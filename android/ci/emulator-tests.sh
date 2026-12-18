#!/usr/bin/env bash
# Runs the instrumentation tests on the emulator this workflow booted.
#
# The android-emulator-runner action hands each line of `script:` to the shell on its own, so a loop written there
# is cut in half ("Syntax error: end of file unexpected"). The whole run lives here instead, where bash reads it as
# one script. A device that answers adb is not a device that has booted, so the boot is waited for rather than asked
# about once, and a boot that never finishes fails the job loudly.
set -euo pipefail

adb wait-for-device
booted=""
for _ in $(seq 1 60); do
  if [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ]; then
    booted=yes
    break
  fi
  sleep 5
done
if [ -z "$booted" ]; then
  echo "::error::the emulator did not finish booting in five minutes"
  exit 1
fi
echo "emulator booted"

cd "$(dirname "$0")/.."
./gradlew connectedDebugAndroidTest --no-daemon
