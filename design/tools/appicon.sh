#!/bin/sh
# Draws the Kokogram mark (one speech bubble with a dot, monochrome) and writes every raster the targets need.
# Needs ImageMagick with librsvg. Run from anywhere: design/tools/appicon.sh
# The Android vector drawables and web/static/favicon.svg hold the same geometry by hand; keep them in step.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
bg='#111110' fg='#f2f2f0'
shape="<g transform=\"translate(0 -1.5)\"><path d=\"M9.5 8.5h13a3 3 0 0 1 3 3v6.5a3 3 0 0 1-3 3h-7l-5 4v-4h-1a3 3 0 0 1-3-3v-6.5a3 3 0 0 1 3-3z\" fill=\"none\" stroke=\"$fg\" stroke-width=\"2\" stroke-linejoin=\"round\"/><circle cx=\"16\" cy=\"14.75\" r=\"1.9\" fill=\"$fg\"/></g>"
svg() { printf '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">%s%s</svg>' "$1" "$shape"; }
svg "<rect width=\"32\" height=\"32\" rx=\"8\" fill=\"$bg\"/>" > "$tmp/round.svg"
svg "<rect width=\"32\" height=\"32\" fill=\"$bg\"/>" > "$tmp/square.svg"
svg '' > "$tmp/glyph.svg"
cp "$tmp/round.svg" "$root/web/static/favicon.svg"
px() { magick -background none -density 2400 "$1" -resize "$2x$2" -depth 8 "$3"; }
for s in 16 24 32 48 64 128 256 512 1024; do px "$tmp/round.svg" $s "$root/packaging/icons/kokogram-$s.png"; done
magick "$root/packaging/icons/kokogram-16.png" "$root/packaging/icons/kokogram-32.png" "$root/packaging/icons/kokogram-48.png" "$root/packaging/icons/kokogram-256.png" "$root/packaging/icons/kokogram.ico"
px "$tmp/round.svg" 192 "$root/web/static/icon-192.png"
px "$tmp/round.svg" 512 "$root/web/static/icon-512.png"
magick "$root/packaging/icons/kokogram-64.png" -depth 8 rgba:"$root/kokogram-ui/assets/tray-64.rgba"
ios="$root/ios/kokogram/Assets.xcassets"
for s in 40 58 60 80 87 120 180 1024; do magick -background none -density 2400 "$tmp/square.svg" -resize "${s}x$s" -background "$bg" -alpha remove -alpha off -depth 8 "$ios/AppIcon.appiconset/icon-$s.png"; done
mkdir -p "$ios/Splash.imageset"
for k in 1 2 3; do px "$tmp/glyph.svg" $((96 * k)) "$ios/Splash.imageset/splash-${k}x.png"; done
