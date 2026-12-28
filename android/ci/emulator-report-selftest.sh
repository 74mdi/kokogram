#!/usr/bin/env bash
# Checks that the emulator report guard says what it means, on fixtures instead of on a run.
#
# The guard is what turns "gradle finished" into "these tests ran and passed", so a mistake in it is a green job that
# proves nothing - the failure this job has already had once. Its cases are cheap to state and expensive to discover
# late, so each one is a fixture here: a real orchestrator report (taken from run 52238482725 on 2026-12-28, which
# executed seven tests with none failing), a second file whose only test fails, a report with no testcases, and a
# directory that does not exist. Each case asserts both the exit code and the sentence the guard prints, because the
# sentence is what a person reads when a run goes red.
#
# Needs only bash and python3, so it runs on every push rather than waiting for an emulator.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
guard="$here/emulator-report.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

failures=0
# check <name> <expected exit> <expected text> <dir>
check() {
  local name="$1" want_exit="$2" want_text="$3" dir="$4" out got
  out=$(bash "$guard" "$dir" 2>&1)
  got=$?
  if [ "$got" -ne "$want_exit" ]; then
    echo "::error::the report guard exited $got for the case \"$name\", expected $want_exit"
    printf '%s\n' "$out" | sed 's/^/    /'
    failures=$((failures + 1))
    return
  fi
  if ! printf '%s\n' "$out" | grep -qF -- "$want_text"; then
    echo "::error::the report guard's \"$name\" case did not say: $want_text"
    printf '%s\n' "$out" | sed 's/^/    /'
    failures=$((failures + 1))
    return
  fi
  echo "ok: $name (exit $got)"
  printf '%s\n' "$out" | tail -3 | sed 's/^/    /'
}

mkdir -p "$work/green/connected/debug" "$work/second-file-fails/connected/debug" "$work/zero-tests/connected/debug"

# A real orchestrator report: one XML for the whole run, seven testcases, nothing failing.
cp "$here/fixtures/orchestrator-run-green.xml" "$work/green/connected/debug/TEST-emulator-5554 - 14-_app-.xml"
check "a green orchestrator report" 0 "every instrumentation test that ran passed" "$work/green"

# The same green file, plus a second file whose one test failed. This is the case the old guard could not see: it read
# the first XML it found and never opened the rest.
cp "$here/fixtures/orchestrator-run-green.xml" "$work/second-file-fails/connected/debug/TEST-emulator-5554 - 14-_app-.xml"
cat > "$work/second-file-fails/connected/debug/TEST-emulator-5554 - 15-_app-.xml" <<'XML'
<?xml version='1.0' encoding='UTF-8' ?>
<testsuite name="app.kokogram.MentionImeTest" tests="2" failures="1" errors="0" skipped="0" time="4.0">
  <testcase classname="app.kokogram.MentionImeTest" name="one" time="2.0"/>
  <testcase classname="app.kokogram.MentionImeTest" name="two" time="2.0">
    <failure message="the field lost the text">assertion failed</failure>
  </testcase>
</testsuite>
XML
check "a failure in a second report file" 1 "instrumentation test(s) failed" "$work/second-file-fails"

# A report that exists and holds nothing: the runner started and found no test to run.
cat > "$work/zero-tests/connected/debug/TEST-emulator-5554 - 14-_app-.xml" <<'XML'
<?xml version='1.0' encoding='UTF-8' ?>
<testsuite name="app.kokogram" tests="0" failures="0" errors="0" skipped="0"/>
XML
check "a report with no testcases" 1 "ran zero tests" "$work/zero-tests"

# No report at all: the boot or the install failed before a test could start.
check "no report directory" 1 "no report directory at" "$work/absent"

if [ "$failures" -gt 0 ]; then
  echo "::error::$failures of the report guard's cases did not behave as they should"
  exit 1
fi
echo "the report guard behaves as intended in all four cases"
