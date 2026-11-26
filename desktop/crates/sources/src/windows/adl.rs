//! AMD Radeon telemetry via ADL (`atiadlxx.dll`, installed with the Adrenalin driver): board
//! power in watts, which the vendor-neutral D3DKMT data only gives as a percentage, plus the
//! hotspot (junction) temperature and graphics clock. No admin rights needed.
//!
//! Uses `ADL2_New_QueryPMLogData_Get`, the sensor block behind Adrenalin's own overlay; RX 5000
//! (Navi) and newer report through it. LibreHardwareMonitor reads AMD GPUs the same way.

use crate::{Metric, MetricSource, Role};
use anyhow::{bail, Result};
use std::ffi::c_void;
use windows_sys::Win32::Foundation::FreeLibrary;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapAlloc};

// ADL_PMLOG_SENSORS indices (adl_defines.h).
const PMLOG_CLK_GFXCLK: usize = 1;
const PMLOG_TEMPERATURE_EDGE: usize = 8;
const PMLOG_INFO_ACTIVITY_GFX: usize = 19;
const PMLOG_ASIC_POWER: usize = 23;
const PMLOG_TEMPERATURE_HOTSPOT: usize = 27;
const PMLOG_MAX_SENSORS: usize = 256;

#[repr(C)]
#[derive(Clone, Copy)]
struct SingleSensor {
    supported: i32,
    value: i32,
}

#[repr(C)]
struct PmLogDataOutput {
    size: i32,
    sensors: [SingleSensor; PMLOG_MAX_SENSORS],
}

/// `AdapterInfo` from adl_structures.h (Windows layout, 1572 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
struct AdapterInfo {
    size: i32,
    adapter_index: i32,
    udid: [u8; 256],
    bus_number: i32,
    device_number: i32,
    function_number: i32,
    vendor_id: i32,
    adapter_name: [u8; 256],
    display_name: [u8; 256],
    present: i32,
    exist: i32,
    driver_path: [u8; 256],
    driver_path_ext: [u8; 256],
    pnp_string: [u8; 256],
    os_display_index: i32,
}

type Context = *mut c_void;
type MallocCb = unsafe extern "system" fn(i32) -> *mut c_void;
type CreateFn = unsafe extern "C" fn(MallocCb, i32, *mut Context) -> i32;
type DestroyFn = unsafe extern "C" fn(Context) -> i32;
type NumAdaptersFn = unsafe extern "C" fn(Context, *mut i32) -> i32;
type AdapterInfoFn = unsafe extern "C" fn(Context, *mut AdapterInfo, i32) -> i32;
type PmLogFn = unsafe extern "C" fn(Context, i32, *mut PmLogDataOutput) -> i32;

/// ADL allocates through this; memory it hands back is never freed by ADL. We only use it for
/// small, one-off buffers, so a process-heap allocation that lives until exit is fine.
unsafe extern "system" fn adl_malloc(size: i32) -> *mut c_void {
    HeapAlloc(GetProcessHeap(), 0, size.max(0) as usize)
}

const ADL_VENDOR_AMD: i32 = 1002;

pub struct Adl {
    lib: *mut c_void,
    ctx: Context,
    destroy: DestroyFn,
    pmlog: PmLogFn,
    /// One ADL index per physical GPU (ADL lists one entry per display output).
    adapters: Vec<i32>,
}

// The ADL context is only used from the polling thread that owns this source.
unsafe impl Send for Adl {}

