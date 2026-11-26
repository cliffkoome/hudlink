# Security policy

HUDLink runs with administrator rights on Windows and installs a kernel driver (PawnIO), so
security reports are taken seriously.

## Supported versions

Only the latest release receives fixes.

## Reporting a vulnerability

Please **don't open a public issue**. Report it privately through
[GitHub's private vulnerability reporting](https://github.com/cliffkoome/hudlink/security/advisories/new),
with steps to reproduce and the affected version. You can expect a first reply within a week.

## Scope

In scope: the desktop app, `hudctl`, the firmware, the Windows installer, and the Bluetooth
protocol.

Bundled third-party components (PresentMon, the PawnIO driver and its modules) should be reported
to their own projects; links are in
[packaging/windows/THIRD-PARTY.txt](packaging/windows/THIRD-PARTY.txt).

## Design notes

- The Bluetooth link carries display data only. The display accepts layout and value messages
  and never sends commands back to the PC. The link isn't paired or encrypted, so someone in
  Bluetooth range could write to the display; that can change what it shows, nothing more.
- HUDLink uses the signed PawnIO driver and only loads its official read-only temperature and
  energy modules, instead of the vulnerable `RTCore64.sys` driver that MSI Afterburner uses
  (CVE-2019-16098). See [docs/windows.md](docs/windows.md).
