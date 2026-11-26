//! MSI Afterburner monitoring via its `MAHMSharedMemory` file mapping.
//!
//! The layout follows `MAHMSharedMemory.h` from the Afterburner SDK (v2.0):
//!
//! ```text
//! header: u32 signature ('MAHM'), u32 version, u32 headerSize, u32 numEntries,
//!         u32 entrySize, i32 time, [v2] u32 numGpuEntries, u32 gpuEntrySize
//! entry:  char srcName[260], srcUnits[260], localizedSrcName[260],
//!         localizedSrcUnits[260], recommendedFormat[260],
//!         f32 data, f32 minLimit, f32 maxLimit, u32 flags, [v2] u32 gpu, u32 srcId
//! ```
//!
//! Entries start at `headerSize` and are `entrySize` apart. Both come from the header, so the
//! code keeps working if a later Afterburner version grows either struct.
//!
//! Notes for users:
//! - FPS / frametime entries only exist while RivaTuner Statistics Server is running.
//! - CPU temperature/power/usage must be enabled in Afterburner > Settings > Monitoring.

use crate::{Metric, Role};

/// `'MAHM'` as a C multi-char constant.
pub const SIGNATURE: u32 = 0x4D41_484D;
/// Afterburner writes this signature when it shuts down.
pub const SIGNATURE_DEAD: u32 = 0xDEAD;

const MAX_PATH: usize = 260;
const OFF_DATA: usize = MAX_PATH * 5;
const OFF_GPU: usize = OFF_DATA + 16;
const OFF_SRC_ID: usize = OFF_DATA + 20;
const MIN_ENTRY_V1: usize = OFF_DATA + 16;

// MONITORING_SOURCE_ID_* values from the SDK. Only the ones mapped to a role are listed.
mod src {
    pub const GPU_TEMPERATURE: u32 = 0x00;
    pub const CORE_CLOCK: u32 = 0x20;
    pub const GPU_USAGE: u32 = 0x30;
    pub const FB_USAGE: u32 = 0x32; // VRAM used (MB)
    pub const FRAMERATE: u32 = 0x50;
    pub const FRAMETIME: u32 = 0x51;
    pub const FRAMERATE_1PCT_LOW: u32 = 0x55;
    pub const GPU_ABS_POWER: u32 = 0x61;
    pub const CPU_TEMPERATURE: u32 = 0x80;
    pub const CPU_USAGE: u32 = 0x90;
    pub const RAM_USAGE: u32 = 0x91;
    pub const CPU_CLOCK: u32 = 0xA0;
    pub const CPU_POWER: u32 = 0x100;
}

#[derive(Debug, PartialEq)]
pub enum ParseError {
    TooSmall,
    NotRunning,
    BadSignature(u32),
    BadLayout,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooSmall => write!(f, "shared memory smaller than header"),
            Self::NotRunning => write!(f, "Afterburner has exited"),
            Self::BadSignature(s) => write!(f, "unexpected signature {s:#x}"),
            Self::BadLayout => write!(f, "entry table exceeds mapping"),
        }
    }
}
impl std::error::Error for ParseError {}

/// One raw entry, before role mapping.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub units: String,
    pub value: f32,
    pub gpu: u32,
    pub src_id: u32,
}

fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    // Afterburner writes the non-localized fields in ASCII; lossy is fine for anything else.
    String::from_utf8_lossy(&b[..end]).trim().to_string()
}

