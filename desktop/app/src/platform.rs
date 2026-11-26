//! Platform glue for the desktop app.
//!
//! On Windows, FPS (PresentMon/ETW) and CPU temp/power (PawnIO) need administrator rights,
//! like MSI Afterburner. The app relaunches itself elevated through UAC once at startup; if the
//! user declines, it keeps running with what is readable without admin (GPU, CPU load, RAM).

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    pub fn is_elevated() -> bool {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut e as *mut _ as _,
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut len,
            );
            CloseHandle(token);
            ok != 0 && e.TokenIsElevated != 0
        }
    }

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    /// Runs `exe args` through UAC ("runas"). Returns false if the user declined.
    pub fn run_elevated(exe: &std::path::Path, args: &str) -> bool {
        let verb = wide("runas".as_ref());
        let file = wide(exe.as_os_str());
        let params = wide(args.as_ref());
        let r = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        r as isize > 32
    }

    /// If not elevated (and not opted out), relaunch elevated and tell the caller to exit.
    pub fn relaunch_elevated_if_needed() -> bool {
        if is_elevated() || std::env::var_os("HUDLINK_NO_ELEVATE").is_some() {
            return false;
        }
        let Ok(exe) = std::env::current_exe() else { return false };
        let args: Vec<String> = std::env::args().skip(1).collect();
        if run_elevated(&exe, &args.join(" ")) {
            return true;
        }
        log::warn!("running without administrator rights: FPS and CPU temp/power unavailable");
        false
    }

    /// Runs the bundled PawnIO installer silently and waits for it.
    pub fn install_pawnio() -> anyhow::Result<()> {
        let setup = hudlink_sources::windows::tools_dir().join("PawnIO_setup.exe");
        anyhow::ensure!(setup.exists(), "{} not found", setup.display());
        let status = std::process::Command::new(&setup).args(["-install", "-silent"]).status()?;
        // 0 = installed, 3010 = installed, reboot required.
        match status.code() {
            Some(0) => Ok(()),
            Some(3010) => anyhow::bail!("PawnIO installed; restart Windows to finish"),
            c => anyhow::bail!("PawnIO installer failed ({c:?})"),
        }
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
pub fn relaunch_elevated_if_needed() -> bool {
    false
}
