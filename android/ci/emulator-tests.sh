#!/usr/bin/env bash
# Runs the instrumentation tests on the emulator this workflow booted.
#
# The android-emulator-runner action hands each line of `script:` to the shell on its own, so a loop written there
# is cut in half ("Syntax error: end of file unexpected"). The whole run lives here instead, where bash reads it as
# one script. A device that answers adb is not a device that has booted, so the boot is waited for rather than asked
# about once, and a boot that never finishes fails the job loudly.
#
# The pictures are pulled from here, while the emulator is alive and the app is still installed. They used to be
# pulled by a workflow step after this script, and that step never produced one file in four runs: by then the action
# has killed the emulator ("error: device offline") and Gradle has uninstalled the app whose files it read.
set -euo pipefail

# The repository root, taken before the cd below: the reassembler lives at <root>/android/ci, and the script runs from
# android/ once it gets to Gradle. Run 52802509999 failed on "can't open .../android/android/ci/reassemble-shot.py" - the
# guard did its job (it failed the run for the missing picture) but the path was mine, not the picture's.
root=$(cd "$(dirname "$0")/../.." && pwd)

SHOTS="${RUNNER_TEMP:-/tmp}/screens"
mkdir -p "$SHOTS"
: > "$SHOTS/frames.txt"

# pull_frame <name>: copy one picture out of the app's own files directory, and record the outcome either way, so a
# frame that is missing is named as missing instead of leaving the artifact empty and the run looking like it tried.
# run-as, not adb pull: on Android 11+ adb cannot read the app's external files directory, so a picture written
# there would exist on the device and read as missing here.
missing_frames=()

# The bookkeeping both routes share: pulled or rebuilt, a frame either exists or the run fails naming it.
frame_taken() {
  local keep=()
  for f in ${missing_frames[@]+"${missing_frames[@]}"}; do [ "$f" = "$1" ] || keep+=("$f"); done
  missing_frames=(${keep[@]+"${keep[@]}"})
}

frame_missing() {
  local seen=no
  for f in ${missing_frames[@]+"${missing_frames[@]}"}; do [ "$f" = "$1" ] && seen=yes; done
  [ "$seen" = yes ] || missing_frames+=("$1")
}
pull_frame() {
  local name="$1"
  # A PNG, not merely bytes: a missing file makes the device shell print "cat: files/x.png: No such file or directory"
  # to stdout, which a plain non-empty check reads as a taken frame. That is how run 52766699792 reported
  # "pin-sheet.png taken (52 bytes)" for a picture that did not exist.
  if adb exec-out run-as app.kokogram cat "files/$name" > "$SHOTS/$name" 2>/dev/null \
     && [ "$(head -c 8 "$SHOTS/$name" | od -An -tx1 | tr -d ' \n')" = "89504e470d0a1a0a" ]; then
    echo "frame $name taken ($(wc -c < "$SHOTS/$name") bytes)" | tee -a "$SHOTS/frames.txt"
  else
    local why="missing"
    if [ -s "$SHOTS/$name" ]; then why="not a PNG: $(head -c 60 "$SHOTS/$name" | tr -d '\n')"; fi
    rm -f "$SHOTS/$name"
    missing_frames+=("$name")
    echo "frame $name not taken ($why)" | tee -a "$SHOTS/frames.txt"
  fi
}

# pull_text <name>: a short note the tests write, pulled the same way a frame is, so the job can say what the app's own
# store held in each half instead of guessing why a session did not come back.
pull_text() {
  local name="$1"
  if adb exec-out run-as app.kokogram cat "files/$name" > "$SHOTS/$name" 2>/dev/null && [ -s "$SHOTS/$name" ] \
     && ! head -c 4 "$SHOTS/$name" | grep -q '^cat:'; then
    echo "note $name: $(tr '\n' ' ' < "$SHOTS/$name")" | tee -a "$SHOTS/frames.txt"
  else
    rm -f "$SHOTS/$name"
    echo "note $name not written" | tee -a "$SHOTS/frames.txt"
  fi
}