/// Parse a snapshot of the shared memory. Pure, so it can be tested on any OS.
pub fn parse(mem: &[u8]) -> Result<Vec<Entry>, ParseError> {
    if mem.len() < 24 {
        return Err(ParseError::TooSmall);
    }
    match u32_at(mem, 0) {
        SIGNATURE => {}
        SIGNATURE_DEAD => return Err(ParseError::NotRunning),
        s => return Err(ParseError::BadSignature(s)),
    }
    let header_size = u32_at(mem, 8) as usize;
    let num = u32_at(mem, 12) as usize;
    let entry_size = u32_at(mem, 16) as usize;
    if entry_size < MIN_ENTRY_V1 || header_size.saturating_add(num.saturating_mul(entry_size)) > mem.len() {
        return Err(ParseError::BadLayout);
    }
    let has_v2 = entry_size >= OFF_SRC_ID + 4;
    Ok((0..num)
        .map(|i| {
            let e = &mem[header_size + i * entry_size..][..entry_size];
            let raw = f32::from_le_bytes(e[OFF_DATA..OFF_DATA + 4].try_into().unwrap());
            Entry {
                name: cstr(&e[..MAX_PATH]),
                units: cstr(&e[MAX_PATH..2 * MAX_PATH]),
                // Afterburner reports FLT_MAX for "no data".
                value: if raw.is_finite() && raw.abs() < 1e30 { raw } else { f32::NAN },
                gpu: if has_v2 { u32_at(e, OFF_GPU) } else { 0 },
                src_id: if has_v2 { u32_at(e, OFF_SRC_ID) } else { u32::MAX },
            }
        })
        .collect())
}

fn role_for(e: &Entry) -> Option<Role> {
    // Per-core CPU entries ("CPU1 temperature", "CPU3 usage") share the aggregate's source id.
    // Only the aggregate gets a role.
    let aggregate_cpu = |n: &str| e.name.eq_ignore_ascii_case(n);
    if e.gpu != 0 && e.src_id < src::FRAMERATE {
        return None; // default layout uses the first GPU only
    }
    Some(match e.src_id {
        src::GPU_TEMPERATURE => Role::GpuTemp,
        src::CORE_CLOCK => Role::GpuClock,
        src::GPU_USAGE => Role::GpuLoad,
        src::FB_USAGE => Role::VramUsed,
        src::FRAMERATE => Role::Fps,
        src::FRAMETIME => Role::FrameTime,
        src::FRAMERATE_1PCT_LOW => Role::Fps1Low,
        src::GPU_ABS_POWER => Role::GpuPower,
        src::CPU_TEMPERATURE if aggregate_cpu("CPU temperature") => Role::CpuTemp,
        src::CPU_USAGE if aggregate_cpu("CPU usage") => Role::CpuLoad,
        src::CPU_CLOCK if aggregate_cpu("CPU clock") => Role::CpuClock,
        src::CPU_POWER if aggregate_cpu("CPU power") => Role::CpuPower,
        src::RAM_USAGE => Role::RamUsed,
        _ => return None,
    })
}

pub fn to_metrics(entries: Vec<Entry>) -> Vec<Metric> {
    entries
        .into_iter()
        .map(|e| {
            let role = role_for(&e);
            let label = if e.gpu > 0 { format!("GPU{} {}", e.gpu + 1, e.name) } else { e.name.clone() };
            Metric { id: format!("ab:{}:{}", e.gpu, e.name), label, unit: e.units, value: e.value, role }
        })
        .collect()
}

#[cfg(windows)]
pub use win::Afterburner;

#[cfg(windows)]
mod win {
    use super::*;
    use crate::MetricSource;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Memory::{
        MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ, MEMORY_BASIC_INFORMATION,
        MEMORY_MAPPED_VIEW_ADDRESS,
    };

    struct View {
        handle: HANDLE,
        addr: MEMORY_MAPPED_VIEW_ADDRESS,
        len: usize,
    }

    // The view is only ever read from the owning thread; the raw pointers are plain addresses.
    unsafe impl Send for View {}

    impl Drop for View {
        fn drop(&mut self) {
            unsafe {
                UnmapViewOfFile(self.addr);
                CloseHandle(self.handle);
            }
        }
    }

    impl View {
        fn open() -> anyhow::Result<Self> {
            let name: Vec<u16> = "MAHMSharedMemory\0".encode_utf16().collect();
            unsafe {
                let handle = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
                if handle.is_null() {
                    anyhow::bail!("Afterburner not running (no MAHMSharedMemory)");
                }
                let addr = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0);
                if addr.Value.is_null() {
                    CloseHandle(handle);
                    anyhow::bail!("MapViewOfFile failed");
                }
                let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
                VirtualQuery(addr.Value, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>());
                Ok(Self { handle, addr, len: info.RegionSize })
            }
        }

