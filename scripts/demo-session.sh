#!/usr/bin/env bash
# Real desktop session: server + seeded users + the iced client under Xvfb, driven by xdotool.
# Needs: Xvfb xdotool scrot. Build first: cargo build --release -p kokogram-server -p kokogram-client -p kokogram-client-core --examples
# usage: scripts/demo-session.sh [target-dir] [out-dir]
set -euo pipefail
T=${1:-target/release}; OUT=${2:-/tmp/kokogram-demo}; mkdir -p "$OUT"; D=$(mktemp -d)
KOKOGRAM_BIND=127.0.0.1:18080 KOKOGRAM_DB="$D/s.db" "$T/kokogram-server" & SP=$!
trap 'kill $SP $XP $CP 2>/dev/null || true' EXIT
sleep 2; "$T/examples/demo_seed" http://127.0.0.1:18080 "$D/alice"
Xvfb :9 -screen 0 1100x720x24 & XP=$!; sleep 1; export DISPLAY=:9
KOKOGRAM_DATA_DIR="$D/alice" "$T/kokogram-client" & CP=$!; sleep 4
xdotool windowfocus "$(xdotool search --name Kokogram | head -1)"
scrot -o "$OUT/1-channel.png"
"$T/examples/demo_say" http://127.0.0.1:18080 bob 1 "live message from bob while the window is open"; sleep 1.5
scrot -o "$OUT/2-live-message.png"
xdotool mousemove 550 690 click 1; sleep 0.4; xdotool type --delay 60 "reply typed with real key presses"; xdotool key Return; sleep 1.5
scrot -o "$OUT/3-sent.png"; grep VmRSS "/proc/$CP/status" | tee "$OUT/rss.txt"
