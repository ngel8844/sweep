#!/bin/sh
# Checks the built app bundle, then sweeps real folders with it through Finder.
set -eu
cd "$(dirname "$0")/.."

app=dist/Sweep.app
sweep=$app/Contents/MacOS/Sweep

fail() {
    echo "FAILED: $1" >&2
    exit 1
}

# Finder may stop to ask a question nobody is here to answer.
within_a_minute() {
    perl -e 'alarm 60; exec @ARGV' "$@"
}

contents() {
    ls -A "$1" | sort | xargs
}

plutil -lint "$app/Contents/Info.plist" >/dev/null
codesign --verify --strict "$app"
codesign --display --verbose "$app" 2>&1 | grep -q "flags=.*runtime" || fail "hardened runtime is off"
[ "$(lipo -archs "$sweep" | tr ' ' '\n' | sort | xargs)" = "arm64 x86_64" ] || fail "not a universal binary"
[ -s "$app/Contents/Resources/AppIcon.icns" ] || fail "icon is missing"

echo "Sweeping a folder"
folder=$(mktemp -d)
elsewhere=$(mktemp -d)
touch "$folder/a.txt" "$folder/.hidden" "$folder/.DS_Store" "$folder/odd:name" "$elsewhere/precious"
mkdir -p "$folder/nested/deep"
ln -s "$elsewhere/precious" "$folder/link"

said=$(within_a_minute "$sweep" "$folder")

[ "$said" = "Moved 5 items to the Trash." ] || fail "said: $said"
[ "$(contents "$folder")" = ".DS_Store" ] || fail "left behind: $(contents "$folder")"
[ -e "$elsewhere/precious" ] || fail "followed a symlink and moved its target"

echo "Undoing it in Finder"
within_a_minute osascript >/dev/null \
    -e 'tell application "Finder" to activate' \
    -e 'delay 1' \
    -e 'tell application "System Events" to tell process "Finder" to click menu item 1 of menu "Edit" of menu bar 1'
sleep 3
[ -e "$folder/a.txt" ] && [ -d "$folder/nested/deep" ] || fail "undo left: $(contents "$folder")"

echo "Previewing and sweeping only old items"
folder=$(mktemp -d)
touch "$folder/new.txt"
touch -t 202001010000 "$folder/old.txt"

said=$("$sweep" --dry-run --older-than 30d "$folder")

[ "$(echo "$said" | tail -1)" = "Would move 1 item to the Trash." ] || fail "preview said: $said"
[ "$(contents "$folder")" = "new.txt old.txt" ] || fail "the preview moved something"

within_a_minute "$sweep" --older-than 30d "$folder" >/dev/null
[ "$(contents "$folder")" = "new.txt" ] || fail "older-than left: $(contents "$folder")"

echo "Refusing a system folder"
"$sweep" /System 2>/dev/null && fail "swept a system folder"

echo "Installing into /Applications"
SWEEP_DMG=dist/Sweep.dmg sh ../install.sh >/dev/null
welcome=$(within_a_minute osascript \
    -e 'tell application "System Events" to tell process "Sweep"' \
    -e 'repeat until exists window 1' -e 'delay 0.2' -e 'end repeat' \
    -e 'set shown to value of every static text of window 1' \
    -e 'click button "OK" of window 1' \
    -e 'return shown' \
    -e 'end tell')
case "$welcome" in
    *"Sweep is ready"*) ;;
    *) fail "the welcome said: $welcome" ;;
esac

echo "Sweeping from the Services menu"
folder=$(mktemp -d)
touch "$folder/a.txt" "$folder/b.txt"
/System/Library/CoreServices/pbs -update
within_a_minute swift scripts/perform-service.swift "Move Contents to Trash" "$folder" || fail "the service is not registered"
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
    [ -z "$(contents "$folder")" ] && break
    sleep 1
done
[ -z "$(contents "$folder")" ] || fail "the service left: $(contents "$folder")"

echo "All good."
