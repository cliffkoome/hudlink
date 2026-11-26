//! `hudctl`: test the display and the sources without the GUI.
//!
//! ```text
//! hudctl scan                 # list HUDLink displays in range
//! hudctl sources [--watch]    # print every metric this PC exposes
//! hudctl fake [--rate 4]      # drive the display with synthetic data
//! hudctl run  [--rate 4]      # headless: real sensors -> display (default layout)
//! ```

use anyhow::Result;
use clap::{Parser, Subcommand};
use hudlink_link::{LinkHandle, LinkStatus};
use hudlink_sources::{layout::Layout, Hub, Metric, Role, Snapshot};
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List HUDLink displays in range.
    Scan {
        #[arg(long, default_value_t = 5)]
        secs: u64,
    },
    /// Print the metrics every source reports.
    Sources {
        /// Refresh every second until Ctrl-C.
        #[arg(long)]
        watch: bool,
    },
    /// Send synthetic data to the display (no sensors needed).
    Fake {
        #[arg(long, default_value_t = 4.0)]
        rate: f32,
        /// Device id from `hudctl scan`. Default: first found.
        #[arg(long)]
        device: Option<String>,
    },
    /// Stream real sensor data with the default layout.
    Run {
        #[arg(long, default_value_t = 4.0)]
        rate: f32,
        #[arg(long)]
        device: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    match Cli::parse().cmd {
        Cmd::Scan { secs } => {
            let adapter = hudlink_link::adapter().await?;
            let found = hudlink_link::scan(&adapter, Duration::from_secs(secs)).await?;
            if found.is_empty() {
                println!("no HUDLink displays found");
            }
            for f in found {
                println!("{:<40} {:<10} rssi {}", f.id, f.name, f.rssi.map(|r| r.to_string()).unwrap_or("?".into()));
            }
        }
        Cmd::Sources { watch } => {
            let mut hub = Hub::with_platform_sources();
            hub.poll(); // prime delta-based sensors (CPU load, RAPL)
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                print_snapshot(&hub.poll());
                if !watch {
                    break;
                }
            }
        }
        Cmd::Fake { rate, device } => {
            let start = Instant::now();
            stream(rate, device, move || fake_snapshot(start.elapsed().as_secs_f32())).await?;
        }
        Cmd::Run { rate, device } => {
            let mut hub = Hub::with_platform_sources();
            stream(rate, device, move || hub.poll()).await?;
        }
    }
    Ok(())
}

async fn stream(rate: f32, device: Option<String>, mut next: impl FnMut() -> Snapshot) -> Result<()> {
    let layout = Layout::default();
    let rt = tokio::runtime::Handle::current();
    let link: LinkHandle = hudlink_link::spawn(&rt, device, layout.slot_configs());
    let mut status = link.status.clone();
    let mut tick = tokio::time::interval(Duration::from_secs_f32(1.0 / rate.clamp(0.5, 20.0)));
    let mut seq = 0u8;
    loop {
        tokio::select! {
            _ = tick.tick() => {
                let snap = next();
                link.frames.send_replace(Some(layout.telemetry(seq, &snap)));
                seq = seq.wrapping_add(1);
            }
            r = status.changed() => {
                r?;
                match &*status.borrow() {
                    LinkStatus::Connected { id, info, .. } => log::info!("connected {id} [{info}]"),
                    s => log::info!("{s:?}"),
                }
            }
            _ = tokio::signal::ctrl_c() => return Ok(()),
        }
    }
}

fn print_snapshot(s: &Snapshot) {
    for (name, st) in &s.status {
        match st {
            Ok(n) => println!("[{name}] {n} metrics"),
            Err(e) => println!("[{name}] unavailable: {e}"),
        }
    }
    for m in &s.metrics {
        let role = m.role.map(|r| format!("{r:?}")).unwrap_or_default();
        println!("  {:<36} {:>10.1} {:<5} {:<10} {}", m.label, m.value, m.unit, role, m.id);
    }
    println!();
}

/// Plausible gaming numbers that drift, so every tile and colour state gets exercised.
fn fake_snapshot(t: f32) -> Snapshot {
    let w = |period: f32, lo: f32, hi: f32| lo + (hi - lo) * (0.5 + 0.5 * (t * std::f32::consts::TAU / period).sin());
    let fps = w(17.0, 25.0, 165.0);
    let m = |role, label: &str, unit: &str, v| Metric::new(format!("fake:{label}"), label, unit, v).role(role);
    Snapshot {
        metrics: vec![
            m(Role::Fps, "Framerate", "FPS", fps),
            m(Role::Fps1Low, "1% low", "FPS", fps * 0.72),
            m(Role::GpuTemp, "GPU temp", "C", w(23.0, 55.0, 90.0)),
            m(Role::GpuPower, "GPU power", "W", w(11.0, 90.0, 320.0)),
            m(Role::GpuLoad, "GPU load", "%", w(7.0, 60.0, 99.0)),
            m(Role::VramUsed, "VRAM", "MB", w(31.0, 3000.0, 11000.0)),
            m(Role::CpuTemp, "CPU temp", "C", w(19.0, 45.0, 93.0)),
            m(Role::CpuPower, "CPU power", "W", w(13.0, 35.0, 140.0)),
            m(Role::CpuLoad, "CPU load", "%", w(5.0, 20.0, 99.0)),
            m(Role::RamUsed, "RAM", "GB", w(41.0, 9.0, 21.0)),
        ],
        status: vec![("fake", Ok(10))],
    }
}
