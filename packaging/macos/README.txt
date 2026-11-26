HUDLink for macOS
=================

HUDLink shows your computer's stats on a small Bluetooth display next to your
monitor. This package is the desktop app that reads the sensors and sends them
to the display.

Project page:  https://github.com/cliffkoome/hudlink
Report a bug:  https://github.com/cliffkoome/hudlink/issues

Note: on macOS, HUDLink currently reads CPU load and RAM only. GPU, FPS and
temperature readings are available on Windows and Linux.


Requirements
------------
- A Mac with Apple Silicon (M1 or newer)
- A HUDLink display with the firmware flashed (see "The display" below)


Installing
----------
In Terminal, from this folder:

  xattr -d com.apple.quarantine hudlink hudctl
  sudo install -m755 hudlink hudctl /usr/local/bin/

The first line is needed because the app is not signed by Apple; without it,
macOS refuses to open it.


First run
---------
1. Power the display. It shows "Waiting for PC over Bluetooth...".
2. Run "hudlink" in Terminal.
3. Allow Bluetooth access when macOS asks. If you missed the prompt, enable it
   for Terminal under System Settings > Privacy & Security > Bluetooth.
4. Within about 10 seconds the dot at the top of the window turns green
   ("Connected: HUDLink") and the display shows live values.

Settings are saved in ~/Library/Application Support/hudlink/config.toml.


The display
-----------
If your display is not flashed yet:

  1. Plug the ESP32 board into the Mac with USB.
  2. In Chrome or Edge, open https://espressif.github.io/esptool-js/
  3. Click "Connect" and choose the usbserial port.
  4. Add hudlink-firmware-lolin_d32.bin (from the Releases page) at address
     0x0 and click "Program". Then press the board's RST button.

Wiring diagram: https://github.com/cliffkoome/hudlink/blob/main/docs/wiring.md


Troubleshooting
---------------
  hudctl scan       Can the Mac see the display?
  hudctl sources    Which sensors are available

Only one program can be connected to the display at a time, so close hudctl
before starting the app.


Uninstalling
------------
  sudo rm /usr/local/bin/hudlink /usr/local/bin/hudctl
  rm -rf ~/Library/Application\ Support/hudlink


Files
-----
hudlink       The HUDLink app
hudctl        Command-line tool (scan, sources, fake, run)
LICENSE.txt   Licence (MIT)
