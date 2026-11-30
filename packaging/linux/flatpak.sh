#!/bin/sh
# Builds kokogram-VERSION-x86_64.flatpak, a single-file bundle, from a release binary.
# Needs flatpak and flatpak-builder with the flathub remote added. usage: flatpak.sh BINARY VERSION OUT.flatpak
set -eu
bin=$1 version=$2 out=$3
out=$(cd "$(dirname "$out")" && pwd)/$(basename "$out")
here=$(cd "$(dirname "$0")" && pwd)
id=chat.kokogram.kokogram
work=$(mktemp -d)
"$here/stage.sh" "$bin" "$work/stage" /app "$version"
cp "$here/$id.yml" "$work/$id.yml"
cd "$work"
flatpak-builder --user --force-clean --disable-rofiles-fuse --install-deps-from=flathub --repo=repo build "$id.yml" >/dev/null
flatpak build-bundle repo "$out" "$id" >/dev/null
cd - >/dev/null
rm -rf "$work"
