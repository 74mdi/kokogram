#!/usr/bin/env bash
# Drives the desktop's error toast through every way it leaves: its own expiry, the close button on it, and Esc.
#
# The sentence this checks, from the desktop's toast: "A toast leaves when its time is up, when the person dismisses it, or
# on Esc." The claim's row said the expiry path had never been watched firing and the dismiss button had never been clicked
# in a drive. Both are watched here, on a released binary.
#
# The toast is raised the way a person raises it: bob writes to alice, who has blocked him, and the client says so above
# the composer. The toast is then read off the screen by colour - it is the only thing drawn in the danger colour - so the
# expiry and the dismissal are both a pixel that changes, not a sleep that ends.
#
# Local only for now, and the reason is known: in desktop-shots this drive shares a display with two other drives, and the
# window it finds there belongs to an app an earlier step started and did not fully kill - a signed-in account with a chat
# list, which has no sign-in form in it. Killing by process name did not remove it. Until it runs in a job of its own, with
# a display nobody else has used, it stays out of the workflow.
#
# What it needs: Xvfb, xdotool, scrot, python3 with PIL, bun. The sign-in form is found in a screenshot rather than clicked
# at fixed coordinates, because the window's size decides where its rows are (see signin.py).
#
# Usage: BIN=/path/to/AppRun LABEL=v0.12.22 ./toast.sh
set -uo pipefail
BIN=${BIN:?set BIN to the AppRun of an extracted release AppImage}
LABEL=${LABEL:?set LABEL to the version being driven}
SHOT=${SHOT:-/tmp/desk-toast}
PORT=${PORT:-18099}
# The toast's own box on a 1280x800 screen, read off the 0.12.22 frame: x 386..712, y 606..647. The close button sits at
# the right end of it. Both are checked before they are trusted: the box must be empty at rest and full when the toast is up.
TOAST_X1=${TOAST_X1:-386}
TOAST_X2=${TOAST_X2:-712}
TOAST_Y1=${TOAST_Y1:-606}
TOAST_Y2=${TOAST_Y2:-647}
CLOSE_X=${CLOSE_X:-700}
CLOSE_Y=${CLOSE_Y:-627}
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
mkdir -p "$SHOT"
export DISPLAY=:99
pkill -f 'Xvfb :99' 2>/dev/null
pkill -x AppRun 2>/dev/null
pkill -x kokogram-client 2>/dev/null
# The released AppImage runs `kokogram` once it has exec'd, not `AppRun`: a window left by an earlier drive on this display
# is a signed-in account with a chat list, and this drive would find that window, read no form in it, and report the app as
# broken. That is exactly what it did in desktop-shots, where three drives share one display.
pkill -x kokogram 2>/dev/null
# A server left behind by an interrupted run holds the port, and the health check then passes against it: every account
# this drive creates would land in that other database. It is killed by its script name, not by the word kokogram.
# The bracket keeps the pattern from matching this script's own command line, which contains the same words: a plain
# `pkill -f` would kill the drive that is running it.
pkill -f 'server/src/main[.]ts' 2>/dev/null
sleep 1
rm -f /tmp/.X99-lock
Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
XVFB=$!
for _ in $(seq 1 20); do DISPLAY=:99 xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep 0.5; done
if ! DISPLAY=:99 xdotool getdisplaygeometry >/dev/null 2>&1; then echo "no display on :99, so nothing can be driven"; exit 1; fi

fail=0
say() { echo "$1"; }
click() { xdotool mousemove "$1" "$2" click 1; }
type() { xdotool type --delay 40 "$1"; }

toast_pixels() {
  python3 - "$1" "$TOAST_X1" "$TOAST_Y1" "$TOAST_X2" "$TOAST_Y2" <<'PY'
import sys
from PIL import Image
path, x1, y1, x2, y2 = sys.argv[1], *[int(v) for v in sys.argv[2:6]]
im = Image.open(path).convert('RGB')
n = 0
for y in range(y1, y2):
    for x in range(x1, x2):
        r, g, b = im.getpixel((x, y))
        if r > g + 25 and r > b + 25:
            n += 1
print(n)
PY
}

