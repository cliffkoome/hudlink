# Installing HUDLink

The [README](../README.md#installation) has the short version. Every download also contains a
`README.txt` with the steps for that OS.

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

**Installer (recommended):** download `hudlink-<version>-windows-x86_64-setup.exe` and run it.

1. SmartScreen may warn that the app is unrecognised, because the build isn't code-signed.
   Click **More info → Run anyway**.
2. The installer asks for admin once. It installs to `C:\Program Files\HUDLink`, adds a Start menu
   entry, installs the signed PawnIO sensor driver (CPU temp/watts), and by default registers
   HUDLink to **start at sign-in without a UAC prompt**. Untick that on the *Additional tasks* page
   if you'd rather start it yourself.
3. Launching from the Start menu shows a UAC prompt: FPS (bundled PresentMon) and CPU sensors need
   admin, just like Afterburner. Nothing else to install: no Afterburner or RivaTuner.

Upgrade by running a newer installer over the old one. Uninstall from *Settings → Apps*; your
settings in `%APPDATA%\hudlink` are kept.

**Portable:** `hudlink-<version>-windows-x86_64-portable.zip` runs from any folder (or a USB
stick) and keeps its settings in `config.toml` beside `hudlink.exe`. Extract the whole folder
first rather than running `hudlink.exe` from inside the zip, or it can't find PresentMon and
PawnIO. The first elevated launch installs PawnIO silently. For start-at-sign-in, see
[windows.md](windows.md).

### Linux (x86_64)

```sh
tar xzf hudlink-<version>-linux-x86_64.tar.gz
cd hudlink-<version>-linux-x86_64
./install.sh                 # or: sudo ./install.sh --system   (installs under /usr/local)
```

HUDLink then shows up in your app menu. `./install.sh --uninstall` removes it again.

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