# rebuild_pin_shot: put the pin test's picture back together from logcat.
#
# It cannot be pulled from the device: the suite runs under AndroidX Test Orchestrator with clearPackageData=true, which
# wipes the app's data before every test, so the file the pin test wrote is gone by the time the run ends. Run
# 52801189580 is the evidence - the capture did not fail (it wrote no error file) and the pull still found nothing. The
# test streams the same bytes through logcat, and android/ci/reassemble-shot.py refuses a picture that is not whole.
rebuild_pin_shot() {
  adb logcat -d -s kokogram-shot:I > "$SHOTS/pin-sheet-logcat.txt" 2>/dev/null || true
  if python3 "$root/android/ci/reassemble-shot.py" "$SHOTS/pin-sheet-logcat.txt" "$SHOTS/pin-sheet.png" > "$SHOTS/pin-sheet-rebuild.txt" 2>&1; then
    local keep=()
    for f in ${missing_frames[@]+"${missing_frames[@]}"}; do [ "$f" = "pin-sheet.png" ] || keep+=("$f"); done
    missing_frames=(${keep[@]+"${keep[@]}"})
    echo "frame pin-sheet.png taken ($(wc -c < "$SHOTS/pin-sheet.png") bytes, rebuilt from logcat)" | tee -a "$SHOTS/frames.txt"
  else
    echo "frame pin-sheet.png not taken (logcat did not carry a whole picture: $(tr '\n' ' ' < "$SHOTS/pin-sheet-rebuild.txt" | head -c 200))" | tee -a "$SHOTS/frames.txt"
  fi
}

# Every picture the scenes stream out, in one place, because both outcomes need them: a failing run that took a picture and
# then threw it away is the same fault as a capture that only exists in the success path - the run that failed is the run
# whose picture is worth reading.
rebuild_scene_frames() {
  # The waiting row's two pictures, each on its own logcat tag so their chunks do not collide in the same stream: the row
  # waiting, and the same message after the other person opened the app on a device.
  rebuild_tagged_shot kokogram-shot-waiting waiting-row
  rebuild_tagged_shot kokogram-shot-done waiting-done
  rebuild_tagged_shot kokogram-shot-unprepared unprepared-row-shown
  rebuild_tagged_shot kokogram-shot-unprepared-done unprepared-row-discarded
  # The refusal scene: one picture, because the sentence and the row are one state.
  rebuild_tagged_shot kokogram-shot-refused refused-send
  # The typing line: there, and gone. Two pictures because the claim has two halves.
  rebuild_tagged_shot kokogram-shot-typing typing-shown
  rebuild_tagged_shot kokogram-shot-typing-cleared typing-cleared
  # A picture in a message: the thread as the sender sees it, and the same rule at both ends of the size range.
  rebuild_tagged_shot kokogram-shot-picture picture-sent
  rebuild_tagged_shot kokogram-shot-picture-small picture-small
  rebuild_tagged_shot kokogram-shot-picture-large picture-large
  # A profile picture drawn on the screen.
  rebuild_tagged_shot kokogram-shot-avatar avatar-received
}

# A failing run's pictures are copied under a name that says so, so nothing from a red run can be read as a green one's.
copy_frames_as_failed() {
  for f in waiting-row waiting-done unprepared-row-shown unprepared-row-discarded refused-send typing-shown typing-cleared picture-sent picture-small picture-large avatar-received; do
    if [ -s "$SHOTS/$f.png" ]; then
      cp "$SHOTS/$f.png" "$SHOTS/$f-failed.png"
      echo "frame $f-failed.png taken (the same bytes, under a name that says this run failed)" | tee -a "$SHOTS/frames.txt"
    fi
  done
}

