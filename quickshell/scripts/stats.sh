#!/bin/sh
# prints: cpu% ram% gpu-temp
read -r _ u1 n1 s1 i1 w1 q1 sq1 _ < /proc/stat
sleep 1
read -r _ u2 n2 s2 i2 w2 q2 sq2 _ < /proc/stat
busy=$(( (u2+n2+s2+q2+sq2) - (u1+n1+s1+q1+sq1) ))
total=$(( busy + (i2+w2) - (i1+w1) ))
if [ "$total" -gt 0 ]; then cpu=$(( busy * 100 / total )); else cpu=0; fi
ram=$(awk '/MemTotal/{t=$2} /MemAvailable/{a=$2} END{printf "%d", (t-a)*100/t}' /proc/meminfo)
gpu=$(nvidia-smi --query-gpu=temperature.gpu --format=csv,noheader 2>/dev/null | head -1)
echo "${cpu} ${ram} ${gpu:--}"
