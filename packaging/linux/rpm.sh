#!/bin/sh
# Builds kokogram-VERSION-1.x86_64.rpm from a release binary. Needs rpmbuild. usage: rpm.sh BINARY VERSION OUT.rpm
set -eu
bin=$1 version=$2 out=$3
version=$(printf '%s' "$version" | tr - '~')
here=$(cd "$(dirname "$0")" && pwd)
top=$(mktemp -d)
stage=$top/stage
"$here/stage.sh" "$bin" "$stage" /usr "$version"
mkdir -p "$top/SPECS"
cat > "$top/SPECS/kokogram.spec" <<'SPEC'
Name:           kokogram
Version:        %{ver}
Release:        1
Summary:        Private chat client
License:        Apache-2.0
URL:            https://kokogram.pages.dev
BuildArch:      x86_64
# The binary is built elsewhere. rpm should not look inside it for dependencies or strip it.
AutoReqProv:    no
Requires:       glibc, libxkbcommon, libxkbcommon-x11
Recommends:     libnotify, libwayland-client, libX11, mesa-libGL, vulkan-loader
%global debug_package %{nil}
%global __strip /bin/true
%global _build_id_links none
%description
A small, fast chat client written in Rust. Talks to a kokogram server you run.
%install
cp -a %{stage}/. %{buildroot}/
%files
%{_bindir}/kokogram
%{_datadir}/applications/chat.kokogram.kokogram.desktop
%{_datadir}/icons/hicolor/*/apps/chat.kokogram.kokogram.png
%{_datadir}/metainfo/chat.kokogram.kokogram.metainfo.xml
%{_datadir}/licenses/kokogram/LICENSE
SPEC
rpmbuild -bb --define "_topdir $top" --define "stage $stage" --define "ver $version" "$top/SPECS/kokogram.spec" >/dev/null
cp "$top"/RPMS/x86_64/kokogram-"$version"-1.x86_64.rpm "$out"
rm -rf "$top"
