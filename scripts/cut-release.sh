#!/usr/bin/env bash
# Cut a release: bump the version, prove the tree builds exactly the way CI builds it, then tag and push.
#
# The locked build is here because of 0.12.25: Cargo.toml was bumped and committed without a build, Cargo.lock still named
# the previous version, and every CI job runs `cargo build --locked`, so android, linux and the iOS core all failed before
# compiling a line and publish had nothing to download. A version bump that forgets the lock now fails before the tag
# exists, which is the only place that failure is still free.
set -euo pipefail
ver=${1:?usage: cut-release.sh <version> "<tag sentence>"}
sentence=${2:?usage: cut-release.sh <version> "<tag sentence>"}
cd "$(dirname "$0")/.."

python3 - "$ver" <<'PY'
import sys
v = sys.argv[1]
p = 'Cargo.toml'
s = open(p).read()
import re
s2, n = re.subn(r'(?m)^version = "0\.12\.\d+"$', f'version = "{v}"', s, count=1)
if n != 1:
    sys.exit('Cargo.toml: no version line to bump')
open(p, 'w').write(s2)
print(f'Cargo.toml -> {v}')
PY

export PATH="$HOME/.cargo/bin:$HOME/.bun/bin:$PATH"
# Refreshes Cargo.lock to the new version.
cargo build -p kokogram-client
# What CI runs, and the reason this script exists: no lock drift past this line.
cargo build --locked -p kokogram-client
cargo test -p kokogram-ui

git add -A
git -c user.name=74mdi -c user.email=74mdi@users.noreply.github.com commit -q -m "$ver"
git -c user.name=74mdi -c user.email=74mdi@users.noreply.github.com tag -a "v$ver" -m "Kokogram $ver: $sentence"
echo "tagged v$ver"
if [ -n "${KOKO_TOKEN:-}" ]; then
  git -c credential.helper='!f() { echo username=74mdi; echo password=$KOKO_TOKEN; }; f' push origin main --follow-tags
else
  echo "not pushed: set KOKO_TOKEN to push (git push origin main --follow-tags)"
fi
