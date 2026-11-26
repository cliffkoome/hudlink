//! Native Windows sources. No third-party monitoring app needed:
//! - [`gpu`]: GPU temp/fan/power%/load/VRAM via D3DKMT + PDH (any vendor, no admin)
//! - [`pawnio`]: CPU temp + package watts via the PawnIO driver (admin)
//! - [`presentmon`]: FPS / 1% low / frame time via bundled PresentMon (admin)
//!
//! - [`adl`]: AMD Radeon watts, hotspot temp and clock via the Adrenalin driver's ADL (no admin)
//!
//! NVIDIA watts and clocks come from `nvidia.rs` (NVML). MSI Afterburner remains an optional,
//! lower-priority source.

#[cfg(windows)]
pub mod adl;
pub mod gpu;
#[cfg(windows)]
pub mod pawnio;
#[cfg(windows)]
pub mod presentmon;

use std::path::PathBuf;

/// Where bundled helpers live: `PresentMon.exe`, `PawnIO_setup.exe`, `pawnio/*.bin`.
/// Defaults to the directory of the running executable; `HUDLINK_TOOLS_DIR` overrides it.
pub fn tools_dir() -> PathBuf {
    std::env::var_os("HUDLINK_TOOLS_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// A source that failed to start, reported in the source status list instead of disappearing.
pub struct Unavailable {
    pub name: &'static str,
    pub reason: String,
}

impl crate::MetricSource for Unavailable {
    fn name(&self) -> &'static str {
        self.name
    }
    fn poll(&mut self) -> anyhow::Result<Vec<crate::Metric>> {
        anyhow::bail!("{}", self.reason)
    }
}

#[cfg(windows)]
pub fn sources() -> Vec<Box<dyn crate::MetricSource>> {
    let dir = tools_dir();
    let mut v: Vec<Box<dyn crate::MetricSource>> = Vec::new();
    let mut add = |name: &'static str, r: anyhow::Result<Box<dyn crate::MetricSource>>| match r {
        Ok(s) => v.push(s),
        Err(e) => v.push(Box::new(Unavailable { name, reason: format!("{e:#}") })),
    };
    add("presentmon", presentmon::PresentMon::spawn(&dir.join("PresentMon.exe")).map(|s| Box::new(s) as _));
    if let Some(n) = crate::nvidia::Nvidia::try_new() {
        add("nvml", Ok(Box::new(n)));
    }
    if let Some(a) = adl::Adl::try_new() {
        add("amd-adl", Ok(Box::new(a)));
    }
    add("windows-gpu", gpu::WinGpu::new().map(|s| Box::new(s) as _));
    add("pawnio-cpu", pawnio::PawnCpu::new(&dir.join("pawnio")).map(|s| Box::new(s) as _));
    v
}
