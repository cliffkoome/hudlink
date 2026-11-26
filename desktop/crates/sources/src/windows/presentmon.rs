//! FPS on Windows via Intel PresentMon (MIT), bundled next to hudlink.exe.
//!
//! PresentMon reads the DXGI/D3D9/Vulkan present events from Windows' ETW tracing. Nothing
//! is injected into the game, unlike RivaTuner, so it is safe with anti-cheat. ETW needs
//! administrator rights (or membership of "Performance Log Users").
//!
//! We run `PresentMon.exe --output_stdout` and fold each CSV row (`Application`, `ProcessID`,
//! `MsBetweenPresents`) into [`FrameStats`], then report the foreground process's FPS.

use crate::fps::{field, CsvCols, FrameStats};
use crate::{Metric, MetricSource, Role};
use anyhow::{bail, Result};
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SESSION: &str = "HUDLink";

#[derive(Default)]
struct Shared {
    stats: FrameStats,
    error: Option<String>,
    started: bool,
}

pub struct PresentMon {
    child: Child,
    shared: Arc<Mutex<Shared>>,
}

impl PresentMon {
    pub fn spawn(exe: &Path) -> Result<Self> {
        if !exe.exists() {
            bail!("{} not found", exe.display());
        }
        let mut child = Command::new(exe)
            .args([
                "--output_stdout",
                "--no_console_stats",
                "--stop_existing_session",
                "--session_name",
                SESSION,
                "--no_track_gpu",
                "--no_track_input",
                "--exclude",
                "dwm.exe",
                "--exclude",
                "hudlink.exe",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        let shared = Arc::new(Mutex::new(Shared::default()));

        let out = child.stdout.take().unwrap();
        let sh = shared.clone();
        std::thread::Builder::new().name("presentmon".into()).spawn(move || {
            let mut cols: Option<(usize, usize, usize)> = None;
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                let Some((app, pid, ms)) = cols else {
                    let c = CsvCols::parse(&line);
                    if let (Some(a), Some(p), Some(m)) =
                        (c.idx("Application"), c.idx("ProcessID"), c.idx("MsBetweenPresents"))
                    {
                        cols = Some((a, p, m));
                        sh.lock().unwrap().started = true;
                    }
                    continue;
                };
                let (Some(a), Some(p), Some(m)) = (field(&line, app), field(&line, pid), field(&line, ms)) else {
                    continue;
                };
                let (Ok(p), Ok(m)) = (p.parse::<u32>(), m.parse::<f32>()) else { continue };
                sh.lock().unwrap().stats.push(Instant::now(), p, a, m);
            }
        })?;

        // PresentMon explains failures (no admin, session clash) on stderr.
        let err = child.stderr.take().unwrap();
        let sh = shared.clone();
        std::thread::Builder::new().name("presentmon-err".into()).spawn(move || {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                if !line.trim().is_empty() {
                    log::warn!("PresentMon: {line}");
                    sh.lock().unwrap().error = Some(line);
                }
            }
        })?;

        Ok(Self { child, shared })
    }
}

impl Drop for PresentMon {
    fn drop(&mut self) {
        // The next start uses --stop_existing_session, so a stale ETW session can't pile up.
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

fn foreground_pid() -> Option<u32> {
    unsafe {
        let w = GetForegroundWindow();
        if w.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        (pid != 0).then_some(pid)
    }
}

impl MetricSource for PresentMon {
    fn name(&self) -> &'static str {
        "presentmon"
    }

    fn poll(&mut self) -> Result<Vec<Metric>> {
        if let Ok(Some(status)) = self.child.try_wait() {
            let err = self.shared.lock().unwrap().error.clone();
            bail!("PresentMon exited ({status}){}", err.map(|e| format!(": {e}")).unwrap_or_default());
        }
        let mut sh = self.shared.lock().unwrap();
        if !sh.started {
            if let Some(e) = &sh.error {
                bail!("PresentMon: {e}");
            }
        }
        let r = sh.stats.reading(Instant::now(), foreground_pid());
        let (fps, low, ft, app) = match &r {
            Some(r) => (r.fps, r.low_1pct, r.frametime_ms, r.app.clone()),
            None => (f32::NAN, f32::NAN, f32::NAN, String::new()),
        };
        let label = if app.is_empty() { "Framerate".to_string() } else { format!("Framerate ({app})") };
        Ok(vec![
            Metric::new("pm:fps", label, "FPS", fps).role(Role::Fps),
            Metric::new("pm:1low", "1% low", "FPS", low).role(Role::Fps1Low),
            Metric::new("pm:frametime", "Frame time", "ms", ft).role(Role::FrameTime),
        ])
    }
}
