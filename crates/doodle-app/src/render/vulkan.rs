use std::collections::HashMap;
use std::ffi::{c_void, CStr};

use ash::vk;
use doodle_core::canvas::{Canvas, TILE};

use super::spirv;
use super::{BackendCapabilities, BackendKind, PaintParams, Renderer};

fn vk_err<T>(r: ash::prelude::VkResult<T>) -> Result<T, String> {
    r.map_err(|e| format!("Vulkan error: {e}"))
}

fn has_ext(exts: &[vk::ExtensionProperties], name: &CStr) -> bool {
    exts.iter()
        .any(|e| e.extension_name_as_c_str().map(|s| s == name).unwrap_or(false))
}

fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

fn find_memory_type(
    instance: &ash::Instance,
    phys: vk::PhysicalDevice,
    type_filter: u32,
    props: vk::MemoryPropertyFlags,
) -> Result<u32, String> {
    let mem = unsafe { instance.get_physical_device_memory_properties(phys) };
    for i in 0..mem.memory_type_count as usize {
        if (type_filter & (1 << i)) != 0 && (mem.memory_types[i].property_flags & props) == props {
            return Ok(i as u32);
        }
    }
    Err("no suitable Vulkan memory type".to_string())
}

struct BufferRes {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    size: vk::DeviceSize,
}

struct TextureRes {
    image: vk::Image,
    view: vk::ImageView,
    memory: vk::DeviceMemory,
    width: u32,
    height: u32,
    layout: vk::ImageLayout,
}

struct UiTexture {
    tex: TextureRes,
    sampler: vk::Sampler,
    desc: vk::DescriptorSet,
}

struct PendingTexUpload {
    id: egui::TextureId,
    bytes: Vec<u8>,
    pos: Option<[usize; 2]>,
    width: u32,
    height: u32,
}

pub struct VulkanBackend {
    caps: BackendCapabilities,
    instance: ash::Instance,
    surface_ext: ash::khr::surface::Instance,
    surface: vk::SurfaceKHR,
    phys: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    swapchain_ext: ash::khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    swapchain_extent: vk::Extent2D,
    swapchain_format: vk::Format,
    present_mode: vk::PresentModeKHR,
    surface_caps: vk::SurfaceCapabilitiesKHR,
    framebuffers: Vec<vk::Framebuffer>,
    swapchain_image_views: Vec<vk::ImageView>,
    render_pass: vk::RenderPass,
    descriptor_set_layout: vk::DescriptorSetLayout,
    descriptor_pool: vk::DescriptorPool,
    pipeline_layout: vk::PipelineLayout,
    canvas_pipeline: vk::Pipeline,
    egui_pipeline: vk::Pipeline,
    command_pool: vk::CommandPool,
    command_buffer: vk::CommandBuffer,
    image_available: vk::Semaphore,
    render_finished: vk::Semaphore,
    in_flight: vk::Fence,
    canvas_ubo: BufferRes,
    egui_ubo: BufferRes,
    canvas_sampler: vk::Sampler,
    canvas_desc: vk::DescriptorSet,
    canvas_image: Option<TextureRes>,
    canvas_size: (u32, u32),
    quad_vbo: BufferRes,
    staging: BufferRes,
    ui_vbo: BufferRes,
    ui_vertex_bytes: Vec<u8>,
    ui_textures: HashMap<egui::TextureId, UiTexture>,
    pending_tex_uploads: Vec<PendingTexUpload>,
    pending_swap: bool,
    image_index: u32,
    image_acquired: bool,
}

fn create_buffer(
    device: &ash::Device,
    instance: &ash::Instance,
    phys: vk::PhysicalDevice,
    size: vk::DeviceSize,
    usage: vk::BufferUsageFlags,
    props: vk::MemoryPropertyFlags,
) -> Result<BufferRes, String> {
    let size = size.max(4);
    unsafe {
        let buffer = vk_err(device.create_buffer(
            &vk::BufferCreateInfo {
                size,
                usage,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                ..Default::default()
            },
            None,
        ))?;
        let req = device.get_buffer_memory_requirements(buffer);
        let mt = find_memory_type(instance, phys, req.memory_type_bits, props)?;
        let memory = vk_err(device.allocate_memory(
            &vk::MemoryAllocateInfo {
                allocation_size: req.size,
                memory_type_index: mt,
                ..Default::default()
            },
            None,
        ))?;
        vk_err(device.bind_buffer_memory(buffer, memory, 0))?;
        Ok(BufferRes {
            buffer,
            memory,
            size,
        })
    }
}

impl BufferRes {
    unsafe fn destroy(&self, device: &ash::Device) {
        device.destroy_buffer(self.buffer, None);
        device.free_memory(self.memory, None);
    }
}

fn create_image(
    device: &ash::Device,
    instance: &ash::Instance,
    phys: vk::PhysicalDevice,
    width: u32,
    height: u32,
) -> Result<TextureRes, String> {
    unsafe {
        let image = vk_err(device.create_image(
            &vk::ImageCreateInfo {
                image_type: vk::ImageType::TYPE_2D,
                format: vk::Format::R8G8B8A8_UNORM,
                extent: vk::Extent3D {
                    width,
                    height,
                    depth: 1,
                },
                mip_levels: 1,
                array_layers: 1,
                samples: vk::SampleCountFlags::TYPE_1,
                tiling: vk::ImageTiling::OPTIMAL,
                usage: vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED,
                sharing_mode: vk::SharingMode::EXCLUSIVE,
                initial_layout: vk::ImageLayout::UNDEFINED,
                ..Default::default()
            },
            None,
        ))?;
        let req = device.get_image_memory_requirements(image);
        let mt = find_memory_type(
            instance,
            phys,
            req.memory_type_bits,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )?;
        let memory = vk_err(device.allocate_memory(
            &vk::MemoryAllocateInfo {
                allocation_size: req.size,
                memory_type_index: mt,
                ..Default::default()
            },
            None,
        ))?;
        vk_err(device.bind_image_memory(image, memory, 0))?;
        let view = vk_err(device.create_image_view(
            &vk::ImageViewCreateInfo {
                image,
                view_type: vk::ImageViewType::TYPE_2D,
                format: vk::Format::R8G8B8A8_UNORM,
                subresource_range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                ..Default::default()
            },
            None,
        ))?;
        Ok(TextureRes {
            image,
            view,
            memory,
            width,
            height,
            layout: vk::ImageLayout::UNDEFINED,
        })
    }
}