# The waiting row's two pictures, each on its own logcat tag so their chunks do not collide in the same stream.
rebuild_tagged_shot() {
  local tag=$1 name=$2
  # The file first: a picture pulled whole cannot be a picture that was cut off. The logcat path stays as the fallback for
  # the case the platform refuses the collection, and it is the fallback that carries the chunk count.
  # The device name carries the test's own stamp as well as the run id, so the pull asks for this name in this run rather
  # than for one exact path. Exactly one file has to match: two would mean the name was taken twice in one run, which is a
  # thing to say rather than to pick from.
  local ondevice
  ondevice=$(adb shell ls "$SHOTS_DIR" 2>/dev/null | tr -d '\r' | grep -E "^$name(-.*)?-$RUNID\.png$" || true)
  local matches
  matches=$(printf '%s' "$ondevice" | grep -c . || true)
  if [ "$matches" = "1" ] && adb pull "$SHOTS_DIR/$ondevice" "$SHOTS/$name.png" >/dev/null 2>&1 \
     && [ "$(head -c 8 "$SHOTS/$name.png" | od -An -tx1 | tr -d ' \n')" = "89504e470d0a1a0a" ]; then
    frame_taken "$name.png"
    echo "frame $name.png taken ($(wc -c < "$SHOTS/$name.png") bytes, pulled from the device as a file: $ondevice)" | tee -a "$SHOTS/frames.txt"
    return 0
  fi
  if [ "$matches" != "0" ]; then
    echo "frame $name.png: $matches files on the device matched this name in run $RUNID, so none was chosen: $ondevice" | tee -a "$SHOTS/frames.txt"
  fi
  adb logcat -d -s "$tag":I > "$SHOTS/$name-logcat.txt" 2>/dev/null || true
  if python3 "$root/android/ci/reassemble-shot.py" "$SHOTS/$name-logcat.txt" "$SHOTS/$name.png" > "$SHOTS/$name-rebuild.txt" 2>&1; then
    frame_taken "$name.png"
    echo "frame $name.png taken ($(wc -c < "$SHOTS/$name.png") bytes, rebuilt from logcat)" | tee -a "$SHOTS/frames.txt"
  else
    frame_missing "$name.png"
    echo "frame $name.png not taken (logcat did not carry a whole picture: $(tr '\n' ' ' < "$SHOTS/$name-rebuild.txt" | head -c 200))" | tee -a "$SHOTS/frames.txt"
  fi
}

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

# A system dialog takes the window's focus, and the pin tests wait for the app's window to have focus before they drive
# anything: run 52766699792 failed both of them because "Pixel Launcher isn't responding" was on the screen, and the
# frame taken in the same run shows it. Hiding error dialogs changes no assertion about the app - a crash in the app
# still fails its test, and the crash file is still pulled.
adb shell settings put global hide_error_dialogs 1 || true
adb shell settings put secure anr_show_background 0 || true
# The pin test sends its picture through logcat, so the buffer starts empty: boot noise would otherwise be able to
# evict the lines before the run ends.
# A bigger ring buffer before anything runs: the privacy frame is a full-screen picture streamed through logcat as
# base64, and on the default buffer the end of the emission was already gone when the run read it back ("no b64 end
# line: the emission was cut off", run 52930744307). A frame that cannot be read back is a frame that is not there.
# 64M, not 16M: a scene frame is a full-screen picture streamed as base64 and the privacy frame lost two chunks at 16M under
# the load of sixteen tests. The buffer is the transport's only slack, and a frame that arrives short fails the run by name -
# which is honest, and still a run lost. Nothing else here reads logcat, so the cost is device memory during the sweep.
adb logcat -G 64M || true
adb logcat -c || true

# Where the scenes put their pictures, so they can be pulled as files instead of read out of a buffer that can lose chunks.
# Cleared before anything runs: the collection survives `pm clear`, so without this a run could pull a frame from an earlier
# run - whole, valid, and of the wrong thing. Every name carries this run's id, and the pull asks for that name, so a stale
# file cannot answer for a missing one.
RUNID="${GITHUB_RUN_ID:-local}"
SHOTS_DIR="/sdcard/Pictures/kokogram-shots"
adb shell rm -rf "$SHOTS_DIR" 2>/dev/null || true
echo "pictures directory cleared; this run is $RUNID"

