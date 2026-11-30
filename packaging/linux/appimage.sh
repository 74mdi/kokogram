#!/bin/sh
# Builds kokogram-x86_64.AppImage. usage: appimage.sh BINARY VERSION OUT   (needs appimagetool on PATH)
set -eu
bin=$1 version=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
app=$(mktemp -d)/kokogram.AppDir
"$here/stage.sh" "$bin" "$app" /usr "$version"
cp "$app/usr/share/applications/chat.kokogram.kokogram.desktop" "$app/"
cp "$app/usr/share/icons/hicolor/256x256/apps/chat.kokogram.kokogram.png" "$app/"
ln -s usr/bin/kokogram "$app/AppRun"
ARCH=x86_64 appimagetool --appimage-extract-and-run "$app" "$out" 2>/dev/null || ARCH=x86_64 appimagetool "$app" "$out"
