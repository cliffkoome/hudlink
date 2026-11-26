//! Persistent settings: `<config dir>/hudlink/config.toml`.

use hudlink_sources::layout::Layout;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Saved display id. `None` = connect to the first HUDLink found.
    pub device: Option<String>,
    pub rate_hz: f32,
    pub enabled: bool,
    pub layout: Layout,
}

impl Default for Config {
    fn default() -> Self {
        Self { device: None, rate_hz: 4.0, enabled: true, layout: Layout::default() }
    }
}

pub fn path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("hudlink").join("config.toml"))
}

impl Config {
    pub fn load() -> Self {
        let Some(p) = path() else { return Self::default() };
        match std::fs::read_to_string(&p) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
                log::warn!("ignoring invalid {}: {e}", p.display());
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        let res = (|| -> anyhow::Result<()> {
            std::fs::create_dir_all(p.parent().unwrap())?;
            // Write-then-rename so a crash mid-save never leaves a truncated config.
            let tmp = p.with_extension("toml.tmp");
            std::fs::write(&tmp, toml::to_string_pretty(self)?)?;
            std::fs::rename(&tmp, &p)?;
            Ok(())
        })();
        if let Err(e) = res {
            log::warn!("saving config: {e:#}");
        }
    }
}
