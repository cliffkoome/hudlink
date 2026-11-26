//! Frame-time aggregation shared by the FPS sources (PresentMon on Windows, MangoHud on Linux).
//! Pure logic, unit-tested on every OS.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// Column lookup for a CSV header line, by name.
#[derive(Debug, Clone, Default)]
pub struct CsvCols {
    names: Vec<String>,
}

impl CsvCols {
    pub fn parse(header: &str) -> Self {
        Self { names: header.trim().split(',').map(|s| s.trim().to_string()).collect() }
    }
    pub fn idx(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(name))
    }
}

/// Field `i` of a CSV row (no quoting: neither PresentMon nor MangoHud quote fields).
pub fn field(row: &str, i: usize) -> Option<&str> {
    row.trim_end().split(',').nth(i).map(str::trim)
}

const WINDOW: Duration = Duration::from_secs(10);
const FPS_WINDOW: Duration = Duration::from_secs(1);

/// Per-process frame history. Feed frame times as they arrive; read FPS for the process
/// that is currently presenting (preferring the foreground one).
#[derive(Default)]
pub struct FrameStats {
    procs: HashMap<u32, Proc>,
}

struct Proc {
    name: String,
    frames: VecDeque<(Instant, f32)>, // (arrival, ms since previous present)
}

#[derive(Debug, Clone, PartialEq)]
pub struct FpsReading {
    pub pid: u32,
    pub app: String,
    pub fps: f32,
    pub low_1pct: f32,
    pub frametime_ms: f32,
}

impl FrameStats {
    pub fn push(&mut self, now: Instant, pid: u32, app: &str, ms_between: f32) {
        if !(ms_between.is_finite() && ms_between > 0.0 && ms_between < 5000.0) {
            return;
        }
        let p = self.procs.entry(pid).or_insert_with(|| Proc { name: app.to_string(), frames: VecDeque::new() });
        p.frames.push_back((now, ms_between));
        while p.frames.front().is_some_and(|(t, _)| now.duration_since(*t) > WINDOW) {
            p.frames.pop_front();
        }
    }

    /// FPS of `prefer` if it presented recently, else of the busiest presenting process.
    pub fn reading(&mut self, now: Instant, prefer: Option<u32>) -> Option<FpsReading> {
        self.procs.retain(|_, p| p.frames.back().is_some_and(|(t, _)| now.duration_since(*t) < Duration::from_secs(3)));
        let recent = |p: &Proc| p.frames.iter().filter(|(t, _)| now.duration_since(*t) <= FPS_WINDOW).count();
        let pid = prefer
            .filter(|pid| self.procs.get(pid).is_some_and(|p| recent(p) > 0))
            .or_else(|| self.procs.iter().max_by_key(|(_, p)| recent(p)).map(|(pid, _)| *pid))?;
        let p = &self.procs[&pid];

        let last: Vec<f32> =
            p.frames.iter().filter(|(t, _)| now.duration_since(*t) <= FPS_WINDOW).map(|(_, ms)| *ms).collect();
        if last.is_empty() {
            return None;
        }
        let mean = last.iter().sum::<f32>() / last.len() as f32;
        let mut all: Vec<f32> = p.frames.iter().map(|(_, ms)| *ms).collect();
        all.sort_by(|a, b| b.partial_cmp(a).unwrap()); // slowest first
                                                       // 1% low = FPS over the slowest 1% of frames in the window (at least one frame).
        let k = (all.len() / 100).max(1);
        let worst = all[..k].iter().sum::<f32>() / k as f32;
        Some(FpsReading { pid, app: p.name.clone(), fps: 1000.0 / mean, low_1pct: 1000.0 / worst, frametime_ms: mean })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_columns_by_name() {
        let c = CsvCols::parse("Application,ProcessID,SwapChainAddress,MsBetweenPresents\r\n");
        assert_eq!(c.idx("processid"), Some(1));
        assert_eq!(c.idx("MsBetweenPresents"), Some(3));
        assert_eq!(field("game.exe,42,0x1,6.94\r\n", 3), Some("6.94"));
    }

    #[test]
    fn fps_prefers_foreground_and_computes_lows() {
        let t0 = Instant::now();
        let mut s = FrameStats::default();
        // Game: 144 fps for a second with one 50 ms hitch, browser: 60 fps.
        for i in 0..144 {
            let t = t0 + Duration::from_micros(i * 6944);
            s.push(t, 100, "game.exe", if i == 70 { 50.0 } else { 6.944 });
            if i % 2 == 0 {
                s.push(t, 200, "browser.exe", 16.67);
            }
        }
        let now = t0 + Duration::from_millis(999);
        let g = s.reading(now, Some(100)).unwrap();
        assert_eq!(g.app, "game.exe");
        assert!((g.fps - 138.0).abs() < 3.0, "{}", g.fps); // hitch pulls the mean down a bit
        assert!((g.low_1pct - 20.0).abs() < 0.5, "{}", g.low_1pct); // the 50 ms frame
        assert_eq!(s.reading(now, Some(200)).unwrap().app, "browser.exe");
        assert_eq!(s.reading(now, Some(999)).unwrap().app, "game.exe"); // busiest fallback
        assert!(s.reading(now + Duration::from_secs(5), None).is_none()); // everything went quiet
    }
}
