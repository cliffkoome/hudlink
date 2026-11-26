//! Everything off the UI thread: a tokio runtime that runs the BLE link and the sensor poller.
//! The UI reads the latest state through `watch` receivers and changes it through setters.

use hudlink_link::{Found, LinkHandle, LinkStatus};
use hudlink_sources::{layout::Layout, Hub, Snapshot};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::watch;

/// Last manual scan result; `None` while a scan is running.
pub type ScanResult = Arc<Mutex<Option<Result<Vec<Found>, String>>>>;

pub struct Engine {
    rt: Runtime,
    link: LinkHandle,
    layout: watch::Sender<Layout>,
    rate: watch::Sender<f32>,
    pub snapshot: watch::Receiver<Snapshot>,
    pub scan: ScanResult,
}

impl Engine {
    pub fn start(device: Option<String>, layout: Layout, rate_hz: f32, enabled: bool) -> anyhow::Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
        let link = hudlink_link::spawn(rt.handle(), device, layout.slot_configs());
        link.enabled.send_replace(enabled);
        let (layout_tx, layout_rx) = watch::channel(layout);
        let (rate_tx, rate_rx) = watch::channel(rate_hz);
        let (snap_tx, snap_rx) = watch::channel(Snapshot::default());
        rt.spawn(poller(layout_rx, rate_rx, snap_tx, link.frames.clone()));
        Ok(Self {
            rt,
            link,
            layout: layout_tx,
            rate: rate_tx,
            snapshot: snap_rx,
            scan: Arc::new(Mutex::new(Some(Ok(vec![])))),
        })
    }

    pub fn status(&self) -> LinkStatus {
        self.link.status.borrow().clone()
    }

    pub fn set_layout(&self, layout: &Layout) {
        self.link.layout.send_replace(layout.slot_configs());
        self.layout.send_replace(layout.clone());
    }

    pub fn set_rate(&self, hz: f32) {
        self.rate.send_replace(hz);
    }

    pub fn set_device(&self, device: Option<String>) {
        self.link.target.send_replace(device);
    }

    pub fn set_enabled(&self, on: bool) {
        self.link.enabled.send_replace(on);
    }

    pub fn start_scan(&self) {
        let slot = self.scan.clone();
        *slot.lock().unwrap() = None;
        self.rt.spawn(async move {
            let res = async {
                let a = hudlink_link::adapter().await?;
                hudlink_link::scan(&a, Duration::from_secs(4)).await
            }
            .await
            .map_err(|e| format!("{e:#}"));
            *slot.lock().unwrap() = Some(res);
        });
    }
}

/// Polls sensors at the configured rate. Every tick it publishes the snapshot (for the UI)
/// and the telemetry frame (for the link).
async fn poller(
    mut layout: watch::Receiver<Layout>,
    mut rate: watch::Receiver<f32>,
    snap_tx: watch::Sender<Snapshot>,
    frames: tokio::sync::watch::Sender<Option<hudlink_protocol::Telemetry>>,
) {
    // Hub owns OS handles (NVML, file mappings). Build it on a blocking thread, then keep
    // polling there: sensor reads are short syscalls, but some (NVML) can block for a moment.
    let hub = tokio::task::spawn_blocking(Hub::with_platform_sources).await.expect("hub init");
    let hub = Arc::new(Mutex::new(hub));
    let mut seq = 0u8;
    loop {
        let period = Duration::from_secs_f32(1.0 / rate.borrow_and_update().clamp(0.5, 20.0));
        let h = hub.clone();
        let snap = match tokio::task::spawn_blocking(move || h.lock().unwrap().poll()).await {
            Ok(s) => s,
            Err(e) => {
                log::error!("sensor poll panicked: {e}");
                return;
            }
        };
        let frame = layout.borrow_and_update().telemetry(seq, &snap);
        seq = seq.wrapping_add(1);
        frames.send_replace(Some(frame));
        if snap_tx.send(snap).is_err() {
            return; // UI gone
        }
        tokio::select! {
            _ = tokio::time::sleep(period) => {}
            _ = rate.changed() => {}
        }
    }
}
