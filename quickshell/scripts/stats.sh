#!/bin/sh
# prints: cpu% ram% gpu-temp (no blocking sleep)
state="${XDG_RUNTIME_DIR:-/tmp}/sh-ell-cpu.prev"
read -r _ u n s i w q sq _ < /proc/stat
busy=$((u + n + s + q + sq))
total=$((busy + i + w))

cpu=0
if [ -r "$state" ]; then
    read -r prev_busy prev_total < "$state"
    db=$((busy - prev_busy))
    dt=$((total - prev_total))
    if [ "$dt" -gt 0 ]; then
        cpu=$((db * 100 / dt))
    fi
fi
printf '%s %s\n' "$busy" "$total" > "$state"

ram=$(awk '/MemTotal/{t=$2} /MemAvailable/{a=$2} END{if(t>0) printf "%d", (t-a)*100/t; else print 0}' /proc/meminfo)

gpu="-"
if command -v nvidia-smi >/dev/null 2>&1; then
    g=$(nvidia-smi --query-gpu=temperature.gpu --format=csv,noheader 2>/dev/null | head -n1)
    [ -n "$g" ] && gpu="$g"
else
    for f in /sys/class/drm/card*/device/hwmon/hwmon*/temp1_input; do
        if [ -r "$f" ]; then
            read -r mc < "$f"
            [ -n "$mc" ] && gpu=$((mc / 1000))
            break
        fi
    done
fi

echo "${cpu} ${ram} ${gpu}"