impl TextureRes {
    unsafe fn destroy(&self, device: &ash::Device) {
        device.destroy_image_view(self.view, None);
        device.destroy_image(self.image, None);
        device.free_memory(self.memory, None);
    }
}

fn create_sampler(
    device: &ash::Device,
    min: vk::Filter,
    mag: vk::Filter,
    wrap: vk::SamplerAddressMode,
) -> Result<vk::Sampler, String> {
    unsafe {
        vk_err(device.create_sampler(
            &vk::SamplerCreateInfo {
                mag_filter: mag,
                min_filter: min,
                address_mode_u: wrap,
                address_mode_v: wrap,
                address_mode_w: wrap,
                anisotropy_enable: vk::FALSE,
                max_anisotropy: 1.0,
                compare_enable: vk::FALSE,
                mip_lod_bias: 0.0,
                min_lod: 0.0,
                max_lod: 0.0,
                border_color: vk::BorderColor::INT_TRANSPARENT_BLACK,
                unnormalized_coordinates: vk::FALSE,
                ..Default::default()
            },
            None,
        ))
    }
}

fn shader_module(device: &ash::Device, code: &[u8]) -> Result<vk::ShaderModule, String> {
    let w = words(code);
    unsafe {
        vk_err(device.create_shader_module(
            &vk::ShaderModuleCreateInfo::default().code(&w),
            None,
        ))
    }
}

