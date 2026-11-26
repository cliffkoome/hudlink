//! Linux FPS from MangoHud's CSV log.
//!
//! MangoHud flushes one row per `log_interval` while logging, so tailing the newest log gives
//! near-live FPS. Games must run under MangoHud with logging into HUDLink's folder, e.g. in
//! `~/.config/MangoHud/MangoHud.conf`:
//!
//! ```text
//! output_folder=~/.local/share/hudlink/mangohud
//! autostart_log=1
//! log_interval=250
//! log_duration=0      # keep logging for the whole session
//! no_display          # optional: hide MangoHud's own overlay
//! ```
//!
//! then launch with `mangohud %command%` (Steam) or `mangohud <game>`.

use crate::fps::{field, CsvCols};
use crate::{Metric, MetricSource, Role};
use anyhow::bail;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub fn log_dir() -> PathBuf {
    std::env::var_os("HUDLINK_MANGOHUD_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs_data().map(|d| d.join("hudlink/mangohud")))
        .unwrap_or_else(|| PathBuf::from("/tmp/hudlink-mangohud"))
}

fn dirs_data() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

struct Tail {
    path: PathBuf,
    reader: BufReader<File>,
    cols: Option<(usize, usize)>, // (fps, frametime)
}

pub struct MangoHud {
    dir: PathBuf,
    tail: Option<Tail>,
    last: Option<(f32, f32, SystemTime)>,
}

impl MangoHud {
    pub fn new() -> Self {
        Self { dir: log_dir(), tail: None, last: None }
    }

    #[cfg(test)]
    fn with_dir(dir: PathBuf) -> Self {
        Self { dir, tail: None, last: None }
    }

    /// Newest per-frame log (skips `*_summary.csv`).
    fn newest(&self) -> Option<PathBuf> {
        std::fs::read_dir(&self.dir)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "csv"))
            .filter(|p| !p.to_string_lossy().ends_with("_summary.csv"))
            .max_by_key(|p| p.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH))
    }

    fn open(path: &Path) -> std::io::Result<Tail> {
        Ok(Tail { path: path.to_path_buf(), reader: BufReader::new(File::open(path)?), cols: None })
    }
}

impl Default for MangoHud {
    fn default() -> Self {
        Self::new()
    }
}

impl MetricSource for MangoHud {
    fn name(&self) -> &'static str {
        "mangohud"
    }

    fn poll(&mut self) -> anyhow::Result<Vec<Metric>> {
        let Some(newest) = self.newest() else {
            bail!("no MangoHud logs in {} (see docs/linux.md to enable)", self.dir.display());
        };
        if self.tail.as_ref().is_none_or(|t| t.path != newest) {
            self.tail = Some(Self::open(&newest)?);
            self.last = None;
        }
        let t = self.tail.as_mut().unwrap();
        let mut line = String::new();
        loop {
            line.clear();
            let pos = t.reader.stream_position()?;
            if t.reader.read_line(&mut line)? == 0 {
                break;
            }
            if !line.ends_with('\n') {
                t.reader.seek(SeekFrom::Start(pos))?; // partial row: retry next poll
                break;
            }
            if t.cols.is_none() {
                let c = CsvCols::parse(&line);
                if let (Some(f), Some(ft)) = (c.idx("fps"), c.idx("frametime")) {
                    t.cols = Some((f, ft));
                }
                continue; // version / system-info preamble before the frame header
            }
            let (fi, fti) = t.cols.unwrap();
            if let (Some(fps), Some(ft)) = (
                field(&line, fi).and_then(|v| v.parse::<f32>().ok()),
                field(&line, fti).and_then(|v| v.parse::<f32>().ok()),
            ) {
                self.last = Some((fps, ft, SystemTime::now()));
            }
        }
        // No rows for a few seconds = game closed or paused logging.
        let live = self.last.filter(|(_, _, at)| at.elapsed().unwrap_or_default() < Duration::from_secs(3));
        let (fps, ft) = live.map(|(f, ft, _)| (f, ft)).unwrap_or((f32::NAN, f32::NAN));
        Ok(vec![
            Metric::new("mangohud:fps", "Framerate", "FPS", fps).role(Role::Fps),
            Metric::new("mangohud:frametime", "Frame time", "ms", ft).role(Role::FrameTime),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn tails_newest_log() {
        let dir = std::env::temp_dir().join(format!("hudlink-mh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("game_2026-11-26_20-00-00.csv");
        let mut f = File::create(&path).unwrap();
        writeln!(f, "v1\n0.8.0\n---------------------SYSTEM INFO---------------------").unwrap();
        writeln!(f, "os,cpu,gpu,ram,kernel,driver,cpuscheduler\nArch,Ryzen,RX,32,6.12,mesa,").unwrap();
        writeln!(f, "--------------------FRAME METRICS--------------------").unwrap();
        writeln!(f, "fps,frametime,cpu_load,cpu_power,gpu_load,elapsed").unwrap();
        writeln!(f, "143.5,6.97,30,40,90,1000").unwrap();
        f.flush().unwrap();
        std::fs::write(dir.join("game_summary.csv"), "x").unwrap();

        let mut m = MangoHud::with_dir(dir.clone());
        let ms = m.poll().unwrap();
        assert_eq!(ms[0].value, 143.5);
        assert_eq!(ms[1].value, 6.97);

        write!(f, "120.0,8.3").unwrap(); // partial row is not consumed
        f.flush().unwrap();
        assert_eq!(m.poll().unwrap()[0].value, 143.5);
        writeln!(f, ",30,40,90,1250").unwrap();
        f.flush().unwrap();
        assert_eq!(m.poll().unwrap()[0].value, 120.0);
        std::fs::remove_dir_all(dir).ok();
    }
}
