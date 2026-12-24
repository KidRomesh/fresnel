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
cat > "$apps/fresnel.desktop" <<D
[Desktop Entry]
Type=Application
Name=Fresnel
Comment=Switch the glass look on or off
Exec="$bin" toggle
Icon=preferences-desktop-theme-global
Categories=Settings;
Actions=refresh;

[Desktop Action refresh]
Name=Refresh colours
Exec="$bin" refresh
D
echo "Installed. Check it first:  ~/.local/bin/fresnel status"
echo "Then switch it on:          ~/.local/bin/fresnel on"
