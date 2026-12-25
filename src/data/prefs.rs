use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

pub const MIN_WINDOW_OPACITY: f32 = 0.35;
pub const MAX_WINDOW_OPACITY: f32 = 1.0;
pub const DEFAULT_WINDOW_OPACITY: f32 = 0.95;

pub const DEFAULT_WINDOW_WIDTH: f32 = 1140.0;
pub const DEFAULT_WINDOW_HEIGHT: f32 = 740.0;
pub const MIN_WINDOW_WIDTH: f32 = 820.0;
pub const MIN_WINDOW_HEIGHT: f32 = 560.0;
pub const MAX_WINDOW_WIDTH: f32 = 3840.0;
pub const MAX_WINDOW_HEIGHT: f32 = 2160.0;

fn default_window_width() -> f32 {
    DEFAULT_WINDOW_WIDTH
}

fn default_window_height() -> f32 {
    DEFAULT_WINDOW_HEIGHT
}

fn default_true() -> bool {
    true
}

fn default_window_opacity() -> f32 {
    DEFAULT_WINDOW_OPACITY
}

fn default_rounding() -> String {
    "rounded".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    PtBr,
    En,
    Es,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FocusAlertMode {
    #[default]
    SoundAndNotify,
    NotifyOnly,
    Silent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserPrefs {
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub focus_alert_mode: FocusAlertMode,
    #[serde(default)]
    pub auto_start_break: bool,
    #[serde(default)]
    pub auto_start_next_pomodoro: bool,
    #[serde(default = "default_true")]
    pub blur_enabled: bool,
    #[serde(default = "default_true")]
    pub window_blur: bool,
    #[serde(default = "default_window_opacity")]
    pub window_opacity: f32,
    #[serde(default = "default_rounding")]
    pub rounding: String,
    #[serde(default)]
    pub syncthing_dir: String,
    #[serde(default)]
    pub close_to_tray: bool,
    #[serde(default)]
    pub habits_compact_mode: bool,
    #[serde(default)]
    pub calendar_month_mode: bool,
    #[serde(default = "default_true")]
    pub notes_grid_layout: bool,
    #[serde(default = "default_window_width")]
    pub window_width: f32,
    #[serde(default = "default_window_height")]
    pub window_height: f32,
}

impl Default for UserPrefs {
    fn default() -> Self {
        Self {
            user_name: String::new(),
            language: Language::default(),
            focus_alert_mode: FocusAlertMode::default(),
            auto_start_break: false,
            auto_start_next_pomodoro: false,
            blur_enabled: true,
            window_blur: true,
            window_opacity: DEFAULT_WINDOW_OPACITY,
            rounding: default_rounding(),
            syncthing_dir: String::new(),
            close_to_tray: false,
            habits_compact_mode: false,
            calendar_month_mode: false,
            notes_grid_layout: true,
            window_width: DEFAULT_WINDOW_WIDTH,
            window_height: DEFAULT_WINDOW_HEIGHT,
        }
    }
}

impl UserPrefs {
    pub fn clamped_opacity(&self) -> f32 {
        self.window_opacity
            .clamp(MIN_WINDOW_OPACITY, MAX_WINDOW_OPACITY)
    }

    pub fn clamped_window_size(&self) -> (f32, f32) {
        (
            self.window_width.clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_WIDTH),
            self.window_height
                .clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_HEIGHT),
        )
    }

    pub fn config_path() -> PathBuf {
        if let Some(proj) = ProjectDirs::from("com", "tazk", "tazk") {
            proj.config_dir().join("prefs.json")
        } else {
            PathBuf::from("tazk_prefs.json")
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<Self>(&raw) {
                parsed.window_opacity = parsed.clamped_opacity();
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut to_save = self.clone();
        to_save.window_opacity = to_save.clamped_opacity();
        let body = serde_json::to_string_pretty(&to_save).map_err(std::io::Error::other)?;
        fs::write(path, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_legacy_prefs_with_default_appearance() {
        let legacy = r#"{
            "user_name": "Gabriel",
            "language": "En",
            "focus_alert_mode": "NotifyOnly",
            "auto_start_break": true,
            "auto_start_next_pomodoro": false
        }"#;
        let parsed: UserPrefs = serde_json::from_str(legacy).expect("legacy prefs should parse");
        assert_eq!(parsed.user_name, "Gabriel");
        assert_eq!(parsed.language, Language::En);
        assert_eq!(parsed.focus_alert_mode, FocusAlertMode::NotifyOnly);
        assert!(parsed.auto_start_break);
        assert!(parsed.blur_enabled);
        assert!(parsed.window_blur);
        assert!((parsed.window_opacity - DEFAULT_WINDOW_OPACITY).abs() < f32::EPSILON);
        assert_eq!(parsed.rounding, "rounded");
        assert!(
            !parsed.close_to_tray,
            "legacy prefs must default close_to_tray to false"
        );
    }

    #[test]
    fn close_to_tray_roundtrips_through_json() {
        let mut prefs = UserPrefs::default();
        assert!(!prefs.close_to_tray, "default must be false");
        prefs.close_to_tray = true;
        let encoded = serde_json::to_string(&prefs).expect("serialize prefs");
        let decoded: UserPrefs = serde_json::from_str(&encoded).expect("deserialize prefs");
        assert!(decoded.close_to_tray);
    }

    #[test]
    fn missing_close_to_tray_field_defaults_to_false() {
        let raw = r#"{"user_name": "Ana", "language": "Es"}"#;
        let parsed: UserPrefs = serde_json::from_str(raw).expect("minimal prefs should parse");
        assert_eq!(parsed.user_name, "Ana");
        assert_eq!(parsed.language, Language::Es);
        assert!(!parsed.close_to_tray);
    }

    #[test]
    fn clamps_window_opacity_bounds() {
        let low = UserPrefs {
            window_opacity: 0.1,
            ..Default::default()
        };
        let high = UserPrefs {
            window_opacity: 2.5,
            ..Default::default()
        };
        assert!((low.clamped_opacity() - MIN_WINDOW_OPACITY).abs() < f32::EPSILON);
        assert!((high.clamped_opacity() - MAX_WINDOW_OPACITY).abs() < f32::EPSILON);
    }

    #[test]
    fn clamps_window_size_bounds() {
        let tiny = UserPrefs {
            window_width: 200.0,
            window_height: 150.0,
            ..Default::default()
        };
        assert_eq!(
            tiny.clamped_window_size(),
            (MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)
        );
        let huge = UserPrefs {
            window_width: 9000.0,
            window_height: 5000.0,
            ..Default::default()
        };
        assert_eq!(
            huge.clamped_window_size(),
            (MAX_WINDOW_WIDTH, MAX_WINDOW_HEIGHT)
        );
    }
}
