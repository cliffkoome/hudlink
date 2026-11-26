HUDLink for Linux
=================

HUDLink shows your PC's gaming stats (FPS, GPU and CPU temperature, power and
load, memory) on a small Bluetooth display next to your monitor. This package
is the desktop app that reads the sensors and sends them to the display.

Project page:  https://github.com/cliffkoome/hudlink
Report a bug:  https://github.com/cliffkoome/hudlink/issues


Requirements
------------
- x86_64 Linux with glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36,
  Arch/Manjaro and later)
- BlueZ with the bluetooth service running, and Bluetooth 4.0 or newer
- A Vulkan-capable GPU driver (Mesa or NVIDIA)
- A HUDLink display with the firmware flashed (see "The display" below)


Installing
----------
From this folder:

  ./install.sh

This copies hudlink and hudctl to ~/.local/bin, and adds HUDLink to your
application menu with its icon. No root needed. Make sure ~/.local/bin is on
your PATH (it is by default on most distributions).

To install for all users instead:

  sudo ./install.sh --system        (installs under /usr/local)


First run
---------
1. Power the display. It shows "Waiting for PC over Bluetooth...".
2. Start HUDLink from your application menu, or run "hudlink".
3. Within about 10 seconds the dot at the top of the window turns green
   ("Connected: HUDLink") and the display shows live values.
4. To change what a slot shows, click the slot in the preview, then click a
   metric in the list on the right.

Settings are saved in ~/.config/hudlink/config.toml.


Optional setup
--------------
GPU (NVIDIA and AMD), CPU temperature, load and RAM work without setup.

FPS: Linux has no system-wide frame counter, so HUDLink reads MangoHud's log.
Add these lines to ~/.config/MangoHud/MangoHud.conf:

  output_folder=~/.local/share/hudlink/mangohud
  autostart_log=1
  log_interval=250
  log_duration=0

then launch games with MangoHud (Steam launch options: mangohud %command%).

CPU power: the kernel only lets root read the RAPL energy counter. To make
it readable at every boot (a small side-channel trade-off, CVE-2020-8694):

  echo 'z /sys/class/powercap/intel-rapl:0/energy_uj 0444 - - -' | \
    sudo tee /etc/tmpfiles.d/hudlink-rapl.conf
  sudo systemd-tmpfiles --create /etc/tmpfiles.d/hudlink-rapl.conf

Details: https://github.com/cliffkoome/hudlink/blob/main/docs/linux.md


The display
-----------
If your display is not flashed yet:

  1. Plug the ESP32 board into the PC with USB.
  2. In Chrome or Chromium, open https://espressif.github.io/esptool-js/
  3. Click "Connect" and choose the USB serial port (ttyUSB0 / CH340). If you
     get a permission error, add yourself to the "uucp" (Arch) or "dialout"
     (Debian/Ubuntu) group and log in again.
  4. Add hudlink-firmware-lolin_d32.bin (from the Releases page) at address
     0x0 and click "Program". Then press the board's RST button.

Or from a terminal:  esptool.py --chip esp32 write_flash 0x0 hudlink-firmware-lolin_d32.bin

Wiring diagram: https://github.com/cliffkoome/hudlink/blob/main/docs/wiring.md


Troubleshooting
---------------
  hudctl scan       Can the PC see the display?
  hudctl sources    Which sensors are available, and why any are missing

- "Bluetooth is off":  rfkill unblock bluetooth && bluetoothctl power on
- Never connects: close any other program using the display (including
  hudctl). Only one can be connected at a time.
- A slot shows "--": that sensor is unavailable; "hudctl sources" says why.
- The window does not open: check that a Vulkan driver is installed
  (vulkaninfo --summary).


Uninstalling
------------
  ./install.sh --uninstall          (or: sudo ./install.sh --system --uninstall)

Your settings in ~/.config/hudlink are kept; delete that folder to remove them.


Files
-----
hudlink           The HUDLink app
hudctl            Command-line tool (scan, sources, fake, run)
install.sh        Installer / uninstaller
hudlink.desktop   Application menu entry
icons/            App icons
LICENSE.txt       Licence (MIT)
