# Wiring: Lolin D32 → 2.4" Uno TFT shield

The shield is built for an Arduino Uno's headers (8+8+6+6 pins). The D32 has a different
layout, so wire it with female-female jumpers instead of plugging it in.

![Wiring diagram: Lolin D32 to the 2.4" TFT shield](images/wiring.png)

The diagram is a KiCad schematic: [`hardware/hudlink-wiring.kicad_sch`](../hardware/hudlink-wiring.kicad_sch)
(open it with KiCad 8 or newer), with a printable
[PDF](../hardware/hudlink-wiring.pdf). Pin labels such as **R11** mean *right header, 11th pin
from the antenna end*; the shield side uses the Uno names printed on the board (D8, A1, ...).

## Before you wire: check the shield's chips

Turn the shield over and read the small chips next to the headers.

| You see | Meaning | Action |
|---|---|---|
| **74LVC245** (or none at all) | 3.3 V-friendly | Wire as below |
| **74HC245** powered from 5 V | It expects ≥3.5 V logic; the ESP32 gives 3.3 V, which is marginal | It often works anyway. If you see garbage, power the shield's 5V pin from 3V3 instead (the LCD runs at 3.3 V through the onboard regulator, and the HC245 is fine at 3.3 V) |
| **AMS1117-3.3** regulator | Converts 5V to 3.3V for the LCD | Normal. Feed 5V into the shield's 5V pin, and leave its 3V3 pin unconnected |

## Pin map

The firmware takes these from `firmware/platformio.ini` → `[hud] pins`. If you change the wiring, change them there.

| Shield pin | Function | D32 GPIO | Notes |
|---|---|---|---|
| LCD_D0 | data bit 0 | **16** | |
| LCD_D1 | data bit 1 | **17** | |
| LCD_D2 | data bit 2 | **18** | |
| LCD_D3 | data bit 3 | **19** | |
| LCD_D4 | data bit 4 | **21** | |
| LCD_D5 | data bit 5 | **22** | |
| LCD_D6 | data bit 6 | **23** | |
| LCD_D7 | data bit 7 | **25** | |
| LCD_WR | write strobe | **26** | |
| LCD_RS | data/command (Uno A2) | **27** | |
| LCD_CS | chip select (Uno A3) | **33** | ADC1 pin, kept free for touch later |
| LCD_RST | reset (Uno A4) | **32** | |
| LCD_RD | read strobe (Uno A0) | **4** | Needed for the ID probe |
| 5V | power | **USB (5V)** pin | |
| 3V3 | power | **leave unconnected** | See the warning below |
| GND | ground | **GND** | |
| SD_* | microSD | n/c | Not used yet |

### By position on the Lolin D32

Pinout diagrams such as mischianti.org's show two numbers per pin: the **GPIO number** (the one
used here) and the module's physical pin number. Don't wire by the physical number. Counting
from the antenna end:

- **Left header:** 1 3V3 (leave empty) · 6 GPIO32 ← RST · 7 GPIO33 ← CS · 8 GPIO25 ← D7 ·
  9 GPIO26 ← WR · 10 GPIO27 ← RS · 15 VUSB ← shield 5V
- **Right header:** 1 GND ← GND · 2 GPIO23 ← D6 · 3 GPIO22 ← D5 · 4/5 TX/RX (leave empty) ·
  6 GPIO21 ← D4 · 7 GPIO19 ← D3 · 8 GPIO18 ← D2 · 9 GPIO5 (empty) · 10 GPIO17 ← D1 ·
  11 GPIO16 ← D0 · 12 GPIO4 ← RD

> **Don't connect the shield's 3V3 pin to the D32.** That pin is the output of the shield's own
> AMS1117 regulator. Tying it to the D32's 3V3 makes the LCD share the ESP32's small onboard
> regulator. The Bluetooth radio's current bursts then sag the rail, and the panel turns white, or
> black with coloured lines, as soon as BLE starts. It looks fine in the `fake` build because the
> radio is off. Power the shield from **5V → VUSB** only.

Why these pins:
- **Avoids strapping pins** 0, 2, 12 and 15. GPIO12 pulled high at boot selects 1.8 V flash and the board won't start. The InstaScreen wiring used it for WR.
- **Avoids** the flash pins 6–11 and the input-only pins 34–39.
- **All data pins are below GPIO32**, which LovyanGFX's fast parallel path needs.

On the Uno headers, the data pins are labelled LCD_D0–D7 on digital pins 8, 9 and 2–7. The control pins are on A0–A4.

## Bring-up

1. Wire it up, connect the D32 over USB, then run
   `cd firmware && pio run -e idprobe -t upload && pio device monitor`.
2. Read the verdict:
   - `ILI9341` or `ST7789`: set `panel = ...` in `platformio.ini` as printed.
   - `no response`: a wire is wrong or loose. All `00`/`FF` usually means a bad RD, RS or data line.
   - `ILI9325`/`ST7781`: LovyanGFX doesn't support these. Open an issue with the dump.
3. `pio run -e fake -t upload`: the dashboard should animate with synthetic data.
   - Colours swapped (blue ↔ red): add `-D HUD_PANEL_BGR=1`.
   - Colours inverted: add `-D HUD_PANEL_INVERT=1`.
   - Glitchy or partial pixels: shorten the wires, or lower `freq_write` in `src/lgfx_config.hpp` to 10 MHz.
4. `pio run -e lolin_d32 -t upload`: the real firmware. It shows "Waiting for PC" with its Bluetooth address.
