#!/bin/sh
# Builds kokogram-VERSION-x86_64.AppImage from a release binary. Needs appimagetool on PATH.
# usage: appimage.sh BINARY VERSION OUT.AppImage
set -eu
bin=$1 version=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
id=chat.kokogram.kokogram
dir=$(mktemp -d)/kokogram.AppDir
"$here/stage.sh" "$bin" "$dir" /usr "$version"
cp "$dir/usr/share/applications/$id.desktop" "$dir/$id.desktop"
cp "$dir/usr/share/icons/hicolor/256x256/apps/$id.png" "$dir/$id.png"
cp "$dir/$id.png" "$dir/.DirIcon"
cat > "$dir/AppRun" <<'RUN'
#!/bin/sh
exec "$(dirname "$(readlink -f "$0")")/usr/bin/kokogram" "$@"
RUN
chmod 755 "$dir/AppRun"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 appimagetool --no-appstream "$dir" "$out" >/dev/null
rm -rf "$(dirname "$dir")"
