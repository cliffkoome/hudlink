# Linux notes

## What's read

| Metric | Source | Needs |
|---|---|---|
| NVIDIA temp / power / load / clock / VRAM | NVML (`libnvidia-ml.so`, loaded at runtime) | proprietary driver |
| AMD GPU temp / power / load / clock / VRAM | `/sys/class/hwmon/*` (`amdgpu`) | nothing |
| CPU temp | hwmon `k10temp`, `zenpower` or `coretemp` | nothing |
| CPU package power | RAPL `/sys/class/powercap/intel-rapl:0/energy_uj` | read permission (below) |
| CPU load, clock, RAM | `sysinfo` | nothing |
| FPS, frame time | MangoHud's live CSV log (below) | MangoHud |

Run `hudctl sources` to see exactly what your machine exposes.

## FPS (MangoHud)

Linux has no system-wide equivalent of ETW present events, so FPS comes from
[MangoHud](https://github.com/flightlessmango/MangoHud). Its logger flushes one CSV row per
`log_interval`, and HUDLink tails the newest log. Add to `~/.config/MangoHud/MangoHud.conf`:

```ini
output_folder=~/.local/share/hudlink/mangohud
autostart_log=1
log_interval=250
log_duration=0
# no_display    # uncomment to hide MangoHud's own overlay
```

Then launch games with MangoHud: Steam launch options `mangohud %command%`, or `mangohud <game>`
(Lutris/Heroic have a MangoHud toggle). FPS shows as unavailable when no log has been written in the last 3 s.
Override the folder with `HUDLINK_MANGOHUD_DIR`. Old logs can be deleted at any time.

AMD GPU watts come from `amdgpu`'s `power1_average` (or `power1_input` on newer kernels) and need no setup.

## CPU power (RAPL) permission

Since kernel 5.10, `energy_uj` is readable only by root. The restriction is deliberate: fine-grained
energy readings enabled the "Platypus" side-channel attack (CVE-2020-8694). On a single-user
gaming PC, making it world-readable is a reasonable trade-off. Decide for yourself.

This systemd-tmpfiles rule makes it readable at every boot:

```sh
echo 'z /sys/class/powercap/intel-rapl:0/energy_uj 0444 - - -' | sudo tee /etc/tmpfiles.d/hudlink-rapl.conf
sudo systemd-tmpfiles --create /etc/tmpfiles.d/hudlink-rapl.conf
```

AMD Zen CPUs expose the same `intel-rapl` path.

## Bluetooth

HUDLink uses BlueZ over D-Bus (through btleplug). If `hudctl scan` says Bluetooth is off:

```sh
rfkill unblock bluetooth
bluetoothctl power on
```
