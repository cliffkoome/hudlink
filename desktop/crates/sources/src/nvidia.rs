//! NVIDIA GPUs via NVML. Works on Linux and Windows.

use crate::{Metric, MetricSource, Role};

pub struct Nvidia {
    nvml: nvml_wrapper::Nvml,
}

impl Nvidia {
    /// Loads NVML at runtime (`libnvidia-ml.so` / `nvml.dll`, shipped with the NVIDIA driver).
    /// `None` on machines without an NVIDIA GPU.
    pub fn try_new() -> Option<Self> {
        match nvml_wrapper::Nvml::init() {
            Ok(nvml) => Some(Self { nvml }),
            Err(e) => {
                log::debug!("NVML unavailable: {e}");
                None
            }
        }
    }
}

impl MetricSource for Nvidia {
    fn name(&self) -> &'static str {
        "nvml"
    }

    fn poll(&mut self) -> anyhow::Result<Vec<Metric>> {
        use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
        let mut out = Vec::new();
        for i in 0..self.nvml.device_count()? {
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
                    opt(d.power_usage().map(|mw| mw as f32 / 1000.0)),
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
