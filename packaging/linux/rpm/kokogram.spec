# Built from a prebuilt release binary, so no compile step. Fedora and other rpm distros.
# rpmbuild -bb --define "kokobin /path/to/kokogram-client" --define "kokover 0.4.0" kokogram.spec
Name:           kokogram
Version:        %{kokover}
Release:        1
Summary:        Private chat client
License:        MIT
URL:            https://kokogram.pages.dev
Vendor:         7amdi
Packager:       7amdi <https://7amdi.is-a.dev>
ExclusiveArch:  x86_64
Requires:       libxkbcommon
Recommends:     libwayland-client
Recommends:     libX11
Recommends:     vulkan-loader
Recommends:     libayatana-appindicator-gtk3
AutoReqProv:    no
%global debug_package %{nil}
%global __strip /bin/true

%description
A small, fast chat client written in Rust. Talks to a kokogram server you run.

%install
sh %{kokodir}/stage.sh %{kokobin} %{buildroot} /usr %{version}

%files
/usr/bin/kokogram
/usr/share/applications/chat.kokogram.kokogram.desktop
/usr/share/icons/hicolor/*/apps/chat.kokogram.kokogram.png
/usr/share/metainfo/chat.kokogram.kokogram.metainfo.xml
%license /usr/share/licenses/kokogram/LICENSE
