#!/usr/bin/env bash
# Drives the desktop's "Start with the computer" switch on a released binary.
#
# The sentence this checks, from the desktop's Settings: "Start with the computer". The row in docs/claims.md said "not
# checked" for months, because the switch writes a file outside the app and nobody had looked at the file.
#
# Four states, each asserted on the file and not on the switch's own colour:
#   1  switch untouched                 -> no autostart entry
#   2  switch on                        -> an entry exists, and its Exec names the binary that is running
#   3  app restarted with the entry     -> the switch reads on, so the state comes from the file and not from memory
#   4  switch off                       -> the entry is gone
#
# The failure this catches is the one the claim names: the switch on and no entry, or the entry there with the switch off.
#
# What it needs: Xvfb, xdotool, scrot, bun, cargo. The click on the switch is checked by the file it writes, so a missed
# click fails the run instead of producing a picture that looks fine.
#
# Usage: BIN=/path/to/AppRun LABEL=v0.12.21 ./autostart.sh
set -uo pipefail
BIN=${BIN:?set BIN to the AppRun of an extracted release AppImage}
LABEL=${LABEL:?set LABEL to the version being driven}
ON_X=${ON_X:-373}       # the "on" button of the System group, on a 900x700 screen
OFF_X=${OFF_X:-427}
SWITCH_Y=${SWITCH_Y:-507}
PORT=${PORT:-18099}     # 8080 is taken on the machine this runs on
SHOT=${SHOT:-/tmp/desk-autostart}
HOME_DIR=$(mktemp -d /tmp/kokogram-autostart-XXXXXX)
ENTRY="$HOME_DIR/.config/autostart/kokogram.desktop"
mkdir -p "$SHOT"
export DISPLAY=:99
pkill -f 'Xvfb :99' 2>/dev/null
pkill -x AppRun 2>/dev/null
pkill -x kokogram-client 2>/dev/null
sleep 1
rm -f /tmp/.X99-lock
Xvfb :99 -screen 0 900x700x24 >/dev/null 2>&1 &
XVFB=$!
for _ in $(seq 1 20); do DISPLAY=:99 xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep 0.5; done
if ! DISPLAY=:99 xdotool getdisplaygeometry >/dev/null 2>&1; then echo "no display on :99, so nothing can be driven"; exit 1; fi

cd "$(dirname "$0")/../.." || exit 1
DB=$(mktemp -u /tmp/kokogram-autostart-XXXXXX.db)
KOKOGRAM_BIND=127.0.0.1:$PORT KOKOGRAM_DB="$DB" KOKOGRAM_REG_BURST=20 ~/.bun/bin/bun server/src/main.ts >"$SHOT/server.log" 2>&1 &
SRV=$!
for _ in $(seq 1 30); do curl -sf "http://127.0.0.1:$PORT/healthz" >/dev/null && break; sleep 1; done
curl -s -X POST -H 'Content-Type: application/json' -d '{"username":"autodev","password":"password123"}' "http://127.0.0.1:$PORT/api/register" >/dev/null

# The app writes into its own HOME, so the entry lands somewhere this script owns and nothing touches the real one.
start_app() {
  HOME="$HOME_DIR" "$BIN" >"$SHOT/app-$1.log" 2>&1 &
  APP=$!
  sleep 7
  local win
  win=$(xdotool search --sync --onlyvisible --name '[Kk]okogram' | tail -1)
  xdotool windowfocus "$win" 2>/dev/null || true
  xdotool mousemove 550 262 click 1; xdotool key ctrl+a; xdotool type --delay 40 "http://127.0.0.1:$PORT"
  xdotool mousemove 550 338 click 1; xdotool key ctrl+a; xdotool type --delay 40 'autodev'
  xdotool mousemove 550 390 click 1; xdotool key ctrl+a; xdotool type --delay 40 'password123'
  xdotool mousemove 550 466 click 1
  sleep 8
  # Ctrl+, opens Settings, which is the one entry that does not depend on a click landing on a small icon.
  xdotool key --clearmodifiers ctrl+comma
  sleep 2
  xdotool mousemove 550 450 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5
  sleep 1
}

fail=0
say() { echo "$1"; }

start_app 1
scrot -o "$SHOT/$LABEL-1-untouched.png"
if [ -e "$ENTRY" ]; then say "1 FAIL: an autostart entry exists before the switch was touched: $(cat "$ENTRY")"; fail=1; else say "1 ok: no autostart entry before the switch was touched"; fi

xdotool mousemove "$ON_X" "$SWITCH_Y" click 1
sleep 2
scrot -o "$SHOT/$LABEL-2-switch-on.png"
if [ ! -f "$ENTRY" ]; then
  say "2 FAIL: the switch is on and there is no entry at $ENTRY"; fail=1
elif ! grep -qF "$(readlink -f "$BIN")" "$ENTRY"; then
  say "2 FAIL: the entry does not name the running binary: $(cat "$ENTRY")"; fail=1
else
  say "2 ok: the entry exists and names the running binary"
fi

kill $APP 2>/dev/null; wait $APP 2>/dev/null; sleep 2
start_app 2
scrot -o "$SHOT/$LABEL-3-after-restart.png"
# The switch's own colour is the only place the reading shows, so it is compared against the same crop with the switch off.
on_px=$(python3 - "$SHOT/$LABEL-2-switch-on.png" "$ON_X" "$SWITCH_Y" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
x, y = int(sys.argv[2]), int(sys.argv[3])
print(im.getpixel((x, y)))
PY
)
after_px=$(python3 - "$SHOT/$LABEL-3-after-restart.png" "$ON_X" "$SWITCH_Y" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
x, y = int(sys.argv[2]), int(sys.argv[3])
print(im.getpixel((x, y)))
PY
)
# A pixel is only evidence if it moves between the two states: the sample above is the button's own text, white when
# unselected and dark on the accent when selected. If state 1 and state 2 read the same, the sample proves nothing and
# state 3 must not pass on it.
off_px=$(python3 - "$SHOT/$LABEL-1-untouched.png" "$ON_X" "$SWITCH_Y" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB')
x, y = int(sys.argv[2]), int(sys.argv[3])
print(im.getpixel((x, y)))
PY
)
if [ "$off_px" = "$on_px" ]; then
  say "3 FAIL: the sample at $ON_X,$SWITCH_Y reads $on_px in both states, so it cannot show which state the switch is in"; fail=1
elif [ "$on_px" = "$after_px" ]; then say "3 ok: after a restart the switch reads the state from the entry ($on_px, against $off_px when off)"; else say "3 FAIL: the switch read $after_px after a restart, and $on_px when it was clicked on"; fail=1; fi

xdotool mousemove "$OFF_X" "$SWITCH_Y" click 1
sleep 2
scrot -o "$SHOT/$LABEL-4-switch-off.png"
if [ -e "$ENTRY" ]; then say "4 FAIL: the switch is off and the entry is still there: $(cat "$ENTRY")"; fail=1; else say "4 ok: the entry is gone with the switch off"; fi

kill $APP $SRV $XVFB 2>/dev/null
wait 2>/dev/null
rm -rf "$HOME_DIR" "$DB"
echo "shots in $SHOT"
[ "$fail" = 0 ] && echo "autostart: every state matches its claim" || echo "autostart: something did not match"
exit "$fail"
