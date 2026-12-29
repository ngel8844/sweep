#!/bin/sh
# Installs Sweep for macOS into /Applications.
#
#   curl -fsSL https://raw.githubusercontent.com/ngel8844/sweep/main/install.sh | sh
#
# Set SWEEP_DMG to install from a disk image you already have.
set -eu

url=https://github.com/ngel8844/sweep/releases/latest/download/Sweep.dmg
work=$(mktemp -d)
dmg=${SWEEP_DMG:-$work/Sweep.dmg}

cleanup() {
    hdiutil detach -quiet "$work/volume" 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT

[ -f "$dmg" ] || curl -fsSL "$url" -o "$dmg"

hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/volume" "$dmg"
codesign --verify --strict "$work/volume/Sweep.app"
rm -rf /Applications/Sweep.app
ditto "$work/volume/Sweep.app" /Applications/Sweep.app

open /Applications/Sweep.app
echo "Sweep is installed. Right-click in Finder and choose Move Contents to Trash or Move Duplicates to Trash."
