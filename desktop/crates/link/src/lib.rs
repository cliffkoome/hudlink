//! BLE link to the HUDLink display.
//!
//! Two layers:
//! - [`scan`] / [`Device`]: one-shot operations, used by `hudctl scan`.
//! - [`spawn`]: a background task that finds the display, connects, pushes the layout, and
//!   streams telemetry. It reconnects with backoff whenever the link drops. The GUI and
//!   `hudctl run` drive it through the channels on [`LinkHandle`].

use anyhow::{anyhow, bail, Context, Result};
use btleplug::api::{Central, CentralState, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Manager, Peripheral};
use hudlink_protocol::{SlotConfig, Telemetry, CONFIG_UUID, INFO_UUID, SERVICE_UUID, TELEMETRY_UUID};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

/// A display seen during a scan.
#[derive(Clone, Debug)]
pub struct Found {
    /// Platform peripheral id (MAC on Linux/Windows, UUID on macOS). Stable enough to save.
    pub id: String,
    pub name: String,
    pub rssi: Option<i16>,
    peripheral: Peripheral,
}

pub async fn adapter() -> Result<Adapter> {
    let manager = Manager::new().await.context("Bluetooth manager")?;
    manager.adapters().await?.into_iter().next().ok_or_else(|| anyhow!("no Bluetooth adapter found"))
}

/// Scan for `duration` and return every peripheral advertising the HUDLink service.
pub async fn scan(adapter: &Adapter, duration: Duration) -> Result<Vec<Found>> {
    if let Ok(CentralState::PoweredOff) = adapter.adapter_state().await {
        bail!("Bluetooth is off (on Linux: `rfkill unblock bluetooth` and power on the adapter)");
    }
    adapter
        .start_scan(ScanFilter { services: vec![SERVICE_UUID] })
        .await
        .context("starting BLE scan (is Bluetooth on?)")?;
    sleep(duration).await;
    adapter.stop_scan().await.ok();
    let mut found = Vec::new();
    for p in adapter.peripherals().await? {
        let Some(props) = p.properties().await? else { continue };
        // Some backends ignore the scan filter, so check the advertised service or the name.
        let name = props.local_name.clone().unwrap_or_default();
        if props.services.contains(&SERVICE_UUID) || name == "HUDLink" {
            found.push(Found { id: p.id().to_string(), name, rssi: props.rssi, peripheral: p });
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.rssi.unwrap_or(i16::MIN)));
    Ok(found)
}

/// A connected display.
pub struct Device {
    p: Peripheral,
    telemetry: Characteristic,
    config: Characteristic,
    info: Option<Characteristic>,
}

impl Device {
    pub async fn connect(found: &Found) -> Result<Self> {
        let p = found.peripheral.clone();
        timeout(Duration::from_secs(10), p.connect()).await.context("connect timed out")??;
        timeout(Duration::from_secs(10), p.discover_services()).await.context("service discovery timed out")??;
        let chars = p.characteristics();
        let find = |u| chars.iter().find(|c| c.uuid == u).cloned();
        let dev = Self {
            telemetry: find(TELEMETRY_UUID).ok_or_else(|| anyhow!("telemetry characteristic missing"))?,
            config: find(CONFIG_UUID).ok_or_else(|| anyhow!("config characteristic missing"))?,
            info: find(INFO_UUID),
            p,
        };
        log::info!("connected to {} (mtu {})", found.id, dev.p.mtu());
        Ok(dev)
    }

    /// Largest single write the link allows right now (ATT MTU minus 3-byte header).
    fn max_write(&self) -> usize {
        (self.p.mtu() as usize).saturating_sub(3).max(20)
    }

    pub async fn info(&self) -> Result<String> {
        let c = self.info.as_ref().ok_or_else(|| anyhow!("info characteristic missing"))?;
        Ok(String::from_utf8_lossy(&self.p.read(c).await?).into_owned())
    }

    pub async fn send_layout(&self, configs: &[SlotConfig]) -> Result<()> {
        for c in configs {
            let bytes = c.encode()?;
            if bytes.len() > self.max_write() {
                log::warn!(
                    "slot {} config is {} bytes but MTU allows {}; the device may drop it",
                    c.slot,
                    bytes.len(),
                    self.max_write()
                );
            }
            self.p.write(&self.config, &bytes, WriteType::WithResponse).await?;
        }
        Ok(())
    }

    /// Sends one frame. If the MTU is small (23 by default), the frame is split into chunks.
    /// Every entry carries its own slot index, so the device just applies each chunk.
    pub async fn send_telemetry(&self, t: &Telemetry) -> Result<()> {
        let per_chunk = ((self.max_write() - 4) / 5).max(1);
        for chunk in t.entries.chunks(per_chunk) {
            let part = Telemetry { seq: t.seq, entries: chunk.to_vec() };
            self.p.write(&self.telemetry, &part.encode()?, WriteType::WithoutResponse).await?;
        }
        Ok(())
    }

    pub async fn is_connected(&self) -> bool {
        self.p.is_connected().await.unwrap_or(false)
    }

    pub async fn disconnect(&self) {
        self.p.disconnect().await.ok();
    }
}

// ---------- background runner ----------

#[derive(Clone, Debug, PartialEq)]
pub enum LinkStatus {
    Idle,
    NoAdapter(String),
    Scanning,
    Connecting {
        id: String,
        name: String,
    },
    Connected {
        id: String,
        name: String,
        info: String,
    },
    /// Waiting to retry after a failure.
    Retrying {
        reason: String,
        in_secs: u64,
    },
}

