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
    "$appdir/usr/share/applications" "$appdir/usr/share/metainfo" \
    "$appdir/usr/share/icons/hicolor/256x256/apps" \
    "$appdir/usr/share/doc/belka-desktop" "$appdir/usr/share/fonts/belka"
install -m 755 "$binary" "$appdir/usr/bin/belka-desktop"
install -m 755 "$yggstack" "$appdir/usr/bin/yggstack"
install -m 755 "$root/packaging/appimage/AppRun" "$appdir/AppRun"
install -m 644 "$root/packaging/appimage/belka-desktop.desktop" "$appdir/"
install -m 644 "$appdir/belka-desktop.desktop" "$appdir/usr/share/applications/"
install -m 644 "$root/packaging/appimage/belka-desktop.metainfo.xml" \
    "$appdir/usr/share/metainfo/belka-desktop.metainfo.xml"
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

# Bundle the libraries iced/wgpu and cpal load at startup, including the
# EGL/GBM/GL/Vulkan loader layers. GPU driver implementations stay on the host
# (Mesa, NVIDIA, AMD), as required by the graphics stack.
for lib in libasound.so.2 libxkbcommon.so.0 libxkbcommon-x11.so.0 \
    libwayland-client.so.0 libwayland-egl.so.1 libwayland-server.so.0 \
    libwayland-cursor.so.0 libopus.so.0 libpipewire-0.3.so.0 \
    libxcb.so.1 libxcb-randr.so.0 libxcb-xkb.so.1 libxcb-shm.so.0 \
    libxcb-render.so.0 libxcb-xfixes.so.0 libxcb-shape.so.0 \
    libX11.so.6 libX11-xcb.so.1 libXau.so.6 libXdmcp.so.6 libXext.so.6 \
    libXcursor.so.1 libXinerama.so.1 libXi.so.6 libXrandr.so.2 \
    libXfixes.so.3 libXcomposite.so.1 libXtst.so.6 \
    libEGL.so.1 libGL.so.1 libGLX.so.0 libGLdispatch.so.0 \
    libgbm.so.1 libdrm.so.2 libvulkan.so.1; do
    source=$(ldconfig -p | awk -v name="$lib" '$1 == name && !found { print $NF; found = 1 }')
    if test -z "$source"; then
        echo "Missing required AppImage library: $lib" >&2
        exit 1
    fi
    cp -L "$source" "$appdir/usr/lib/$lib"
    chmod 644 "$appdir/usr/lib/$lib"
done

export APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64
"$tool" --runtime-file "$runtime" "$appdir" "$out/Belka-x86_64.AppImage"
(
    cd "$out"
    install -m 644 "$root/packaging/appimage/yggstack.LICENSE" "$root/packaging/appimage/THIRD_PARTY_NOTICES" .
    sha256sum Belka-x86_64.AppImage > SHA256SUMS
)
