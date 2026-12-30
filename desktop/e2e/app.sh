#!/usr/bin/env bash
# Starting and stopping the released desktop app, for the drives that type into it.
#
# The AppImage is a wrapper: it execs `kokogram`, and from then on the process does not answer to the name the drive
# launched. A drive that keeps the wrapper's pid, or kills by name, leaves the app running - and the next drive on the same
# display finds a signed-in window that is not its own. That is exactly what happened in desktop-shots, where three drives
# share one display: the toast drive found another drive's chat list and reported that the app had no sign-in form.
#
# So the app is started in its own process group and the group is killed. The name is the one thing an AppImage changes;
# the group is not.
#
# Usage, in a drive that has already set BIN and SHOT:
#   source "$(dirname "$0")/app.sh"
#   app_start /tmp/home-somewhere          # HOME for this app; stdout and stderr go to $SHOT/app.log
#   ...
#   app_kill
#
# `set -m` gives each background job its own process group; without it the app would share the script's group and the kill
# below would take the script with it.
set -m

APP_PGID=""

# app_start <home> [log file] [extra env assignments...]: starts the app in its own group, remembers the group in APP_PGID
# and prints it, so a drive with two apps can keep both.
app_start() {
  local home=$1 log=${2:-$SHOT/app.log}
  shift 2 2>/dev/null || shift 1
  env HOME="$home" "$@" "$BIN" >"$log" 2>&1 &
  APP_PGID=$!
  disown "$APP_PGID" 2>/dev/null || true
  printf '%s\n' "$APP_PGID"
}

# app_kill [pgid]: kills that process group, or the one app_start remembered.
app_kill() {
  local pg=${1:-$APP_PGID}
  [ -n "$pg" ] || return 0
  kill -TERM -"$pg" 2>/dev/null
  sleep 1
  kill -KILL -"$pg" 2>/dev/null
  wait "$pg" 2>/dev/null || true
  [ "$pg" = "$APP_PGID" ] && APP_PGID=""
  return 0
}

# Any app left on this display from an earlier run, whoever started it. By process group, not by name: the drives all start
# the same wrapper and none of them can tell the survivors apart by what they are called.
app_kill_strays() {
  pkill -x AppRun 2>/dev/null
  pkill -x kokogram 2>/dev/null
  pkill -x kokogram-client 2>/dev/null
  sleep 1
}

# provenance: says in the run's own output which binary this drive is launching, and which process is running it.
#
# Written because two frames from different builds came out byte-identical - the window size, theme and font are the same,
# and scrot writes no timestamp - so a frame's bytes cannot say which binary drew it. What can: the path, its hash checked
# against the release's SHA256SUMS, and the exe the running process reports, which for an AppImage is inside the
# extraction the wrapper made (/tmp/appimage_extracted_*/usr/bin/kokogram) and cannot be a debug build's target/debug path.
# Call it after app_start, and call mark_frame at the end of a published-binary drive so the run leaves one frame whose
# pixels are its own.
provenance() {
  echo "=== binary this run launches"
  echo "BIN=$BIN"
  sha256sum "$BIN" 2>/dev/null
  if [ -f /downloads/SHA256SUMS ]; then
    ( cd /downloads && grep -F "$(basename "$BIN")" SHA256SUMS > /tmp/proof.sums && sha256sum -c /tmp/proof.sums )
  else
    echo "no /downloads/SHA256SUMS next to the binary: hash above is not checked against the release"
  fi
  echo "=== the running app process"
  local p e
  for p in $(pgrep -x kokogram 2>/dev/null) $(pgrep -x kokogram-client 2>/dev/null); do
    # A process that died between the pgrep and the readlink prints nothing rather than "exe=" - an empty line in this
    # output is worse than no line, because it invites the reader to wonder which entry is the app.
    e=$(readlink "/proc/$p/exe" 2>/dev/null || true)
    [ -n "$e" ] && echo "pid=$p exe=$e"
  done
}

