<div align="center">

<img src="packaging/icons/hudlink.svg" width="96" alt="HUDLink icon">

# HUDLink

**A desk-side gaming stats display: FPS, GPU and CPU temperature, power and load on a small
screen next to your monitor, streamed from your PC over Bluetooth.**

[![Release](https://img.shields.io/github/v/release/cliffkoome/hudlink)](https://github.com/cliffkoome/hudlink/releases/latest)
[![CI](https://github.com/cliffkoome/hudlink/actions/workflows/ci.yml/badge.svg)](https://github.com/cliffkoome/hudlink/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey)

<img src="docs/images/demo.gif" width="520" alt="HUDLink display showing live FPS, GPU and CPU stats while playing Counter-Strike 2">

</div>

## What is it?

HUDLink keeps your performance numbers off your game screen. An ESP32 board drives a 2.4" TFT
display, and a desktop app on your PC reads the sensors and sends the values to it over Bluetooth
Low Energy several times a second. No USB cable to the PC, no overlay in your game.

- **Native sensor reading.** No MSI Afterburner, RivaTuner or HWiNFO needed. On Windows, FPS
  comes from Intel PresentMon, which reads Windows' own frame events without injecting anything
  into the game, and CPU sensors from the signed PawnIO driver.
- **Works across vendors.** NVIDIA, AMD and Intel GPUs; Intel and AMD CPUs.
- **Windows, Linux and macOS** desktop app, plus a headless CLI (`hudctl`).
- **Configurable.** Choose which metric goes in each of the 10 slots, with warning and critical
  colour thresholds, from a live preview in the app.
- **Cheap hardware.** Roughly US$10 of parts and 15 jumper wires. No soldering.

## Contents

- [Hardware](#hardware)
- [Installation](#installation)
- [Usage](#usage)
- [Troubleshooting](#troubleshooting)
- [Building from source](#building-from-source)
- [How it works](#how-it-works)
- [Contributing](#contributing)
- [License](#license)

## Hardware

| Part | Notes |
|---|---|
| **Wemos/Lolin D32** (ESP32) | Any ESP32 dev board works if you adjust the pins |
| **2.4" TFT "Uno shield"**, 240×320, 8-bit parallel | ILI9341 or ST7789 controller (the common red mcufriend-style board) |
| 15 female-female jumper wires | |
| Micro-USB cable and a 5 V supply | Any phone charger or a spare USB port |
| A PC with Bluetooth 4.0 or newer | Most laptops; a US$10 USB dongle for desktops |

Wire the shield to the D32 as shown below. Full pin table, power notes and bring-up steps are in
**[docs/wiring.md](docs/wiring.md)**; the KiCad source is in [`hardware/`](hardware/).

<p align="center">
  <a href="docs/images/wiring.png"><img src="docs/images/wiring.png" width="720" alt="Wiring diagram: Lolin D32 to the 2.4 inch TFT shield"></a>
</p>

> [!WARNING]
> Don't connect the shield's **3V3** pin. Power the shield from the D32's **5V (VUSB)** pin only,
> or the screen browns out when Bluetooth starts.

## Installation

Everything is on the **[Releases page](https://github.com/cliffkoome/hudlink/releases/latest)**:

| Download | For |
|---|---|
| `hudlink-firmware-lolin_d32.bin` | The display board (flash once, from any OS) |
| `hudlink-<version>-windows-x86_64-setup.exe` | Windows 10/11 installer (recommended) |
| `hudlink-<version>-windows-x86_64-portable.zip` | Windows, no install |
| `hudlink-<version>-linux-x86_64.tar.gz` | Linux x86_64 |
| `hudlink-<version>-macos-arm64.tar.gz` | macOS on Apple Silicon |

Each download includes a `README.txt` with the instructions for that OS.

### 1. Flash the display

No tools to install, just Chrome or Edge:

1. Plug the D32 into your PC with USB (directly, not through a hub).
2. Open the [ESP web flasher](https://espressif.github.io/esptool-js/), click **Connect** and
   pick the serial port (`CH340` / `USB Serial`). Windows may need the
   [CH340 driver](https://www.wch-ic.com/downloads/CH341SER_EXE.html).
3. Add `hudlink-firmware-lolin_d32.bin` at address **`0x0`** and click **Program**.
4. Press the board's **RST** button. The screen shows *Waiting for PC over Bluetooth...*

### 2. Install the desktop app

<details open>
<summary><b>Windows 10/11</b></summary>

1. Run `hudlink-<version>-windows-x86_64-setup.exe`. If SmartScreen warns that the app is
   unrecognised (the build isn't code-signed), click **More info → Run anyway**.
2. Follow the installer. It installs to `C:\Program Files\HUDLink`, adds a Start menu entry,
   installs the PawnIO sensor driver, and (optionally) starts HUDLink when you sign in.
3. Launch **HUDLink** from the Start menu and accept the UAC prompt. FPS and CPU temperature
   need administrator rights, as with Afterburner.

Uninstall from *Settings → Apps*. Prefer no installer? Extract the portable zip to a folder and
run `hudlink.exe` from there. More detail: [docs/windows.md](docs/windows.md).
</details>

<details>
<summary><b>Linux (x86_64)</b></summary>

```sh
tar xzf hudlink-<version>-linux-x86_64.tar.gz
cd hudlink-<version>-linux-x86_64
./install.sh            # installs to ~/.local; ./install.sh --uninstall removes it
```

HUDLink then appears in your app menu. Needs BlueZ (the `bluetooth` service) and a
Vulkan-capable GPU driver. FPS (via MangoHud) and CPU power need a little setup:
[docs/linux.md](docs/linux.md).
</details>

<details>
<summary><b>macOS (Apple Silicon)</b></summary>

```sh
tar xzf hudlink-<version>-macos-arm64.tar.gz
cd hudlink-<version>-macos-arm64
xattr -d com.apple.quarantine hudlink hudctl   # unsigned build
sudo install -m755 hudlink hudctl /usr/local/bin/
hudlink
```

Allow Bluetooth access when asked. On macOS, HUDLink currently reads CPU load and RAM only.
</details>

### 3. Check it works

Start HUDLink. Within about 10 seconds the dot in the app's header turns green
(*Connected: HUDLink*), and the display switches to the dashboard with a green **LIVE** dot.

## Usage

The app shows a live 1:1 preview of the display.

- **Change a slot:** click it in the preview, then click any metric in the list on the right.
- **Thresholds:** set warn and critical values per slot (green → amber → red), scale and decimals.
- **Several displays:** pin a specific board under *Display*, or leave it on *Any HUDLink*.
- **Send rate:** 1–8 updates per second.

Settings are saved to `%APPDATA%\hudlink\config.toml` on Windows and `~/.config/hudlink/config.toml`
on Linux and macOS (or next to `hudlink.exe` in the portable version).

`hudctl`, the command-line tool, is included in every download:

```sh
hudctl scan       # can the PC see the display?
hudctl sources    # which sensors does this PC expose, and why any are missing
hudctl fake       # animate the display with synthetic data
hudctl run        # stream without the window (headless)
```

## Troubleshooting

| Problem | Fix |
|---|---|
| App never connects | Run `hudctl scan`. Only one program can connect at a time, so close `hudctl` before the app. Make sure Bluetooth is on. |
| A slot shows `--` | That sensor isn't available. `hudctl sources` (as administrator on Windows) says why. |
| No FPS on Windows | Accept the UAC prompt: PresentMon needs administrator rights. |
| No CPU temperature on Windows | The PawnIO driver isn't installed. Reinstall, or run the app once as administrator. |
| No FPS on Linux | Launch the game with MangoHud and logging on: [docs/linux.md](docs/linux.md#fps-mangohud). |
| White or striped screen once Bluetooth starts | The shield's 3V3 pin is connected. Disconnect it and power from 5V: [docs/wiring.md](docs/wiring.md). |
| Garbled or wrong colours | See *Bring-up* in [docs/wiring.md](docs/wiring.md#bring-up). |

Still stuck? [Open an issue](https://github.com/cliffkoome/hudlink/issues/new/choose) and include
the output of `hudctl sources`.

## Building from source

Requires [Rust](https://rustup.rs) (stable) and [PlatformIO](https://platformio.org/install/cli).

```sh
# Firmware
cd firmware
pio run -e idprobe -t upload && pio device monitor   # identify the LCD controller
pio run -e fake -t upload                            # dashboard with synthetic data
pio run -e lolin_d32 -t upload                       # real Bluetooth firmware

# Desktop
cd desktop
cargo run --release -p hudlink                       # the app
cargo run --release -p hudctl -- sources             # the CLI
cargo test --workspace
```

Linux builds need `libdbus-1-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev`
(Debian/Ubuntu names; Arch and Manjaro ship them already).

### Repository layout

| Path | Contents |
|---|---|
| `firmware/` | PlatformIO project: Arduino-ESP32, LovyanGFX, NimBLE-Arduino |
| `desktop/app` | Desktop app (Rust, [GPUI](https://www.gpui.rs)) |
| `desktop/crates/hudctl` | Command-line tool |
| `desktop/crates/sources` | Sensor readers for each OS, and the slot layout |
| `desktop/crates/link` | Bluetooth LE client: scan, connect, reconnect |
| `desktop/crates/protocol` | Wire format shared with the firmware |
| `hardware/` | KiCad wiring schematic and PDF |
| `packaging/` | Icons, Windows installer script, per-OS `README.txt` |
| `docs/` | [Wiring](docs/wiring.md), [Windows](docs/windows.md), [Linux](docs/linux.md), [protocol](docs/protocol.md), [detailed install](docs/install.md) |

## How it works

```
 PC                                                  Lolin D32 + 2.4" TFT
┌──────────────────────────────────────┐   BLE    ┌──────────────────────────┐
│ sources ── Win: PresentMon, D3DKMT,  │  GATT    │ NimBLE ─► inbox queue    │
│            PDH, NVML, ADL, PawnIO    │ ───────► │            │             │
│            Linux: NVML/hwmon/RAPL,   │ 4 Hz     │  hudproto decoder        │
│            MangoHud; sysinfo (all)   │          │            │             │
│ layout  ── roles/ids → 10 slots      │ ~54 B    │            │             │
│ link    ── btleplug, auto-reconnect  │          │  LovyanGFX sprites,      │
│ app     ── GPUI window  |  hudctl CLI│          │  redraw only what changed│
└──────────────────────────────────────┘          └──────────────────────────┘
```

| Metric | Windows | Linux |
|---|---|---|
| FPS, 1% low, frame time | PresentMon (ETW, no injection) | MangoHud live log |
| GPU temperature, load, VRAM | D3DKMT + PDH (any vendor) | NVML, `amdgpu` hwmon |
| GPU power (W) | NVML (NVIDIA), ADL (AMD) | NVML, `amdgpu` hwmon |
| CPU temperature, power | PawnIO driver (Intel MSR, AMD SMN/RAPL) | hwmon, RAPL |
| CPU load, RAM | sysinfo | sysinfo |

Design choices:

- **Bluetooth LE rather than serial Bluetooth**, because it's the only Bluetooth transport that
  works on Windows, Linux *and* macOS.
- **The PC sends labels, units and thresholds once on connect, then only values** (5 bytes per
  slot). The firmware doesn't know what "GPU temp" means, so new metrics need no firmware update.
- **Golden test vectors** in [docs/protocol.md](docs/protocol.md) are checked by both the Rust
  tests and the firmware's native tests, so the two sides can't drift apart.
- **No full-screen framebuffer** (the D32 has no PSRAM). Each tile renders into a small sprite
  and is redrawn only when its value, colour or staleness changes.

### Known limitations

- No tray icon yet: closing the window quits. Use `hudctl run` to stream in the background.
- Linux FPS needs games launched under MangoHud.
- Intel GPUs report power only as a percentage on Windows.
- Slot labels can only be renamed in `config.toml`.

## Contributing

Bug reports, sensor support for more hardware and pull requests are welcome. See
[CONTRIBUTING.md](CONTRIBUTING.md). Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE). Windows builds bundle third-party components under their own licences
(PresentMon: MIT; PawnIO modules: LGPL-2.1); see
[packaging/windows/THIRD-PARTY.txt](packaging/windows/THIRD-PARTY.txt).
