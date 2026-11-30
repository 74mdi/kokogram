#!/usr/bin/env bash
# Desktop panels demo: drag the grip, collapse, open the member card. usage: panels-shot.sh [target-dir] [out-dir]
T=${1:-target/debug}; OUT=${2:-/tmp/panels}; mkdir -p $OUT; D=$(mktemp -d)
KOKOGRAM_BIND=127.0.0.1:18080 KOKOGRAM_BIND=127.0.0.1:18080 KOKOGRAM_DB="$D/s.db" bun server/src/main.ts >/dev/null 2>&1 & SP=$!
sleep 1.5; $T/examples/demo_seed http://127.0.0.1:18080 "$D/alice" >/dev/null
Xvfb :9 -screen 0 1280x720x24 2>/dev/null & XP=$!; sleep 1; export DISPLAY=:9
KOKOGRAM_DATA_DIR="$D/alice" $T/kokogram-client >/dev/null 2>&1 & CP=$!; sleep 6
WIN=$(xdotool search --name Kokogram | head -1); xdotool windowsize $WIN 1280 720; xdotool windowfocus $WIN; sleep 2
scrot -o $OUT/1-default.png
xdotool mousemove 280 400; sleep .5; xdotool mousemove 291 400; sleep .5; xdotool mousedown 1; sleep .5; for x in 310 340 370 400; do xdotool mousemove $x 400; sleep .4; done; xdotool mouseup 1; sleep 1.5
scrot -o $OUT/2-dragged.png
cat $D/alice/panels
xdotool mousemove 431 20 click 1; sleep 1.5; scrot -o $OUT/3-channels-collapsed.png
xdotool mousemove 1030 20 click 1; sleep 1.5; scrot -o $OUT/4-both-collapsed.png
xdotool mousemove 1252 20 click 1; sleep 1.5; xdotool mousemove 1096 78 click 1; sleep 2.5; scrot -o $OUT/5-member-card.png
xdotool key Escape; xdotool mousemove 640 700 click 1; sleep 1
xdotool windowsize $WIN 760 600; sleep 2; scrot -o $OUT/6-width760.png
xdotool windowsize $WIN 1100 600; sleep 2; scrot -o $OUT/7-width1100.png
cat $D/alice/panels
kill $CP $XP $SP; wait 2>/dev/null; echo $D
