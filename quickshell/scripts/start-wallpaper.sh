#!/bin/sh
# usage: start-wallpaper.sh DEFAULT_IMAGE
# Runs the wallpaper daemon. Until a wallpaper has been chosen, the bundled one
# is copied into the library and selected.
state="${XDG_STATE_HOME:-$HOME/.local/state}/wallpaper-switcher/state.json"
if [ ! -e "$state" ]; then
    dir="$HOME/Pictures/Wallpapers"
    pic="$dir/default.jpg"
    mkdir -p "$dir" "${state%/*}"
    { [ -e "$pic" ] || install -m 644 "$1" "$pic"; } &&
        printf '{"current":{"*":"%s"}}\n' "$pic" > "$state"
fi
exec wallpaper-switcher daemon
