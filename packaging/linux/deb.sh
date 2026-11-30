#!/bin/sh
# Builds kokogram_VERSION_ARCH.deb from a release binary. usage: deb.sh BINARY VERSION OUT.deb
set -eu
bin=$1 version=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
root=$(mktemp -d)
"$here/stage.sh" "$bin" "$root" /usr "$version"
chmod 755 "$root"
size=$(du -sk "$root" | cut -f1)
install -dm755 "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CTL
Package: kokogram
Version: $version
Section: net
Priority: optional
Architecture: amd64
Depends: libc6, libxkbcommon0, libxkbcommon-x11-0
Recommends: libnotify-bin, libwayland-client0, libx11-6, libgl1, libvulkan1, libayatana-appindicator3-1
Installed-Size: $size
Maintainer: 7amdi <https://7amdi.is-a.dev>
Homepage: https://kokogram.pages.dev
Description: Private chat client
 A small, fast chat client written in Rust. Talks to a kokogram server you run.
CTL
fakeroot dpkg-deb --build -Zxz "$root" "$out" >/dev/null
rm -rf "$root"
