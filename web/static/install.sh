#!/usr/bin/env bash
# kokogram server installer. One script, two modes.
#
#   curl -fsSL https://kokogram.pages.dev/install.sh | sudo bash     service mode (Debian, systemd, root)
#   curl -fsSL https://kokogram.pages.dev/install.sh | bash          portable mode (any Linux or macOS, no root)
#
# Service mode is picked on its own when you are root on Debian with systemd. Anything else, or
# KOKOGRAM_MODE=portable, gets portable mode.
#
# Portable mode puts Bun and the latest release under ~/.kokogram (KOKOGRAM_HOME changes that), writes
# ~/.kokogram/start.sh and runs the server in the foreground. It listens on 0.0.0.0:$PORT (default 8080), keeps its
# database in ~/.kokogram/data, and never touches anything outside that folder. Keep it alive with whatever your
# host uses: a container command, a process manager, tmux. KOKOGRAM_START=0 installs without starting.
# KOKOGRAM_SRC=/path/to/checkout installs from a local checkout instead of a release.
#
# Service mode, in order:
#   1. checks this is Debian (or a Debian derivative) running systemd, as root
#   2. installs curl, unzip and ca-certificates with apt if they are missing
#   3. installs Bun into /opt/kokogram/bun, unless a Bun the service user can run is already installed
#   4. downloads the source of the latest kokogram release and keeps server/src
#   5. creates a "kokogram" system user (before step 3), /var/lib/kokogram for the database, /etc/kokogram.env for settings
#   6. installs and starts a systemd service named kokogram, so it survives reboots
#   7. installs /opt/kokogram/update.sh and a systemd timer that runs it every night, so the server
#      keeps itself on the latest release (turn that off with KOKOGRAM_AUTOUPDATE=0, see below)
#   8. prints the server link
#
# Updates: the timer (kokogram-update.timer, about 04:30 plus up to an hour of random delay) checks the
# latest release, and only when it is newer swaps the new files in, restarts the server (a second or
# two of downtime), checks /healthz, and puts the previous version back if the new one does not come up.
# Update right now with:  sudo /opt/kokogram/update.sh      See what it did:  journalctl -u kokogram-update
# Running this installer again also updates. Your database and /etc/kokogram.env are kept. Remove everything with:
#   sudo systemctl disable --now kokogram kokogram-update.timer && sudo rm -rf /opt/kokogram /etc/systemd/system/kokogram.service /etc/systemd/system/kokogram-update.* /etc/kokogram.env
# (the database in /var/lib/kokogram stays until you delete it yourself).
#
# Settings (set them before the command, after sudo):
#   KOKOGRAM_PORT=8080   port to listen on, first install only (default: first free port from 8080)
#   KOKOGRAM_AUTOUPDATE=0  no nightly updates (update by hand with /opt/kokogram/update.sh); 1 turns them back on.
#                      Left unset, a first install turns them on and a rerun keeps what you chose before.
#
# Why source and not a binary: the server is a few TypeScript files with no
# dependencies, so the release tarball is all it needs.
set -euo pipefail

REPO="74mdi/kokogram"
DIR=/opt/kokogram
DATA=/var/lib/kokogram
ENVFILE=/etc/kokogram.env
UNIT=/etc/systemd/system/kokogram.service
PORT="${KOKOGRAM_PORT:-}"
AUTO="${KOKOGRAM_AUTOUPDATE:-}"

