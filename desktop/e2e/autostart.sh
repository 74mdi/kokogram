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
ON_X=${ON_X:-273}       # the "on" button of the System group, on a 900x700 screen
OFF_X=${OFF_X:-327}
SWITCH_Y=${SWITCH_Y:-494}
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
  # The form is laid out from the window's size, so the rows in it move when the window does: on v0.12.21 the sign-in
  # button sat at y=466 and on v0.12.22, whose window now fits the display, it sits at y=436. Constants passed on one
  # build and missed on the next, and a missed click here looks exactly like a switch that does not work. So the targets
  # are read off the picture: the three field boxes and the accent button, by shape and colour.
  scrot -o "$SHOT/$LABEL-$1-form.png"
  if ! form_present "$SHOT/$LABEL-$1-form.png"; then
    # No login screen: on the first start that is a bug, on the restart it is the session that came back from disk.
    if [ "$1" = 1 ]; then
      say "the app did not show a sign-in form on a fresh profile, so nothing below would be testing the switch"; fail=1; return 1
    fi
    say "the app came back signed in, so the session survived the restart"
    xdotool key --clearmodifiers ctrl+comma
    sleep 2
    xdotool mousemove 550 450 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5
    sleep 1
    return 0
  fi
  if [ "$1" = 2 ]; then
    say "the app came back to the login screen after a restart, so the session did not survive it"; fail=1; return 1
  fi
  targets=$(form_targets "$SHOT/$LABEL-$1-form.png") || { say "the sign-in form is on screen but its fields could not be read, so nothing below would be testing the switch"; fail=1; return 1; }
  { read -r fx1 fy1; read -r fx2 fy2; read -r fx3 fy3; read -r bx by; } <<<"$targets"
  xdotool mousemove "$fx1" "$fy1" click 1; xdotool key ctrl+a; xdotool type --delay 40 "http://127.0.0.1:$PORT"
  xdotool mousemove "$fx2" "$fy2" click 1; xdotool key ctrl+a; xdotool type --delay 40 'autodev'
  xdotool mousemove "$fx3" "$fy3" click 1; xdotool key ctrl+a; xdotool type --delay 40 'password123'
  xdotool mousemove "$bx" "$by" click 1
  sleep 8
  # Signing in is the one step whose failure used to show up two steps later as "the switch does not work". The login
  # screen is gone or it is not, and this says which.
  scrot -o "$SHOT/$LABEL-$1-signed-in.png"
  if form_present "$SHOT/$LABEL-$1-signed-in.png"; then
    say "sign-in did not happen: the sign-in form is still on screen, so the switch below was never reached"
    fail=1; return 1
  fi
  # Ctrl+, opens Settings, which is the one entry that does not depend on a click landing on a small icon.
  xdotool key --clearmodifiers ctrl+comma
  sleep 2
  xdotool mousemove 550 450 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5 click 5
  sleep 1
}

fail=0
say() { echo "$1"; }

# What is on the login screen, read from the picture: the three field boxes, then the accent-filled sign-in button.
FIELD_RGB="36,36,35"
ACCENT_RGB="143,180,232"

# Both readers below share this: the rows of the picture that are mostly one colour, grouped into bands. A row counts
# when at least `mincount` of its pixels match, which is what makes a row through the middle of a field still a field
# row: its text takes pixels out of the run without taking the field away.
scan_py() {
  cat <<'SCANPY'
import sys
from PIL import Image

path, field, accent = sys.argv[1], [int(v) for v in sys.argv[2].split(',')], [int(v) for v in sys.argv[3].split(',')]

def near(p, c, tol=6):
    return all(abs(p[i] - c[i]) <= tol for i in range(3))

def accent_like(p):
    # The button's fill moves with its state: it reads (143,180,232) at rest and (153,186,233) under the pointer. An
    # exact colour matched one of those and missed the other, so the test is the light blue itself, not a value of it.
    r, g, b = p
    return 120 <= r <= 200 and 150 <= g <= 215 and b >= 200

def bands(colour, mincount):
    im = Image.open(path).convert('RGB')
    same = accent_like if colour is accent else (lambda p: near(p, colour))
    rows = []
    for y in range(im.height):
        xs = [x for x in range(im.width) if same(im.getpixel((x, y)))]
        if len(xs) >= mincount:
            rows.append((y, min(xs), max(xs)))
    out = []
    for y, a, b in rows:
        if out and y - out[-1][-1][0] <= 2:
            out[-1].append((y, a, b))
        else:
            out.append([(y, a, b)])
    return [(min(r[0] for r in g), max(r[0] for r in g), min(r[1] for r in g), max(r[2] for r in g)) for g in out]
SCANPY
}

form_targets() {
  { scan_py; cat <<'MAINPY'
fields = bands(field, 200)
button = bands(accent, 250)
if len(fields) < 3 or not button:
    sys.exit(1)
for top, bottom, left, right in fields[:3]:
    print((left + right) // 2, (top + bottom) // 2)
top, bottom, left, right = button[0]
print((left + right) // 2, (top + bottom) // 2)
MAINPY
  } | python3 - "$1" "$FIELD_RGB" "$ACCENT_RGB"
}

# The same reading as a yes/no: three field bands and a wide accent band mean the login screen is still up.
form_present() {
  { scan_py; cat <<'MAINPY'
sys.exit(0 if len(bands(field, 200)) >= 3 and len(bands(accent, 250)) >= 1 else 1)
MAINPY
  } | python3 - "$1" "$FIELD_RGB" "$ACCENT_RGB"
}

if start_app 1; then
scrot -o "$SHOT/$LABEL-1-untouched.png"
if [ -e "$ENTRY" ]; then say "1 FAIL: an autostart entry exists before the switch was touched: $(cat "$ENTRY")"; fail=1; else say "1 ok: no autostart entry before the switch was touched"; fi

xdotool mousemove "$ON_X" "$SWITCH_Y" click 1
sleep 2
scrot -o "$SHOT/$LABEL-2-switch-on.png"
if [ ! -f "$ENTRY" ]; then
  say "2 FAIL: nothing wrote an entry at $ENTRY after a click at $ON_X,$SWITCH_Y; if the settings layout moved, the click missed the switch"; fail=1
else
  # An AppImage is a wrapper: BIN is AppRun, and the process it starts is usr/bin/kokogram inside the extraction. Asking
  # the kernel what is actually running answers the question for both an AppImage and a cargo build; asking for $BIN
  # named the wrapper and would have failed every AppImage run.
  want=$(for p in $(pgrep -x kokogram) $(pgrep -x AppRun); do readlink -f "/proc/$p/exe" 2>/dev/null; done | head -1)
  [ -n "$want" ] || want=$(readlink -f "$BIN")
  if grep -qF "$want" "$ENTRY"; then
    say "2 ok: the entry exists and names the running binary ($want)"
  elif grep -qF "$(readlink -f "$BIN")" "$ENTRY"; then
    say "2 ok: the entry exists and names the binary that was launched ($(readlink -f "$BIN"))"
  else
    say "2 FAIL: the entry names neither the running binary ($want) nor the one that was launched: $(cat "$ENTRY")"; fail=1
  fi
fi

kill $APP 2>/dev/null; wait $APP 2>/dev/null; sleep 2
if start_app 2; then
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

fi
fi
kill $APP $SRV $XVFB 2>/dev/null
wait 2>/dev/null
rm -rf "$HOME_DIR" "$DB"
echo "shots in $SHOT"
[ "$fail" = 0 ] && echo "autostart: every state matches its claim" || echo "autostart: something did not match"
exit "$fail"
