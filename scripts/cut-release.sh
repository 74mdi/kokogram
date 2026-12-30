#!/usr/bin/env bash
# Cut a release: bump the version, prove the tree builds exactly the way CI builds it, then tag and push.
#
# The locked build is here because of 0.12.25: Cargo.toml was bumped and committed without a build, Cargo.lock still named
# the previous version, and every CI job runs `cargo build --locked`, so android, linux and the iOS core all failed before
# compiling a line and publish had nothing to download. A version bump that forgets the lock now fails before the tag
# exists, which is the only place that failure is still free.
#
# --dry-run does every check and then puts the tree back: no commit, no tag, no push. A script that cuts releases and has
# never been run is a promise, not a tool, so this flag is what makes the checks themselves checkable.
set -euo pipefail

dry=0
args=()
for a in "$@"; do
  case "$a" in
    --dry-run) dry=1 ;;
    *) args+=("$a") ;;
  esac
done
set -- ${args[@]+"${args[@]}"}
ver=${1:?usage: cut-release.sh <version> "<tag sentence>" [--dry-run]}
sentence=${2:?usage: cut-release.sh <version> "<tag sentence>" [--dry-run]}
cd "$(dirname "$0")/.."

# One cut at a time. On 0.12.28 a cut whose harness call had been killed as "detached children terminated" was in fact
# still running in its own session; a second attempt raced it, found the bump already committed and exited, and the tag
# that shipped came from the run I had written off. A cut that cannot take this lock stops instead of racing.
# If a run is ever reported terminated, look at the repo first - tags, HEAD, the release assets - before retrying.
lock=.git/cut-release.lock
if ! mkdir "$lock" 2>/dev/null; then
  other=$(cat "$lock/pid" 2>/dev/null || echo "")
  if [ -n "$other" ] && kill -0 "$other" 2>/dev/null; then
    echo "another cut is running (lock $lock, pid $other); stopping rather than racing it" >&2
    exit 1
  fi
  # A cut that is killed outright leaves the lock behind. A lock whose process is gone is not a cut in progress.
  echo "taking over a lock left by pid ${other:-unknown}, which is not running" >&2
  rm -rf "$lock"
  mkdir "$lock" 2>/dev/null || { echo "could not take $lock" >&2; exit 1; }
fi
echo $$ >"$lock/pid"
trap 'rm -rf "$lock"' EXIT INT TERM

if [ -n "$(git status --porcelain)" ]; then
  echo "working tree is not clean; a cut starts from a committed tree" >&2
  exit 1
fi

# A release page is built from docs/release-notes.md, so a cut whose version has no section there publishes a page that
# describes an older version and says nothing about what shipped. 0.12.28 through 0.12.36 all did exactly that, and the
# page for 0.12.36 opened with 0.12.27's heading. The notes come first, and a cut without them stops before the tag.
if ! grep -qE "^Kokogram ${ver//./\\.} " docs/release-notes.md; then
  echo "docs/release-notes.md has no section for $ver: its release page would describe an older version" >&2
  exit 1
fi

python3 - "$ver" <<'PY'
import re, sys
v = sys.argv[1]
p = 'Cargo.toml'
s = open(p).read()
s2, n = re.subn(r'(?m)^version = "0\.12\.\d+"$', f'version = "{v}"', s, count=1)
if n != 1:
    sys.exit('Cargo.toml: no version line to bump')
open(p, 'w').write(s2)
print(f'Cargo.toml -> {v}')
PY

export PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$PATH"
echo "+ cargo build -p kokogram-client   (refreshes Cargo.lock to the new version)"
cargo build -p kokogram-client
echo "+ cargo build --locked -p kokogram-client   (what CI runs)"
cargo build --locked -p kokogram-client
echo "+ cargo test -p kokogram-ui"
cargo test -p kokogram-ui

if [ "$dry" = 1 ]; then
  git checkout -- Cargo.toml Cargo.lock
  echo "dry run: checks passed, Cargo.toml and Cargo.lock put back, nothing committed, tagged or pushed"
  exit 0
fi

git add -A
git -c user.name=74mdi -c user.email=74mdi@users.noreply.github.com commit -q -m "$ver"
git -c user.name=74mdi -c user.email=74mdi@users.noreply.github.com tag -a "v$ver" -m "Kokogram $ver: $sentence"
echo "tagged v$ver"
if [ -n "${KOKO_TOKEN:-}" ]; then
  git -c credential.helper='!f() { echo username=74mdi; echo password=$KOKO_TOKEN; }; f' push origin main --follow-tags
else
  echo "not pushed: set KOKO_TOKEN to push (git push origin main --follow-tags)"
fi
