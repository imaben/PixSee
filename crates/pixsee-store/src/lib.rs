//! Lightweight TOML settings persistence mirroring Ace (`com.pixsee.app`).

use anyhow::Result;
use directories::ProjectDirs;
use pixsee_core::{SortDirection, SortField, SortOrder};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CanvasBackdrop {
    #[default]
    Theme,
    Black,
    DarkGray,
    LightGray,
    Checkerboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WheelBehavior {
    /// Mouse wheel zooms at cursor (PixSee default).
    #[default]
    Zoom,
    /// Mouse wheel switches previous/next image.
    Navigate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemePreference,
    /// `"system"`, `"zh-CN"`, or `"en"`
    pub language: String,
    pub backdrop: CanvasBackdrop,
    pub wheel_behavior: WheelBehavior,
    pub show_exif_panel: bool,
    pub show_filmstrip: bool,
    pub slideshow_interval_secs: u64,
    pub sort_field: SortField,
    pub sort_direction: SortDirection,
    pub auto_hide_hud: bool,
    pub raw_prefer_full: bool,
    pub check_for_updates: bool,
    pub last_check_at: Option<String>,
    /// Last closed / last changed window chrome: exclusive fullscreen (F11).
    pub window_fullscreen: bool,
    /// Last closed / last changed window chrome: maximized (title-bar double-click).
    pub window_maximized: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            language: "system".to_string(),
            backdrop: CanvasBackdrop::Theme,
            wheel_behavior: WheelBehavior::Zoom,
            show_exif_panel: false,
            show_filmstrip: false,
            slideshow_interval_secs: 4,
            sort_field: SortField::Name,
            sort_direction: SortDirection::Asc,
            auto_hide_hud: true,
            raw_prefer_full: false,
            check_for_updates: true,
            last_check_at: None,
            window_fullscreen: false,
            window_maximized: false,
        }
    }
}

impl AppSettings {
    pub fn sort_order(&self) -> SortOrder {
        SortOrder {
            field: self.sort_field,
            direction: self.sort_direction,
        }
    }
}

pub fn config_file_path() -> PathBuf {
    if let Some(dirs) = ProjectDirs::from("com", "pixsee", "app") {
        dirs.config_dir().join("settings.toml")
    } else {
        PathBuf::from(".pixsee").join("settings.toml")
    }
}

pub fn updates_dir() -> PathBuf {
    if let Some(dirs) = ProjectDirs::from("com", "pixsee", "app") {
        dirs.data_dir().join("updates")
    } else {
        PathBuf::from(".pixsee").join("updates")
    }
}

pub fn load_settings() -> Result<AppSettings> {
    let path = config_file_path();
    if !path.exists() {
        return Ok(AppSettings::default());
    }
    let text = std::fs::read_to_string(&path)?;
    let parsed: AppSettings = toml::from_str(&text)?;
    Ok(parsed)
}

pub fn save_settings(settings: &AppSettings) -> Result<()> {
    let path = config_file_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(settings)?;
    std::fs::write(&path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_default_settings_toml() {
        let s = AppSettings::default();
        assert_eq!(s.wheel_behavior, WheelBehavior::Zoom);
        let serialized = toml::to_string_pretty(&s).unwrap();
        let restored: AppSettings = toml::from_str(&serialized).unwrap();
        assert_eq!(restored.wheel_behavior, WheelBehavior::Zoom);
        assert_eq!(restored.theme, ThemePreference::System);
        assert_eq!(restored.slideshow_interval_secs, 4);
    }
}