impl VulkanBackend {
    pub fn new(window_ptr: *mut c_void) -> Result<Self, String> {
        let entry = unsafe { ash::Entry::load() }.map_err(|e| format!("Vulkan load: {e}"))?;
        let exts = unsafe { vk_err(entry.enumerate_instance_extension_properties(None)) }?;
        if !has_ext(&exts, ash::khr::surface::NAME)
            || !has_ext(&exts, ash::khr::android_surface::NAME)
        {
            return Err("missing VK_KHR_surface or VK_KHR_android_surface".to_string());
        }
        let app_info = vk::ApplicationInfo {
            api_version: vk::make_api_version(0, 1, 0, 0),
            ..Default::default()
        };
        let instance = unsafe {
            vk_err(entry.create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&app_info)
                    .enabled_extension_names(&[
                        ash::khr::surface::NAME.as_ptr(),
                        ash::khr::android_surface::NAME.as_ptr(),
                    ]),
                None,
            ))?
        };
        let surface_ext = ash::khr::surface::Instance::new(&entry, &instance);
        let android_surface_ext = ash::khr::android_surface::Instance::new(&entry, &instance);
        let surface = unsafe {
            vk_err(android_surface_ext.create_android_surface(
                &vk::AndroidSurfaceCreateInfoKHR::default()
                    .window(window_ptr as *mut vk::ANativeWindow),
                None,
            ))?
        };
        let phys_list = unsafe { vk_err(instance.enumerate_physical_devices()) }?;
        let mut chosen = None;
        for p in phys_list {
            let qfam = unsafe { instance.get_physical_device_queue_family_properties(p) };
            let dev_exts = unsafe { vk_err(instance.enumerate_device_extension_properties(p)) }?;
            if !has_ext(&dev_exts, ash::khr::swapchain::NAME) {
                continue;
            }
            for (i, q) in qfam.iter().enumerate() {
                if !q.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
                    continue;
                }
                let supports = unsafe {
                    vk_err(surface_ext.get_physical_device_surface_support(
                        p,
                        i as u32,
                        surface,
                    ))?
                };
                if supports {
                    chosen = Some((p, i as u32));
                    break;
                }
            }
            if chosen.is_some() {
                break;
            }
        }
        let (phys, queue_family) =
            chosen.ok_or_else(|| "no Vulkan physical device with graphics+present".to_string())?;
        let surface_caps = unsafe {
            vk_err(surface_ext.get_physical_device_surface_capabilities(phys, surface))?
        };
        let formats = unsafe {
            vk_err(surface_ext.get_physical_device_surface_formats(phys, surface))?
        };
        let format = formats
            .iter()
            .find(|f| {
                f.format == vk::Format::R8G8B8A8_SRGB
                    && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
            .or_else(|| {
                formats.iter().find(|f| {
                    f.format == vk::Format::R8G8B8A8_UNORM
                        && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
                })
            })
            .or_else(|| formats.first())
            .ok_or_else(|| "no usable Vulkan surface format".to_string())?
            .clone();
        let present_modes = unsafe {
            vk_err(surface_ext.get_physical_device_surface_present_modes(phys, surface))?
        };
        let present_mode = if present_modes.contains(&vk::PresentModeKHR::MAILBOX) {
            vk::PresentModeKHR::MAILBOX
        } else if present_modes.contains(&vk::PresentModeKHR::FIFO) {
            vk::PresentModeKHR::FIFO
        } else {
            *present_modes
                .first()
                .ok_or_else(|| "no Vulkan present mode".to_string())?
        };
        let device = unsafe {
            vk_err(instance.create_device(
                phys,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&[vk::DeviceQueueCreateInfo::default()
                        .queue_family_index(queue_family)
                        .queue_priorities(&[1.0])])
                    .enabled_extension_names(&[ash::khr::swapchain::NAME.as_ptr()]),
                None,
            ))?
        };
        let queue = unsafe { device.get_device_queue(queue_family, 0) };
        let swapchain_ext = ash::khr::swapchain::Device::new(&instance, &device);

        let desc_set_layout = unsafe {
            vk_err(device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&[
                    vk::DescriptorSetLayoutBinding {
                        binding: 0,
                        descriptor_type: vk::DescriptorType::UNIFORM_BUFFER,
                        descriptor_count: 1,
                        stage_flags: vk::ShaderStageFlags::VERTEX,
                        ..Default::default()
                    },
                    vk::DescriptorSetLayoutBinding {
                        binding: 1,
                        descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                        descriptor_count: 1,
                        stage_flags: vk::ShaderStageFlags::FRAGMENT,
                        ..Default::default()
                    },
                ]),
                None,
            ))?
        };
        let descriptor_pool = unsafe {
            vk_err(device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .flags(vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET)
                    .max_sets(512)
                    .pool_sizes(&[
                        vk::DescriptorPoolSize {
                            ty: vk::DescriptorType::UNIFORM_BUFFER,
                            descriptor_count: 512,
                        },
                        vk::DescriptorPoolSize {
                            ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                            descriptor_count: 512,
                        },
                    ]),
                None,
            ))?
        };
        let pipeline_layout = unsafe {
            vk_err(device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&[desc_set_layout]),
                None,
            ))?
        };
        let render_pass = unsafe {
            vk_err(device.create_render_pass(
                &vk::RenderPassCreateInfo::default()
                    .attachments(&[vk::AttachmentDescription {
                        format: format.format,
                        samples: vk::SampleCountFlags::TYPE_1,
                        load_op: vk::AttachmentLoadOp::CLEAR,
                        store_op: vk::AttachmentStoreOp::STORE,
                        stencil_load_op: vk::AttachmentLoadOp::DONT_CARE,
                        stencil_store_op: vk::AttachmentStoreOp::DONT_CARE,
                        initial_layout: vk::ImageLayout::UNDEFINED,
                        final_layout: vk::ImageLayout::PRESENT_SRC_KHR,
                        ..Default::default()
                    }])
                    .subpasses(&[vk::SubpassDescription::default()
                        .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                        .color_attachments(&[vk::AttachmentReference {
                            attachment: 0,
                            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                        }])])
                    .dependencies(&[vk::SubpassDependency {
                        src_subpass: vk::SUBPASS_EXTERNAL,
                        dst_subpass: 0,
                        src_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                        dst_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                        src_access_mask: vk::AccessFlags::empty(),
                        dst_access_mask: vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                        ..Default::default()
                    }]),
                None,
            ))?
        };
        let canvas_vs = shader_module(&device, spirv::CANVAS_VERT_SPV)?;
        let canvas_fs = shader_module(&device, spirv::CANVAS_FRAG_SPV)?;
        let egui_vs = shader_module(&device, spirv::EGUI_VERT_SPV)?;
        let egui_fs = shader_module(&device, spirv::EGUI_FRAG_SPV)?;
        let dynamic = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let viewport_state = vk::PipelineViewportStateCreateInfo {
            viewport_count: 1,
            scissor_count: 1,
            ..Default::default()
        };
        let raster = vk::PipelineRasterizationStateCreateInfo {
            polygon_mode: vk::PolygonMode::FILL,
            cull_mode: vk::CullModeFlags::NONE,
            front_face: vk::FrontFace::COUNTER_CLOCKWISE,
            line_width: 1.0,
            ..Default::default()
        };
        let multisample = vk::PipelineMultisampleStateCreateInfo {
            rasterization_samples: vk::SampleCountFlags::TYPE_1,
            ..Default::default()
        };
        let no_blend = [vk::PipelineColorBlendAttachmentState {
            blend_enable: vk::FALSE,
            src_color_blend_factor: vk::BlendFactor::ONE,
            dst_color_blend_factor: vk::BlendFactor::ZERO,
            color_blend_op: vk::BlendOp::ADD,
            src_alpha_blend_factor: vk::BlendFactor::ONE,
            dst_alpha_blend_factor: vk::BlendFactor::ZERO,
            alpha_blend_op: vk::BlendOp::ADD,
            color_write_mask: vk::ColorComponentFlags::RGBA,
        }];
        let ui_blend = [vk::PipelineColorBlendAttachmentState {
            blend_enable: vk::TRUE,
            src_color_blend_factor: vk::BlendFactor::ONE,
            dst_color_blend_factor: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            color_blend_op: vk::BlendOp::ADD,
            src_alpha_blend_factor: vk::BlendFactor::ONE,
            dst_alpha_blend_factor: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            alpha_blend_op: vk::BlendOp::ADD,
            color_write_mask: vk::ColorComponentFlags::RGBA,
        }];
        let canvas_vi = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&[vk::VertexInputBindingDescription {
                binding: 0,
                stride: 8,
                input_rate: vk::VertexInputRate::VERTEX,
            }])
            .vertex_attribute_descriptions(&[vk::VertexInputAttributeDescription {
                location: 0,
                binding: 0,
                format: vk::Format::R32G32_SFLOAT,
                offset: 0,
            }]);
        let ui_vi = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&[vk::VertexInputBindingDescription {
                binding: 0,
                stride: 20,
                input_rate: vk::VertexInputRate::VERTEX,
            }])
            .vertex_attribute_descriptions(&[
                vk::VertexInputAttributeDescription {
                    location: 0,
                    binding: 0,
                    format: vk::Format::R32G32_SFLOAT,
                    offset: 0,
                },
                vk::VertexInputAttributeDescription {
                    location: 1,
                    binding: 0,
                    format: vk::Format::R32G32_SFLOAT,
                    offset: 8,
                },
                vk::VertexInputAttributeDescription {
                    location: 2,
                    binding: 0,
                    format: vk::Format::R8G8B8A8_UNORM,
                    offset: 16,
                },
            ]);
        let make_pipeline = |vs: vk::ShaderModule,
                             fs: vk::ShaderModule,
                             vi: &vk::PipelineVertexInputStateCreateInfo<'_>,
                             cb: &[vk::PipelineColorBlendAttachmentState]|
         -> Result<vk::Pipeline, String> {
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(vs)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(fs)
                    .name(c"main"),
            ];
            let input_assembly =
                vk::PipelineInputAssemblyStateCreateInfo::default()
                    .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(cb);
            let dyn_state = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic);
            let infos = [vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(vi)
                .input_assembly_state(&input_assembly)
                .viewport_state(&viewport_state)
                .rasterization_state(&raster)
                .multisample_state(&multisample)
                .color_blend_state(&blend)
                .dynamic_state(&dyn_state)
                .layout(pipeline_layout)
                .render_pass(render_pass)];
            let mut res = unsafe {
                device.create_graphics_pipelines(vk::PipelineCache::null(), &infos, None)
            }
            .map_err(|(_, e)| format!("Vulkan error: {e}"))?;
            Ok(res.remove(0))
        };
        let canvas_pipeline = make_pipeline(canvas_vs, canvas_fs, &canvas_vi, &no_blend)?;
        let egui_pipeline = make_pipeline(egui_vs, egui_fs, &ui_vi, &ui_blend)?;
        unsafe {
            device.destroy_shader_module(canvas_vs, None);
            device.destroy_shader_module(canvas_fs, None);
            device.destroy_shader_module(egui_vs, None);
            device.destroy_shader_module(egui_fs, None);
        }

        let command_pool = unsafe {
            vk_err(device.create_command_pool(
                &vk::CommandPoolCreateInfo {
                    flags: vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
                    queue_family_index: queue_family,
                    ..Default::default()
                },
                None,
            ))?
        };
        let command_buffer = unsafe {
            vk_err(device.allocate_command_buffers(&vk::CommandBufferAllocateInfo {
                command_pool,
                level: vk::CommandBufferLevel::PRIMARY,
                command_buffer_count: 1,
                ..Default::default()
            }))?
            .remove(0)
        };
        let image_available = unsafe {
            vk_err(device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None))?
        };
        let render_finished = unsafe {
            vk_err(device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None))?
        };
        let in_flight = unsafe {
            vk_err(device.create_fence(
                &vk::FenceCreateInfo {
                    flags: vk::FenceCreateFlags::SIGNALED,
                    ..Default::default()
                },
                None,
            ))?
        };
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let canvas_ubo = create_buffer(
            &device,
            &instance,
            phys,
            48,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
            host,
        )?;
        let egui_ubo = create_buffer(
            &device,
            &instance,
            phys,
            16,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
            host,
        )?;
        let quad_vbo = create_buffer(
            &device,
            &instance,
            phys,
            48,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            host,
        )?;
        unsafe {
            let ptr = vk_err(device.map_memory(quad_vbo.memory, 0, 48, vk::MemoryMapFlags::default()))?;
            let verts: [f32; 12] = [
                0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0,
            ];
            std::ptr::copy_nonoverlapping(verts.as_ptr() as *const u8, ptr as *mut u8, 48);
            device.unmap_memory(quad_vbo.memory);
        }
        let staging = create_buffer(
            &device,
            &instance,
            phys,
            1024 * 1024,
            vk::BufferUsageFlags::TRANSFER_SRC,
            host,
        )?;
        let ui_vbo = create_buffer(
            &device,
            &instance,
            phys,
            1024 * 1024,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            host,
        )?;
        let canvas_sampler = create_sampler(
            &device,
            vk::Filter::LINEAR,
            vk::Filter::LINEAR,
            vk::SamplerAddressMode::CLAMP_TO_EDGE,
        )?;
        let canvas_desc = unsafe {
            vk_err(device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(descriptor_pool)
                    .set_layouts(&[desc_set_layout]),
            ))?
            .remove(0)
        };
        unsafe {
            device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(canvas_desc)
                    .dst_binding(0)
                    .descriptor_count(1)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .buffer_info(&[vk::DescriptorBufferInfo {
                        buffer: canvas_ubo.buffer,
                        offset: 0,
                        range: 48,
                    }])],
                &[],
            );
        }

        let props = unsafe { instance.get_physical_device_properties(phys) };
        let caps = BackendCapabilities {
            kind: BackendKind::Vulkan,
            max_texture_size: props.limits.max_image_dimension2_d,
            device_name: unsafe {
                CStr::from_ptr(props.device_name.as_ptr())
                    .to_string_lossy()
                    .into_owned()
            },
        };

        let mut b = Self {
            caps,
            instance,
            surface_ext,
            surface,
            phys,
            device,
            queue,
            swapchain_ext,
            swapchain: vk::SwapchainKHR::null(),
            swapchain_extent: vk::Extent2D { width: 0, height: 0 },
            swapchain_format: format.format,
            present_mode,
            surface_caps,
            framebuffers: Vec::new(),
            swapchain_image_views: Vec::new(),
            render_pass,
            descriptor_set_layout: desc_set_layout,
            descriptor_pool,
            pipeline_layout,
            canvas_pipeline,
            egui_pipeline,
            command_pool,
            command_buffer,
            image_available,
            render_finished,
            in_flight,
            canvas_ubo,
            egui_ubo,
            canvas_sampler,
            canvas_desc,
            canvas_image: None,
            canvas_size: (0, 0),
            quad_vbo,
            staging,
            ui_vbo,
            ui_vertex_bytes: Vec::new(),
            ui_textures: HashMap::new(),
            pending_tex_uploads: Vec::new(),
            pending_swap: false,
            image_index: 0,
            image_acquired: false,
        };
        b.recreate_swapchain(1, 1)?;
        Ok(b)
    }

    fn recreate_swapchain(&mut self, width: u32, height: u32) -> Result<(), String> {
        let caps = self.surface_caps;
        let cw = if caps.max_image_extent.width == u32::MAX {
            width.max(1)
        } else {
            width.max(caps.min_image_extent.width).min(caps.max_image_extent.width).max(1)
        };
        let ch = if caps.max_image_extent.height == u32::MAX {
            height.max(1)
        } else {
            height.max(caps.min_image_extent.height).min(caps.max_image_extent.height).max(1)
        };
        if self.swapchain != vk::SwapchainKHR::null()
            && self.swapchain_extent.width == cw
            && self.swapchain_extent.height == ch
            && !self.pending_swap
        {
            return Ok(());
        }
        self.pending_swap = false;
        self.image_acquired = false;
        unsafe {
            self.device.queue_wait_idle(self.queue).map_err(|e| format!("{e}"))?;
            self.destroy_swapchain();
            let mut count = caps.min_image_count.max(2);
            if caps.max_image_count > 0 {
                count = count.min(caps.max_image_count);
            }
            let swapchain = vk_err(self.swapchain_ext.create_swapchain(
                &vk::SwapchainCreateInfoKHR {
                    surface: self.surface,
                    min_image_count: count,
                    image_format: self.swapchain_format,
                    image_color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
                    image_extent: vk::Extent2D {
                        width: cw,
                        height: ch,
                    },
                    image_array_layers: 1,
                    image_usage: vk::ImageUsageFlags::COLOR_ATTACHMENT,
                    image_sharing_mode: vk::SharingMode::EXCLUSIVE,
                    pre_transform: caps.current_transform,
                    composite_alpha: vk::CompositeAlphaFlagsKHR::OPAQUE,
                    present_mode: self.present_mode,
                    clipped: vk::TRUE,
                    ..Default::default()
                },
                None,
            ))?;
            let images = vk_err(self.swapchain_ext.get_swapchain_images(swapchain))?;
            let mut framebuffers = Vec::with_capacity(images.len());
            let mut views = Vec::with_capacity(images.len());
            for img in &images {
                let view = vk_err(self.device.create_image_view(
                    &vk::ImageViewCreateInfo {
                        image: *img,
                        view_type: vk::ImageViewType::TYPE_2D,
                        format: self.swapchain_format,
                        subresource_range: vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        },
                        ..Default::default()
                    },
                    None,
                ))?;
                let fb = vk_err(self.device.create_framebuffer(
                    &vk::FramebufferCreateInfo::default()
                        .render_pass(self.render_pass)
                        .attachments(&[view])
                        .width(cw)
                        .height(ch)
                        .layers(1),
                    None,
                ))?;
                framebuffers.push(fb);
                views.push(view);
            }
            self.swapchain = swapchain;
            self.swapchain_extent = vk::Extent2D { width: cw, height: ch };
            self.framebuffers = framebuffers;
            self.swapchain_image_views = views;
        }
        Ok(())
    }

    unsafe fn destroy_swapchain(&mut self) {
        for fb in self.framebuffers.drain(..) {
            self.device.destroy_framebuffer(fb, None);
        }
        for v in self.swapchain_image_views.drain(..) {
            self.device.destroy_image_view(v, None);
        }
        if self.swapchain != vk::SwapchainKHR::null() {
            self.swapchain_ext.destroy_swapchain(self.swapchain, None);
            self.swapchain = vk::SwapchainKHR::null();
        }
        self.image_acquired = false;
    }

    fn ensure_canvas_texture(&mut self, cw: u32, ch: u32) -> Result<(), String> {
        if self.canvas_size == (cw, ch) && self.canvas_image.is_some() {
            return Ok(());
        }
        unsafe {
            if let Some(old) = self.canvas_image.take() {
                old.destroy(&self.device);
            }
            let tex = create_image(&self.device, &self.instance, self.phys, cw.max(1), ch.max(1))?;
            self.device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(self.canvas_desc)
                    .dst_binding(1)
                    .descriptor_count(1)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&[vk::DescriptorImageInfo {
                        sampler: self.canvas_sampler,
                        image_view: tex.view,
                        image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    }])],
                &[],
            );
            self.canvas_image = Some(tex);
            self.canvas_size = (cw, ch);
        }
        Ok(())
    }

    fn ensure_staging(&mut self, needed: usize) -> Result<(), String> {
        if (self.staging.size as usize) >= needed {
            return Ok(());
        }
        unsafe {
            self.device.queue_wait_idle(self.queue).map_err(|e| format!("{e}"))?;
            self.staging.destroy(&self.device);
        }
        let size = needed.max(self.staging.size as usize * 2).max(1024 * 1024);
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        self.staging = create_buffer(
            &self.device,
            &self.instance,
            self.phys,
            size as vk::DeviceSize,
            vk::BufferUsageFlags::TRANSFER_SRC,
            host,
        )?;
        Ok(())
    }

    fn ensure_ui_vbo(&mut self, needed: usize) -> Result<(), String> {
        if (self.ui_vbo.size as usize) >= needed {
            return Ok(());
        }
        unsafe {
            self.device.queue_wait_idle(self.queue).map_err(|e| format!("{e}"))?;
            self.ui_vbo.destroy(&self.device);
        }
        let size = needed.max(self.ui_vbo.size as usize * 2).max(1024 * 1024);
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        self.ui_vbo = create_buffer(
            &self.device,
            &self.instance,
            self.phys,
            size as vk::DeviceSize,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            host,
        )?;
        Ok(())
    }

    fn alloc_ui_desc(&self) -> Result<vk::DescriptorSet, String> {
        unsafe {
            let mut sets = vk_err(self.device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(self.descriptor_pool)
                    .set_layouts(&[self.descriptor_set_layout]),
            ))?;
            let s = sets.remove(0);
            self.device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(s)
                    .dst_binding(0)
                    .descriptor_count(1)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .buffer_info(&[vk::DescriptorBufferInfo {
                        buffer: self.egui_ubo.buffer,
                        offset: 0,
                        range: 16,
                    }])],
                &[],
            );
            Ok(s)
        }
    }

    fn image_bytes(image: &egui::ImageData) -> Vec<u8> {
        let (w, h) = (image.width(), image.height());
        let mut bytes = Vec::with_capacity(w * h * 4);
        match image {
            egui::ImageData::Color(img) => {
                for p in &img.pixels {
                    bytes.extend_from_slice(&p.to_array());
                }
            }
            egui::ImageData::Font(img) => {
                for p in img.srgba_pixels(None) {
                    bytes.extend_from_slice(&p.to_array());
                }
            }
        }
        bytes
    }

    fn apply_egui_textures(&mut self, delta: &egui::TexturesDelta) -> Result<(), String> {
        unsafe {
            for id in &delta.free {
                if let Some(ut) = self.ui_textures.remove(id) {
                    self.device.free_descriptor_sets(self.descriptor_pool, &[ut.desc])
                        .map_err(|e| format!("{e}"))?;
                    self.device.destroy_sampler(ut.sampler, None);
                    ut.tex.destroy(&self.device);
                }
            }
            for (id, image_delta) in &delta.set {
                let (w, h) = (image_delta.image.width() as u32, image_delta.image.height() as u32);
                let bytes = Self::image_bytes(&image_delta.image);
                let opts = image_delta.options;
                let min = match opts.minification {
                    egui::TextureFilter::Nearest => vk::Filter::NEAREST,
                    egui::TextureFilter::Linear => vk::Filter::LINEAR,
                };
                let mag = match opts.magnification {
                    egui::TextureFilter::Nearest => vk::Filter::NEAREST,
                    egui::TextureFilter::Linear => vk::Filter::LINEAR,
                };
                let wrap = match opts.wrap_mode {
                    egui::TextureWrapMode::ClampToEdge => vk::SamplerAddressMode::CLAMP_TO_EDGE,
                    egui::TextureWrapMode::Repeat => vk::SamplerAddressMode::REPEAT,
                    egui::TextureWrapMode::MirroredRepeat => vk::SamplerAddressMode::MIRRORED_REPEAT,
                };
                let existing = self.ui_textures.get(id);
                if let (Some(pos), Some(_)) = (image_delta.pos, existing) {
                    self.pending_tex_uploads.push(PendingTexUpload {
                        id: *id,
                        bytes,
                        pos: Some([pos[0], pos[1]]),
                        width: w,
                        height: h,
                    });
                    continue;
                }
                let sampler = create_sampler(&self.device, min, mag, wrap)?;
                let tex = create_image(&self.device, &self.instance, self.phys, w.max(1), h.max(1))?;
                let desc = self.alloc_ui_desc()?;
                self.device.update_descriptor_sets(
                    &[vk::WriteDescriptorSet::default()
                        .dst_set(desc)
                        .dst_binding(1)
                        .descriptor_count(1)
                        .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                        .image_info(&[vk::DescriptorImageInfo {
                            sampler,
                            image_view: tex.view,
                            image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        }])],
                    &[],
                );
                if let Some(old) = self.ui_textures.remove(id) {
                    self.device.free_descriptor_sets(self.descriptor_pool, &[old.desc])
                        .map_err(|e| format!("{e}"))?;
                    self.device.destroy_sampler(old.sampler, None);
                    old.tex.destroy(&self.device);
                }
                self.ui_textures.insert(*id, UiTexture { tex, sampler, desc });
                self.pending_tex_uploads.push(PendingTexUpload {
                    id: *id,
                    bytes,
                    pos: None,
                    width: w,
                    height: h,
                });
            }
        }
        Ok(())
    }

    fn upload_ubo<T: Copy>(&self, buf: &BufferRes, data: &[T]) -> Result<(), String> {
        let bytes = std::mem::size_of_val(data);
        unsafe {
            let ptr = vk_err(self.device.map_memory(buf.memory, 0, bytes as vk::DeviceSize, vk::MemoryMapFlags::default()))?;
            std::ptr::copy_nonoverlapping(data.as_ptr() as *const u8, ptr as *mut u8, bytes);
            self.device.unmap_memory(buf.memory);
        }
        Ok(())
    }

    fn record_barrier(
        device: &ash::Device,
        cmd: vk::CommandBuffer,
        image: vk::Image,
        old: vk::ImageLayout,
        new: vk::ImageLayout,
        src_stage: vk::PipelineStageFlags,
        dst_stage: vk::PipelineStageFlags,
        src_access: vk::AccessFlags,
        dst_access: vk::AccessFlags,
    ) {
        unsafe {
            device.cmd_pipeline_barrier(
                cmd,
                src_stage,
                dst_stage,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[vk::ImageMemoryBarrier {
                    src_access_mask: src_access,
                    dst_access_mask: dst_access,
                    old_layout: old,
                    new_layout: new,
                    src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                    dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                    image,
                    subresource_range: vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    },
                    ..Default::default()
                }],
            );
        }
    }

    fn render_inner(
        &mut self,
        canvas: &mut Canvas,
        params: &PaintParams,
        screen_px: [f32; 2],
        ppp: f32,
        primitives: &[egui::ClippedPrimitive],
        textures_delta: &egui::TexturesDelta,
    ) -> Result<(), String> {
        let w = screen_px[0] as u32;
        let h = screen_px[1] as u32;
        if w == 0 || h == 0 {
            return Ok(());
        }
        if w > self.caps.max_texture_size || h > self.caps.max_texture_size {
            return Err("screen exceeds Vulkan image limits".to_string());
        }
        self.recreate_swapchain(w, h)?;
        unsafe {
            vk_err(self.device.wait_for_fences(&[self.in_flight], true, u64::MAX))?;
            vk_err(self.device.reset_fences(&[self.in_flight]))?;
        }

        let (dirty, full) = canvas.recomposite_dirty();
        let (cw, ch) = (canvas.width, canvas.height);
        self.ensure_canvas_texture(cw, ch)?;
        self.apply_egui_textures(textures_delta)?;

        let mut staging_needed = 0usize;
        let full_bytes = (cw as usize) * (ch as usize) * 4;
        if full {
            staging_needed += full_bytes;
        } else {
            for &(tx, ty) in &dirty {
                let x0 = tx * TILE;
                let y0 = ty * TILE;
                if x0 >= cw || y0 >= ch {
                    continue;
                }
                let tw = TILE.min(cw - x0) as usize;
                let th = TILE.min(ch - y0) as usize;
                staging_needed += (tw * th * 4 + 3) & !3;
            }
        }
        for u in &self.pending_tex_uploads {
            staging_needed += (u.bytes.len() + 3) & !3;
        }
        self.ensure_staging(staging_needed)?;

        self.ui_vertex_bytes.clear();
        for cp in primitives {
            let mesh = match &cp.primitive {
                egui::epaint::Primitive::Mesh(m) => m,
                egui::epaint::Primitive::Callback(_) => continue,
            };
            for &idx in &mesh.indices {
                let Some(v) = mesh.vertices.get(idx as usize) else {
                    continue;
                };
                self.ui_vertex_bytes
                    .extend_from_slice(&(v.pos.x * ppp).to_le_bytes());
                self.ui_vertex_bytes
                    .extend_from_slice(&(v.pos.y * ppp).to_le_bytes());
                self.ui_vertex_bytes.extend_from_slice(&v.uv.x.to_le_bytes());
                self.ui_vertex_bytes.extend_from_slice(&v.uv.y.to_le_bytes());
                self.ui_vertex_bytes.extend_from_slice(&v.color.to_array());
            }
        }
        self.ensure_ui_vbo(self.ui_vertex_bytes.len())?;

        let mut offset = 0usize;
        let mut canvas_copies: Vec<vk::BufferImageCopy> = Vec::new();
        unsafe {
            let map = vk_err(self.device.map_memory(
                self.staging.memory,
                0,
                staging_needed.max(4) as vk::DeviceSize,
                vk::MemoryMapFlags::default(),
            ))? as *mut u8;
            if full {
                std::ptr::copy_nonoverlapping(canvas.composite.as_ptr(), map.add(offset), full_bytes);
                canvas_copies.push(vk::BufferImageCopy {
                    buffer_offset: offset as vk::DeviceSize,
                    buffer_row_length: 0,
                    buffer_image_height: 0,
                    image_subresource: vk::ImageSubresourceLayers {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        mip_level: 0,
                        base_array_layer: 0,
                        layer_count: 1,
                    },
                    image_offset: vk::Offset3D { x: 0, y: 0, z: 0 },
                    image_extent: vk::Extent3D {
                        width: cw,
                        height: ch,
                        depth: 1,
                    },
                });
                offset += (full_bytes + 3) & !3;
            } else {
                for &(tx, ty) in &dirty {
                    let x0 = tx * TILE;
                    let y0 = ty * TILE;
                    if x0 >= cw || y0 >= ch {
                        continue;
                    }
                    let tw = TILE.min(cw - x0) as usize;
                    let th = TILE.min(ch - y0) as usize;
                    let row_bytes = tw * 4;
                    for row in 0..th {
                        let src = ((y0 as usize + row) * cw as usize + x0 as usize) * 4;
                        let dst = offset + row * row_bytes;
                        std::ptr::copy_nonoverlapping(
                            canvas.composite.as_ptr().add(src),
                            map.add(dst),
                            row_bytes,
                        );
                    }
                    canvas_copies.push(vk::BufferImageCopy {
                        buffer_offset: offset as vk::DeviceSize,
                        buffer_row_length: 0,
                        buffer_image_height: 0,
                        image_subresource: vk::ImageSubresourceLayers {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            mip_level: 0,
                            base_array_layer: 0,
                            layer_count: 1,
                        },
                        image_offset: vk::Offset3D {
                            x: x0 as i32,
                            y: y0 as i32,
                            z: 0,
                        },
                        image_extent: vk::Extent3D {
                            width: tw as u32,
                            height: th as u32,
                            depth: 1,
                        },
                    });
                    offset += (tw * th * 4 + 3) & !3;
                }
            }
            let mut ui_copies: Vec<(vk::Image, vk::BufferImageCopy, vk::ImageLayout)> =
                Vec::new();
            for u in &self.pending_tex_uploads {
                std::ptr::copy_nonoverlapping(u.bytes.as_ptr(), map.add(offset), u.bytes.len());
                let Some(ut) = self.ui_textures.get(&u.id) else {
                    continue;
                };
                let (x, y, uw, uh) = match u.pos {
                    Some(pos) => (pos[0] as i32, pos[1] as i32, u.width, u.height),
                    None => (0, 0, ut.tex.width, ut.tex.height),
                };
                ui_copies.push((
                    ut.tex.image,
                    vk::BufferImageCopy {
                        buffer_offset: offset as vk::DeviceSize,
                        buffer_row_length: 0,
                        buffer_image_height: 0,
                        image_subresource: vk::ImageSubresourceLayers {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            mip_level: 0,
                            base_array_layer: 0,
                            layer_count: 1,
                        },
                        image_offset: vk::Offset3D { x, y, z: 0 },
                        image_extent: vk::Extent3D {
                            width: uw,
                            height: uh,
                            depth: 1,
                        },
                    },
                    ut.tex.layout,
                ));
                offset += (u.bytes.len() + 3) & !3;
            }
            self.device.unmap_memory(self.staging.memory);
            if !self.ui_vertex_bytes.is_empty() {
                let ptr = vk_err(self.device.map_memory(
                    self.ui_vbo.memory,
                    0,
                    self.ui_vertex_bytes.len() as vk::DeviceSize,
                    vk::MemoryMapFlags::default(),
                ))?;
                std::ptr::copy_nonoverlapping(
                    self.ui_vertex_bytes.as_ptr(),
                    ptr as *mut u8,
                    self.ui_vertex_bytes.len(),
                );
                self.device.unmap_memory(self.ui_vbo.memory);
            }

            let scale = params.fit_px * params.zoom;
            let (sin, cos) = params.rotation.sin_cos();
            self.upload_ubo(
                &self.canvas_ubo,
                &[
                    screen_px[0], screen_px[1],
                    params.canvas_w as f32, params.canvas_h as f32,
                    params.vp_center_px[0], params.vp_center_px[1],
                    params.offset_px[0], params.offset_px[1],
                    scale, cos, sin, 0.0,
                ],
            )?;
            self.upload_ubo(&self.egui_ubo, &[screen_px[0], screen_px[1], 0.0, 0.0])?;

            let (image_index, suboptimal) =
                match self.swapchain_ext.acquire_next_image(
                    self.swapchain,
                    u64::MAX,
                    self.image_available,
                    vk::Fence::null(),
                ) {
                    Ok(v) => v,
                    Err(e)
                        if e == vk::Result::ERROR_OUT_OF_DATE_KHR
                            || e == vk::Result::SUBOPTIMAL_KHR =>
                    {
                        self.pending_swap = true;
                        return Ok(());
                    }
                    Err(e) => return Err(format!("Vulkan error: {e}")),
                };
            if suboptimal {
                self.pending_swap = true;
            }
            self.image_index = image_index;
            self.image_acquired = true;

            vk_err(self.device.begin_command_buffer(
                self.command_buffer,
                &vk::CommandBufferBeginInfo {
                    flags: vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT,
                    ..Default::default()
                },
            ))?;
            self.device.cmd_set_viewport(
                self.command_buffer,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: screen_px[0],
                    height: screen_px[1],
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            let full_scissor = [vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: self.swapchain_extent,
            }];
            self.device.cmd_set_scissor(self.command_buffer, 0, &full_scissor);

            if let Some(tex) = self.canvas_image.as_mut() {
                if !canvas_copies.is_empty() {
                    if tex.layout != vk::ImageLayout::TRANSFER_DST_OPTIMAL {
                        Self::record_barrier(
                            &self.device,
                            self.command_buffer,
                            tex.image,
                            tex.layout,
                            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                            vk::PipelineStageFlags::FRAGMENT_SHADER,
                            vk::PipelineStageFlags::TRANSFER,
                            vk::AccessFlags::SHADER_READ,
                            vk::AccessFlags::TRANSFER_WRITE,
                        );
                        tex.layout = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
                    }
                    self.device.cmd_copy_buffer_to_image(
                        self.command_buffer,
                        self.staging.buffer,
                        tex.image,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        &canvas_copies,
                    );
                    Self::record_barrier(
                        &self.device,
                        self.command_buffer,
                        tex.image,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        vk::PipelineStageFlags::TRANSFER,
                        vk::PipelineStageFlags::FRAGMENT_SHADER,
                        vk::AccessFlags::TRANSFER_WRITE,
                        vk::AccessFlags::SHADER_READ,
                    );
                    tex.layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
                }
            }
            for (img, copy, old_layout) in &ui_copies {
                Self::record_barrier(
                    &self.device,
                    self.command_buffer,
                    *img,
                    *old_layout,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::PipelineStageFlags::FRAGMENT_SHADER,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::AccessFlags::SHADER_READ,
                    vk::AccessFlags::TRANSFER_WRITE,
                );
                self.device.cmd_copy_buffer_to_image(
                    self.command_buffer,
                    self.staging.buffer,
                    *img,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    std::slice::from_ref(copy),
                );
                Self::record_barrier(
                    &self.device,
                    self.command_buffer,
                    *img,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::FRAGMENT_SHADER,
                    vk::AccessFlags::TRANSFER_WRITE,
                    vk::AccessFlags::SHADER_READ,
                );
            }
            for (img, _, _) in &ui_copies {
                if let Some(ut) = self.ui_textures.values_mut().find(|ut| ut.tex.image == *img) {
                    ut.tex.layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
                }
            }
            self.pending_tex_uploads.clear();

            let clear = vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [0.105, 0.113, 0.137, 1.0],
                },
            };
            self.device.cmd_begin_render_pass(
                self.command_buffer,
                &vk::RenderPassBeginInfo::default()
                    .render_pass(self.render_pass)
                    .framebuffer(self.framebuffers[image_index as usize])
                    .render_area(vk::Rect2D {
                        offset: vk::Offset2D { x: 0, y: 0 },
                        extent: self.swapchain_extent,
                    })
                    .clear_values(&[clear]),
                vk::SubpassContents::INLINE,
            );
            self.device.cmd_bind_pipeline(
                self.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                self.canvas_pipeline,
            );
            self.device.cmd_bind_descriptor_sets(
                self.command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                self.pipeline_layout,
                0,
                &[self.canvas_desc],
                &[],
            );
            self.device.cmd_bind_vertex_buffers(
                self.command_buffer,
                0,
                &[self.quad_vbo.buffer],
                &[0],
            );
            self.device.cmd_draw(self.command_buffer, 6, 1, 0, 0);

            if !self.ui_vertex_bytes.is_empty() {
                self.device.cmd_bind_pipeline(
                    self.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.egui_pipeline,
                );
                self.device.cmd_bind_vertex_buffers(
                    self.command_buffer,
                    0,
                    &[self.ui_vbo.buffer],
                    &[0],
                );
                let mut vertex_offset = 0u32;
                for cp in primitives {
                    let mesh = match &cp.primitive {
                        egui::epaint::Primitive::Mesh(m) => m,
                        egui::epaint::Primitive::Callback(_) => continue,
                    };
                    if mesh.indices.is_empty() {
                        continue;
                    }
                    let n = mesh.indices.len() as u32;
                    let c = cp.clip_rect;
                    let x0 = (c.min.x * ppp).floor().max(0.0) as i32;
                    let x1 = (c.max.x * ppp).ceil().min(screen_px[0]) as i32;
                    let y0 = (c.min.y * ppp).floor().max(0.0) as i32;
                    let y1 = (c.max.y * ppp).ceil().min(screen_px[1]) as i32;
                    let sw = (x1 - x0).max(0) as u32;
                    let sh = (y1 - y0).max(0) as u32;
                    if sw == 0 || sh == 0 {
                        vertex_offset += n;
                        continue;
                    }
                    let Some(ut) = self.ui_textures.get(&mesh.texture_id) else {
                        vertex_offset += n;
                        continue;
                    };
                    self.device.cmd_set_scissor(
                        self.command_buffer,
                        0,
                        &[vk::Rect2D {
                            offset: vk::Offset2D { x: x0, y: y0 },
                            extent: vk::Extent2D {
                                width: sw,
                                height: sh,
                            },
                        }],
                    );
                    self.device.cmd_bind_descriptor_sets(
                        self.command_buffer,
                        vk::PipelineBindPoint::GRAPHICS,
                        self.pipeline_layout,
                        0,
                        &[ut.desc],
                        &[],
                    );
                    self.device.cmd_draw(self.command_buffer, n, 1, vertex_offset, 0);
                    vertex_offset += n;
                }
            }
            self.device.cmd_end_render_pass(self.command_buffer);
            vk_err(self.device.end_command_buffer(self.command_buffer))?;

            let waits = [self.image_available];
            let stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let signals = [self.render_finished];
            let cmds = [self.command_buffer];
            let submits = [vk::SubmitInfo::default()
                .wait_semaphores(&waits)
                .wait_dst_stage_mask(&stages)
                .command_buffers(&cmds)
                .signal_semaphores(&signals)];
            vk_err(self.device.queue_submit(self.queue, &submits, self.in_flight))?;
        }
        Ok(())
    }

    unsafe fn destroy_swapchain_and_device(&mut self) {
        self.device.queue_wait_idle(self.queue).ok();
        self.destroy_swapchain();
        for (_, ut) in self.ui_textures.drain() {
            self.device.free_descriptor_sets(self.descriptor_pool, &[ut.desc]).ok();
            self.device.destroy_sampler(ut.sampler, None);
            ut.tex.destroy(&self.device);
        }
        if let Some(c) = self.canvas_image.take() {
            c.destroy(&self.device);
        }
        self.canvas_ubo.destroy(&self.device);
        self.egui_ubo.destroy(&self.device);
        self.quad_vbo.destroy(&self.device);
        self.staging.destroy(&self.device);
        self.ui_vbo.destroy(&self.device);
        self.device.destroy_sampler(self.canvas_sampler, None);
        self.device.destroy_fence(self.in_flight, None);
        self.device.destroy_semaphore(self.render_finished, None);
        self.device.destroy_semaphore(self.image_available, None);
        self.device.destroy_command_pool(self.command_pool, None);
        self.device.destroy_pipeline(self.egui_pipeline, None);
        self.device.destroy_pipeline(self.canvas_pipeline, None);
        self.device.destroy_pipeline_layout(self.pipeline_layout, None);
        self.device.destroy_descriptor_pool(self.descriptor_pool, None);
        self.device.destroy_descriptor_set_layout(self.descriptor_set_layout, None);
        self.device.destroy_render_pass(self.render_pass, None);
        self.device.destroy_device(None);
        self.surface_ext.destroy_surface(self.surface, None);
        self.instance.destroy_instance(None);
    }
}

