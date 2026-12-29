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
