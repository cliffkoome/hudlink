//! Native Linux sensors: NVML (NVIDIA), hwmon (CPU temp, AMD GPU), RAPL (CPU package watts).
//! There is no FPS source on Linux in v1.

use crate::{Metric, MetricSource, Role};
use anyhow::{bail, Context};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub fn sources() -> Vec<Box<dyn MetricSource>> {
    let mut v: Vec<Box<dyn MetricSource>> = Vec::new();
    match Nvidia::new() {
        Ok(n) => v.push(Box::new(n)),
        Err(e) => log::debug!("NVML unavailable: {e}"),
    }
    v.push(Box::new(Hwmon::discover()));
    v.push(Box::new(Rapl::new()));
    v
}

// ---------- NVIDIA ----------

pub struct Nvidia {
    nvml: nvml_wrapper::Nvml,
}

impl Nvidia {
    pub fn new() -> anyhow::Result<Self> {
        // Loads libnvidia-ml.so at runtime; fails cleanly on machines without the driver.
        Ok(Self { nvml: nvml_wrapper::Nvml::init()? })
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

// ---------- hwmon ----------

fn read_num(path: &Path) -> Option<f64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

struct Sensor {
    id: String,
    label: String,
    unit: &'static str,
    path: PathBuf,
    scale: f64,
    role: Option<Role>,
}

pub struct Hwmon {
    sensors: Vec<Sensor>,
}

impl Hwmon {
    pub fn discover() -> Self {
        Self { sensors: discover_in(Path::new("/sys/class/hwmon")) }
    }
}

fn discover_in(root: &Path) -> Vec<Sensor> {
    let mut sensors = Vec::new();
    let Ok(dirs) = fs::read_dir(root) else { return sensors };
    let mut dirs: Vec<_> = dirs.flatten().map(|d| d.path()).collect();
    dirs.sort();
    let mut have_cpu = false;
    let mut have_amd = false;
    for dir in dirs {
        let name = fs::read_to_string(dir.join("name")).unwrap_or_default().trim().to_string();
        match name.as_str() {
            // k10temp temp1 = Tctl, coretemp temp1 = Package id 0, zenpower temp1 = Tdie.
            "k10temp" | "coretemp" | "zenpower" if !have_cpu => {
                have_cpu = true;
                sensors.push(Sensor {
                    id: format!("hwmon:{name}:temp1"),
                    label: "CPU temp".into(),
                    unit: "C",
                    path: dir.join("temp1_input"),
                    scale: 1e-3,
                    role: Some(Role::CpuTemp),
                });
            }
            "amdgpu" => {
                let first = !have_amd;
                have_amd = true;
                let tag = |r| if first { Some(r) } else { None };
                let dev = dir.join("device");
                // Integrated GPUs expose amdgpu too; dGPUs have dedicated VRAM worth showing.
                let power = ["power1_average", "power1_input"].iter().map(|f| dir.join(f)).find(|p| p.exists());
                let id = dir.file_name().unwrap().to_string_lossy().to_string();
                sensors.push(Sensor {
                    id: format!("hwmon:{id}:edge"),
                    label: "GPU temp".into(),
                    unit: "C",
                    path: dir.join("temp1_input"),
                    scale: 1e-3,
                    role: tag(Role::GpuTemp),
                });
                if let Some(p) = power {
                    sensors.push(Sensor {
                        id: format!("hwmon:{id}:power"),
                        label: "GPU power".into(),
                        unit: "W",
                        path: p,
                        scale: 1e-6,
                        role: tag(Role::GpuPower),
                    });
                }
                sensors.push(Sensor {
                    id: format!("hwmon:{id}:busy"),
                    label: "GPU load".into(),
                    unit: "%",
                    path: dev.join("gpu_busy_percent"),
                    scale: 1.0,
                    role: tag(Role::GpuLoad),
                });
                sensors.push(Sensor {
                    id: format!("hwmon:{id}:sclk"),
                    label: "GPU clock".into(),
                    unit: "MHz",
                    path: dir.join("freq1_input"),
                    scale: 1e-6,
                    role: tag(Role::GpuClock),
                });
                sensors.push(Sensor {
                    id: format!("hwmon:{id}:vram"),
                    label: "VRAM used".into(),
                    unit: "MB",
                    path: dev.join("mem_info_vram_used"),
                    scale: 1.0 / 1_048_576.0,
                    role: tag(Role::VramUsed),
                });
            }
            _ => {}
        }
    }
    sensors.retain(|s| s.path.exists());
    sensors
}

impl MetricSource for Hwmon {
    fn name(&self) -> &'static str {
        "hwmon"
    }

    fn poll(&mut self) -> anyhow::Result<Vec<Metric>> {
        if self.sensors.is_empty() {
            bail!("no supported hwmon sensors (k10temp/coretemp/zenpower/amdgpu)");
        }
        Ok(self
            .sensors
            .iter()
            .map(|s| Metric {
                id: s.id.clone(),
                label: s.label.clone(),
                unit: s.unit.into(),
                value: read_num(&s.path).map(|v| (v * s.scale) as f32).unwrap_or(f32::NAN),
                role: s.role,
            })
            .collect())
    }
}

// ---------- RAPL ----------

/// CPU package power from the powercap energy counter (Intel, and AMD Zen via `intel-rapl` too).
/// Since 2020 kernels make `energy_uj` root-only; see `docs/linux.md` for the udev rule.
pub struct Rapl {
    dir: PathBuf,
    last: Option<(u64, Instant)>,
}

impl Rapl {
    pub fn new() -> Self {
        Self { dir: PathBuf::from("/sys/class/powercap/intel-rapl:0"), last: None }
    }
}

impl Default for Rapl {
    fn default() -> Self {
        Self::new()
    }
}

/// Watts from two counter readings, handling wrap-around at `range` µJ.
pub fn rapl_watts(prev: u64, now: u64, range: u64, secs: f64) -> f32 {
    let delta = if now >= prev { now - prev } else { now + range.saturating_sub(prev) };
    (delta as f64 / 1e6 / secs) as f32
}

impl MetricSource for Rapl {
    fn name(&self) -> &'static str {
        "rapl"
    }

