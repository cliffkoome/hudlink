//! Vendor-neutral GPU telemetry on Windows, the same data Task Manager shows:
//! - D3DKMT `KMTQAITYPE_ADAPTERPERFDATA`: temperature, fan RPM, power (% of limit)
//! - PDH `GPU Engine` / `GPU Adapter Memory` counters: 3D engine load and dedicated VRAM use
//!
//! No admin rights or vendor SDK needed. Exact watts come from NVML on NVIDIA (see nvidia.rs).

/// PDH instance names carry the adapter LUID as `luid_0x<high>_0x<low>`.
pub fn luid_tag(high: i32, low: u32) -> String {
    format!("luid_0x{:08x}_0x{:08x}", high as u32, low)
}

/// Sum of `(instance, value)` pairs whose instance belongs to the adapter (and, for engines,
/// to the 3D engine type). PDH reports one engine instance per process.
pub fn sum_for_adapter<'a>(items: impl IntoIterator<Item = (&'a str, f64)>, luid: &str) -> f64 {
    items.into_iter().filter(|(name, _)| name.to_ascii_lowercase().contains(luid)).map(|(_, v)| v).sum()
}

#[cfg(windows)]
pub use imp::WinGpu;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::{Metric, MetricSource, Role};
    use anyhow::{bail, Result};
    use std::ptr::null_mut;
    use windows_sys::Wdk::Graphics::Direct3D::*;
    use windows_sys::Win32::System::Performance::*;

    struct Adapter {
        handle: u32,
        luid: String,
    }

    struct Pdh {
        query: PDH_HQUERY,
        engine: PDH_HCOUNTER,
        vram: PDH_HCOUNTER,
    }

    // PDH handles are plain pointers owned by this struct and only used from one thread.
    unsafe impl Send for Pdh {}

    impl Drop for Pdh {
        fn drop(&mut self) {
            unsafe { PdhCloseQuery(self.query) };
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    impl Pdh {
        fn new() -> Result<Self> {
            unsafe {
                let mut query = null_mut();
                if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                    bail!("PdhOpenQuery failed");
                }
                let mut engine = null_mut();
                let mut vram = null_mut();
                let e = PdhAddEnglishCounterW(
                    query,
                    wide(r"\GPU Engine(*engtype_3D)\Utilization Percentage").as_ptr(),
                    0,
                    &mut engine,
                );
                let v = PdhAddEnglishCounterW(
                    query,
                    wide(r"\GPU Adapter Memory(*)\Dedicated Usage").as_ptr(),
                    0,
                    &mut vram,
                );
                if e != 0 || v != 0 {
                    PdhCloseQuery(query);
                    bail!("GPU performance counters unavailable (Windows 10 1709+ needed)");
                }
                PdhCollectQueryData(query); // rate counters need a baseline sample
                Ok(Self { query, engine, vram })
            }
        }

        fn array(&self, counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
            unsafe {
                let (mut size, mut count) = (0u32, 0u32);
                let r = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, null_mut());
                if r != PDH_MORE_DATA || size == 0 {
                    return vec![];
                }
                // Buffer holds the item array followed by the instance-name strings.
                let mut buf = vec![0u64; (size as usize).div_ceil(8)];
                let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
                if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
                    return vec![];
                }
                (0..count as usize)
                    .filter_map(|i| {
                        let it = &*items.add(i);
                        // PDH_CSTATUS_VALID_DATA = 0, PDH_CSTATUS_NEW_DATA = 1; anything else is invalid.
                        if it.FmtValue.CStatus > 1 {
                            return None;
                        }
                        let mut n = 0;
                        while *it.szName.add(n) != 0 {
                            n += 1;
                        }
                        let name = String::from_utf16_lossy(std::slice::from_raw_parts(it.szName, n));
                        Some((name, it.FmtValue.Anonymous.doubleValue))
                    })
                    .collect()
            }
        }
    }

    pub struct WinGpu {
        adapters: Vec<Adapter>,
        pdh: Option<Pdh>,
    }

    impl WinGpu {
        pub fn new() -> Result<Self> {
            let mut adapters = Vec::new();
            unsafe {
                let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 0, pAdapters: null_mut() };
                D3DKMTEnumAdapters2(&mut e);
                let mut infos = vec![D3DKMT_ADAPTERINFO::default(); e.NumAdapters as usize];
                e.pAdapters = infos.as_mut_ptr();
                if D3DKMTEnumAdapters2(&mut e) < 0 {
                    bail!("D3DKMTEnumAdapters2 failed");
                }
                for info in &infos[..e.NumAdapters as usize] {
                    // Keep adapters that report perf data with real readings (skips the
                    // Microsoft Basic Render Driver and adapters without sensors).
                    match perfdata(info.hAdapter) {
                        Some(p) if p.Temperature > 0 || p.MaxMemoryFrequency > 0 => adapters.push(Adapter {
                            handle: info.hAdapter,
                            luid: luid_tag(info.AdapterLuid.HighPart, info.AdapterLuid.LowPart),
                        }),
                        _ => {
                            D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: info.hAdapter });
                        }
                    }
                }
            }
            if adapters.is_empty() {
                bail!("no GPU reports telemetry through D3DKMT");
            }
            let pdh = Pdh::new().map_err(|e| log::warn!("{e}")).ok();
            Ok(Self { adapters, pdh })
        }
    }

    impl Drop for WinGpu {
        fn drop(&mut self) {
            for a in &self.adapters {
                unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.handle }) };
            }
        }
    }

    fn perfdata(handle: u32) -> Option<D3DKMT_ADAPTER_PERFDATA> {
        let mut p = D3DKMT_ADAPTER_PERFDATA::default();
        let mut q = D3DKMT_QUERYADAPTERINFO {
            hAdapter: handle,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: &mut p as *mut _ as *mut _,
            PrivateDriverDataSize: std::mem::size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
        };
        (unsafe { D3DKMTQueryAdapterInfo(&mut q) } >= 0).then_some(p)
    }

    impl MetricSource for WinGpu {
        fn name(&self) -> &'static str {
            "windows-gpu"
        }

        fn poll(&mut self) -> Result<Vec<Metric>> {
            let (engines, vram) = match &self.pdh {
                Some(p) => {
                    unsafe { PdhCollectQueryData(p.query) };
                    (p.array(p.engine), p.array(p.vram))
                }
                None => (vec![], vec![]),
            };
            let mut out = Vec::new();
            for (i, a) in self.adapters.iter().enumerate() {
                let first = i == 0;
                let tag = |r: Role| first.then_some(r);
                let pre = if first { String::new() } else { format!("GPU{} ", i + 1) };
                let id = |s: &str| format!("wgpu:{i}:{s}");
                if let Some(p) = perfdata(a.handle) {
                    let temp = if p.Temperature > 0 { p.Temperature as f32 / 10.0 } else { f32::NAN };
                    out.push(Metric {
                        role: tag(Role::GpuTemp),
                        ..Metric::new(id("temp"), format!("{pre}GPU temp"), "C", temp)
                    });
                    out.push(Metric::new(id("fan"), format!("{pre}GPU fan"), "RPM", p.FanRPM as f32));
                    out.push(Metric::new(id("power_pct"), format!("{pre}GPU power"), "%", p.Power as f32 / 10.0));
                    out.push(Metric::new(
                        id("memclk"),
                        format!("{pre}GPU mem clock"),
                        "MHz",
                        (p.MemoryFrequency / 1_000_000) as f32,
                    ));
                }
                if self.pdh.is_some() {
                    let load = sum_for_adapter(engines.iter().map(|(n, v)| (n.as_str(), *v)), &a.luid).min(100.0);
                    let used = sum_for_adapter(vram.iter().map(|(n, v)| (n.as_str(), *v)), &a.luid);
                    out.push(Metric {
                        role: tag(Role::GpuLoad),
                        ..Metric::new(id("load"), format!("{pre}GPU load"), "%", load as f32)
                    });
                    out.push(Metric {
                        role: tag(Role::VramUsed),
                        ..Metric::new(id("vram"), format!("{pre}VRAM used"), "MB", (used / 1_048_576.0) as f32)
                    });
                }
            }
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_pdh_instances_by_luid() {
        let luid = luid_tag(0, 0xD1B6);
        assert_eq!(luid, "luid_0x00000000_0x0000d1b6");
        let items = [
            ("pid_1234_luid_0x00000000_0x0000D1B6_phys_0_eng_0_engtype_3D", 61.5),
            ("pid_99_luid_0x00000000_0x0000D1B6_phys_0_eng_0_engtype_3D", 20.0),
            ("pid_99_luid_0x00000000_0x0000AAAA_phys_0_eng_0_engtype_3D", 99.0),
        ];
        assert_eq!(sum_for_adapter(items, &luid), 81.5);
    }
}
