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
# A device test that fails says why here: the app's own crash file and the log around it. Without this the only
# evidence is one line of JUnit output, which is what "no compose hierarchies found in the app" was last time.
if ! ./gradlew connectedDebugAndroidTest --no-daemon; then
  echo "::group::the app's own crash log, if it wrote one"
  adb shell run-as app.kokogram cat files/last-crash.txt 2>/dev/null || echo "(none)"
  echo "::endgroup::"
  echo "::group::logcat, filtered to this app and crashes"
  adb logcat -d -v brief 2>/dev/null | grep -Ei "kokogram|AndroidRuntime|FATAL|Compose|ActivityTaskManager.*MainActivity" | tail -300 || true
  echo "::endgroup::"
  exit 1
fi
