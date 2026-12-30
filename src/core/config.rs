//! Global (non per-instance) launcher settings.

use serde::{Deserialize, Serialize};

use super::paths::{read_json, write_json, AppPaths};
use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Explicit Java executable for all instances (overrides auto-detection).
    pub java_path: Option<String>,
    /// Default memory allocation used when creating a new instance (MiB).
    pub default_memory_min: u32,
    pub default_memory_max: u32,
    /// Default JVM arguments prepended to every launch.
    #[serde(default)]
    pub default_jvm_args: Vec<String>,
    /// How many files to download in parallel.
    pub concurrent_downloads: usize,
    /// Enable Discord-style background update checks on startup.
    pub check_updates_on_start: bool,
    /// Show snapshots / betas in the version picker.
    pub show_snapshots: bool,
    /// Close the launcher window when the game starts.
    pub close_on_launch: bool,
    /// Keep the launcher running and show a "running" state instead.
    pub keep_launcher_open: bool,
    /// UI accent theme.
    pub theme: Theme,
    /// Modrinth API base URL (overridable for self-hosted Labrinth).
    pub modrinth_api_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            java_path: None,
            default_memory_min: 1024,
            default_memory_max: 4096,
            // Deliberately conservative, because these are passed to whatever
            // Java the game needs — currently Java 25 for Minecraft 26.x. Tuning
            // flags like -XX:G1NewSizePercent are *experimental* there and abort
            // the JVM unless -XX:+UnlockExperimentalVMOptions precedes them,
            // which is a poor trade for a few percent of GC tuning. G1 is the
            // default collector anyway, so only the encoding is worth setting.
            default_jvm_args: vec!["-Dfile.encoding=UTF-8".into()],
            concurrent_downloads: 8,
            check_updates_on_start: true,
            show_snapshots: false,
            close_on_launch: false,
            keep_launcher_open: true,
            theme: Theme::Dark,
            modrinth_api_url: "https://api.modrinth.com/v2".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
    System,
}

/// Approved public-client registration for this fork.
pub fn microsoft_client_id() -> Result<String> {
    let id = std::env::var("BERRY_MICROSOFT_CLIENT_ID")
        .or_else(|_| std::env::var("AETHER_MS_CLIENT_ID"))
        .unwrap_or_default();
    uuid::Uuid::parse_str(id.trim())
        .map(|id| id.to_string())
        .map_err(|_| crate::error::AetherError::Auth(
            "Online sign-in needs an approved Berry public client ID in BERRY_MICROSOFT_CLIENT_ID.".into()
        ))
}

impl Settings {
    pub fn load(paths: &AppPaths) -> Result<Self> {
        Ok(read_json(&paths.config_file())?.unwrap_or_default())
    }

    pub fn save(&self, paths: &AppPaths) -> Result<()> {
        write_json(&paths.config_file(), self)
    }
}