cd "$ROOT"
rm -f /tmp/toast.db
KOKOGRAM_CORS_ORIGIN=http://127.0.0.1:4173 KOKOGRAM_BIND=127.0.0.1:$PORT KOKOGRAM_DB=/tmp/toast.db KOKOGRAM_REG_BURST=20 \
  bun server/src/main.ts >"$SHOT/server.log" 2>&1 &
SRV=$!
for _ in $(seq 1 30); do curl -sf "http://127.0.0.1:$PORT/healthz" >/dev/null && break; sleep 1; done
if ! curl -sf "http://127.0.0.1:$PORT/healthz" >/dev/null; then
  say "no server answered on $PORT, so nothing here would be testing the toast: $(tail -3 "$SHOT/server.log" | tr '\n' ' ')"
  kill $APP $SRV $XVFB 2>/dev/null; exit 1
fi
TA=$(curl -s -X POST -H 'Content-Type: application/json' -d '{"username":"alice","password":"password123"}' "http://127.0.0.1:$PORT/api/register" | python3 -c "import json,sys;print(json.load(sys.stdin)['token'])" 2>/dev/null)
if [ -z "${TA:-}" ]; then
  say "the server refused the registration, so nothing here would be testing the toast"
  kill $APP $SRV $XVFB 2>/dev/null; exit 1
fi
curl -s -X POST -H 'Content-Type: application/json' -d '{"username":"bob","password":"password123"}' "http://127.0.0.1:$PORT/api/register" >/dev/null
curl -s -o /dev/null -X POST -H "Authorization: Bearer $TA" "http://127.0.0.1:$PORT/api/users/bob/block"
say "alice has blocked bob"

rm -rf /tmp/home-toast; mkdir -p /tmp/home-toast
HOME=/tmp/home-toast "$BIN" >"$SHOT/app.log" 2>&1 &
APP=$!
# The window and its form are waited for, not slept at: a released AppImage on a CI runner with software rendering takes
# several seconds longer to draw than on the machine it was written on, and a fixed pause turned that into "the form could
# not be read", which reads like a broken build.
W=""
for _ in $(seq 1 40); do
  W=$(xdotool search --onlyvisible --name '[Kk]okogram' 2>/dev/null | tail -1)
  [ -n "$W" ] && break
  sleep 1
done
if [ -z "$W" ]; then
  say "no window appeared, so the app did not start: $(tail -3 "$SHOT/app.log" | tr '\n' ' ')"
  kill $APP $SRV $XVFB 2>/dev/null; exit 1
fi
# More than one window means one of them is somebody else's: this drive reads the form off the screen and would take the
# wrong one.
windows=$(xdotool search --onlyvisible --name '[Kk]okogram' 2>/dev/null | wc -l)
if [ "$windows" -ne 1 ]; then
  say "$windows kokogram windows are open, so this drive cannot tell which one is its own"
  kill $APP $SRV $XVFB 2>/dev/null; exit 1
fi
xdotool windowmove "$W" 0 0
xdotool windowfocus "$W" 2>/dev/null || true
targets=""
for _ in $(seq 1 40); do
  scrot -o "$SHOT/$LABEL-0-form.png"
  targets=$(python3 "$HERE/signin.py" targets "$SHOT/$LABEL-0-form.png" 2>/dev/null) && break
  targets=""
  sleep 1
done
if [ -z "$targets" ]; then
  say "the window is up but its sign-in form never appeared, so nothing below would be testing the toast"
  kill $APP $SRV $XVFB 2>/dev/null; exit 1
fi
{ read -r fx1 fy1; read -r fx2 fy2; read -r fx3 fy3; read -r bx by; } <<<"$targets"
click "$fx1" "$fy1"; xdotool key ctrl+a; type "http://127.0.0.1:$PORT"
click "$fx2" "$fy2"; xdotool key ctrl+a; type 'bob'
click "$fx3" "$fy3"; xdotool key ctrl+a; type 'password123'
click "$bx" "$by"
sleep 12
click 208 98
sleep 2
scrot -o "$SHOT/$LABEL-1-signed-in.png"
at_rest=$(toast_pixels "$SHOT/$LABEL-1-signed-in.png")
say "toast box at rest: $at_rest danger pixels"
if [ "$at_rest" -gt 100 ]; then say "the toast box is not empty before anything was sent ($at_rest), so this drive cannot read it"; fail=1; fi

