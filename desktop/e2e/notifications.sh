#!/usr/bin/env bash
# Drives the desktop's notification rule on a released binary, with a second account that has no window.
#
# The sentence this checks, from the desktop's Settings: "Notifications show the sender and the message by default, and only
# for chats you are not looking at." The rule lives in the core and is decided from the foreground chat the client tells it
# about, so what is really under test is the client's wiring.
#
# Three states, one message each:
#   A  nothing open, window focused        -> a notification, and the message is NOT marked read
#   B  chat open, window focused           -> no notification, and the message IS marked read
#   C  chat open, window in the background -> a notification, and the message is NOT marked read
#
# How each piece works:
#   * the second account is `second-account/`, a core with no UI; it sends and then prints whether the desktop marked its
#     message read, which is the receipt a picture cannot show;
#   * the notifier is a `notify-send` script first on PATH that records its arguments, because a machine running this has no
#     notification daemon to look at;
#   * the click that opens the chat is asserted on the pixels: the header must stop saying the note-to-self name. A missed
#     click fails the run instead of producing output that looks fine.
#
# What it needs: Xvfb, xdotool, scrot, python3 with PIL, bun, cargo. What it refuses to continue without: the click landing,
# which is checked before anything is sent in state B.
#
# Usage: BIN=/path/to/AppRun LABEL=v0.12.19 ./notifications.sh
set -uo pipefail
BIN=${BIN:?set BIN to the AppRun of an extracted release AppImage}
LABEL=${LABEL:?set LABEL to the version being driven}
ROW_Y=${ROW_Y:-84}     # the second row of the chat list on a 900x700 screen with the app's own 1100x720 window
NOTICE_X=${NOTICE_X:-208}  # the new-device notice's close button, when that notice is up
NOTICE_Y=${NOTICE_Y:-98}
SHOT=${SHOT:-/tmp/desk-e2e}
mkdir -p "$SHOT" /tmp/fakebin
export DISPLAY=:99
pkill -f 'Xvfb :99' 2>/dev/null
# By process name, not by command line: `pkill -f kokogram` also matches the shell that ran this script, and takes the
# run down with it.
pkill -x AppRun 2>/dev/null
pkill -x kokogram-client 2>/dev/null
sleep 1
# A display left behind by an interrupted run keeps its lock, and Xvfb then exits without saying so.
rm -f /tmp/.X99-lock
Xvfb :99 -screen 0 900x700x24 >/dev/null 2>&1 &
XVFB=$!
for _ in $(seq 1 20); do DISPLAY=:99 xdotool getdisplaygeometry >/dev/null 2>&1 && break; sleep 0.5; done
if ! DISPLAY=:99 xdotool getdisplaygeometry >/dev/null 2>&1; then echo "no display on :99, so nothing can be driven"; exit 1; fi

cat > /tmp/fakebin/notify-send <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >> /tmp/notify.log
EOF
chmod +x /tmp/fakebin/notify-send
: > /tmp/notify.log

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
# Built into the repo's target directory so the core's dependencies are shared rather than compiled again: the first build
# of this tool alone is a minute, and the drive is only a minute more.
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/target}
cargo build --quiet --manifest-path "$here/second-account/Cargo.toml" || { echo "the second account did not build"; exit 1; }
SEND="$CARGO_TARGET_DIR/debug/second-account"

cd "$root"
rm -f /tmp/notif.db
KOKOGRAM_CORS_ORIGIN=http://127.0.0.1:4173 KOKOGRAM_BIND=127.0.0.1:18099 KOKOGRAM_DB=/tmp/notif.db KOKOGRAM_REG_BURST=20 \
  ~/.bun/bin/bun server/src/main.ts >/tmp/notif-server.log 2>&1 &
SRV=$!
trap 'kill $SRV $XVFB 2>/dev/null' EXIT
for _ in $(seq 1 30); do curl -sf http://127.0.0.1:18099/healthz >/dev/null && break; sleep 1; done
for u in deskdev peerdev; do
  curl -s -X POST -H 'Content-Type: application/json' -d "{\"username\":\"$u\",\"password\":\"password123\"}" \
    http://127.0.0.1:18099/api/register >/dev/null
done
rm -rf /tmp/homeA /tmp/homeB "/tmp/second-account-peerdev"
mkdir -p /tmp/homeA /tmp/homeB

