//! Cross-platform fallback: CPU load and RAM use via `sysinfo`. Works on Windows, Linux, macOS.

use crate::{Metric, MetricSource, Role};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

pub struct SystemSource {
    sys: System,
}

impl SystemSource {
    pub fn new() -> anyhow::Result<Self> {
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_usage().with_frequency())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        )?;
        Ok(Self { sys })
    }
}

impl MetricSource for SystemSource {
    fn name(&self) -> &'static str {
        "system"
    }

    fn poll(&mut self) -> anyhow::Result<Vec<Metric>> {
        // CPU usage is computed from the delta since the previous refresh; the hub polls at
        // >= 1 Hz, which is well above sysinfo's minimum interval.
        self.sys.refresh_cpu_specifics(CpuRefreshKind::nothing().with_usage().with_frequency());
        self.sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let cpus = self.sys.cpus();
        let max_mhz = cpus.iter().map(|c| c.frequency()).max().unwrap_or(0);
        Ok(vec![
            Metric::new("sys:cpu_load", "CPU load", "%", self.sys.global_cpu_usage()).role(Role::CpuLoad),
            Metric::new("sys:cpu_clock", "CPU clock", "MHz", max_mhz as f32).role(Role::CpuClock),
            Metric::new("sys:ram_used", "RAM used", "GB", self.sys.used_memory() as f32 / 1e9).role(Role::RamUsed),
            Metric::new(
                "sys:ram_pct",
                "RAM",
                "%",
                100.0 * self.sys.used_memory() as f32 / self.sys.total_memory().max(1) as f32,
            ),
        ])
    }
}