# Raise the toast the way a person does, then wait for it to be on screen rather than assuming a fixed pause is enough.
# The first version slept three seconds and, on a slow run, took its picture of a toast that had not been drawn yet - which
# read as "the toast did not come back" and skipped the path it was there to test.
raise() {
  click 209 20
  sleep 2
  type 'alice'
  sleep 1
  click 707 423
  for _ in $(seq 1 12); do
    sleep 0.5
    scrot -o "$SHOT/probe.png"
    if [ "$(toast_pixels "$SHOT/probe.png")" -gt 300 ]; then return 0; fi
  done
  return 1
}

raised=0
if raise; then
  raised=1
  scrot -o "$SHOT/$LABEL-2-raised.png"
  say "toast up: $(toast_pixels "$SHOT/$LABEL-2-raised.png") danger pixels"
else
  say "no toast was drawn after the send, so none of the three paths could be watched"; fail=1
fi

if [ "$raised" = 1 ]; then
gone=0
waited=0
for _ in $(seq 1 30); do
  scrot -o "$SHOT/probe.png"
  now=$(toast_pixels "$SHOT/probe.png")
  if [ "$now" -le 50 ]; then gone=1; break; fi
  sleep 0.5
  waited=$((waited + 1))
done
say "the toast was still up after ${waited} half-seconds"
scrot -o "$SHOT/$LABEL-3-expired.png"
if [ "$gone" = 1 ]; then say "the toast left on its own with nothing clicked"; else
  say "the toast was still drawn after 15 seconds with nothing clicked: the expiry path did not fire"; fail=1
fi
else
  say "the expiry path was not tried, because the toast was never raised"; fail=1
fi

if raise; then
  scrot -o "$SHOT/$LABEL-4-raised-again.png"
  say "toast up again: $(toast_pixels "$SHOT/$LABEL-4-raised-again.png") danger pixels"
  click "$CLOSE_X" "$CLOSE_Y"
  dismissed=0
  after=0
  for _ in $(seq 1 6); do
    sleep 0.5
    after=$((after + 1))
    scrot -o "$SHOT/probe.png"
    now=$(toast_pixels "$SHOT/probe.png")
    if [ "$now" -le 50 ]; then dismissed=1; break; fi
  done
  say "after the click the toast was gone within ${after} half-seconds"
  scrot -o "$SHOT/$LABEL-5-dismissed.png"
  if [ "$dismissed" = 1 ]; then say "the toast left when its close button was clicked, inside three seconds"; else
    say "the toast was still drawn three seconds after its close button was clicked"; fail=1
  fi
else
  say "the toast did not come back, so the close button could not be tried"; fail=1
fi

# 3. Esc: raised once more, and closed from the keyboard. Same short bound as the click, so the key is the only thing that
#    could have closed it.
if raise; then
  scrot -o "$SHOT/$LABEL-6-raised-again.png"
  say "toast up a third time: $(toast_pixels "$SHOT/$LABEL-6-raised-again.png") danger pixels"
  xdotool key --clearmodifiers Escape
  escaped=0
  after_esc=0
  for _ in $(seq 1 6); do
    sleep 0.5
    after_esc=$((after_esc + 1))
    scrot -o "$SHOT/probe.png"
    now=$(toast_pixels "$SHOT/probe.png")
    if [ "$now" -le 50 ]; then escaped=1; break; fi
  done
  scrot -o "$SHOT/$LABEL-7-escaped.png"
  say "after Esc the toast was gone within ${after_esc} half-seconds"
  if [ "$escaped" = 1 ]; then say "the toast left when Esc was pressed, inside three seconds"; else
    say "the toast was still drawn three seconds after Esc"; fail=1
  fi
else
  say "the toast did not come back, so Esc could not be tried"; fail=1
fi

kill $APP $SRV $XVFB 2>/dev/null
wait 2>/dev/null
rm -rf /tmp/home-toast /tmp/toast.db
echo "frames in $SHOT"
[ "$fail" = 0 ] && echo "toast: all three ways out match the claim" || echo "toast: something did not match"
exit "$fail"
