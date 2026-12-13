#!/bin/sh
# usage: apply-theme.sh BG SURFACE TEXT ACCENT ACCENT2 MUTED   (hex colours)
mkdir -p "$HOME/.config/rofi"

rgb() {
    h=${1#\#}
    printf '%d, %d, %d' "0x$(echo "$h" | cut -c1-2)" "0x$(echo "$h" | cut -c3-4)" "0x$(echo "$h" | cut -c5-6)"
}

cat > "$HOME/.config/rofi/colors.rasi" << EOF2
* {
    bg:       rgba ( $(rgb "$1"), 92 % );
    bg-solid: rgba ( $(rgb "$1"), 100 % );
    surface:  rgba ( $(rgb "$2"), 100 % );
    text:     rgba ( $(rgb "$3"), 100 % );
    accent:   rgba ( $(rgb "$4"), 100 % );
    accent2:  rgba ( $(rgb "$5"), 100 % );
    muted:    rgba ( $(rgb "$6"), 100 % );
}
EOF2