/// Controls for the background link task. Dropping it stops the task.
pub struct LinkHandle {
    /// Device to use (`Found::id`). `None` = first HUDLink found. Changing it reconnects.
    pub target: watch::Sender<Option<String>>,
    /// Full layout. Re-sent on every connect and whenever it changes.
    pub layout: watch::Sender<Vec<SlotConfig>>,
    /// Latest frame. Each new value is written to the device once.
    pub frames: watch::Sender<Option<Telemetry>>,
    /// `false` pauses the link (disconnects) without dropping the handle.
    pub enabled: watch::Sender<bool>,
    pub status: watch::Receiver<LinkStatus>,
}

pub fn spawn(rt: &tokio::runtime::Handle, target: Option<String>, layout: Vec<SlotConfig>) -> LinkHandle {
    let (target_tx, target_rx) = watch::channel(target);
    let (layout_tx, layout_rx) = watch::channel(layout);
    let (frames_tx, frames_rx) = watch::channel(None);
    let (enabled_tx, enabled_rx) = watch::channel(true);
    let (status_tx, status_rx) = watch::channel(LinkStatus::Idle);
    rt.spawn(run(target_rx, layout_rx, frames_rx, enabled_rx, status_tx));
    LinkHandle { target: target_tx, layout: layout_tx, frames: frames_tx, enabled: enabled_tx, status: status_rx }
}

async fn run(
    mut target: watch::Receiver<Option<String>>,
    mut layout: watch::Receiver<Vec<SlotConfig>>,
    mut frames: watch::Receiver<Option<Telemetry>>,
    mut enabled: watch::Receiver<bool>,
    status: watch::Sender<LinkStatus>,
) {
    let mut backoff = 1u64;
    loop {
        if status.is_closed() {
            return; // handle dropped
        }
        if !*enabled.borrow_and_update() {
            status.send_replace(LinkStatus::Idle);
            if enabled.changed().await.is_err() {
                return;
            }
            continue;
        }
        let adapter = match adapter().await {
            Ok(a) => a,
            Err(e) => {
                status.send_replace(LinkStatus::NoAdapter(format!("{e:#}")));
                sleep(Duration::from_secs(5)).await;
                continue;
            }
        };
        let reason = session(&adapter, &mut target, &mut layout, &mut frames, &mut enabled, &status).await;
        match reason {
            Ok(()) => backoff = 1, // deliberate reconnect (target/enabled changed)
            Err(e) => {
                log::warn!("link: {e:#}");
                status.send_replace(LinkStatus::Retrying { reason: format!("{e:#}"), in_secs: backoff });
                tokio::select! {
                    _ = sleep(Duration::from_secs(backoff)) => {}
                    _ = target.changed() => {}
                    _ = enabled.changed() => {}
                }
                backoff = (backoff * 2).min(30);
            }
        }
    }
}

/// One scan → connect → stream cycle. `Ok` = asked to reconnect, `Err` = link failure.
async fn session(
    adapter: &Adapter,
    target: &mut watch::Receiver<Option<String>>,
    layout: &mut watch::Receiver<Vec<SlotConfig>>,
    frames: &mut watch::Receiver<Option<Telemetry>>,
    enabled: &mut watch::Receiver<bool>,
    status: &watch::Sender<LinkStatus>,
) -> Result<()> {
    status.send_replace(LinkStatus::Scanning);
    let want = target.borrow_and_update().clone();
    let found = scan(adapter, Duration::from_secs(4)).await?;
    let pick = match &want {
        Some(id) => found.into_iter().find(|f| &f.id == id),
        None => found.into_iter().next(),
    }
    .ok_or_else(|| anyhow!("display not found{}", want.as_deref().map(|w| format!(" ({w})")).unwrap_or_default()))?;

    status.send_replace(LinkStatus::Connecting { id: pick.id.clone(), name: pick.name.clone() });
    let dev = Device::connect(&pick).await?;
    let result = stream(&dev, &pick, target, layout, frames, enabled, status).await;
    dev.disconnect().await;
    result
}

async fn stream(
    dev: &Device,
    pick: &Found,
    target: &mut watch::Receiver<Option<String>>,
    layout: &mut watch::Receiver<Vec<SlotConfig>>,
    frames: &mut watch::Receiver<Option<Telemetry>>,
    enabled: &mut watch::Receiver<bool>,
    status: &watch::Sender<LinkStatus>,
) -> Result<()> {
    let info = dev.info().await.unwrap_or_default();
    let cfg = layout.borrow_and_update().clone();
    dev.send_layout(&cfg).await?;
    status.send_replace(LinkStatus::Connected { id: pick.id.clone(), name: pick.name.clone(), info });

    let mut health = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            r = frames.changed() => {
                r.map_err(|_| anyhow!("frame sender dropped"))?;
                let frame = frames.borrow_and_update().clone();
                if let Some(t) = frame {
                    timeout(Duration::from_secs(3), dev.send_telemetry(&t)).await.context("write timed out")??;
                }
            }
            r = layout.changed() => {
                r.map_err(|_| anyhow!("layout sender dropped"))?;
                let cfg = layout.borrow_and_update().clone();
                dev.send_layout(&cfg).await?;
            }
            _ = target.changed() => return Ok(()),
            _ = enabled.changed() => return Ok(()),
            _ = health.tick() => {
                if !dev.is_connected().await {
                    return Err(anyhow!("display disconnected"));
                }
            }
        }
    }
}
