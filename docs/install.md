# Installing HUDLink

Download everything from the [Releases page](https://github.com/cliffkoome/hudlink/releases/latest).
There are two parts: the **firmware** for the board, and the **desktop app** for each PC.

## 1. Flash the display (once, from any OS)

No tools needed, just Chrome or Edge:

1. Wire the board as in [wiring.md](wiring.md). **Don't connect the shield's 3V3 pin.**
2. Plug the Lolin D32 **directly** into the PC, not through a hub.
3. Open the [ESP web flasher](https://espressif.github.io/esptool-js/) and click **Connect**, then pick the serial port
   (`CH340` / `USB Serial`; on Windows you may need the [CH340 driver](https://www.wch-ic.com/downloads/CH341SER_EXE.html)).
4. Add `hudlink-firmware-lolin_d32.bin` at **address `0x0`**, then click **Program**.
5. Press the board's RST button. The screen shows *"Waiting for PC over Bluetooth..."*.

Or from a terminal: `esptool.py --chip esp32 write_flash 0x0 hudlink-firmware-lolin_d32.bin`.
Developers can also run `pio run -e lolin_d32 -t upload` from `firmware/`.

## 2. Install the desktop app

The PC needs Bluetooth 4.0 or newer.

### Windows 10/11

1. Download `hudlink-<version>-windows-x86_64.zip` and extract it, e.g. to `C:\Program Files\HUDLink`.
2. Run `hudlink.exe`. SmartScreen may warn that the app is unrecognised, because the build isn't
   code-signed. Click **More info → Run anyway**.
3. Accept the UAC prompt. FPS (bundled PresentMon) and CPU temp/watts (PawnIO driver) need admin,
   just like Afterburner. The first elevated launch installs the signed PawnIO driver silently.
   Nothing else to install: no Afterburner or RivaTuner.
4. Optional, start with Windows: use a scheduled task with "highest privileges" so there's no UAC
   prompt at every login. There's a ready-made PowerShell snippet in [windows.md](windows.md).

### Linux (x86_64)

```sh
tar xzf hudlink-<version>-linux-x86_64.tar.gz
cd hudlink-<version>-linux-x86_64
install -Dm755 hudlink hudctl -t ~/.local/bin/
install -Dm644 hudlink.desktop -t ~/.local/share/applications/
```

HUDLink then shows up in your app menu (make sure `~/.local/bin` is on your `PATH`).

Runtime requirements are BlueZ (`bluetooth` service running) and a Vulkan-capable GPU driver. If
`hudctl scan` says Bluetooth is off: `rfkill unblock bluetooth && bluetoothctl power on`.
For CPU watts and FPS (via MangoHud), see [linux.md](linux.md).

### macOS (Apple Silicon)

```sh
tar xzf hudlink-<version>-macos-arm64.tar.gz
cd hudlink-<version>-macos-arm64
xattr -d com.apple.quarantine hudlink hudctl   # unsigned build: lets Gatekeeper run it
sudo install -m755 hudlink hudctl /usr/local/bin/
hudlink
```

macOS asks for Bluetooth permission on the first run. Allow it, or later under *System Settings →
Privacy & Security → Bluetooth* for your terminal. Only CPU load and RAM are available on macOS.

## 3. Check it works

1. Start `hudlink`. Within about 10 s the header dot turns green with *"Connected: HUDLink"*.
2. The display switches from the waiting screen to the dashboard, with a green **LIVE** dot.
3. To pick a different value, click a slot in the preview, then click a metric on the right.

If something's wrong, `hudctl scan` (can the PC see the board?) and `hudctl sources` (which
sensors does it read?) narrow it down. Only one program can be connected to the display at a
time, so close `hudctl` before starting the app.

## Building from source

See the [README](../README.md#quick-start): Rust stable plus PlatformIO.
