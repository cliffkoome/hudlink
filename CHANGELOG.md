# Changelog

All notable changes to HUDLink are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.2] - 2026-11-27

### Added
- KiCad wiring schematic (`hardware/`) and a wiring diagram in the docs.
- Plain-text `README.txt` in every download, with install steps for that OS.
- Linux `install.sh` (per-user or `--system`, with `--uninstall`).
- Contributing guide, security policy, code of conduct and issue templates.

### Changed
- Rewritten README with a demo, hardware list and per-OS install instructions.
- Downloads ship `LICENSE.txt` and `README.txt` instead of Markdown files.

## [0.2.1] - 2026-11-27

### Added
- Windows: GPU power in watts, hotspot temperature and clock for AMD Radeon RX 5000 and newer,
  read through the Adrenalin driver's ADL library.

## [0.2.0] - 2026-11-27

### Added
- Windows installer (Inno Setup): Start menu entry, PawnIO driver install, optional start at
  sign-in without a UAC prompt, clean uninstall.
- Windows portable zip that keeps its settings next to `hudlink.exe`.
- App icon, embedded in `hudlink.exe` and installed on Linux.

### Fixed
- NVIDIA laptop GPUs that don't report power now get watts from the energy counter.
- `nvml.dll` is also found on older drivers that install it under `NVSMI`.
- A sensor that exists but has no reading no longer hides the same metric from another source.

## [0.1.0] - 2026-11-26

### Added
- First release: ESP32 firmware for the 2.4" TFT, desktop app and `hudctl` CLI for Windows,
  Linux and macOS, connected over Bluetooth LE.
- Native Windows sensors: PresentMon (FPS), D3DKMT and PDH (GPU), NVML (NVIDIA), PawnIO (CPU).
- Linux sensors: NVML, `amdgpu` and CPU hwmon, RAPL, and FPS through MangoHud.

[Unreleased]: https://github.com/cliffkoome/hudlink/compare/v0.2.2...HEAD
[0.2.2]: https://github.com/cliffkoome/hudlink/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/cliffkoome/hudlink/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/cliffkoome/hudlink/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/cliffkoome/hudlink/releases/tag/v0.1.0
