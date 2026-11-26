# Contributing to HUDLink

Thanks for helping. Bug reports, support for more sensors and boards, and documentation fixes are
all welcome.

## Reporting a bug

[Open an issue](https://github.com/cliffkoome/hudlink/issues/new/choose) using the bug report
form. The most useful thing to include is the output of `hudctl sources` (run it as
administrator on Windows), along with your OS, CPU and GPU.

## Development setup

You need [Rust](https://rustup.rs) (stable) for the desktop app and
[PlatformIO](https://platformio.org/install/cli) for the firmware.

```sh
# Desktop app and CLI
cd desktop
cargo run -p hudlink                 # the app
cargo run -p hudctl -- sources       # the CLI
cargo test --workspace

# Firmware
cd firmware
pio run -e lolin_d32 -t upload       # build and flash
pio test -e native                   # protocol tests on your PC
```

On Linux, install the build dependencies listed in the [README](README.md#building-from-source).
`hudctl fake` animates a display with synthetic data, so you can work on the firmware without
running a game.

## Pull requests

1. Fork the repository and create a branch from `main`.
2. Keep each pull request to one change, and add tests where it makes sense.
3. Before pushing, run:
   ```sh
   cd desktop && cargo fmt --all && cargo clippy --workspace --all-targets && cargo test --workspace
   ```
4. If you change the wire format, update [docs/protocol.md](docs/protocol.md) and its golden
   vectors. Both the Rust and the firmware tests check them.
5. Add a line under *Unreleased* in [CHANGELOG.md](CHANGELOG.md) for anything user-visible.

CI builds and tests the desktop app on Windows, Linux and macOS, and builds the firmware.

## Adding a sensor source

Sources live in `desktop/crates/sources`. Implement the `MetricSource` trait, give each metric a
stable id, and set a `Role` (GPU temp, CPU power, ...) on the main ones so they fill the default
layout. Register the source in that OS's `sources()` function. Sources earlier in the list win
when two provide the same role.

## Releases

Maintainers push a `vX.Y.Z` tag. The release workflow builds the firmware, the Windows installer
and portable zip, and the Linux and macOS archives, then publishes a GitHub release.

## Code of conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md).