click() { xdotool mousemove "$1" "$2" click 1; }
type() { xdotool type --delay 40 "$1"; }
send() { "$SEND" http://127.0.0.1:18099 peerdev deskdev "$1" 2>/dev/null | grep -E '^read:|^unread:'; }

HOME=/tmp/homeA PATH=/tmp/fakebin:$PATH "$BIN" >/tmp/notif-app.log 2>&1 &
APP=$!
sleep 6
WA=$(xdotool search --onlyvisible --name '[Kk]okogram' | tail -1)
xdotool windowmove "$WA" 0 0
xdotool windowfocus "$WA" 2>/dev/null || true
# The sign-in form is found in a screenshot: the window fits the display, so its rows move with the screen, and the
# coordinates this used to click moved with them. A missed click here used to surface later as "no notification".
scrot -o "$SHOT/$LABEL-0-signin.png"
targets=$(python3 "$here/signin.py" targets "$SHOT/$LABEL-0-signin.png") || {
  echo "the sign-in form could not be read off the screen, so nothing below would be testing the notification rule"; kill $APP 2>/dev/null; exit 1; }
{ read -r fx1 fy1; read -r fx2 fy2; read -r fx3 fy3; read -r bx by; } <<<"$targets"
click "$fx1" "$fy1"; xdotool key ctrl+a; type 'http://127.0.0.1:18099'
click "$fx2" "$fy2"; xdotool key ctrl+a; type 'deskdev'
click "$fx3" "$fy3"; xdotool key ctrl+a; type 'password123'
click "$bx" "$by"
sleep 15
scrot -o "$SHOT/$LABEL-0-signed-in.png"
if python3 "$here/signin.py" present "$SHOT/$LABEL-0-signed-in.png"; then
  echo "sign-in did not happen: the sign-in form is still on screen, so nothing below would be testing the notification rule"
  kill $APP 2>/dev/null
  exit 1
fi
# A device that has just signed in is told once about the account's other devices; that line covers the top of the list.
click "$NOTICE_X" "$NOTICE_Y"
sleep 2
scrot -o "$SHOT/$LABEL-0-list.png"

echo "== A: nothing open, window focused"
: > /tmp/notify.log
A_READ=$(send 'case A, nothing open')
sleep 2
A_NOTIFY=$(wc -l < /tmp/notify.log)
echo "notified=$A_NOTIFY $A_READ"

echo "== B: the chat open and focused"
scrot -o "$SHOT/$LABEL-1-before-open.png"
click 100 "$ROW_Y"
sleep 3
scrot -o "$SHOT/$LABEL-2-open.png"
LANDED=$(python3 - "$SHOT/$LABEL-1-before-open.png" "$SHOT/$LABEL-2-open.png" <<'EOF'
import sys
from PIL import Image, ImageChops
a = Image.open(sys.argv[1]).crop((260, 0, 520, 36))
b = Image.open(sys.argv[2]).crop((260, 0, 520, 36))
print('yes' if ImageChops.difference(a, b).getbbox() else 'no')
EOF
)
echo "the header changed after the click: $LANDED"
if [ "$LANDED" != "yes" ]; then
  echo "the click did not open the chat, so the rest of this run would prove nothing"
  kill $APP 2>/dev/null
  exit 1
fi
: > /tmp/notify.log
B_READ=$(send 'case B, chat open and focused')
sleep 2
B_NOTIFY=$(wc -l < /tmp/notify.log)
echo "notified=$B_NOTIFY $B_READ"
scrot -o "$SHOT/$LABEL-3-open-message.png"

echo "== C: the window in the background, that chat still open"
HOME=/tmp/homeB PATH=/tmp/fakebin:$PATH "$BIN" >/tmp/notif-app2.log 2>&1 &
APP2=$!
sleep 5
WB=$(xdotool search --onlyvisible --name '[Kk]okogram' | tail -1)
xdotool windowmove "$WB" 300 100
xdotool windowfocus "$WB" 2>/dev/null || true
sleep 1
: > /tmp/notify.log
C_READ=$(send 'case C, window in the background')
sleep 3
C_NOTIFY=$(wc -l < /tmp/notify.log)
echo "notified=$C_NOTIFY $C_READ"
scrot -o "$SHOT/$LABEL-4-background.png"

echo "== $LABEL"
echo "A nothing open:            notified=$A_NOTIFY (want >=1)  $A_READ (want unread)"
echo "B open and focused:        notified=$B_NOTIFY (want 0)    $B_READ (want read)"
echo "C open, in the background: notified=$C_NOTIFY (want >=1)  $C_READ (want unread)"
kill $APP $APP2 2>/dev/null
