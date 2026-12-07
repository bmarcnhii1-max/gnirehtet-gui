use crate::lang::Lang;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub auto_start_on_device: bool,
    pub minimize_to_tray: bool,
    pub restart_on_disconnect: bool,
    pub show_stats: bool,
    pub show_journal: bool,
    pub kit_dir: Option<String>,
    pub language: Lang,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_start_on_device: true,
            minimize_to_tray: true,
            restart_on_disconnect: false,
            show_stats: false,
            show_journal: true,
            kit_dir: None,
            language: Lang::En,
        }
    }
}

pub fn load_settings(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_settings(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(settings).expect("settings serialize");
    std::fs::write(path, json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("gnirehtet-gui-test-{}-{}.json", std::process::id(), name))
    }

    #[test]
    fn defaults_match_design() {
        let s = Settings::default();
        assert!(s.show_journal);
        assert!(!s.show_stats);
        assert!(s.minimize_to_tray);
        assert!(s.auto_start_on_device);
        assert!(!s.restart_on_disconnect);
        assert_eq!(s.kit_dir, None);
        assert_eq!(s.language, Lang::En);
    }

    #[test]
    fn partial_json_keeps_defaults() {
        let path = temp_path("partial");
        std::fs::write(&path, r#"{"showStats":true}"#).unwrap();
        let s = load_settings(&path);
        assert!(s.show_stats);
        assert!(s.show_journal);
        assert!(s.minimize_to_tray);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn save_then_load_roundtrip() {
        let path = temp_path("roundtrip");
        let mut s = Settings::default();
        s.show_stats = true;
        s.restart_on_disconnect = true;
        save_settings(&path, &s).unwrap();
        assert_eq!(load_settings(&path), s);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let path = temp_path("missing");
        assert_eq!(load_settings(&path), Settings::default());
    }
}
