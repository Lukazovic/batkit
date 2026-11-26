//! User settings shared by the GUI, the CLI and the background agent.

use crate::i18n::Lang;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Light/dark appearance of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// `None` = follow the OS language.
    pub lang: Option<Lang>,
    /// Seconds between two samples taken by the agent.
    pub interval_s: u64,
    /// Days of full-resolution samples before they are averaged per minute.
    pub raw_days: u32,
    /// Days of history kept in total (sessions and daily health are kept forever).
    pub keep_days: u32,
    /// Show the agent's icon in the system tray (applies when the agent starts).
    pub tray: bool,
    /// Desktop notifications for unusual drain and apps blocking sleep.
    pub alerts: bool,
    /// Use measured CPU power (RAPL on Linux) when the OS lets batkit read it.
    pub detailed: bool,
    pub theme: ThemeChoice,
    /// Ask GitHub once a day whether a newer release exists (window only).
    pub update_check: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            lang: None,
            interval_s: 10,
            raw_days: 7,
            keep_days: 90,
            tray: true,
            alerts: true,
            detailed: true,
            theme: ThemeChoice::System,
            update_check: true,
        }
    }
}

impl Config {
    pub fn load() -> Config {
        std::fs::read_to_string(config_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, json)
    }

    /// Clamped so a hand-edited file can't make the agent spin or stall.
    pub fn interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.interval_s.clamp(2, 300))
    }

    pub fn lang(&self) -> Lang {
        self.lang.unwrap_or_else(Lang::detect)
    }
}

/// Where history lives. `BATKIT_DATA_DIR` overrides it (handy for tests and demos).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("BATKIT_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("batkit")
}

pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("batkit")
        .join("config.json")
}

pub fn db_path() -> PathBuf {
    data_dir().join("batkit.db")
}
