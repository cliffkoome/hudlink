//! Hardware metric sources and the slot layout that maps them onto the display.
//!
//! Each [`MetricSource`] reports a flat list of [`Metric`]s with stable string ids.
//! [`Hub`] polls all available sources in priority order, and [`layout`] maps metric ids to
//! display slots (filling in defaults from each metric's [`Role`]).

pub mod afterburner;
pub mod cpu_regs;
pub mod fps;
pub mod layout;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
pub mod mangohud;
#[cfg(any(target_os = "linux", windows))]
pub mod nvidia;
pub mod system;
pub mod windows;

use serde::{Deserialize, Serialize};

/// A well-known quantity, used to build a sensible default layout without user config.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    Fps,
    Fps1Low,
    FrameTime,
    GpuTemp,
    GpuPower,
    GpuLoad,
    GpuClock,
    VramUsed,
    CpuTemp,
    CpuPower,
    CpuLoad,
    CpuClock,
    RamUsed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Metric {
    /// Stable across runs, e.g. `ab:0x80:CPU temperature` or `nvml:0:power`.
    pub id: String,
    pub label: String,
    pub unit: String,
    /// `NaN` when the sensor exists but has no reading right now.
    pub value: f32,
    pub role: Option<Role>,
}

impl Metric {
    pub fn new(id: impl Into<String>, label: impl Into<String>, unit: impl Into<String>, value: f32) -> Self {
        Self { id: id.into(), label: label.into(), unit: unit.into(), value, role: None }
    }
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }
}

pub trait MetricSource: Send {
    fn name(&self) -> &'static str;
    /// Read the current values. An `Err` means the source is unavailable right now
    /// (e.g. Afterburner not running); the hub keeps polling it.
    fn poll(&mut self) -> anyhow::Result<Vec<Metric>>;
}

/// Result of polling every source once.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// All metrics, in source priority order (earlier sources win role lookups).
    pub metrics: Vec<Metric>,
    /// `(source name, Ok(count) | Err(reason))`, for the UI / `hudctl sources`.
    pub status: Vec<(&'static str, Result<usize, String>)>,
}

impl Snapshot {
    pub fn get(&self, id: &str) -> Option<&Metric> {
        self.metrics.iter().find(|m| m.id == id)
    }
    /// The highest-priority metric with this role that has a reading right now, so a source
    /// whose sensor is unsupported on this machine (value `NaN`) falls through to the next one.
    pub fn by_role(&self, role: Role) -> Option<&Metric> {
        let mut with_role = self.metrics.iter().filter(|m| m.role == Some(role));
        let first = with_role.clone().next();
        with_role.find(|m| m.value.is_finite()).or(first)
    }
}

pub struct Hub {
    sources: Vec<Box<dyn MetricSource>>,
}

impl Hub {
    /// All sources compiled for this OS, highest priority first.
    pub fn with_platform_sources() -> Self {
        let mut sources: Vec<Box<dyn MetricSource>> = Vec::new();
        // Native readers first: earlier sources win role lookups (GPU temp, FPS, ...).
        #[cfg(windows)]
        sources.extend(windows::sources());
        // Optional: if MSI Afterburner happens to be running, its extra sensors appear too.
        #[cfg(windows)]
        sources.push(Box::new(afterburner::Afterburner::default()));
        #[cfg(target_os = "linux")]
        sources.extend(linux::sources());
        match system::SystemSource::new() {
            Ok(s) => sources.push(Box::new(s)),
            Err(e) => log::warn!("sysinfo unavailable: {e}"),
        }
        Self { sources }
    }

    pub fn new(sources: Vec<Box<dyn MetricSource>>) -> Self {
        Self { sources }
    }

    pub fn poll(&mut self) -> Snapshot {
        let mut snap = Snapshot::default();
        for s in &mut self.sources {
            match s.poll() {
                Ok(ms) => {
                    snap.status.push((s.name(), Ok(ms.len())));
                    snap.metrics.extend(ms);
                }
                Err(e) => snap.status.push((s.name(), Err(format!("{e:#}")))),
            }
        }
        snap
    }
}
