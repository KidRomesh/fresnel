#!/usr/bin/env bash
# Builds Fresnel and puts it in ~/.local/bin. Changes nothing about your desktop.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
if ! command -v cargo >/dev/null; then
    echo "Rust is missing. Run: sudo pacman -S --needed rust aurorae"
    exit 1
fi
cargo build --release --locked
bin="$HOME/.local/bin/fresnel"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
install -Dm755 target/release/fresnel "$bin"
mkdir -p "$apps"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
install -Dm644 app/fresnel.svg "$icons/fresnel.svg"
# Older versions had an on/off entry; the app replaces it.
rm -f "$apps/fresnel.desktop"
# This exact name lets the dock match the window to its icon.
cat > "$apps/org.fresnel.qml.desktop" <<D
[Desktop Entry]
Type=Application
Name=Fresnel
Comment=Wallpapers, glass and colours
Exec="$bin" app
Icon=fresnel
Categories=Settings;
Keywords=wallpaper;theme;glass;colour;
Actions=next;random;toggle;

[Desktop Action next]
Name=Next wallpaper
Exec="$bin" wall next

[Desktop Action random]
Name=Surprise wallpaper
Exec="$bin" wall random

[Desktop Action toggle]
Name=Glass on or off
Exec="$bin" toggle
D
if command -v kbuildsycoca6 >/dev/null; then kbuildsycoca6 >/dev/null 2>&1 || true; fi
echo "Installed. Check it first:  ~/.local/bin/fresnel status"
echo "Then switch it on:          ~/.local/bin/fresnel on"
echo "The app is called Fresnel in your launcher."