# mark_frame <shot path> [composer y]: types a marker that only this run could have typed into the composer and captures
# it. The frame's bytes are then unique to the run, and the text in it names the run's own clock.
mark_frame() {
  local out=$1 y=${2:-692}
  local before=/tmp/mark-before.png
  local mark="proof $(date +%H:%M:%S) $MARK_TAG"
  local mid=/tmp/mark-mid.png
  scrot -o "$before"
  xdotool mousemove 500 "$y" click 1
  sleep 1
  # Between the click and the typing: the click itself can change the screen (it dismisses an open card, which dims the
  # chat behind it), and only the typing is the marker. Comparing against this frame is what makes the guard about the
  # marker rather than about the click.
  scrot -o "$mid"
  xdotool type --delay 60 "$mark"
  sleep 2
  scrot -o "$out"
  # A marker frame is only worth anything if the marker is in it. A whole-screen comparison passed a frame with no marker
  # in it twice on the picture drive: once with no chat open, and once when the click dismissed an open card and the typing
  # had nowhere to go. markcheck.py compares the composer field, which is where the marker is typed and the only place it
  # can show.
  if ! python3 "$(dirname "${BASH_SOURCE[0]}")/markcheck.py" "$mid" "$out"; then
    return 1
  fi
  echo "MARK=$mark"
  sha256sum "$out"
}

# A stack of header strips for reading several frames at once, always at the FULL width of the frame.
# A crop that cuts the header's control column turns a true statement into a false flag: on 0.12.28 a strip cropped at
# x=1010 cut the archive button off, and the missing control was reported as a defect that did not exist. So the crop runs
# from the left edge to the right edge, and a frame too narrow to hold the whole header is refused rather than cropped.
# Usage: stack_strips OUT LABEL=FRAME [LABEL=FRAME ...]
stack_strips() {
  local out=$1; shift
  python3 - "$out" "$@" <<'PY'
import sys
from PIL import Image, ImageDraw
out, items = sys.argv[1], [a.split('=', 1) for a in sys.argv[2:]]
rows = []
for lab, fn in items:
    im = Image.open(fn).convert('RGB')
    if im.width < 1000:
        sys.exit(f"STACK REFUSED: {fn} is {im.width}px wide, too narrow to hold the header's control column")
    rows.append((lab, im.crop((0, 8, im.width, 110))))
h = sum(c.height for _, c in rows)
w = max(c.width for _, c in rows)
o = Image.new('RGB', (w, h), (0, 0, 0))
y = 0
for lab, c in rows:
    o.paste(c, (0, y))
    y += c.height
d = ImageDraw.Draw(o)
y = 0
for lab, c in rows:
    d.text((4, y + 2), lab, fill=(120, 255, 120))
    y += c.height
o.save(out)
print(f"{out} {o.size[0]}x{o.size[1]}")
PY
}

# Start an X display for a drive. The old Xvfb is waited for rather than assumed dead: removing /tmp/.X11-unix/X99 while a
# dying server still holds it makes the next Xvfb fail to bind, and the app then dies with XOpenDisplayFailed - which is
# how two mention drives were lost in a row. Sets DISPLAY and XVFB_PID; display_stop ends it.
display_start() {
  local d=${1:-:99} w=${2:-1280} h=${3:-800} n=${1#:}
  pkill -x Xvfb 2>/dev/null
  for _ in $(seq 1 20); do pgrep -x Xvfb >/dev/null || break; sleep 0.5; done
  rm -f "/tmp/.X${n}-lock" "/tmp/.X11-unix/X${n}"
  sleep 1
  Xvfb "$d" -screen 0 "${w}x${h}x24" >"/tmp/xvfb-${n}.log" 2>&1 &
  XVFB_PID=$!
  export DISPLAY=$d
  for _ in $(seq 1 40); do
    if xdotool getdisplaygeometry >/dev/null 2>&1; then sleep 2; return 0; fi
    sleep 0.5
  done
  echo "DISPLAY FAILED: no display on $d after 20s" >&2
  cat "/tmp/xvfb-${n}.log" >&2
  return 1
}
display_stop() { [ -n "${XVFB_PID:-}" ] && kill "$XVFB_PID" 2>/dev/null; unset XVFB_PID; return 0; }
