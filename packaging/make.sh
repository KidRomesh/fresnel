#!/usr/bin/env bash
# Makes dist/fresnel-VERSION-setup.sh: the installer with the source inside.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
grep -qx "pkgver=$version" packaging/PKGBUILD || { echo "PKGBUILD has another version than Cargo.toml"; exit 1; }
mkdir -p dist
out="dist/fresnel-$version-setup.sh"
{
    cat packaging/setup.sh
    tar -cz --owner=0 --group=0 --exclude=./target --exclude=./dist --exclude=./.git --transform 's|^\.|fresnel|' .
} > "$out"
echo "$out"
