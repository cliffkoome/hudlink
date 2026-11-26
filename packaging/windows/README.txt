HUDLink for Windows
===================

HUDLink shows your PC's gaming stats (FPS, GPU and CPU temperature, power and
load, memory) on a small Bluetooth display next to your monitor. This package
is the desktop app that reads the sensors and sends them to the display.

Project page:  https://github.com/cliffkoome/hudlink
Report a bug:  https://github.com/cliffkoome/hudlink/issues


Requirements
------------
- Windows 10 (1709 or later) or Windows 11, 64-bit
- Bluetooth 4.0 or newer (built in, or a USB dongle)
- A HUDLink display with the firmware flashed (see "The display" below)


Installing
----------
Installer (hudlink-<version>-windows-x86_64-setup.exe), recommended:

  1. Run the installer. If SmartScreen says "Windows protected your PC",
     click "More info", then "Run anyway". The app is not code-signed.
  2. Accept the administrator prompt and follow the steps. The installer:
       - installs HUDLink to C:\Program Files\HUDLink
       - adds HUDLink to the Start menu
       - installs the PawnIO sensor driver (needed for CPU temperature/power)
       - optionally starts HUDLink when you sign in, without a UAC prompt
  3. Start HUDLink from the Start menu and click "Yes" on the UAC prompt.

Portable (hudlink-<version>-windows-x86_64-portable.zip):

  1. Right-click the zip, choose "Extract All...", and pick a folder.
     Do not run hudlink.exe from inside the zip: it needs the other files.
  2. Run hudlink.exe from the extracted folder and click "Yes" on the UAC
     prompt. The first run installs the PawnIO sensor driver.
  3. Settings are saved in config.toml in the same folder.


First run
---------
1. Power the display. It shows "Waiting for PC over Bluetooth...".
2. Start HUDLink. Within about 10 seconds the dot at the top of the window
   turns green ("Connected: HUDLink") and the display shows live values.
3. To change what a slot shows, click the slot in the preview, then click a
   metric in the list on the right.


Why it asks for administrator rights
------------------------------------
FPS (read by the bundled Intel PresentMon) and CPU temperature/power (read
through the signed PawnIO driver) need administrator rights, as they do in
MSI Afterburner. If you click "No", HUDLink still runs and shows GPU stats,
CPU load and RAM. HUDLink never injects anything into your games.


The display
-----------
If your display is not flashed yet:

  1. Plug the ESP32 board into the PC with USB.
  2. In Chrome or Edge, open https://espressif.github.io/esptool-js/
  3. Click "Connect" and choose the "USB Serial" or "CH340" port. If none
     appears, install the CH340 driver:
     https://www.wch-ic.com/downloads/CH341SER_EXE.html
  4. Add hudlink-firmware-lolin_d32.bin (from the Releases page) at address
     0x0 and click "Program". Then press the board's RST button.

Wiring diagram: https://github.com/cliffkoome/hudlink/blob/main/docs/wiring.md


Troubleshooting
---------------
Open a Command Prompt as administrator in the HUDLink folder and run:

  hudctl scan       Can the PC see the display?
  hudctl sources    Which sensors are available, and why any are missing

- Never connects: close any other program using the display (including
  hudctl), and check that Bluetooth is on.
- A slot shows "--": that sensor is unavailable; "hudctl sources" says why.
- No FPS: HUDLink was started without administrator rights.
- No CPU temperature: the PawnIO driver is missing. Run the installer again.


Uninstalling
------------
Installer version: Settings > Apps > HUDLink > Uninstall. This also removes
the sign-in task. Your settings in %APPDATA%\hudlink are kept.

Portable version: delete the folder.

PawnIO is shared with other tools such as FanControl and LibreHardwareMonitor,
so it is not removed automatically. Remove "PawnIO" from Settings > Apps if
nothing else uses it.


Files
-----
hudlink.exe        The HUDLink app
hudctl.exe         Command-line tool (scan, sources, fake, run)
PresentMon.exe     Intel PresentMon, reads FPS (MIT licence)
PawnIO_setup.exe   PawnIO driver installer
pawnio\            PawnIO modules for Intel and AMD CPUs (LGPL-2.1)
LICENSE.txt        HUDLink licence (MIT)
THIRD-PARTY.txt    Licences of the bundled components