impl Renderer for VulkanBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Vulkan
    }

    fn capabilities(&self) -> &BackendCapabilities {
        &self.caps
    }

    fn render(
        &mut self,
        canvas: &mut Canvas,
        params: &PaintParams,
        screen_px: [f32; 2],
        ppp: f32,
        primitives: &[egui::ClippedPrimitive],
        textures_delta: &egui::TexturesDelta,
    ) -> Result<(), String> {
        self.render_inner(canvas, params, screen_px, ppp, primitives, textures_delta)
    }

    fn present(&mut self) -> Result<(), String> {
        if !self.image_acquired || self.swapchain == vk::SwapchainKHR::null() {
            return Ok(());
        }
        unsafe {
            let swapchains = [self.swapchain];
            let indices = [self.image_index];
            let waits = [self.render_finished];
            let info = vk::PresentInfoKHR::default()
                .wait_semaphores(&waits)
                .swapchains(&swapchains)
                .image_indices(&indices);
            match self.swapchain_ext.queue_present(self.queue, &info) {
                Ok(suboptimal) => {
                    if suboptimal {
                        self.pending_swap = true;
                    }
                }
                Err(e)
                    if e == vk::Result::ERROR_OUT_OF_DATE_KHR
                        || e == vk::Result::SUBOPTIMAL_KHR =>
                {
                    self.pending_swap = true;
                }
                Err(e) => return Err(format!("Vulkan error: {e}")),
            }
        }
        Ok(())
    }
}

impl Drop for VulkanBackend {
    fn drop(&mut self) {
        unsafe {
            self.destroy_swapchain_and_device();
        }
    }
}