    fn poll(&mut self) -> anyhow::Result<Vec<Metric>> {
        let raw = fs::read_to_string(self.dir.join("energy_uj")).with_context(|| {
            format!("cannot read {}/energy_uj (needs udev rule, see docs/linux.md)", self.dir.display())
        })?;
        let now: u64 = raw.trim().parse()?;
        let t = Instant::now();
        let range = read_num(&self.dir.join("max_energy_range_uj")).unwrap_or(u64::MAX as f64) as u64;
        let watts = match self.last {
            Some((prev, pt)) if t.duration_since(pt).as_secs_f64() > 0.05 => {
                rapl_watts(prev, now, range, t.duration_since(pt).as_secs_f64())
            }
            _ => f32::NAN,
        };
        self.last = Some((now, t));
        Ok(vec![Metric::new("rapl:package", "CPU power", "W", watts).role(Role::CpuPower)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapl_handles_wrap() {
        assert_eq!(rapl_watts(1_000_000, 51_000_000, u64::MAX, 1.0), 50.0);
        // counter wrapped at 262_143_328_850 µJ
        let range = 262_143_328_850;
        assert_eq!(rapl_watts(range - 10_000_000, 20_000_000, range, 0.5), 60.0);
    }

    #[test]
    fn hwmon_discovers_fake_tree() {
        let root = std::env::temp_dir().join(format!("hudlink-hwmon-{}", std::process::id()));
        let cpu = root.join("hwmon0");
        let gpu = root.join("hwmon1");
        fs::create_dir_all(&cpu).unwrap();
        fs::create_dir_all(gpu.join("device")).unwrap();
        fs::write(cpu.join("name"), "k10temp\n").unwrap();
        fs::write(cpu.join("temp1_input"), "65250\n").unwrap();
        fs::write(gpu.join("name"), "amdgpu\n").unwrap();
        fs::write(gpu.join("temp1_input"), "54000\n").unwrap();
        fs::write(gpu.join("power1_average"), "187000000\n").unwrap();
        fs::write(gpu.join("device/gpu_busy_percent"), "97\n").unwrap();

        let mut h = Hwmon { sensors: discover_in(&root) };
        let ms = h.poll().unwrap();
        let get = |r| ms.iter().find(|m| m.role == Some(r)).unwrap().value;
        assert_eq!(get(Role::CpuTemp), 65.25);
        assert_eq!(get(Role::GpuTemp), 54.0);
        assert_eq!(get(Role::GpuPower), 187.0);
        assert_eq!(get(Role::GpuLoad), 97.0);
        assert!(ms.iter().all(|m| m.role != Some(Role::VramUsed))); // file absent -> skipped
        fs::remove_dir_all(root).ok();
    }
}
