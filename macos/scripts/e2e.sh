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
printf new > "$folder/new.txt"
printf old > "$folder/old.txt"
touch -t 202001010000 "$folder/old.txt"

said=$("$sweep" --dry-run --older-than 30d "$folder")

[ "$(echo "$said" | tail -1)" = "Would move 1 item (3 bytes) to the Trash." ] || fail "preview said: $said"
[ "$(contents "$folder")" = "new.txt old.txt" ] || fail "the preview moved something"

within_a_minute "$sweep" --older-than 30d "$folder" >/dev/null
[ "$(contents "$folder")" = "new.txt" ] || fail "older-than left: $(contents "$folder")"

echo "Previewing and moving duplicates"
album=$(mktemp -d)
printf "the same picture" > "$album/photo.jpg"
printf "one of a kind" > "$album/notes.txt"
mkdir "$album/backup"
sleep 1
cp "$album/photo.jpg" "$album/photo copy.jpg"
cp "$album/photo.jpg" "$album/backup/photo.jpg"

said=$("$sweep" --duplicates --dry-run "$album")

[ "$(echo "$said" | tail -1)" = "Would move 2 duplicates (32 bytes) to the Trash." ] || fail "preview said: $said"
[ -e "$album/backup/photo.jpg" ] || fail "the preview moved something"

said=$(within_a_minute "$sweep" --duplicates "$album/photo.jpg" "$album/photo copy.jpg")

[ "$said" = "Moved 1 item to the Trash." ] || fail "said: $said"
[ "$(contents "$album")" = "backup notes.txt photo.jpg" ] || fail "duplicates left: $(contents "$album")"
[ -e "$album/backup/photo.jpg" ] || fail "moved a file outside the selection"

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

# Waits for Sweep to ask about duplicates, agrees, and prints what it asked.
agree() {
    within_a_minute osascript \
        -e 'tell application "System Events" to tell process "Sweep"' \
        -e 'repeat until exists button "Move to Trash" of window 1' -e 'delay 0.2' -e 'end repeat' \
        -e 'set shown to value of every static text of window 1' \
        -e 'click button "Move to Trash" of window 1' \
        -e 'return shown' \
        -e 'end tell'
}

gone() {
    for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
        [ -e "$1" ] || return 0
        sleep 1
    done
    return 1
}

echo "Moving duplicates from the Services menu"
within_a_minute swift scripts/perform-service.swift "Move Duplicates to Trash" "$album" || fail "the duplicates service is not registered"
asked=$(agree)
case "$asked" in
    *"Move 1 duplicate to the Trash?"*) ;;
    *) fail "the review said: $asked" ;;
esac
gone "$album/backup/photo.jpg" || fail "the service left the copy in the subfolder"
[ -e "$album/photo.jpg" ] && [ -e "$album/notes.txt" ] || fail "the service left: $(contents "$album")"

echo "Waiting out a long search"
films=$(mktemp -d)
mkfile -n 512m "$films/film.mov"
sleep 1
cp -c "$films/film.mov" "$films/film copy.mov"
within_a_minute swift scripts/perform-service.swift "Move Duplicates to Trash" "$films/film.mov" "$films/film copy.mov"
agree >/dev/null
gone "$films/film copy.mov" || fail "the long search left the copy"
[ -e "$films/film.mov" ] || fail "the long search moved the first copy"

echo "All good."