say() { printf '\033[1m==> %s\033[0m\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

# Download with a progress bar. Gives up if the connection takes over 15 s, or if
# the speed stays under 10 KB/s for 30 s, so a bad network fails instead of hanging.
fetch() {
  curl -fL --progress-bar --connect-timeout 15 --speed-limit 10000 --speed-time 30 --retry 3 --retry-delay 2 -o "$2" "$1"
}

portable() {
  local home=${KOKOGRAM_HOME:-$HOME/.kokogram} arch tag t bun
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) arch=linux-x64; grep -qw avx2 /proc/cpuinfo 2>/dev/null || arch=linux-x64-baseline ;;
    Linux-aarch64 | Linux-arm64) arch=linux-aarch64 ;;
    Darwin-arm64) arch=darwin-aarch64 ;;
    Darwin-x86_64) arch=darwin-x64 ;;
    *) die "unsupported system $(uname -s) $(uname -m) (Bun runs on Linux and macOS, x86_64 or arm64)" ;;
  esac
  for c in curl tar unzip; do command -v "$c" >/dev/null || die "$c is required, install it first"; done
  case "${PORT:-8080}" in *[!0-9]*) die "PORT must be a number" ;; esac
  mkdir -p "$home/data"
  bun=$(command -v bun || true)
  if [ -z "$bun" ] && [ -x "$HOME/.bun/bin/bun" ]; then bun="$HOME/.bun/bin/bun"; fi
  if [ -z "$bun" ]; then
    say "Installing Bun into $home (about 40 MB)"
    t=$(mktemp -d)
    fetch "https://github.com/oven-sh/bun/releases/latest/download/bun-$arch.zip" "$t/bun.zip" || { rm -rf "$t"; die "could not download Bun, check your internet connection"; }
    unzip -q "$t/bun.zip" -d "$t"
    mkdir -p "$home/bun/bin"
    install -m 0755 "$t/bun-$arch/bun" "$home/bun/bin/bun"
    rm -rf "$t"
    bun="$home/bun/bin/bun"
  fi
  "$bun" --version >/dev/null 2>&1 || die "bun does not run here"
  rm -rf "$home/app.new"
  mkdir -p "$home/app.new"
  if [ -n "${KOKOGRAM_SRC:-}" ]; then
    [ -f "$KOKOGRAM_SRC/server/src/main.ts" ] || die "KOKOGRAM_SRC has no server/src/main.ts"
    cp -r "$KOKOGRAM_SRC/server/src" "$KOKOGRAM_SRC/server/package.json" "$home/app.new/"
    tag=local
  else
    say "Downloading the latest release"
    tag=$(curl -fsSIL --connect-timeout 15 --max-time 30 -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest")
    tag=${tag##*/}
    case "$tag" in v[0-9]*) ;; *) die "could not find the latest release ($tag)" ;; esac
    t=$(mktemp -d)
    fetch "https://github.com/$REPO/archive/refs/tags/$tag.tar.gz" "$t/src.tgz" || { rm -rf "$t"; die "could not download release $tag"; }
    tar -xzf "$t/src.tgz" -C "$t"
    cp -r "$t"/*/server/src "$t"/*/server/package.json "$home/app.new/"
    rm -rf "$t"
  fi
  rm -rf "$home/app"
  mv "$home/app.new" "$home/app"
  echo "$tag" >"$home/version"
  # Settings come from the environment at start time; these are only the defaults.
  cat >"$home/start.sh" <<START
#!/bin/sh
# Starts the kokogram server in the foreground. Override any KOKOGRAM_* setting from the environment.
cd "$home/app"
: "\${KOKOGRAM_BIND:=0.0.0.0:\${PORT:-8080}}"
: "\${KOKOGRAM_DB:=$home/data/kokogram.db}"
export KOKOGRAM_BIND KOKOGRAM_DB
exec "$bun" src/main.ts
START
  chmod 0755 "$home/start.sh"
  say "kokogram $tag is installed in $home"
  printf '  Start it:  %s/start.sh\n  Database:  %s/data/kokogram.db\n' "$home" "$home"
  printf '  It speaks plain http. Put HTTPS (a reverse proxy) in front of it and set KOKOGRAM_TRUST_PROXY=1 before real use.\n'
  printf '  Update by running this installer again. Your database is kept.\n'
  [ "${KOKOGRAM_START:-1}" = 0 ] || exec "$home/start.sh"
  exit 0
}

service_ok() {
  [ "$(id -u)" -eq 0 ] && [ "$(uname -s)" = Linux ] && [ -d /run/systemd/system ] && [ -r /etc/os-release ] || return 1
  case " $(. /etc/os-release; echo "${ID:-} ${ID_LIKE:-}") " in *" debian "*) return 0 ;; esac
  return 1
}
case "${KOKOGRAM_MODE:-}" in
  portable) portable ;;
  service) ;;
  "") service_ok || portable ;;
  *) die "KOKOGRAM_MODE must be service or portable" ;;
esac

[ "$(id -u)" -eq 0 ] || die "run as root: curl -fsSL https://kokogram.pages.dev/install.sh | sudo bash"
[ "$(uname -s)" = Linux ] || die "Linux only"
case "$(uname -m)" in x86_64 | aarch64) ;; *) die "unsupported CPU $(uname -m) (Bun needs x86_64 or aarch64)" ;; esac
. /etc/os-release 2>/dev/null || die "cannot read /etc/os-release"
case " ${ID:-} ${ID_LIKE:-} " in *" debian "*) ;; *) die "Debian only for now (this is ${PRETTY_NAME:-unknown})" ;; esac
[ -d /run/systemd/system ] || die "systemd is not running here"
case "$PORT" in *[!0-9]*) die "KOKOGRAM_PORT must be a number" ;; esac
case "$AUTO" in "" | 0 | 1) ;; *) die "KOKOGRAM_AUTOUPDATE must be 0 or 1" ;; esac

say "Installing prerequisites"
need=""
for c in curl unzip tar; do command -v "$c" >/dev/null || need="$need $c"; done
[ -e /etc/ssl/certs/ca-certificates.crt ] || need="$need ca-certificates"
if [ -n "$need" ]; then
  apt-get update -qq
  # shellcheck disable=SC2086
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq $need >/dev/null
fi


