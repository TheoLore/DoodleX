//! Persistent application settings with atomic save and forgiving load.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
    Oled,
}

impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::Dark
    }
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::Dark, ThemeMode::Light, ThemeMode::Oled];

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Dark => "Dark",
            ThemeMode::Light => "Light",
            ThemeMode::Oled => "OLED Black",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    pub theme: ThemeMode,
    pub multi_touch: bool,
    pub rotation: bool,
    pub two_finger_undo: bool,
    pub three_finger_redo: bool,
    pub pressure: bool,
    pub grid: bool,
    pub grid_step: u32,
    pub autosave: bool,
    pub compact_toolbar: bool,
    pub show_cursor: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            multi_touch: true,
            rotation: true,
            two_finger_undo: true,
            three_finger_redo: true,
            pressure: true,
            grid: false,
            grid_step: 64,
            autosave: true,
            compact_toolbar: false,
            show_cursor: true,
        }
    }
}

impl UserSettings {
    pub fn normalized(mut self) -> Self {
        self.grid_step = self.grid_step.clamp(8, 512);
        self
    }
}

/// Load settings from `path`, returning defaults when missing or unreadable.
pub fn load_settings(path: &Path) -> UserSettings {
    let Ok(text) = fs::read_to_string(path) else {
        return UserSettings::default();
    };
    serde_json::from_str::<UserSettings>(&text)
        .map(UserSettings::normalized)
        .unwrap_or_default()
}

/// Atomically persist settings to `path` via sibling `.tmp` file + rename.
pub fn save_settings(path: &Path, settings: &UserSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create settings dir: {e}"))?;
    }
    let clean = settings.clone().normalized();
    let json = serde_json::to_string_pretty(&clean).map_err(|e| format!("serialize settings: {e}"))?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "invalid settings filename".to_string())?;
    let tmp = path.with_file_name(format!("{file_name}.tmp"));
    fs::write(&tmp, json).map_err(|e| format!("write settings tmp: {e}"))?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("rename settings: {e}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_path(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("doodlex_settings_{tag}_{nanos}.json"))
    }

    #[test]
    fn roundtrip_and_atomic_cleanup() {
        let p = tmp_path("rt");
        let s = UserSettings {
            theme: ThemeMode::Light,
            multi_touch: false,
            rotation: false,
            two_finger_undo: true,
            three_finger_redo: false,
            pressure: true,
            grid: true,
            grid_step: 128,
            autosave: false,
            compact_toolbar: true,
            show_cursor: false,
        };
        save_settings(&p, &s).expect("save settings");
        let loaded = load_settings(&p);
        assert_eq!(loaded, s);
        let tmp = p.with_file_name(format!("{}.tmp", p.file_name().unwrap().to_str().unwrap()));
        assert!(!tmp.exists());
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn partial_and_corrupt_json_fall_back_safely() {
        let p = tmp_path("partial");
        fs::write(&p, r#"{"grid": true, "grid_step": 9999}"#).unwrap();
        let loaded = load_settings(&p);
        assert!(loaded.grid);
        assert_eq!(loaded.grid_step, 512);
        assert!(loaded.multi_touch);
        assert!(loaded.show_cursor);
        assert_eq!(loaded.theme, ThemeMode::Dark);

        fs::write(&p, "{not json").unwrap();
        assert_eq!(load_settings(&p), UserSettings::default());
        let _ = fs::remove_file(&p);
    }
}
