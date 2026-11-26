//! Slot layout: which metric goes in which display slot, with label, scale and thresholds.

use crate::{Role, Snapshot};
use hudlink_protocol::{SlotConfig, Telemetry, SLOT_COUNT};
use serde::{Deserialize, Serialize};

/// What feeds one slot. Bound either to an explicit metric id or to a role. A role
/// resolves to whichever source currently provides it, so the same layout works on
/// Windows (Afterburner) and on Linux (NVML/hwmon).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotBinding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    pub label: String,
    pub unit: String,
    #[serde(default)]
    pub decimals: u8,
    pub min: f32,
    pub max: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crit: Option<f32>,
}

impl SlotBinding {
    #[allow(clippy::too_many_arguments)] // private table constructor for Layout::default
    fn role(
        role: Role,
        label: &str,
        unit: &str,
        decimals: u8,
        min: f32,
        max: f32,
        warn: Option<f32>,
        crit: Option<f32>,
    ) -> Self {
        Self { metric: None, role: Some(role), label: label.into(), unit: unit.into(), decimals, min, max, warn, crit }
    }

    pub fn resolve(&self, snap: &Snapshot) -> f32 {
        let m = match (&self.metric, self.role) {
            (Some(id), _) => snap.get(id),
            (None, Some(r)) => snap.by_role(r),
            (None, None) => None,
        };
        m.map(|m| m.value).unwrap_or(f32::NAN)
    }
}

/// Ten slots. `None` = hidden. Index = slot number (see docs/protocol.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub slots: Vec<Option<SlotBinding>>,
}

impl Default for Layout {
    /// The gaming dashboard: FPS hero, then GPU row and CPU row.
    fn default() -> Self {
        use Role::*;
        let s = SlotBinding::role;
        Self {
            slots: vec![
                Some(s(Fps, "FPS", "", 0, 0.0, 165.0, Some(60.0), Some(30.0))),
                Some(s(Fps1Low, "1% low", "", 0, 0.0, 165.0, Some(50.0), Some(25.0))),
                Some(s(GpuTemp, "GPU", "C", 0, 30.0, 95.0, Some(78.0), Some(86.0))),
                Some(s(GpuPower, "GPU", "W", 0, 0.0, 350.0, None, None)),
                Some(s(GpuLoad, "GPU", "%", 0, 0.0, 100.0, None, None)),
                Some(s(VramUsed, "VRAM", "MB", 0, 0.0, 12288.0, None, None)),
                Some(s(CpuTemp, "CPU", "C", 0, 30.0, 95.0, Some(80.0), Some(90.0))),
                Some(s(CpuPower, "CPU", "W", 0, 0.0, 200.0, None, None)),
                Some(s(CpuLoad, "CPU", "%", 0, 0.0, 100.0, Some(90.0), Some(98.0))),
                Some(s(RamUsed, "RAM", "GB", 1, 0.0, 32.0, None, None)),
            ],
        }
    }
}

impl Layout {
    /// Slot config messages to send after connecting. Covers every slot, so stale config
    /// left on the device from a previous session gets overwritten.
    pub fn slot_configs(&self) -> Vec<SlotConfig> {
        (0..SLOT_COUNT)
            .map(|i| match self.slots.get(i as usize).and_then(|s| s.as_ref()) {
                Some(b) => SlotConfig {
                    slot: i,
                    decimals: b.decimals,
                    min: b.min,
                    max: b.max,
                    warn: b.warn.unwrap_or(f32::NAN),
                    crit: b.crit.unwrap_or(f32::NAN),
                    label: b.label.clone(),
                    unit: b.unit.clone(),
                },
                None => SlotConfig::hidden(i),
            })
            .collect()
    }

    pub fn telemetry(&self, seq: u8, snap: &Snapshot) -> Telemetry {
        let entries = self
            .slots
            .iter()
            .take(SLOT_COUNT as usize)
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|b| (i as u8, b.resolve(snap))))
            .collect();
        Telemetry { seq, entries }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Metric;

    #[test]
    fn default_layout_resolves_roles_and_ids() {
        let snap = Snapshot {
            metrics: vec![
                Metric::new("ab:0:Framerate", "Framerate", "FPS", 120.0).role(Role::Fps),
                Metric::new("x:gpu", "GPU temp", "C", 66.0).role(Role::GpuTemp),
                Metric::new("y:gpu", "GPU temp", "C", 10.0).role(Role::GpuTemp), // lower priority
            ],
            status: vec![],
        };
        let mut layout = Layout::default();
        let t = layout.telemetry(3, &snap);
        assert_eq!(t.entries.len(), 10);
        assert_eq!(t.entries[0], (0, 120.0));
        assert_eq!(t.entries[2], (2, 66.0));
        assert!(t.entries[3].1.is_nan());

        layout.slots[3] = Some(SlotBinding { metric: Some("y:gpu".into()), ..layout.slots[2].clone().unwrap() });
        layout.slots[9] = None;
        let t = layout.telemetry(4, &snap);
        assert_eq!(t.entries[3], (3, 10.0));
        assert_eq!(t.entries.len(), 9);
        assert_eq!(layout.slot_configs()[9].label, "");
        for c in layout.slot_configs() {
            c.encode().unwrap();
        }
    }

    #[test]
    fn role_skips_sources_without_a_reading() {
        let snap = Snapshot {
            metrics: vec![
                Metric::new("nvml:0:power", "GPU power", "W", f32::NAN).role(Role::GpuPower),
                Metric::new("ab:power", "GPU power", "W", 140.0).role(Role::GpuPower),
                Metric::new("nvml:0:temp", "GPU temp", "C", f32::NAN).role(Role::GpuTemp),
            ],
            status: vec![],
        };
        assert_eq!(snap.by_role(Role::GpuPower).unwrap().id, "ab:power");
        // Only unreadable sources: still resolves (to NaN) so the UI can show the sensor exists.
        assert_eq!(snap.by_role(Role::GpuTemp).unwrap().id, "nvml:0:temp");
        assert!(snap.by_role(Role::Fps).is_none());
    }

    #[test]
    fn layout_roundtrips_through_toml() {
        let l = Layout::default();
        let text = toml::to_string(&l).unwrap();
        assert!(text.contains("role = \"GpuTemp\""));
        assert_eq!(toml::from_str::<Layout>(&text).unwrap(), l);
    }
}
