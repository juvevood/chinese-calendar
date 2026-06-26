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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub last_viewed_date: Option<NaiveDate>,
    pub current_view: ViewMode,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            last_viewed_date: None,
            current_view: ViewMode::Month,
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