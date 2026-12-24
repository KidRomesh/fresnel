#!/usr/bin/env bash
# Compiles the glass shader. Only needed after changing app/glass.frag.
# Needs qsb: qt6-shadertools on Arch, qt6-qtshadertools on Fedora.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/../app"
qsb="$(command -v qsb || command -v qsb6 || echo /usr/lib/qt6/bin/qsb)"
"$qsb" --glsl "300 es,120,150" --hlsl 50 --msl 12 -o glass.frag.qsb glass.frag
