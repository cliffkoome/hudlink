#!/bin/sh
# HUDLink installer for Linux.
#   ./install.sh                     install for this user (~/.local)
#   sudo ./install.sh --system       install for all users (/usr/local)
#   ./install.sh --uninstall         remove (add --system for a system-wide install)
set -eu

here=$(cd "$(dirname "$0")" && pwd)
prefix="$HOME/.local"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
uninstall=0

for arg in "$@"; do
  case "$arg" in
    --system) prefix=/usr/local; data=/usr/local/share ;;
    --uninstall) uninstall=1 ;;
    -h|--help) sed -n '2,5s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "unknown option: $arg (try --help)" >&2; exit 2 ;;
  esac
done

bin="$prefix/bin"
apps="$data/applications"
icons="$data/icons/hicolor"

refresh() {
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$apps" 2>/dev/null || true
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons" 2>/dev/null || true
}

if [ "$uninstall" = 1 ]; then
  rm -f "$bin/hudlink" "$bin/hudctl" "$apps/hudlink.desktop"
  find "$icons" -path '*/apps/hudlink.*' -delete 2>/dev/null || true
  refresh
  echo "HUDLink removed. Settings in ~/.config/hudlink were kept."
  exit 0
fi

install -Dm755 "$here/hudlink" "$bin/hudlink"
install -Dm755 "$here/hudctl" "$bin/hudctl"
# Absolute Exec path, so the menu entry works even when $bin isn't on PATH.
mkdir -p "$apps"
sed "s|^Exec=hudlink|Exec=$bin/hudlink|" "$here/hudlink.desktop" > "$apps/hudlink.desktop"
chmod 644 "$apps/hudlink.desktop"
(cd "$here/icons" && find . -type f -name 'hudlink.*' | while read -r f; do
  install -Dm644 "$f" "$icons/$f"
done)
refresh

echo "HUDLink installed to $bin."
case ":$PATH:" in
  *":$bin:"*) ;;
  *) echo "Note: $bin is not on your PATH. Start HUDLink from the app menu, or add it to PATH." ;;
esac
echo "Start it from your application menu, or run: hudlink"