# Bun comes from its GitHub release (what bun.sh itself uses), and from the npm
# registry as a fallback. Both are the official build; no installer script is run.
install_bun() {
  local arch pkg url t
  case "$(uname -m)" in
    x86_64) arch=x64; grep -qw avx2 /proc/cpuinfo || arch=x64-baseline ;;
    aarch64) arch=aarch64 ;;
  esac
  t=$(mktemp -d)
  if fetch "https://github.com/oven-sh/bun/releases/latest/download/bun-linux-$arch.zip" "$t/bun.zip"; then
    unzip -q "$t/bun.zip" -d "$t"
    mkdir -p "$DIR/bun/bin"
    install -m 0755 "$t/bun-linux-$arch/bun" "$DIR/bun/bin/bun"
  else
    say "GitHub download failed, trying the npm registry"
    pkg="@oven/bun-linux-$arch"
    url=$(curl -fsS --connect-timeout 15 --max-time 30 "https://registry.npmjs.org/$pkg/latest" | grep -o '"tarball":"[^"]*"' | head -n 1 | cut -d'"' -f4) || true
    [ -n "$url" ] || { rm -rf "$t"; die "could not download Bun from GitHub or npm; check your internet connection"; }
    fetch "$url" "$t/bun.tgz" || { rm -rf "$t"; die "could not download Bun; check your internet connection"; }
    tar -xzf "$t/bun.tgz" -C "$t"
    mkdir -p "$DIR/bun/bin"
    install -m 0755 "$t/package/bin/bun" "$DIR/bun/bin/bun"
  fi
  rm -rf "$t"
}

# The service runs as the kokogram user, so a Bun is only reusable if that user can run it.
id kokogram >/dev/null 2>&1 || useradd --system --home-dir "$DATA" --shell /usr/sbin/nologin kokogram
BUN=""
for c in "$DIR/bun/bin/bun" "$(command -v bun || true)"; do
  case "$c" in "" | /home/* | /root/*) continue ;; esac
  if runuser -u kokogram -- "$c" --version >/dev/null 2>&1; then BUN=$c; break; fi
done
if [ -n "$BUN" ]; then
  say "Using the Bun that is already installed ($BUN $("$BUN" --version))"
else
  say "Installing Bun (about 40 MB)"
  install_bun
  BUN="$DIR/bun/bin/bun"
  runuser -u kokogram -- "$BUN" --version >/dev/null 2>&1 || die "bun did not install"
fi

say "Setting up the service"
install -d -o kokogram -g kokogram -m 0750 "$DATA"
if [ ! -f "$ENVFILE" ]; then
  if [ -z "$PORT" ]; then
    # Take the first free port from 8080 up, so an existing service is never fought over.
    PORT=8080
    while ss -ltn 2>/dev/null | awk '{print $4}' | grep -q ":$PORT\$"; do PORT=$((PORT + 1)); done
  fi
  cat >"$ENVFILE" <<EOF
KOKOGRAM_BIND=0.0.0.0:$PORT
KOKOGRAM_DB=$DATA/kokogram.db
# Set to 1 only when a reverse proxy you control sits in front of the server.
KOKOGRAM_TRUST_PROXY=0
# KOKOGRAM_CORS_ORIGIN=
EOF
fi
cat >"$UNIT" <<EOF
[Unit]
Description=kokogram server (Bun)
After=network-online.target
Wants=network-online.target

[Service]
User=kokogram
Group=kokogram
EnvironmentFile=$ENVFILE
WorkingDirectory=$DIR/app
ExecStart=$BUN src/main.ts
Restart=on-failure
RestartSec=2
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=$DATA

[Install]
WantedBy=multi-user.target
EOF
# update.sh does the download, the swap, the restart and the health check. The installer and the nightly
# timer both run it, so there is one code path to trust.
cat >"$DIR/update.sh" <<'UPD'
#!/usr/bin/env bash
# Moves the kokogram server to the latest release. Run by kokogram-update.timer, or by hand: sudo /opt/kokogram/update.sh
# --force reinstalls even when the version is already the latest.
set -euo pipefail
REPO="74mdi/kokogram"
DIR=/opt/kokogram
ENVFILE=/etc/kokogram.env
say() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
[ "$(id -u)" -eq 0 ] || die "run as root: sudo $0"

fetch() {
  curl -fL --progress-bar --connect-timeout 15 --speed-limit 10000 --speed-time 30 --retry 3 --retry-delay 2 -o "$2" "$1"
}
healthy() {
  local bind port
  bind=$(sed -n 's/^KOKOGRAM_BIND=//p' "$ENVFILE" | tail -n 1)
  port=${bind##*:}
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    if systemctl is-active --quiet kokogram && curl -fsS -o /dev/null "http://127.0.0.1:$port/healthz" 2>/dev/null; then return 0; fi
    sleep 1
  done
  return 1
}

TAG=$(curl -fsSIL --connect-timeout 15 --max-time 30 -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest")
TAG=${TAG##*/}
case "$TAG" in v[0-9]*) ;; *) die "could not find the latest release ($TAG)" ;; esac
cur=$(cat "$DIR/version" 2>/dev/null || true)
if [ "$TAG" = "$cur" ] && [ "${1:-}" != "--force" ] && [ -f "$DIR/app/src/main.ts" ]; then
  say "kokogram $cur is already the latest"
  exit 0
