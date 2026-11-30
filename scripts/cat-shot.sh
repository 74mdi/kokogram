#!/usr/bin/env bash
# Categories on desktop: created via API (as the owner), then rendered in the sidebar and the settings dialog.
T=target/debug; OUT=${1:-/tmp/cat}; mkdir -p $OUT; D=$(mktemp -d); U=http://127.0.0.1:18081
KOKOGRAM_BIND=127.0.0.1:18081 KOKOGRAM_DB="$D/s.db" bun server/src/main.ts >/dev/null 2>&1 & SP=$!
sleep 1.5; $T/examples/demo_seed $U "$D/alice" >/dev/null
TOK=$(curl -s -X POST $U/api/login -H 'content-type: application/json' -d '{"username":"alice","password":"password123"}' | sed 's/.*"token":"\([^"]*\)".*/\1/')
H="authorization: Bearer $TOK"
SID=$(curl -s $U/api/state -H "$H" | sed 's/.*"servers":\[{"id":\([0-9]*\).*/\1/')
CAT=$(curl -s -X POST $U/api/servers/$SID/categories -H "$H" -H 'content-type: application/json' -d '{"name":"Text"}' | sed 's/.*:\([0-9]*\).*/\1/')
curl -s -X POST $U/api/servers/$SID/categories -H "$H" -H 'content-type: application/json' -d '{"name":"Dev"}' >/dev/null
DEV=$(curl -s $U/api/state -H "$H" | grep -o '"id":[0-9]*,"server_id":[0-9]*,"name":"dev"' | head -1 | sed 's/"id":\([0-9]*\).*/\1/')
curl -s -X POST $U/api/channels/$DEV/category -H "$H" -H 'content-type: application/json' -d "{\"category\":$CAT}" >/dev/null
Xvfb :9 -screen 0 1280x720x24 2>/dev/null & XP=$!; sleep 1; export DISPLAY=:9
KOKOGRAM_DATA_DIR="$D/alice" $T/kokogram-client >/dev/null 2>&1 & CP=$!; sleep 6
WIN=$(xdotool search --name Kokogram | head -1); xdotool windowsize $WIN 1280 720; xdotool windowfocus $WIN; sleep 2
xdotool mousemove 28 80 click 1; sleep 2; scrot -o $OUT/1-sidebar.png
xdotool mousemove 130 301 click 1; sleep 2; scrot -o $OUT/2-settings.png
xdotool key Escape; sleep 1; xdotool mousemove 28 80 click 1; sleep 1.5; xdotool mousemove 600 690 click 1; sleep .5; xdotool type --delay 100 "/invite alice"; sleep 1; xdotool key Return; sleep 2.5; scrot -o $OUT/3-invite-cmd.png
kill $CP $XP $SP; wait 2>/dev/null; echo $D
