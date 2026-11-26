# HUDLink

A desk-side gaming stats display. An ESP32 with a 2.4" TFT shows FPS, GPU and CPU temperature,
wattage, load and memory. A desktop app streams the numbers to it over Bluetooth LE. On Windows it
reads native sources on each OS: no MSI Afterburner needed.

```
 PC                                                  Lolin D32 + 2.4" TFT
┌──────────────────────────────────────┐   BLE    ┌──────────────────────────┐
│ sources ── Win: PresentMon, D3DKMT,  │  GATT    │ NimBLE ─► inbox queue    │
│            PDH, NVML, PawnIO         │ ───────► │            │             │
│            Linux: NVML/hwmon/RAPL,   │ 4 Hz     │  hudproto decoder        │
│            MangoHud; sysinfo (all)   │          │            │             │
│ layout  ── roles/ids → 10 slots      │ ~54 B    │            │             │
│ link    ── btleplug, auto-reconnect  │          │  LovyanGFX sprites,      │
│ app     ── GPUI window  |  hudctl CLI│          │  redraw only what changed│
└──────────────────────────────────────┘          └──────────────────────────┘
```

## Install

Prebuilt downloads for **Windows, Linux and macOS**, plus a firmware image you can flash from the
browser, are on the [Releases page](https://github.com/cliffkoome/hudlink/releases/latest).
Step-by-step instructions are in **[docs/install.md](docs/install.md)**.

## Repo

| Path | What |
|---|---|
| `firmware/` | PlatformIO project (Arduino-ESP32, LovyanGFX, NimBLE-Arduino) |
| `desktop/crates/protocol` | Wire format, the Rust side of [`docs/protocol.md`](docs/protocol.md) |
| `desktop/crates/sources` | Metric sources plus the slot `Layout` |
| `desktop/crates/link` | BLE client: scan, connect, chunking by MTU, reconnect with backoff |
| `desktop/crates/hudctl` | CLI: `scan`, `sources`, `fake`, `run` (headless) |
| `desktop/app` | GPUI desktop app |
| `docs/` | [install](docs/install.md), [wiring](docs/wiring.md), [protocol](docs/protocol.md), [Linux notes](docs/linux.md) |
| `packaging/` | Linux `.desktop` entry, used by the release workflow |

## Quick start (from source)

**1. Hardware.** Wire the shield as in [docs/wiring.md](docs/wiring.md), then:

```sh
cd firmware
pio run -e idprobe -t upload && pio device monitor   # identify the LCD controller
pio run -e fake -t upload                            # dashboard with synthetic data
pio run -e lolin_d32 -t upload                       # real BLE firmware
```

**2. PC.**

```sh
cd desktop
cargo run --release -p hudctl -- scan        # is the display visible?
cargo run --release -p hudctl -- fake        # animate it with synthetic data
cargo run --release -p hudctl -- sources     # what sensors does this PC expose?
cargo run --release -p hudlink               # the app
```

Linux builds need `libdbus-1-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev`
(Debian names; Arch/Manjaro already ships them).

## Where the numbers come from

| | Windows | Linux |
|---|---|---|
| FPS / 1% low / frame time | bundled PresentMon (ETW, no injection) | MangoHud live log |
| GPU temp / load / VRAM | D3DKMT + PDH (any vendor), NVML on NVIDIA | NVML, `amdgpu` hwmon |
| GPU watts | NVML (NVIDIA), % of limit on others | NVML, `amdgpu` `power1_average` |
| CPU temp / watts | PawnIO signed driver (Intel MSR, AMD SMN/RAPL) | hwmon `k10temp`/`coretemp`, RAPL |
| CPU load / RAM | sysinfo | sysinfo |

Windows needs admin for FPS and CPU sensors, as Afterburner does. See [docs/windows.md](docs/windows.md)
for why, and for how HUDLink avoids Afterburner's `RTCore64.sys` driver and RivaTuner's DLL
injection. If Afterburner happens to be running, its sensors show up as an extra, optional source.
Linux setup is in [docs/linux.md](docs/linux.md).

## The app

- **Preview.** A 1:1 copy of the device screen with live values. Click a slot to select it.
- **Metrics.** Every metric from every source. Click one to put it in the selected slot.
- **Slot editor.** Warn/crit thresholds (green → amber → red), scale max, decimals, hide, reset.
- **Display.** Scan for and pin a specific board, or use "Any HUDLink". Send rate 1–8 Hz.

The default layout is bound to *roles* (GPU temp, CPU power, …) rather than to specific sensors,
so the same config works on Windows and Linux whichever sensors exist. Settings live in
`~/.config/hudlink/config.toml` (`%APPDATA%\hudlink\config.toml` on Windows). Edit that file
for custom labels.

## Design notes

- **BLE, not classic Bluetooth serial.** It's the only Bluetooth transport that works on Windows, Linux *and* macOS.
- **Fixed 10-slot layout on the device.** The PC sends labels, units and thresholds once on connect, then
  values only (5 bytes per slot). The firmware has no idea what "GPU temp" is.
- **Telemetry is chunked by MTU.** Every entry carries its slot number, so a frame can be split
  across writes when the link negotiates the 23-byte default MTU.
- **Golden vectors** in `docs/protocol.md` are checked by both the Rust tests and the firmware's
  native Unity tests, so the two decoders can't drift apart.
- **No PSRAM on the D32**, so there's no full-screen framebuffer. Each tile renders into a small sprite and
  is pushed only when its text, colour level or staleness changes.

## Known gaps

- No tray icon yet: closing the window quits. Run `hudctl run` for headless streaming.
- Linux FPS needs games launched under MangoHud with logging on.
- Windows native readers are cross-compiled and unit-tested, but haven't run on real hardware yet.
- Labels can only be edited in `config.toml`. The app has no text inputs.
- Uses official `gpui` 0.2.2 from crates.io. `desktop/vendor/xattr` patches one of its
  transitive dependencies for current `libc`. Remove it when gpui publishes an update.
