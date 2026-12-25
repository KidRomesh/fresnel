#!/usr/bin/env bash
# For Fedora, and wherever there is no package: builds Fresnel and puts it in ~/.local. Changes nothing about your desktop.
# On Arch the package is better, see README.md.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
if command -v dnf >/dev/null; then
    need=(cargo gcc aurorae kvantum kdeplasma-addons plasma5support qt6-qtdeclarative-devel curl)
    if ! rpm -q "${need[@]}" >/dev/null 2>&1; then
        echo "==> dnf shows what it will install and asks first."
        sudo dnf install --skip-unavailable "${need[@]}"
    fi
fi
if ! command -v cargo >/dev/null; then
    echo "Rust is missing. On Arch: sudo pacman -S --needed rust aurorae kvantum kdeplasma-addons qt6-declarative"
    exit 1
fi
cargo build --release --locked
bin="$HOME/.local/bin/fresnel"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
# Beside it first: a running program can't be written over.
install -Dm755 target/release/fresnel "$bin.new"
mv "$bin.new" "$bin"
# Not every terminal looks in ~/.local/bin, and `fresnel off` has to work in all of them.
if [ "$(readlink -f /usr/local/bin/fresnel 2>/dev/null)" != "$(readlink -f "$bin")" ] && [ ! -e /usr/bin/fresnel ]; then
    echo "==> One small link in /usr/local/bin, so \`fresnel off\` works in every terminal."
    sudo ln -sfn "$bin" /usr/local/bin/fresnel || echo "Without it, type ~/.local/bin/fresnel instead."
fi
mkdir -p "$apps"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
install -Dm644 app/fresnel.svg "$icons/fresnel.svg"
install -Dm644 -t "${XDG_DATA_HOME:-$HOME/.local/share}/fresnel/wallpapers" wallpapers/*.jpg
# Older versions had an on/off entry; the app replaces it.
rm -f "$apps/fresnel.desktop"
# This exact name lets the dock match the window to its icon.
sed "s|^Exec=fresnel|Exec=\"$bin\"|" app/org.fresnel.qml.desktop > "$apps/org.fresnel.qml.desktop"
if command -v kbuildsycoca6 >/dev/null; then kbuildsycoca6 >/dev/null 2>&1 || true; fi
echo "Installed. Open Fresnel from your launcher; it switches on by itself the first time."
