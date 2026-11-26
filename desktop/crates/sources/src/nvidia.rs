//! NVIDIA GPUs via NVML. Works on Linux and Windows.

use crate::{Metric, MetricSource, Role};
use std::time::Instant;

pub struct Nvidia {
    nvml: nvml_wrapper::Nvml,
    /// Last `(time, millijoules)` per device, for GPUs where `nvmlDeviceGetPowerUsage` is
    /// unsupported (common on laptop GPUs) but the energy counter works.
    energy: Vec<Option<(Instant, u64)>>,
}

impl Nvidia {
    /// Loads NVML at runtime (`libnvidia-ml.so` / `nvml.dll`, shipped with the NVIDIA driver).
    /// `None` on machines without an NVIDIA GPU.
    pub fn try_new() -> Option<Self> {
        let r = nvml_wrapper::Nvml::init();
        // Older (non-DCH) Windows drivers install nvml.dll only under NVSMI, not System32.
        #[cfg(windows)]
        let r = r.or_else(|_| {
            nvml_wrapper::Nvml::builder()
                .lib_path(std::ffi::OsStr::new(r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll"))
                .init()
        });
        match r {
            Ok(nvml) => Some(Self { nvml, energy: Vec::new() }),
            Err(e) => {
                log::debug!("NVML unavailable: {e}");
                None
            }
        }
    }
}

/// Average watts between two energy-counter samples (millijoules).
fn watts_from_energy(prev: (Instant, u64), now: (Instant, u64)) -> Option<f32> {
    let dt = now.0.duration_since(prev.0).as_secs_f32();
    (dt > 0.05 && now.1 >= prev.1).then(|| (now.1 - prev.1) as f32 / 1000.0 / dt)
}

impl MetricSource for Nvidia {
    fn name(&self) -> &'static str {
        "nvml"
    }

    fn poll(&mut self) -> anyhow::Result<Vec<Metric>> {
        use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
        let mut out = Vec::new();
        let count = self.nvml.device_count()?;
        self.energy.resize(count as usize, None);
        for i in 0..count {
            let d = self.nvml.device_by_index(i)?;
            let first = i == 0;
            let tag = |r: Role| if first { Some(r) } else { None };
            let p = |s: &str| format!("nvml:{i}:{s}");
            let pre = if first { String::new() } else { format!("GPU{} ", i + 1) };
            let opt = |r: Result<f32, _>| r.unwrap_or(f32::NAN);
            out.push(Metric {
                role: tag(Role::GpuTemp),
                ..Metric::new(
                    p("temp"),
                    format!("{pre}GPU temp"),
                    "C",
                    opt(d.temperature(TemperatureSensor::Gpu).map(|v| v as f32)),
                )
            });
            out.push(Metric {
                role: tag(Role::GpuPower),
                ..Metric::new(
                    p("power"),
                    format!("{pre}GPU power"),
                    "W",
                    match d.power_usage() {
                        Ok(mw) => mw as f32 / 1000.0,
                        Err(_) => {
                            let now = d.total_energy_consumption().ok().map(|mj| (Instant::now(), mj));
                            let slot = &mut self.energy[i as usize];
                            let w = slot.zip(now).and_then(|(a, b)| watts_from_energy(a, b));
                            if now.is_some() {
                                *slot = now;
                            }
                            w.unwrap_or(f32::NAN)
                        }
                    },
                )
            });
            out.push(Metric {
                role: tag(Role::GpuLoad),
                ..Metric::new(
                    p("load"),
                    format!("{pre}GPU load"),
                    "%",
                    opt(d.utilization_rates().map(|u| u.gpu as f32)),
                )
            });
            out.push(Metric {
                role: tag(Role::GpuClock),
                ..Metric::new(
                    p("clock"),
                    format!("{pre}GPU clock"),
                    "MHz",
                    opt(d.clock_info(Clock::Graphics).map(|v| v as f32)),
                )
            });
            out.push(Metric {
                role: tag(Role::VramUsed),
                ..Metric::new(
                    p("vram"),
                    format!("{pre}VRAM used"),
                    "MB",
                    opt(d.memory_info().map(|m| (m.used / 1_048_576) as f32)),
                )
            });
            if let Ok(fan) = d.fan_speed(0) {
                out.push(Metric::new(p("fan"), format!("{pre}GPU fan"), "%", fan as f32));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn energy_delta_to_watts() {
        let t = Instant::now();
        assert_eq!(watts_from_energy((t, 1_000), (t + Duration::from_secs(2), 101_000)), Some(50.0));
        assert_eq!(watts_from_energy((t, 5), (t, 10)), None); // no time elapsed
        assert_eq!(watts_from_energy((t, 10), (t + Duration::from_secs(1), 5)), None);
        // counter reset
    }
}
