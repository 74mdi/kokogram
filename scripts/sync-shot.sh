#!/usr/bin/env bash
# Desktop appearance sync check: another device (REST) sets the appearance, the running desktop client follows live.
# Needs Xvfb xdotool scrot; build: cargo build --release -p kokogram-server -p kokogram-client --examples
T=${1:-target/release}; OUT=${2:-/tmp/sync-shots}; mkdir -p "$OUT"; D=$(mktemp -d)
KOKOGRAM_BIND=127.0.0.1:18080 KOKOGRAM_DB="$D/s.db" "$T/kokogram-server" >/dev/null & SP=$!
trap 'kill $SP $XP $CP 2>/dev/null || true' EXIT
sleep 3; "$T/examples/demo_seed" http://127.0.0.1:18080 "$D/alice" >/dev/null
Xvfb :9 -screen 0 1100x720x24 2>/dev/null & XP=$!; sleep 1; export DISPLAY=:9
KOKOGRAM_DATA_DIR="$D/alice" "$T/kokogram-client" & CP=$!; sleep 4
scrot -o "$OUT/1-default.png"
TOK=$(curl -s -X POST -H 'content-type: application/json' -d '{"username":"alice","password":"password123"}' http://127.0.0.1:18080/api/login | sed 's/.*"token":"\([^"]*\)".*/\1/')
curl -s -X PUT -H "authorization: Bearer $TOK" -H 'content-type: application/json' -d '{"theme":"amoled","shape":"pill","accent":"#d897b8"}' http://127.0.0.1:18080/api/appearance; echo
sleep 2; scrot -o "$OUT/2-followed-from-other-device.png"
cat "$D/alice/appearance"
WIN=$(xdotool search --name Kokogram | head -1); xdotool windowfocus $WIN
# gear tile is bottom of the rail
xdotool mousemove 26 695 click 1; sleep 1; scrot -o "$OUT/3-settings.png"
