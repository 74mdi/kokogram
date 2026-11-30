#!/usr/bin/env bash
# usage: shot.sh WIDTH HEIGHT NAME [click-x click-y]
W=${1}; H=${2}; N=${3}; CX=${4:-}; CY=${5:-}
. ~/kokogram/env.sh; T=~/kokogram/target-fast/release; OUT=/tmp/d3; mkdir -p $OUT
D=$(mktemp -d)
KOKOGRAM_BIND=127.0.0.1:18080 KOKOGRAM_DB="$D/s.db" bun server/src/main.ts >/dev/null & SP=$!
sleep 1.5; $T/examples/demo_seed http://127.0.0.1:18080 "$D/alice" >/dev/null
Xvfb :9 -screen 0 ${W}x${H}x24 2>/dev/null & XP=$!; sleep 1; export DISPLAY=:9
KOKOGRAM_DATA_DIR="$D/alice" $T/kokogram-client & CP=$!; sleep 4
WIN=$(xdotool search --name Kokogram | head -1); xdotool windowsize $WIN $W $H; xdotool windowfocus $WIN; sleep 1.5
[ -n "$CX" ] && { xdotool mousemove $CX $CY click 1; sleep 1.5; }
scrot -o $OUT/$N.png; grep VmRSS /proc/$CP/status
kill $CP $XP $SP; wait 2>/dev/null
