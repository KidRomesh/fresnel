#!/usr/bin/env bash
# Fresnel, in one file. On Arch it builds a normal package and installs it with
# pacman. On Fedora it builds Fresnel into your home folder, for this account
# only. Run it as yourself, not as root.
#
#   bash THIS_FILE              install or update
#   bash THIS_FILE --unpack DIR only put the source code in DIR
set -euo pipefail
me="$(readlink -f "$0")"
unpack() { mkdir -p "$1"; sed '1,/^__SOURCE__$/d' "$me" | tar -xz -C "$1"; }

if [ "${1:-}" = "--unpack" ]; then
    unpack "${2:?where to?}"
    echo "The source is in $2/fresnel"
    exit 0
fi
if [ "$(id -u)" = 0 ]; then
    echo "Run this as yourself, without sudo. It asks when it needs the password."
    exit 1
fi
if ! command -v pacman >/dev/null && ! command -v dnf >/dev/null; then
    echo "This installer knows Arch and Fedora. Elsewhere: bash $0 --unpack ~/src, then install.sh in there."
    exit 1
fi
state="${XDG_STATE_HOME:-$HOME/.local/state}/fresnel"
# The desktop follows an update, then the window opens.
finish() {
    if [ -e "$state/before.json" ]; then
        echo "==> Updating your desktop. The panels blink for a moment."
        "$1" on
    fi
    if [ -n "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ]; then
        systemd-run --user --collect --quiet "$1" app || true
    fi
    echo "==> Done. Fresnel is in your launcher."
}

mkdir -p "${XDG_CACHE_HOME:-$HOME/.cache}"
work="$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/fresnel-build.XXXXXX")"
trap 'rm -rf "$work"' EXIT
unpack "$work"
if ! command -v pacman >/dev/null; then
    bash "$work/fresnel/install.sh"
    finish "$HOME/.local/bin/fresnel"
    echo "    To uninstall: fresnel quit, then sudo rm /usr/local/bin/fresnel ~/.local/bin/fresnel"
    exit 0
fi
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$work/fresnel/Cargo.toml" | head -1)"
echo "==> Fresnel $version. pacman shows what it will install and asks first."
if ! sudo pacman -S --needed base-devel; then
    echo "If a download failed, update first (sudo pacman -Syu) and run this again."
    exit 1
fi
cp "$work/fresnel/packaging/PKGBUILD" "$work/"
tar -czf "$work/fresnel-$version.tar.gz" -C "$work" fresnel
cd "$work"
# Own folders for the results, whatever makepkg.conf says.
if ! PKGDEST="$work" SRCDEST="$work" BUILDDIR="$work/build" makepkg --syncdeps --install --rmdeps; then
    echo "Nothing about your desktop was changed. If a download failed, update first (sudo pacman -Syu) and run this again."
    exit 1
fi
cd "$HOME"

# Versions before 1.0 lived in your home folder. Their settings stay.
data="${XDG_DATA_HOME:-$HOME/.local/share}"
if [ -e "$HOME/.local/bin/fresnel" ]; then
    echo "==> Clearing the old copy in ~/.local"
    rm -f "$HOME/.local/bin/fresnel" "$data/applications/org.fresnel.qml.desktop" \
        "$data/icons/hicolor/scalable/apps/fresnel.svg"
    for w in /usr/share/fresnel/wallpapers/*.jpg; do
        rm -f "$data/fresnel/wallpapers/$(basename "$w")"
    done
    rmdir --ignore-fail-on-non-empty "$data/fresnel/wallpapers" 2>/dev/null || true
fi

finish /usr/bin/fresnel
echo "    To uninstall: sudo pacman -Rs fresnel"
exit 0
__SOURCE__
