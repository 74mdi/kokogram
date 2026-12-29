#!/usr/bin/env bash
# Fails when a screen in the Android client draws something nobody draws.
#
# The defect this guards is the one that bit twice in one night: state set on the model and a composable written to show it,
# but the composable is never called from any screen, so the person never sees it. A definition is not a drawing. This only
# proves a caller exists somewhere; it cannot prove the caller is the screen that should have it, and it does not try.
set -euo pipefail
cd "$(dirname "$0")/../app/src/main/java/app/kokogram"

found=0
while read -r file fn; do
  # A composable's own definition does not count as a caller, and neither does an argument name in a call (`Notice = ...`).
  calls=$(grep -rn "\b$fn(" . --include='*.kt' | grep -v "fun $fn(" || true)
  if [ -z "$calls" ]; then
    echo "never called: $fn ($file)"
    found=$((found + 1))
  fi
done < <(grep -rn '^\(internal \)\?\(private \)\?fun [A-Z][A-Za-z]*(' . --include='*.kt' | sed -E 's|^([^:]+):[0-9]+:.*fun ([A-Za-z]+)\(.*|\1 \2|')

if [ "$found" -gt 0 ]; then
  echo "$found composable(s) nothing draws"
  exit 1
fi
echo "every composable in the Android client has a caller"
