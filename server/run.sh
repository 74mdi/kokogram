#!/usr/bin/env sh
# Run the Kokogram server in the foreground on any machine with Bun.
#
#   sh server/run.sh
#
# Settings (environment): KOKOGRAM_BIND (default 0.0.0.0:8080), KOKOGRAM_DB
# (default ./kokogram.db), KOKOGRAM_TRUST_PROXY=1 behind a reverse proxy,
# KOKOGRAM_CORS_ORIGIN for a web client on another origin.
# Keep it running with whatever your host uses: a service manager, a
# container, tmux. The only state is the database file.
set -eu
cd "$(dirname "$0")"
if ! command -v bun >/dev/null 2>&1; then
  [ -x "$HOME/.bun/bin/bun" ] || { echo "Bun is not installed. Get it from https://bun.sh" >&2; exit 1; }
  PATH="$HOME/.bun/bin:$PATH"
fi
exec bun src/main.ts
