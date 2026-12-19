#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
out=${1:-"$root/dist"}
tool=${APPIMAGETOOL:?Set APPIMAGETOOL to the verified appimagetool}
runtime=${APPIMAGE_RUNTIME:?Set APPIMAGE_RUNTIME to the verified runtime}
yggstack=${YGGSTACK_BINARY:?Set YGGSTACK_BINARY to the static yggstack binary}
binary=${BELKA_BINARY:-"$root/target/release/belka-desktop"}
appdir=$(mktemp -d)
trap 'rm -rf -- "$appdir"' EXIT HUP INT TERM
chmod 755 "$appdir"

mkdir -p "$out" "$appdir/usr/bin" "$appdir/usr/lib" \
    "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/256x256/apps" \
    "$appdir/usr/share/doc/belka-desktop" "$appdir/usr/share/fonts/belka"
install -m 755 "$binary" "$appdir/usr/bin/belka-desktop"
install -m 755 "$yggstack" "$appdir/usr/bin/yggstack"
install -m 755 "$root/packaging/appimage/AppRun" "$appdir/AppRun"
install -m 644 "$root/packaging/appimage/belka-desktop.desktop" "$appdir/"
install -m 644 "$appdir/belka-desktop.desktop" "$appdir/usr/share/applications/"
install -m 644 "$root/LICENSE" "$root/packaging/appimage/yggstack.LICENSE" \
    "$root/packaging/appimage/THIRD_PARTY_NOTICES" "$appdir/usr/share/doc/belka-desktop/"
for font in NotoSansCJK-Regular.ttc NotoSansDevanagari-Regular.ttf NotoColorEmoji.ttf; do
    source=$(find /usr/share/fonts -type f -name "$font" -print -quit)
    test -n "$source"
    install -m 644 "$source" "$appdir/usr/share/fonts/belka/$font"
done
for package in fonts-noto-cjk fonts-noto-core fonts-noto-color-emoji; do
    license="/usr/share/doc/$package/copyright"
    if test -f "$license"; then
        install -m 644 "$license" "$appdir/usr/share/doc/belka-desktop/$package.copyright"
    fi
done
convert "$root/assets/logo.png" -resize 256x256 "$appdir/belka-desktop.png"
install -m 644 "$appdir/belka-desktop.png" "$appdir/usr/share/icons/hicolor/256x256/apps/"
ln -s belka-desktop.png "$appdir/.DirIcon"

for lib in libasound.so.2 libxkbcommon.so.0 libxkbcommon-x11.so.0 \
    libwayland-client.so.0 libopus.so.0 libpipewire-0.3.so.0 \
    libxcb.so.1 libxcb-randr.so.0 libxcb-xkb.so.1; do
    source=$(ldconfig -p | awk -v name="$lib" '$1 == name && !found { print $NF; found = 1 }')
    test -n "$source"
    install -m 644 "$source" "$appdir/usr/lib/$lib"
done

export APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64
"$tool" --runtime-file "$runtime" "$appdir" "$out/Belka-x86_64.AppImage"
(
    cd "$out"
    install -m 644 "$root/packaging/appimage/yggstack.LICENSE" "$root/packaging/appimage/THIRD_PARTY_NOTICES" .
    sha256sum Belka-x86_64.AppImage > SHA256SUMS
)
