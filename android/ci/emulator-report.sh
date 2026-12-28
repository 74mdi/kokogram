#!/usr/bin/env bash
# Reads the instrumentation reports and says whether the device tests actually ran and passed.
#
# The emulator job has to mean "these tests executed", not "gradle finished". AGP writes one XML per test class, so
# reading the first file it finds can report a green run from one class while another class failed or never ran - the
# exact shape of a job that passes without testing the thing it claims. This counts every testcase in every report and
# names the file a failure came from.
#
# Each outcome gets its own sentence, because they are different problems: no report at all (nothing ran, usually a boot
# or install failure), a report with zero testcases (the runner started and found nothing to run), a failing test, and an
# erroring test.
set -uo pipefail

dir="${1:-android/app/build/outputs/androidTest-results}"
if [ ! -d "$dir" ]; then
  echo "::error::no report directory at $dir, so no instrumentation test ran"
  exit 1
fi

python3 - "$dir" <<'PY'
import glob, os, sys
import xml.etree.ElementTree as ET

root_dir = sys.argv[1]
files = sorted(glob.glob(os.path.join(root_dir, "**", "*.xml"), recursive=True))
if not files:
    print("::error::no instrumentation test report was produced under %s, so no test ran" % root_dir)
    sys.exit(1)

tests = 0
failures = []
errors = []
for path in files:
    try:
        tree = ET.parse(path).getroot()
    except Exception as exc:
        print("::error::%s is not a readable report: %s" % (path, exc))
        sys.exit(1)
    for case in tree.iter("testcase"):
        tests += 1
        name = "%s.%s" % (case.get("classname", "?"), case.get("name", "?"))
        if case.find("failure") is not None:
            failures.append((path, name))
        if case.find("error") is not None:
            errors.append((path, name))

print("reports: %d, testcases: %d, failures: %d, errors: %d" % (len(files), tests, len(failures), len(errors)))
for path, name in failures:
    print("  failed: %s (%s)" % (name, path))
for path, name in errors:
    print("  errored: %s (%s)" % (name, path))

if tests == 0:
    print("::error::the emulator job ran zero tests: %d report files, no testcases in any of them" % len(files))
    sys.exit(1)
if failures:
    print("::error::%d instrumentation test(s) failed" % len(failures))
    sys.exit(1)
if errors:
    print("::error::%d instrumentation test(s) errored" % len(errors))
    sys.exit(1)
print("every instrumentation test that ran passed")
PY
