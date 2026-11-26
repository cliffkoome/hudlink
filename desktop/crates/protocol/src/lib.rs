//! HUDLink BLE wire format, protocol v1. The normative spec is `docs/protocol.md`.

use uuid::Uuid;

pub const VERSION: u8 = 1;
pub const SLOT_COUNT: u8 = 10;
pub const MAX_LABEL: usize = 12;
pub const MAX_UNIT: usize = 6;

pub const SERVICE_UUID: Uuid = Uuid::from_u128(0xb44e0001_3383_4e2a_9b90_f99763f00ce9);
pub const TELEMETRY_UUID: Uuid = Uuid::from_u128(0xb44e0002_3383_4e2a_9b90_f99763f00ce9);
pub const CONFIG_UUID: Uuid = Uuid::from_u128(0xb44e0003_3383_4e2a_9b90_f99763f00ce9);
pub const INFO_UUID: Uuid = Uuid::from_u128(0xb44e0004_3383_4e2a_9b90_f99763f00ce9);

const MSG_TELEMETRY: u8 = 0x01;
const MSG_SLOT_CONFIG: u8 = 0x02;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum Error {
    #[error("slot {0} out of range (0..{SLOT_COUNT})")]
    BadSlot(u8),
    #[error("too many entries: {0} (max {SLOT_COUNT})")]
    TooMany(usize),
    #[error("message truncated")]
    Truncated,
    #[error("unsupported version {0}")]
    Version(u8),
    #[error("unknown message type {0:#04x}")]
    Type(u8),
}

/// One telemetry frame: `(slot, value)` pairs. `NaN` means "unavailable".
#[derive(Debug, Clone, PartialEq)]
pub struct Telemetry {
    pub seq: u8,
    pub entries: Vec<(u8, f32)>,
}

impl Telemetry {
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        if self.entries.len() > SLOT_COUNT as usize {
            return Err(Error::TooMany(self.entries.len()));
        }
        let mut out = Vec::with_capacity(4 + 5 * self.entries.len());
        out.extend_from_slice(&[VERSION, MSG_TELEMETRY, self.seq, self.entries.len() as u8]);
        for &(slot, value) in &self.entries {
            check_slot(slot)?;
            out.push(slot);
            // Canonical NaN so the bytes are stable across platforms.
            let v = if value.is_nan() { f32::NAN } else { value };
            out.extend_from_slice(&v.to_le_bytes());
        }
        Ok(out)
    }
}

/// Layout and colouring for one display slot.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotConfig {
    pub slot: u8,
    pub decimals: u8,
    pub min: f32,
    pub max: f32,
    /// `NaN` = no threshold. `warn > crit` means lower is worse (e.g. FPS).
    pub warn: f32,
    pub crit: f32,
    /// Empty label hides the slot.
    pub label: String,
    pub unit: String,
}

