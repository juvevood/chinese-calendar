use crate::error::{AppError, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Month,
    Day,
}

impl Default for ViewMode {
    fn default() -> Self {
        ViewMode::Month
    }
}

/// Theme preference: follow the OS, force light, or force dark. The cycle
/// button in the menu bar mutates this in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePref {
    System,
    Light,
    Dark,
}

impl Default for ThemePref {
    fn default() -> Self {
        // `None` in the on-disk JSON (`serde(default)`) starts as System
        // so first-time users automatically inherit the OS's preference.
        ThemePref::System
    }
}

impl From<ThemePref> for egui::ThemePreference {
    fn from(p: ThemePref) -> Self {
        match p {
            ThemePref::System => egui::ThemePreference::System,
            ThemePref::Light => egui::ThemePreference::Light,
            ThemePref::Dark => egui::ThemePreference::Dark,
        }
    }
}

impl ThemePref {
    /// Cycle to the next value in the order System → Light → Dark → System.
    pub fn cycle(self) -> Self {
        match self {
            ThemePref::System => ThemePref::Light,
            ThemePref::Light => ThemePref::Dark,
            ThemePref::Dark => ThemePref::System,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub last_viewed_date: Option<NaiveDate>,
    pub current_view: ViewMode,
    #[serde(default)]
    pub theme_pref: ThemePref,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            last_viewed_date: None,
            current_view: ViewMode::Month,
            theme_pref: ThemePref::default(),
        }
    }
}

pub fn data_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("chinese-calendar")
}

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn load() -> Result<Config> {
    let path = config_path();
    if !path.exists() {
        return Ok(Config::default());
    }
    let text = fs::read_to_string(&path)?;
    let cfg: Config = serde_json::from_str(&text)
        .map_err(|e| AppError::Config(format!("parse {}: {}", path.display(), e)))?;
    Ok(cfg)
}

pub fn save(cfg: &Config) -> Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let path = config_path();
    let text = serde_json::to_string_pretty(cfg)
        .map_err(|e| AppError::Config(format!("serialize: {}", e)))?;
    fs::write(&path, text)?;
    Ok(())
}