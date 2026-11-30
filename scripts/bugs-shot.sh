#!/usr/bin/env bash
# Desktop checks: send button hidden when empty, DM switch closes the server chat, toast X closes. usage: bugs-shot.sh [target-dir] [out-dir]
T=${1:-target/debug}; OUT=${2:-/tmp/bugs}; mkdir -p $OUT; D=$(mktemp -d)
KOKOGRAM_BIND=127.0.0.1:18080 KOKOGRAM_DB="$D/s.db" bun server/src/main.ts >/dev/null 2>&1 & SP=$!
sleep 1.5; $T/examples/demo_seed http://127.0.0.1:18080 "$D/alice" >/dev/null
Xvfb :9 -screen 0 1280x720x24 2>/dev/null & XP=$!; sleep 1; export DISPLAY=:9
KOKOGRAM_DATA_DIR="$D/alice" $T/kokogram-client >/dev/null 2>&1 & CP=$!; sleep 6
WIN=$(xdotool search --name Kokogram | head -1); xdotool windowsize $WIN 1280 720; xdotool windowfocus $WIN; sleep 2
scrot -o $OUT/1-empty-input.png
xdotool mousemove 500 690 click 1; sleep .5; xdotool type --delay 60 "hello"; sleep 1; scrot -o $OUT/2-typed.png
xdotool mousemove 28 32 click 1; sleep 1.5; scrot -o $OUT/3-dm-view.png
xdotool mousemove 120 73 click 1; sleep 1; xdotool type --delay 50 "nobodyhere"; xdotool key Return; sleep 2.5; scrot -o $OUT/4-toast.png
xdotool mousemove 696 683 click 1; sleep 1; scrot -o $OUT/5-toast-closed.png
xdotool mousemove 260 696; sleep 1.2; scrot -o $OUT/6-tooltip-signout.png
xdotool mousemove 28 32; sleep 1.2; scrot -o $OUT/7-tooltip-rail.png
xdotool mousemove 28 80 click 1; sleep 1.5
xdotool mousemove 600 70 click 1; sleep 1; scrot -o $OUT/8-compact-actions.png
xdotool mousemove 600 70 click 3; sleep 1; scrot -o $OUT/9-context-menu.png
xdotool key Escape; sleep .6; scrot -o $OUT/10-esc-closed.png
xdotool mousemove 600 500 click 1; sleep .8; scrot -o $OUT/11-click-away-closed.png
xdotool mousemove 600 70 click 1; sleep .8; xdotool mousemove 999 75 click 1; sleep .8; xdotool type --delay 60 "re"; sleep .8; scrot -o $OUT/12-reply-focus.png
xdotool key Return; sleep 1.2; scrot -o $OUT/13-reply-sent.png
xdotool mousemove 28 32 click 1; sleep .8; xdotool mousemove 130 65 click 1; sleep .8; xdotool type --delay 80 "b"; sleep 1.2; scrot -o $OUT/14-dm-search.png
xdotool key Escape; sleep .5; xdotool mousemove 28 80 click 1; sleep .8; xdotool mousemove 130 222 click 1; sleep 1; scrot -o $OUT/15-settings.png
xdotool mousemove 540 305 click 1; sleep .4; xdotool type --delay 80 "Q"; sleep .6
xdotool mousemove 593 343 click 1; sleep .6
xdotool mousemove 740 305 click 1; sleep .4; xdotool key ctrl+a; sleep .3; xdotool type --delay 80 "#8a3a3a"; sleep 1.2; scrot -o $OUT/15b-edit.png
xdotool mousemove 806 546 click 1; sleep 1.5; scrot -o $OUT/16-icon-saved.png
xdotool mousemove 130 222 click 1; sleep 1.2; scrot -o $OUT/17-settings-channels.png
xdotool mousemove 808 410 click 1; sleep 1.2; scrot -o $OUT/18-delete-confirm.png
xdotool mousemove 796 400 click 1; sleep 1.5; scrot -o $OUT/19-deleted.png
xdotool key Escape; sleep .8; xdotool mousemove 600 690 click 1; sleep .6; xdotool type --delay 120 "hey @"; sleep 1.5
xdotool type --delay 120 "b"; sleep 1.5; scrot -o $OUT/20-mention-popup.png
xdotool key Return; sleep 3; xdotool type --delay 120 "look"; sleep 3; scrot -o $OUT/21-mention-completed.png
xdotool key Return; sleep 4; scrot -o $OUT/22-mention-sent.png
kill $CP $XP $SP; wait 2>/dev/null; echo $D