cd "$(dirname "$0")/.."
# A device test that fails says why here: the app's own crash file and the log around it. Without this the only
# evidence is one line of JUnit output, which is what "no compose hierarchies found in the app" was last time.
#
# The privacy card has two halves and they need different worlds: one with the account answering, one with the server
# gone. The offline half runs below, after this script has stopped the server. It needs the session the online half's
# sign-in saved, and Gradle deletes that session when it uninstalls the app at the end of a connected run - which is
# exactly why the offline half sat forty seconds waiting for a session that could not arrive. The flag is AGP's own
# stable option (BooleanOption.ANDROID_TEST_LEAVE_APKS_INSTALLED_AFTER_RUN, default false), and it keeps the app and
# its data in place between the two runs.
LEAVE=-Pandroid.injected.androidTest.leaveApksInstalledAfterRun=true

if ! ./gradlew connectedDebugAndroidTest --no-daemon "$LEAVE" \
     -Pandroid.testInstrumentationRunnerArguments.runId="$RUNID" \
     -Pandroid.testInstrumentationRunnerArguments.notClass=app.kokogram.PrivacyOfflineDeviceTest; then
  echo "::group::the app's own crash log, if it wrote one"
  adb shell run-as app.kokogram cat files/last-crash.txt 2>/dev/null || echo "(none)"
  echo "::endgroup::"
  echo "::group::logcat, filtered to this app and crashes"
  adb logcat -d -v brief 2>/dev/null | grep -Ei "kokogram|AndroidRuntime|FATAL|Compose|ActivityTaskManager.*MainActivity" | tail -300 || true
  echo "::endgroup::"
  # A half that failed still shows what it drew: pull before the exit takes the device away.
  pull_frame pin-sheet.png
  # And when the pull finds nothing - the normal case, because the orchestrator wipes the app's data between tests - the
  # picture still comes out of logcat on a failing run. A capture that exists only when things go well is missing exactly
  # when it is needed: the first emulator run of the refusal scene failed and reported "pin-sheet.png not taken" while the
  # pin test had passed and its emission was sitting in the buffer. The copy carries a name that says this run failed, so
  # a picture in a red run's artifacts cannot be read as one from a green run.
  if [ ! -s "$SHOTS/pin-sheet.png" ]; then rebuild_pin_shot; fi
  if [ -s "$SHOTS/pin-sheet.png" ]; then
    cp "$SHOTS/pin-sheet.png" "$SHOTS/pin-sheet-failed.png"
    frame_taken pin-sheet-failed.png
    echo "frame pin-sheet-failed.png taken (the same bytes, under a name that says this run failed)" | tee -a "$SHOTS/frames.txt"
  fi
  rebuild_tagged_shot kokogram-shot-privacy privacy-online
  rebuild_scene_frames
  copy_frames_as_failed
  pull_text pin-sheet-error.txt
  pull_text session-check.txt
  exit 1
