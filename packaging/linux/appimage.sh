#!/bin/sh
# Builds koko-x86_64.AppImage. usage: appimage.sh BINARY VERSION OUT   (needs appimagetool on PATH)
set -eu
bin=$1 version=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
app=$(mktemp -d)/koko.AppDir
"$here/stage.sh" "$bin" "$app" /usr "$version"
cp "$app/usr/share/applications/chat.koko.koko.desktop" "$app/"
cp "$app/usr/share/icons/hicolor/256x256/apps/chat.koko.koko.png" "$app/"
ln -s usr/bin/koko "$app/AppRun"
ARCH=x86_64 appimagetool --appimage-extract-and-run "$app" "$out" 2>/dev/null || ARCH=x86_64 appimagetool "$app" "$out"
