# Hardware

Wiring between the Lolin D32 (ESP32) and the 2.4" TFT Uno shield, as a KiCad 8+ project.

| File | What |
|---|---|
| `hudlink-wiring.kicad_sch` | Schematic. Open `hudlink-wiring.kicad_pro` in KiCad. |
| `hudlink.kicad_sym` | Symbols for the two boards (project library, via `sym-lib-table`) |
| `hudlink-wiring.pdf` | Printable export |

The PNG in the docs is exported from the schematic:

```sh
kicad-cli sch export svg --exclude-drawing-sheet --no-background-color -o /tmp hudlink-wiring.kicad_sch
```

If you change the wiring, update the pins in `firmware/platformio.ini` (`[hud] pins`) and the table
in [docs/wiring.md](../docs/wiring.md) to match.
