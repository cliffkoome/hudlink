# Windows notes

HUDLink reads everything natively. No MSI Afterburner, RivaTuner or HWiNFO needed.

## What's read

| Metric | Source | Needs |
|---|---|---|
| FPS, 1% low, frame time | bundled **PresentMon** (Intel, MIT), reading Windows ETW present events | admin |
| GPU temp, fan, power % of limit, memory clock | D3DKMT adapter perf data (the same data Task Manager uses) | WDDM 2.x driver |
| GPU load, VRAM used | PDH `GPU Engine` / `GPU Adapter Memory` counters | Windows 10 1709+ |
| NVIDIA watts, clocks, exact VRAM | NVML (`nvml.dll`, installed with the NVIDIA driver); falls back to the energy counter on laptop GPUs that don't report power directly | NVIDIA GPU |
| AMD watts, hotspot temp, clock | ADL (`atiadlxx.dll`, installed with the Adrenalin driver) | Radeon RX 5000 or newer |
| Intel GPU power | only "GPU power %" (pick it from the metric list) | — |
| CPU temp, CPU package watts | **PawnIO** driver + official `IntelMSR` / `AMDFamily17` modules | admin, driver installed |
| CPU load, clock, RAM | `sysinfo` | nothing |
| (optional) anything Afterburner monitors | `MAHMSharedMemory`, used only if Afterburner is already running | — |

Run `hudctl sources` from an elevated terminal to see what your machine exposes, and why any source is unavailable.

## Why admin, and why a driver?

Afterburner faces the same constraints:

- **CPU temperature and power** live in CPU registers (MSRs, AMD SMN) that only kernel code can
  read. Windows has no API for them, so every monitoring tool ships a driver. Afterburner uses
  `RTCore64.sys`, an old driver that let any program read/write any memory (CVE-2019-16098) and is
  now on Microsoft's vulnerable-driver blocklist. HUDLink uses
  [PawnIO](https://github.com/namazso/PawnIO), the signed, open-source driver that
  LibreHardwareMonitor and FanControl switched to. It only runs signed modules, and the two we load
  expose read-only temperature/energy registers.
- **FPS.** RivaTuner injects a DLL into every game to hook `Present()`, which anti-cheat sometimes
  objects to. PresentMon reads the same present events from Windows' built-in ETW tracing without
  touching the game. ETW tracing requires administrator rights (or membership of the *Performance
  Log Users* group).

So `hudlink.exe` asks for elevation through UAC at startup. On the first elevated run it silently
installs PawnIO from the bundled `PawnIO_setup.exe` (`-install -silent`). If you decline UAC, the
app keeps running with GPU stats, CPU load and RAM. Set `HUDLINK_NO_ELEVATE=1` to skip the prompt.

## Start with Windows without a UAC prompt every login

The installer sets this up for you (the *Start HUDLink when I sign in* option). For the portable
zip, do it by hand. A Startup-folder shortcut would trigger UAC at each login, so use a scheduled
task instead, as Afterburner does. From an elevated PowerShell:

```powershell
$exe = "C:\Program Files\HUDLink\hudlink.exe"
$a = New-ScheduledTaskAction -Execute $exe
$t = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$p = New-ScheduledTaskPrincipal -UserId $env:USERNAME -RunLevel Highest
# Defaults would stop the app after 72 h and skip it on battery.
$s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0
Register-ScheduledTask -TaskName HUDLink -Action $a -Trigger $t -Principal $p -Settings $s
```

## Uninstall

Installed: *Settings → Apps → HUDLink → Uninstall* (this also removes the startup task). Portable:
delete the folder, and the `HUDLink` scheduled task if you made one. PawnIO is shared with other tools (FanControl, LHM); remove it from
*Settings → Apps* only if nothing else uses it.

## Bundled files

See `THIRD-PARTY.txt` in the install folder: `PresentMon.exe`, `PawnIO_setup.exe`, `pawnio/IntelMSR.bin`,
`pawnio/AMDFamily17.bin`. Set `HUDLINK_TOOLS_DIR` if you keep them somewhere else (e.g. when running
from `cargo run`).
