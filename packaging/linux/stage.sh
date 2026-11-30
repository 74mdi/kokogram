#!/bin/sh
# Lays out an installed kokogram under DEST/PREFIX. Every Linux package format uses this, so they all ship the same files.
# usage: stage.sh BINARY DEST PREFIX VERSION
set -eu
bin=$1 dest=$2 prefix=$3 version=$4
here=$(cd "$(dirname "$0")" && pwd)
icons=$here/../icons
id=chat.kokogram.kokogram
install -Dm755 "$bin" "$dest$prefix/bin/kokogram"
install -Dm644 "$here/$id.desktop" "$dest$prefix/share/applications/$id.desktop"
for s in 16 24 32 48 64 128 256 512; do
  install -Dm644 "$icons/kokogram-$s.png" "$dest$prefix/share/icons/hicolor/${s}x$s/apps/$id.png"
done
install -dm755 "$dest$prefix/share/metainfo"
sed -e "s/@VERSION@/$version/" -e "s/@DATE@/$(date -u +%Y-%m-%d)/" "$here/$id.metainfo.xml" > "$dest$prefix/share/metainfo/$id.metainfo.xml"
chmod 644 "$dest$prefix/share/metainfo/$id.metainfo.xml"
install -Dm644 "$here/../../LICENSE" "$dest$prefix/share/licenses/kokogram/LICENSE" 2>/dev/null || true
