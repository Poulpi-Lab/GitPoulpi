#!/usr/bin/env bash
# Daily build of the desktop window: the `release` profile of the desktop/
# workspace (16 codegen units, no LTO). The binary lands in
# desktop/target/release/ (or $CARGO_TARGET_DIR/release/). Packaging:
# build-desktop-opti (the `dist` profile). Windows twin: scripts/build-desktop.ps1.
#
#   scripts/build-desktop.sh         (or ./build-desktop.sh at the root; extra args go to cargo)
set -euo pipefail
cd "$(dirname "$0")/../desktop"

cargo build --release --locked -p gitpoulpi-desktop "$@"

out="${CARGO_TARGET_DIR:-target}/release"
echo
echo "Desktop binary ($out, from desktop/):"
f="$out/gitpoulpi-desktop"
if [ -f "$f" ]; then
    awk -v b=gitpoulpi-desktop -v s="$(wc -c < "$f")" 'BEGIN { printf "  %-17s %6.1f MB\n", b, s / 1048576 }'
fi