impl SlotConfig {
    pub fn hidden(slot: u8) -> Self {
        Self {
            slot,
            decimals: 0,
            min: 0.0,
            max: 100.0,
            warn: f32::NAN,
            crit: f32::NAN,
            label: String::new(),
            unit: String::new(),
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        check_slot(self.slot)?;
        let label = truncate_utf8(&self.label, MAX_LABEL);
        let unit = truncate_utf8(&self.unit, MAX_UNIT);
        let mut out = Vec::with_capacity(22 + label.len() + unit.len());
        out.extend_from_slice(&[VERSION, MSG_SLOT_CONFIG, self.slot, self.decimals.min(2)]);
        for v in [self.min, self.max, self.warn, self.crit] {
            let v = if v.is_nan() { f32::NAN } else { v };
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
        out.push(unit.len() as u8);
        out.extend_from_slice(unit.as_bytes());
        Ok(out)
    }
}

/// Decoded message. Used by tests and `hudctl` for loopback checks; the firmware
/// has its own C++ decoder built from the same spec.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Telemetry(Telemetry),
    SlotConfig(SlotConfig),
}

pub fn decode(buf: &[u8]) -> Result<Message, Error> {
    let mut r = Reader(buf);
    let ver = r.u8()?;
    if ver != VERSION {
        return Err(Error::Version(ver));
    }
    match r.u8()? {
        MSG_TELEMETRY => {
            let seq = r.u8()?;
            let n = r.u8()? as usize;
            if n > SLOT_COUNT as usize {
                return Err(Error::TooMany(n));
            }
            let mut entries = Vec::with_capacity(n);
            for _ in 0..n {
                let slot = r.u8()?;
                check_slot(slot)?;
                entries.push((slot, r.f32()?));
            }
            Ok(Message::Telemetry(Telemetry { seq, entries }))
        }
        MSG_SLOT_CONFIG => {
            let slot = r.u8()?;
            check_slot(slot)?;
            let decimals = r.u8()?;
            let (min, max, warn, crit) = (r.f32()?, r.f32()?, r.f32()?, r.f32()?);
            let label = r.str()?;
            let unit = r.str()?;
            Ok(Message::SlotConfig(SlotConfig { slot, decimals, min, max, warn, crit, label, unit }))
        }
        t => Err(Error::Type(t)),
    }
}

fn check_slot(slot: u8) -> Result<(), Error> {
    if slot < SLOT_COUNT {
        Ok(())
    } else {
        Err(Error::BadSlot(slot))
    }
}

fn truncate_utf8(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], Error> {
        if self.0.len() < n {
            return Err(Error::Truncated);
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    fn f32(&mut self) -> Result<f32, Error> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Result<String, Error> {
        let n = self.u8()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Golden vectors from docs/protocol.md, mirrored in firmware/test/test_proto.
    const GOLDEN_TELEMETRY: [u8; 14] =
        [0x01, 0x01, 0x07, 0x02, 0x00, 0x00, 0x00, 0x10, 0x43, 0x02, 0x00, 0x00, 0xC0, 0x7F];
    const GOLDEN_CONFIG: [u8; 26] = [
        0x01, 0x02, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC8, 0x42, 0x00, 0x00, 0xA0, 0x42, 0x00, 0x00,
        0xB4, 0x42, 0x03, 0x47, 0x50, 0x55, 0x01, 0x43,
    ];

    fn gpu_cfg() -> SlotConfig {
        SlotConfig {
            slot: 2,
            decimals: 0,
            min: 0.0,
            max: 100.0,
            warn: 80.0,
            crit: 90.0,
            label: "GPU".into(),
            unit: "C".into(),
        }
    }

    #[test]
    fn telemetry_matches_golden() {
        let t = Telemetry { seq: 7, entries: vec![(0, 144.0), (2, f32::NAN)] };
        assert_eq!(t.encode().unwrap(), GOLDEN_TELEMETRY);
    }

    #[test]
    fn config_matches_golden() {
        assert_eq!(gpu_cfg().encode().unwrap(), GOLDEN_CONFIG);
    }

    #[test]
    fn roundtrip() {
        match decode(&GOLDEN_TELEMETRY).unwrap() {
            Message::Telemetry(t) => {
                assert_eq!(t.seq, 7);
                assert_eq!(t.entries[0], (0, 144.0));
                assert!(t.entries[1].1.is_nan());
            }
            m => panic!("unexpected {m:?}"),
        }
        assert_eq!(decode(&GOLDEN_CONFIG).unwrap(), Message::SlotConfig(gpu_cfg()));
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(Telemetry { seq: 0, entries: vec![(10, 1.0)] }.encode(), Err(Error::BadSlot(10)));
        assert_eq!(decode(&GOLDEN_TELEMETRY[..10]), Err(Error::Truncated));
        assert_eq!(decode(&[2, 1]), Err(Error::Version(2)));
        assert_eq!(decode(&[1, 9]), Err(Error::Type(9)));
    }

    #[test]
    fn label_truncates_on_char_boundary() {
        let mut c = gpu_cfg();
        c.label = "ÅÅÅÅÅÅÅ".into(); // 14 bytes
        let enc = c.encode().unwrap();
        assert_eq!(enc[20], 12);
        assert!(enc.len() <= 22 + MAX_LABEL + MAX_UNIT);
    }
}