        fn bytes(&self) -> &[u8] {
            unsafe { std::slice::from_raw_parts(self.addr.Value as *const u8, self.len) }
        }
    }

    /// Re-opens the mapping when Afterburner restarts.
    #[derive(Default)]
    pub struct Afterburner {
        view: Option<View>,
    }

    impl MetricSource for Afterburner {
        fn name(&self) -> &'static str {
            "afterburner"
        }

        fn poll(&mut self) -> anyhow::Result<Vec<Metric>> {
            if self.view.is_none() {
                self.view = Some(View::open()?);
            }
            // Copy first: Afterburner updates the mapping while we read it.
            let snapshot = self.view.as_ref().unwrap().bytes().to_vec();
            match parse(&snapshot) {
                Ok(entries) => Ok(to_metrics(entries)),
                Err(e) => {
                    self.view = None; // stale or dead mapping: reopen next time
                    Err(e.into())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: usize = OFF_SRC_ID + 4;
    const HEADER: usize = 32;

    fn entry(name: &str, units: &str, value: f32, gpu: u32, src_id: u32) -> Vec<u8> {
        let mut e = vec![0u8; ENTRY];
        e[..name.len()].copy_from_slice(name.as_bytes());
        e[MAX_PATH..MAX_PATH + units.len()].copy_from_slice(units.as_bytes());
        e[OFF_DATA..OFF_DATA + 4].copy_from_slice(&value.to_le_bytes());
        e[OFF_GPU..OFF_GPU + 4].copy_from_slice(&gpu.to_le_bytes());
        e[OFF_SRC_ID..OFF_SRC_ID + 4].copy_from_slice(&src_id.to_le_bytes());
        e
    }

    fn mapping(entries: &[Vec<u8>]) -> Vec<u8> {
        let mut m = Vec::new();
        for v in [SIGNATURE, 0x0002_0000, HEADER as u32, entries.len() as u32, ENTRY as u32, 0, 1, 0] {
            m.extend_from_slice(&v.to_le_bytes());
        }
        for e in entries {
            m.extend_from_slice(e);
        }
        m
    }

    #[test]
    fn parses_and_assigns_roles() {
        let mem = mapping(&[
            entry("GPU temperature", "C", 61.0, 0, src::GPU_TEMPERATURE),
            entry("Power", "W", 215.5, 0, src::GPU_ABS_POWER),
            entry("Framerate", "FPS", 143.9, 0, src::FRAMERATE),
            entry("CPU1 temperature", "C", 70.0, 0, src::CPU_TEMPERATURE),
            entry("CPU temperature", "C", 72.0, 0, src::CPU_TEMPERATURE),
            entry("GPU temperature", "C", 40.0, 1, src::GPU_TEMPERATURE),
            entry("Fan speed", "%", f32::MAX, 0, 0x10),
        ]);
        let ms = to_metrics(parse(&mem).unwrap());
        assert_eq!(ms.len(), 7);
        let role = |r| ms.iter().find(|m| m.role == Some(r)).map(|m| m.value);
        assert_eq!(role(Role::GpuTemp), Some(61.0));
        assert_eq!(role(Role::GpuPower), Some(215.5));
        assert_eq!(role(Role::Fps), Some(143.9));
        assert_eq!(role(Role::CpuTemp), Some(72.0)); // aggregate, not CPU1
        assert_eq!(ms[5].label, "GPU2 GPU temperature");
        assert_eq!(ms[5].role, None);
        assert!(ms[6].value.is_nan()); // FLT_MAX = no data
    }

    #[test]
    fn rejects_dead_and_corrupt() {
        let mut mem = mapping(&[entry("x", "", 1.0, 0, 0)]);
        assert_eq!(parse(&mem[..10]), Err(ParseError::TooSmall));
        mem[12] = 200; // numEntries way past the buffer
        assert_eq!(parse(&mem), Err(ParseError::BadLayout));
        mem[..4].copy_from_slice(&SIGNATURE_DEAD.to_le_bytes());
        assert_eq!(parse(&mem), Err(ParseError::NotRunning));
    }
}
