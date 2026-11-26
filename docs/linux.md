# Linux notes

## What's read

| Metric | Source | Needs |
|---|---|---|
| NVIDIA temp / power / load / clock / VRAM | NVML (`libnvidia-ml.so`, loaded at runtime) | proprietary driver |
| AMD GPU temp / power / load / clock / VRAM | `/sys/class/hwmon/*` (`amdgpu`) | nothing |
| CPU temp | hwmon `k10temp`, `zenpower` or `coretemp` | nothing |
| CPU package power | RAPL `/sys/class/powercap/intel-rapl:0/energy_uj` | read permission (below) |
| CPU load, clock, RAM | `sysinfo` | nothing |
| FPS | not available on Linux yet | — |

Run `hudctl sources` to see exactly what your machine exposes.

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
