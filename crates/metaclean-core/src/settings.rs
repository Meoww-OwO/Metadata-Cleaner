use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const SETTINGS_DIR_NAME: &str = "metaclean";
pub const SETTINGS_FILE_NAME: &str = "settings.json";
pub const DEFAULT_ACCENT_COLOR: &str = "#0F766E";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings
{
    pub preserve_orientation: bool,
    pub preserve_color_profile: bool,
    pub preserve_resolution: bool,
    pub save_as_copy: bool,
    pub preserve_timestamps: bool,
    pub remove_xattrs: bool,
    pub theme_mode: ThemeMode,
    pub accent_color: String,
    pub language: String,
    pub concurrency: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode
{
    Light,
    Dark,
    System,
}

impl Default for Settings
{
    fn default() -> Self
    {
        Self {
            preserve_orientation: true,
            preserve_color_profile: true,
            preserve_resolution: true,
            save_as_copy: true,
            preserve_timestamps: true,
            remove_xattrs: false,
            theme_mode: ThemeMode::System,
            accent_color: DEFAULT_ACCENT_COLOR.to_string(),
            language: "en".to_string(),
            concurrency: None,
        }
    }
}

impl Settings
{
    pub fn validate(&mut self)
    {
        self.accent_color = normalize_accent_color(&self.accent_color)
            .unwrap_or_else(|| DEFAULT_ACCENT_COLOR.to_string());
        if self.concurrency == Some(0)
        {
            self.concurrency = None;
        }
    }
}

pub fn normalize_accent_color(value: &str) -> Option<String>
{
    let trimmed = value.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 && hex.len() != 3
    {
        return None;
    }
    if !hex.chars().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    if hex.len() == 3
    {
        let expanded: String = hex.chars().flat_map(|c| [c, c]).collect();
        return Some(format!("#{}", expanded.to_ascii_uppercase()));
    }
    Some(format!("#{}", hex.to_ascii_uppercase()))
}

pub fn settings_dir() -> Option<PathBuf>
{
    if let Ok(explicit) = std::env::var("METACLEAN_CONFIG_DIR")
    {
        if !explicit.trim().is_empty()
        {
            return Some(PathBuf::from(explicit));
        }
    }
    let base = platform_config_base()?;
    Some(base.join(SETTINGS_DIR_NAME))
}

fn platform_config_base() -> Option<PathBuf>
{
    if cfg!(target_os = "windows")
    {
        return std::env::var_os("APPDATA").map(PathBuf::from);
    }
    if cfg!(target_os = "macos")
    {
        return std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
    {
        return Some(PathBuf::from(xdg));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
}

pub fn load_settings() -> Settings
{
    let Some(path) = settings_dir().map(|dir| dir.join(SETTINGS_FILE_NAME)) else
    {
        return Settings::default();
    };
    let Ok(text) = std::fs::read_to_string(path) else
    {
        return Settings::default();
    };
    let mut settings: Settings = serde_json::from_str(&text).unwrap_or_default();
    settings.validate();
    settings
}

pub fn save_settings(settings: &Settings) -> std::io::Result<()>
{
    let Some(dir) = settings_dir() else
    {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no settings directory"));
    };
    std::fs::create_dir_all(&dir)?;
    let mut normalized = settings.clone();
    normalized.validate();
    let text = serde_json::to_string_pretty(&normalized).map_err(std::io::Error::other)?;
    std::fs::write(dir.join(SETTINGS_FILE_NAME), text)
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn defaults_keep_originals_safe()
    {
        let settings = Settings::default();
        assert!(settings.save_as_copy);
        assert!(settings.preserve_orientation);
        assert_eq!(settings.language, "en");
    }

    #[test]
    fn accent_color_accepts_three_and_six_digit_hex()
    {
        assert_eq!(normalize_accent_color("#abc"), Some("#AABBCC".to_string()));
        assert_eq!(normalize_accent_color("0f766e"), Some("#0F766E".to_string()));
        assert_eq!(normalize_accent_color("#zzzzzz"), None);
        assert_eq!(normalize_accent_color(""), None);
    }

    #[test]
    fn invalid_concurrency_is_cleared()
    {
        let mut settings = Settings { concurrency: Some(0), ..Settings::default() };
        settings.validate();
        assert_eq!(settings.concurrency, None);
    }

    #[test]
    fn serde_round_trip_preserves_values()
    {
        let settings = Settings { theme_mode: ThemeMode::Dark, ..Settings::default() };
        let text = serde_json::to_string(&settings).expect("serialize");
        let parsed: Settings = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(parsed.theme_mode, ThemeMode::Dark);
    }
}
