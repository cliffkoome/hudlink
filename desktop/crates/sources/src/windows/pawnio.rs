//! CPU package temperature and power on Windows through the PawnIO driver.
//!
//! Windows has no user-mode API for CPU temperature/energy, so every monitoring tool ships a
//! kernel driver: Afterburner uses RTCore64, HWiNFO its own, and LibreHardwareMonitor and
//! FanControl use PawnIO. PawnIO is signed, open source, and only runs signed modules that
//! expose narrow, allow-listed operations. We use two official modules:
//! - `IntelMSR.bin`: `ioctl_read_msr` (thermal status, TjMax, RAPL energy)
//! - `AMDFamily17.bin` (Zen 1-5): `ioctl_read_msr` (RAPL) and `ioctl_read_smn` (Tctl)
//!
//! The protocol mirrors PawnIOLib (github.com/namazso/PawnIO, LGPL-2.1): open
//! `\Device\PawnIO`, IOCTL_PIO_LOAD_BINARY with the module blob, then IOCTL_PIO_EXECUTE_FN with a
//! 32-byte NUL-padded function name followed by u64 arguments.

use crate::cpu_regs::*;
use crate::{Metric, MetricSource, Role};
use anyhow::{anyhow, bail, Context, Result};
use std::path::Path;
use std::time::Instant;
use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, WAIT_ABANDONED, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows_sys::Win32::System::IO::DeviceIoControl;

const fn ctl_code(device: u32, function: u32) -> u32 {
    (device << 16) | (function << 2) // METHOD_BUFFERED, FILE_ANY_ACCESS
}
const DEVICE_TYPE: u32 = 41394;
const IOCTL_PIO_LOAD_BINARY: u32 = ctl_code(DEVICE_TYPE, 0x821);
const IOCTL_PIO_EXECUTE_FN: u32 = ctl_code(DEVICE_TYPE, 0x841);
const FN_NAME_LEN: usize = 32;

const MSR_INTEL_TEMPERATURE_TARGET: u64 = 0x1A2;
const MSR_INTEL_PKG_THERM_STATUS: u64 = 0x1B1;
const MSR_INTEL_RAPL_POWER_UNIT: u64 = 0x606;
const MSR_INTEL_PKG_ENERGY_STATUS: u64 = 0x611;
const MSR_AMD_PWR_UNIT: u64 = 0xC001_0299;
const MSR_AMD_PKG_ENERGY_STAT: u64 = 0xC001_029B;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// One PawnIO executor with one module loaded.
struct Executor(HANDLE);

unsafe impl Send for Executor {}

impl Drop for Executor {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn driver_installed() -> bool {
    Executor::open().is_ok()
}

impl Executor {
    fn open() -> Result<Self> {
        let path = wide(r"\\.\GLOBALROOT\Device\PawnIO");
        let h = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() == Some(5) {
                bail!("PawnIO needs administrator rights");
            }
            bail!("PawnIO driver not installed ({e})");
        }
        Ok(Self(h))
    }

    fn load(&self, blob: &[u8]) -> Result<()> {
        let mut ret = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                self.0,
                IOCTL_PIO_LOAD_BINARY,
                blob.as_ptr() as _,
                blob.len() as u32,
                std::ptr::null_mut(),
                0,
                &mut ret,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            bail!("loading PawnIO module: {}", std::io::Error::last_os_error());
        }
        Ok(())
    }

    fn execute(&self, name: &str, input: &[u64], out_len: usize) -> Result<Vec<u64>> {
        let mut buf = vec![0u8; FN_NAME_LEN + input.len() * 8];
        buf[..name.len().min(FN_NAME_LEN - 1)].copy_from_slice(&name.as_bytes()[..name.len().min(FN_NAME_LEN - 1)]);
        for (i, v) in input.iter().enumerate() {
            buf[FN_NAME_LEN + i * 8..][..8].copy_from_slice(&v.to_le_bytes());
        }
        let mut out = vec![0u64; out_len];
        let mut ret = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                self.0,
                IOCTL_PIO_EXECUTE_FN,
                buf.as_ptr() as _,
                buf.len() as u32,
                out.as_mut_ptr() as _,
                (out_len * 8) as u32,
                &mut ret,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            bail!("{name}: {}", std::io::Error::last_os_error());
        }
        out.truncate(ret as usize / 8);
        Ok(out)
    }

    fn read_msr(&self, msr: u64) -> Result<u64> {
        self.execute("ioctl_read_msr", &[msr], 1)?.first().copied().ok_or_else(|| anyhow!("empty MSR read"))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Vendor {
    Intel,
    AmdZen,
}

fn detect_vendor() -> Option<Vendor> {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;
        let v = __cpuid(0);
        let mut id = [0u8; 12];
        id[..4].copy_from_slice(&v.ebx.to_le_bytes());
        id[4..8].copy_from_slice(&v.edx.to_le_bytes());
        id[8..].copy_from_slice(&v.ecx.to_le_bytes());
        let eax = __cpuid(1).eax;
        let base = (eax >> 8) & 0xF;
        let family = if base == 0xF { base + ((eax >> 20) & 0xFF) } else { base };
        match &id {
            b"GenuineIntel" => Some(Vendor::Intel),
            b"AuthenticAMD" if (0x17..=0x1A).contains(&family) => Some(Vendor::AmdZen),
            _ => None,
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    None
}

/// Serialises PCI config access with other tools (HWiNFO, LHM, ...) as PawnIO's docs require.
struct PciLock(HANDLE);

impl PciLock {
    fn acquire() -> Option<Self> {
        let name = wide(r"Global\Access_PCI");
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if h.is_null() {
                return None;
            }
            match WaitForSingleObject(h, 100) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Some(Self(h)),
                _ => {
                    CloseHandle(h);
                    None
                }
            }
        }
    }
}