fi

say "Downloading kokogram $TAG${cur:+ (running $cur)}"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fetch "https://github.com/$REPO/archive/refs/tags/$TAG.tar.gz" "$tmp/src.tgz" || die "could not download release $TAG"
tar -xzf "$tmp/src.tgz" -C "$tmp" --wildcards '*/server/src' '*/server/package.json'
srv=$(echo "$tmp"/*/server)
[ -f "$srv/src/main.ts" ] || die "release $TAG has no Bun server"

# Stage next to the live copy, then swap with two renames, so the server only stops for the restart.
rm -rf "$DIR/app.new" "$DIR/app.prev"
mkdir -p "$DIR/app.new"
cp -r "$srv/src" "$srv/package.json" "$DIR/app.new/"
[ ! -d "$DIR/app" ] || mv "$DIR/app" "$DIR/app.prev"
mv "$DIR/app.new" "$DIR/app"
echo "$TAG" >"$DIR/version"

say "Restarting"
systemctl restart kokogram
if healthy; then
  say "kokogram $TAG is running"
  exit 0
fi
journalctl -u kokogram -n 20 --no-pager >&2 || true
if [ -d "$DIR/app.prev" ]; then
  say "$TAG did not come up, putting ${cur:-the previous version} back"
  rm -rf "$DIR/app"
  mv "$DIR/app.prev" "$DIR/app"
  echo "$cur" >"$DIR/version"
  systemctl restart kokogram
  healthy && die "$TAG failed its health check, rolled back to ${cur:-the previous version}"
fi
die "the server did not come up, see the log above"
UPD
chmod 0755 "$DIR/update.sh"

cat >/etc/systemd/system/kokogram-update.service <<EOF
[Unit]
Description=Update the kokogram server to the latest release
After=network-online.target
Wants=network-online.target

[Service]
Type=oneshot
ExecStart=$DIR/update.sh
EOF
cat >/etc/systemd/system/kokogram-update.timer <<EOF
[Unit]
Description=Nightly kokogram server update check

[Timer]
OnCalendar=*-*-* 04:30:00
RandomizedDelaySec=1h
Persistent=true

[Install]
WantedBy=timers.target
EOF

# 1, or unset on a first install: on. 0: off, remembered so a later rerun does not turn it back on.
[ "$AUTO" != 0 ] || touch "$DIR/no-autoupdate"
[ "$AUTO" != 1 ] || rm -f "$DIR/no-autoupdate"
systemctl daemon-reload
systemctl enable kokogram >/dev/null 2>&1
if [ -e "$DIR/no-autoupdate" ]; then
  systemctl disable --now kokogram-update.timer >/dev/null 2>&1 || true
else
  systemctl enable --now kokogram-update.timer >/dev/null 2>&1
fi
say "Downloading and starting the latest kokogram release"
"$DIR/update.sh" --force
TAG=$(cat "$DIR/version")

bind=$(sed -n 's/^KOKOGRAM_BIND=//p' "$ENVFILE" | tail -n 1)
port=${bind##*:}

host=$(curl -4 -fsS --connect-timeout 5 --max-time 8 https://api.ipify.org 2>/dev/null || true)
[ -n "$host" ] || host=$(hostname -I 2>/dev/null | awk '{print $1}')
[ -n "$host" ] || host=localhost

printf '\n\033[1mkokogram server %s is running.\033[0m\n\n' "$TAG"
printf '  Server link:  http://%s:%s\n\n' "$host" "$port"
printf '  Paste it into the kokogram app as the server address.\n'
printf '  It is plain http. Put it behind HTTPS (a reverse proxy) before real use,\n'
printf '  and open port %s in your firewall if you cannot reach it.\n' "$port"
if [ -e "$DIR/no-autoupdate" ]; then
  printf '  Updates: manual, run  sudo %s/update.sh  (nightly updates are off)\n' "$DIR"
else
  printf '  Updates: automatic, every night. Update now: sudo %s/update.sh\n' "$DIR"
fi
printf '  Manage:  systemctl status kokogram   journalctl -u kokogram -f   settings: %s\n' "$ENVFILE"
