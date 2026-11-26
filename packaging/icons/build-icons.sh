#!/usr/bin/env bash
# Regenerates the raster icons from the SVG sources. Needs rsvg-convert and ImageMagick 7.
# hudlink-small.svg is used for 16-32 px, where the waves and red zone turn into noise.
set -euo pipefail
cd "$(dirname "$0")"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
for n in 16 20 24 32; do rsvg-convert -w $n -h $n hudlink-small.svg -o "$tmp/$n.png"; done
for n in 40 48 64 128 256 512 1024; do rsvg-convert -w $n -h $n hudlink.svg -o "$tmp/$n.png"; done

# Windows: multi-size .ico, embedded into hudlink.exe and used by the installer.
magick "$tmp"/{16,20,24,32,40,48,64,256}.png hudlink.ico

# Linux: hicolor theme PNGs.
for n in 16 24 32 48 64 128 256 512; do
  mkdir -p "hicolor/${n}x${n}/apps"; cp "$tmp/$n.png" "hicolor/${n}x${n}/apps/hudlink.png"
done
mkdir -p hicolor/scalable/apps && cp hudlink.svg hicolor/scalable/apps/hudlink.svg