fi
# The sheet and the privacy card publish to the Pictures collection as well, so the pull comes first for them too.
pull_published() {
  local name=$1 ondevice matches
  ondevice=$(adb shell ls "$SHOTS_DIR" 2>/dev/null | tr -d '\r' | grep -E "^$name(-.*)?-$RUNID\.png$" || true)
  matches=$(printf '%s' "$ondevice" | grep -c . || true)
  if [ "$matches" = "1" ] && adb pull "$SHOTS_DIR/$ondevice" "$SHOTS/$name.png" >/dev/null 2>&1 \
     && [ "$(head -c 8 "$SHOTS/$name.png" | od -An -tx1 | tr -d ' \n')" = "89504e470d0a1a0a" ]; then
    frame_taken "$name.png"
    echo "frame $name.png taken ($(wc -c < "$SHOTS/$name.png") bytes, pulled from the device as a file: $ondevice)" | tee -a "$SHOTS/frames.txt"
    return 0
  fi
  return 1
}
pull_published pin-sheet || true
if [ ! -s "$SHOTS/pin-sheet.png" ]; then pull_frame pin-sheet.png; fi
if [ ! -s "$SHOTS/pin-sheet.png" ]; then rebuild_pin_shot; fi
pull_published privacy-online || true
if [ ! -s "$SHOTS/privacy-online.png" ]; then rebuild_tagged_shot kokogram-shot-privacy privacy-online; fi
# Streamed from logcat like the waiting row: the orchestrator wipes the app's data between tests, so a file this test
# writes is gone by the time the run ends - which is why this frame was reported missing while the test passed.
pull_text pin-sheet-error.txt
pull_text session-check.txt
# What the publish path did, in its own words, before anything is pulled: an insert the collection refused and an empty
# directory look identical from the pull's side, and the difference is the whole question.
adb logcat -d -s kokogram-shot-publish:I 2>/dev/null | tail -20 | tee -a "$SHOTS/frames.txt" || true
# And what the refusal scene saw of its own notice at the moment it took the picture: whether the notice was cleared
# before the capture or was never in the tree the capture reaches.
adb logcat -d -s kokogram-refusal:I 2>/dev/null | tail -10 | tee -a "$SHOTS/frames.txt" || true
echo "--- what is in $SHOTS_DIR on the device:" | tee -a "$SHOTS/frames.txt"
adb shell ls -l "$SHOTS_DIR" 2>&1 | tail -20 | tee -a "$SHOTS/frames.txt" || true

# The waiting row's picture comes out of its own tag whether or not the pull found anything, because under the
# orchestrator the file is always gone by now.
rebuild_scene_frames

# The same card with the server gone: the switches must not be drawn as the account's, and the card must say it could
# not ask. The online half above left a session on the device; this half runs in its own process, with the host's
# server stopped, so the app's ask really fails.
#
# clearPackageData=false is what lets that session exist at all. The suite runs under AndroidX Test Orchestrator with
# clearPackageData=true (android/app/build.gradle.kts), which wipes the app's data before every test - so the offline
# half began with an empty store every time, whatever the online half had saved. Run 52776658929 is the evidence: the
# online note read "saved ... token=64 chars reread=present" and the offline note read "none". The first half keeps the
# default; only this one asks the orchestrator to leave the app's data alone.
echo "stopping the server for the offline half"
pkill -f 'server/src/main.ts' || true
sleep 2
if ! curl -fsS --max-time 2 http://127.0.0.1:18090/healthz > /dev/null 2>&1; then
  echo "server is down"
else
  echo "::error::the server is still answering, so the offline half would prove nothing"
  exit 1
fi
if ! ./gradlew connectedDebugAndroidTest --no-daemon "$LEAVE" -Pandroid.testInstrumentationRunnerArguments.clearPackageData=false -Pandroid.testInstrumentationRunnerArguments.class=app.kokogram.PrivacyOfflineDeviceTest; then
  echo "::group::logcat for the offline half"
  adb logcat -d -v brief 2>/dev/null | grep -Ei "kokogram|AndroidRuntime|FATAL|Compose" | tail -200 || true
  echo "::endgroup::"
  pull_frame privacy-offline.png
  pull_text session-check.txt
  exit 1
fi
pull_frame privacy-offline.png
pull_text session-check.txt
# A frame that is missing is a failed run, not a note: the job exists to photograph these screens, and a green run with
# no picture is the thing that let this step lie for four runs. Named individually so the log says which one.
if [ ${#missing_frames[@]} -gt 0 ]; then
  echo "::error::these frames were not taken: ${missing_frames[*]}"
  exit 1
fi
echo "both halves of the privacy card ran, and every frame was taken"
