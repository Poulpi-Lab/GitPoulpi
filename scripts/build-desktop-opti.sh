#!/usr/bin/env bash
# Optimized build of the desktop window: the `dist` profile of the desktop/
# workspace (thin LTO, stripped). Slow to build, smallest and fastest binary.
# It lands in desktop/target/dist/ (or $CARGO_TARGET_DIR/dist/). Windows twin:
# scripts/build-desktop-opti.ps1.
#
#   scripts/build-desktop-opti.sh    (or ./build-desktop-opti.sh at the root; extra args go to cargo)
set -euo pipefail
cd "$(dirname "$0")/../desktop"

# sccache cannot cache LTO'd final links and gains little here: build without it. AWS-LC (under rustls) is
# compiled from source, never an installed copy.
AWS_LC_SYS_USE_SYSTEM=0 RUSTC_WRAPPER= cargo build --profile dist --locked -p gitpoulpi-desktop "$@"

out="${CARGO_TARGET_DIR:-target}/dist"
echo
echo "Optimized desktop binary ($out, from desktop/):"
f="$out/gitpoulpi-desktop"
if [ -f "$f" ]; then
    awk -v b=gitpoulpi-desktop -v s="$(wc -c < "$f")" 'BEGIN { printf "  %-17s %6.1f MB\n", b, s / 1048576 }'
fi
