# HUDLink BLE protocol — v1

The PC (central) writes to the display (peripheral). The display never notifies; it only
reads what it is sent. All multi-byte numbers are **little-endian**.

## GATT

| Item | UUID | Properties |
|---|---|---|
| Service | `b44e0001-3383-4e2a-9b90-f99763f00ce9` | advertised, device name `HUDLink` |
| `telemetry` | `b44e0002-3383-4e2a-9b90-f99763f00ce9` | write without response |
| `config` | `b44e0003-3383-4e2a-9b90-f99763f00ce9` | write (with response) |
| `info` | `b44e0004-3383-4e2a-9b90-f99763f00ce9` | read, ASCII e.g. `hudlink fw=0.1.0 proto=1` |

The client should request an MTU ≥ 100. Every message fits in a single write at that size.

## Slots

The display has a fixed layout of **10 slots**:

| Slot | Position |
|---|---|
| 0 | Hero value (big, top-left). The sparkline always plots slot 0. |
| 1 | Hero sub-value (small line under the hero, e.g. "1% low") |
| 2–5 | Tile row 1, left → right |
| 6–9 | Tile row 2, left → right |

A slot that has never been configured, or whose label is empty, is hidden.

## Common header

Every message starts with:

| Offset | Type | Meaning |
|---|---|---|
| 0 | u8 | protocol version, `1` |
| 1 | u8 | message type |

A receiver ignores any message whose version or type it doesn't know.

## `0x01` Telemetry (→ `telemetry`)

| Offset | Type | Meaning |
|---|---|---|
| 2 | u8 | sequence number, wraps 255 → 0 |
| 3 | u8 | `n`, number of entries (≤ 10) |
| 4 + 5·i | u8 | slot index |
| 5 + 5·i | f32 | value. `NaN` = unavailable (shown as `--`) |

Size: `4 + 5n` bytes, 54 bytes max. Sent at 1–10 Hz (default 4 Hz).
If no telemetry arrives for 5 s, the display marks every value as stale.

## `0x02` Slot config (→ `config`)

Each slot is configured with one message. The client sends one per slot right after connecting, and again whenever the layout changes.

| Offset | Type | Meaning |
|---|---|---|
| 2 | u8 | slot index |
| 3 | u8 | decimals to show (0–2) |
| 4 | f32 | `min`: scale bottom (sparkline / bar) |
| 8 | f32 | `max`: scale top |
| 12 | f32 | `warn` threshold, `NaN` = none |
| 16 | f32 | `crit` threshold, `NaN` = none |
| 20 | u8 | label length `L` (0–12). `0` hides the slot |
| 21 | L bytes | label, UTF-8 (the display renders ASCII) |
| 21+L | u8 | unit length `U` (0–6) |
| 22+L | U bytes | unit, UTF-8 |

**Threshold direction:** if `warn <= crit`, higher is worse (temps, watts). If `warn > crit`,
lower is worse (FPS). The colour is green below warn, amber at warn and red at crit.

## Golden vectors

These are shared by `desktop/crates/protocol` tests and `firmware/test/test_proto`.

Telemetry, seq 7, slot 0 = 144.0, slot 2 = NaN:
```
01 01 07 02  00 00 00 10 43  02 00 00 C0 7F
```

Slot config, slot 2, 0 decimals, min 0, max 100, warn 80, crit 90, label "GPU", unit "C":
```
01 02 02 00  00 00 00 00  00 00 C8 42  00 00 A0 42  00 00 B4 42  03 47 50 55  01 43
```
