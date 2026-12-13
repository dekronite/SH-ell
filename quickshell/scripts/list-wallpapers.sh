#!/bin/sh
dir="${1:-$HOME/Pictures/Wallpapers}"
find -L "$dir" -maxdepth 1 -type f \( -iname '*.jpg' -o -iname '*.jpeg' -o -iname '*.png' -o -iname '*.webp' \) | sort