impl Drop for Adl {
    fn drop(&mut self) {
        unsafe {
            (self.destroy)(self.ctx);
            FreeLibrary(self.lib);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

impl Adl {
    /// `None` on machines without an AMD driver.
    pub fn try_new() -> Option<Self> {
        match Self::new() {
            Ok(a) => Some(a),
            Err(e) => {
                log::debug!("ADL unavailable: {e:#}");
                None
            }
        }
    }

    fn new() -> Result<Self> {
        unsafe {
            let lib = LoadLibraryW(wide("atiadlxx.dll").as_ptr());
            if lib.is_null() {
                bail!("atiadlxx.dll not found (no AMD driver)");
            }
            macro_rules! sym {
                ($name:literal, $ty:ty) => {
                    match GetProcAddress(lib, concat!($name, "\0").as_ptr()) {
                        Some(f) => std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(f),
                        None => {
                            FreeLibrary(lib);
                            bail!("{} missing from atiadlxx.dll", $name);
                        }
                    }
                };
            }
            let create = sym!("ADL2_Main_Control_Create", CreateFn);
            let destroy = sym!("ADL2_Main_Control_Destroy", DestroyFn);
            let num = sym!("ADL2_Adapter_NumberOfAdapters_Get", NumAdaptersFn);
            let info = sym!("ADL2_Adapter_AdapterInfo_Get", AdapterInfoFn);
            let pmlog = sym!("ADL2_New_QueryPMLogData_Get", PmLogFn);

            let mut ctx: Context = std::ptr::null_mut();
            if create(adl_malloc, 1, &mut ctx) != 0 {
                FreeLibrary(lib);
                bail!("ADL2_Main_Control_Create failed");
            }
            // From here on, Drop cleans up.
            let mut me = Self { lib, ctx, destroy, pmlog, adapters: Vec::new() };

            let mut n = 0;
            if num(ctx, &mut n) != 0 || n <= 0 {
                bail!("ADL reports no adapters");
            }
            let mut infos: Vec<AdapterInfo> = vec![std::mem::zeroed(); n as usize];
            let bytes = (n as usize * std::mem::size_of::<AdapterInfo>()) as i32;
            if info(ctx, infos.as_mut_ptr(), bytes) != 0 {
                bail!("ADL2_Adapter_AdapterInfo_Get failed");
            }
            let mut seen_bus = Vec::new();
            for a in &infos {
                if a.vendor_id != ADL_VENDOR_AMD || seen_bus.contains(&a.bus_number) {
                    continue;
                }
                // Keep GPUs whose PM log answers (skips old pre-Navi cards and phantom entries).
                if me.read(a.adapter_index).is_some() {
                    seen_bus.push(a.bus_number);
                    me.adapters.push(a.adapter_index);
                }
            }
            if me.adapters.is_empty() {
                bail!("no AMD GPU answers ADL2_New_QueryPMLogData_Get (RX 5000 or newer needed)");
            }
            Ok(me)
        }
    }

    fn read(&self, index: i32) -> Option<Box<PmLogDataOutput>> {
        let mut out: Box<PmLogDataOutput> = Box::new(unsafe { std::mem::zeroed() });
        out.size = std::mem::size_of::<PmLogDataOutput>() as i32;
        (unsafe { (self.pmlog)(self.ctx, index, &mut *out) } == 0).then_some(out)
    }
}

/// Chip (ASIC) power in watts: the "GPU power" figure Adrenalin's overlay shows.
fn power_watts(s: &[SingleSensor]) -> f32 {
    let x = s[PMLOG_ASIC_POWER];
    if x.supported != 0 && x.value > 0 {
        x.value as f32
    } else {
        f32::NAN
    }
}

fn sensor(s: &[SingleSensor], i: usize) -> f32 {
    if s[i].supported != 0 {
        s[i].value as f32
    } else {
        f32::NAN
    }
}

impl MetricSource for Adl {
    fn name(&self) -> &'static str {
        "amd-adl"
    }

    fn poll(&mut self) -> Result<Vec<Metric>> {
        let mut out = Vec::new();
        for (i, &idx) in self.adapters.iter().enumerate() {
            let Some(log) = self.read(idx) else { continue };
            let s = &log.sensors[..];
            let first = i == 0;
            let tag = |r: Role| first.then_some(r);
            let pre = if first { String::new() } else { format!("GPU{} ", i + 1) };
            let id = |k: &str| format!("adl:{i}:{k}");
            out.push(Metric {
                role: tag(Role::GpuPower),
                ..Metric::new(id("power"), format!("{pre}GPU power"), "W", power_watts(s))
            });
            out.push(Metric {
                role: tag(Role::GpuTemp),
                ..Metric::new(id("temp"), format!("{pre}GPU temp"), "C", sensor(s, PMLOG_TEMPERATURE_EDGE))
            });
            out.push(Metric::new(
                id("hotspot"),
                format!("{pre}GPU hotspot"),
                "C",
                sensor(s, PMLOG_TEMPERATURE_HOTSPOT),
            ));
            out.push(Metric {
                role: tag(Role::GpuClock),
                ..Metric::new(id("clock"), format!("{pre}GPU clock"), "MHz", sensor(s, PMLOG_CLK_GFXCLK))
            });
            out.push(Metric {
                role: tag(Role::GpuLoad),
                ..Metric::new(id("load"), format!("{pre}GPU load"), "%", sensor(s, PMLOG_INFO_ACTIVITY_GFX))
            });
        }
        if out.is_empty() {
            bail!("ADL stopped answering");
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_layouts_match_adl_headers() {
        assert_eq!(std::mem::size_of::<AdapterInfo>(), 1572);
        assert_eq!(std::mem::size_of::<PmLogDataOutput>(), 4 + 8 * 256);
    }

    #[test]
    fn reads_asic_power() {
        let mut s = [SingleSensor { supported: 0, value: 0 }; PMLOG_MAX_SENSORS];
        assert!(power_watts(&s).is_nan());
        s[PMLOG_ASIC_POWER] = SingleSensor { supported: 1, value: 98 };
        assert_eq!(power_watts(&s), 98.0);
    }
}
