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
# The privacy card has two halves and they need different worlds: one with the account answering, one with the server
# gone. The offline half runs below, after this script has stopped the server.
if ! ./gradlew connectedDebugAndroidTest --no-daemon -Pandroid.testInstrumentationRunnerArguments.notClass=app.kokogram.PrivacyOfflineDeviceTest; then
  echo "::group::the app's own crash log, if it wrote one"
  adb shell run-as app.kokogram cat files/last-crash.txt 2>/dev/null || echo "(none)"
  echo "::endgroup::"
  echo "::group::logcat, filtered to this app and crashes"
  adb logcat -d -v brief 2>/dev/null | grep -Ei "kokogram|AndroidRuntime|FATAL|Compose|ActivityTaskManager.*MainActivity" | tail -300 || true
  echo "::endgroup::"
  exit 1
fi

# The same card with the server gone. The online half above left a session on the device; this half runs in its own
# process, with the host's server stopped, so the app's ask really fails.
echo "stopping the server for the offline half"
pkill -f 'server/src/main.ts' || true
sleep 2
if ! curl -fsS --max-time 2 http://127.0.0.1:18090/healthz > /dev/null 2>&1; then
  echo "server is down"
else
  echo "::error::the server is still answering, so the offline half would prove nothing"
  exit 1
fi
if ! ./gradlew connectedDebugAndroidTest --no-daemon -Pandroid.testInstrumentationRunnerArguments.class=app.kokogram.PrivacyOfflineDeviceTest; then
  echo "::group::logcat for the offline half"
  adb logcat -d -v brief 2>/dev/null | grep -Ei "kokogram|AndroidRuntime|FATAL|Compose" | tail -200 || true
  echo "::endgroup::"
  exit 1
fi
echo "both halves of the privacy card ran"