impl Drop for PciLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

pub struct PawnCpu {
    exec: Executor,
    vendor: Vendor,
    energy_unit: f64,
    last_energy: Option<(u64, Instant)>,
}

impl PawnCpu {
    /// `modules` is the directory holding the signed `IntelMSR.bin` / `AMDFamily17.bin`.
    pub fn new(modules: &Path) -> Result<Self> {
        let vendor = detect_vendor().ok_or_else(|| anyhow!("unsupported CPU (Intel or AMD Zen needed)"))?;
        let file = match vendor {
            Vendor::Intel => "IntelMSR.bin",
            Vendor::AmdZen => "AMDFamily17.bin",
        };
        let blob = std::fs::read(modules.join(file)).with_context(|| format!("missing PawnIO module {file}"))?;
        let exec = Executor::open()?;
        exec.load(&blob)?;
        let unit_msr = exec.read_msr(match vendor {
            Vendor::Intel => MSR_INTEL_RAPL_POWER_UNIT,
            Vendor::AmdZen => MSR_AMD_PWR_UNIT,
        })?;
        Ok(Self { exec, vendor, energy_unit: rapl_energy_unit(unit_msr), last_energy: None })
    }

    fn temp(&self) -> Result<f32> {
        match self.vendor {
            Vendor::Intel => Ok(intel_pkg_temp(
                self.exec.read_msr(MSR_INTEL_TEMPERATURE_TARGET)?,
                self.exec.read_msr(MSR_INTEL_PKG_THERM_STATUS)?,
            )),
            Vendor::AmdZen => {
                let _lock = PciLock::acquire().ok_or_else(|| anyhow!("PCI bus busy"))?;
                let v = self.exec.execute("ioctl_read_smn", &[AMD_SMN_THM_TCON_CUR_TMP], 1)?;
                Ok(amd_tctl(*v.first().ok_or_else(|| anyhow!("empty SMN read"))? as u32))
            }
        }
    }
}

impl MetricSource for PawnCpu {
    fn name(&self) -> &'static str {
        "pawnio-cpu"
    }

    fn poll(&mut self) -> Result<Vec<Metric>> {
        let temp = self.temp().unwrap_or(f32::NAN);
        let energy = self.exec.read_msr(match self.vendor {
            Vendor::Intel => MSR_INTEL_PKG_ENERGY_STATUS,
            Vendor::AmdZen => MSR_AMD_PKG_ENERGY_STAT,
        })?;
        let now = Instant::now();
        let watts = match self.last_energy {
            Some((prev, t)) if now.duration_since(t).as_secs_f64() > 0.05 => {
                rapl_watts(prev, energy, self.energy_unit, now.duration_since(t).as_secs_f64())
            }
            _ => f32::NAN,
        };
        self.last_energy = Some((energy, now));
        Ok(vec![
            Metric::new("pawnio:cpu_temp", "CPU temp", "C", temp).role(Role::CpuTemp),
            Metric::new("pawnio:cpu_power", "CPU power", "W", watts).role(Role::CpuPower),
        ])
    }
}
