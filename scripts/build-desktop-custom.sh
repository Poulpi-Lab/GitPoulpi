#!/usr/bin/env bash
# Interactive custom build of the desktop window: the languages, themes, logo
# colors and features it can leave out (AI, the History workbench and its Lua
# scripts), for a smaller binary. It is scripts/build-custom.sh in its desktop
# mode, over `cargo run -p xtask -- build-custom --desktop`. Output lands in
# desktop/target/custom/ (or $CARGO_TARGET_DIR/custom/). Windows twin:
# scripts/build-desktop-custom.ps1. Details: docs/user/custom-builds.md.
#
#   scripts/build-desktop-custom.sh                 (or ./build-desktop-custom.sh at the root)
#   scripts/build-desktop-custom.sh --langs fr,de --themes nord --no-ai
#       any argument = non-interactive, passed to xtask with --desktop
exec "$(dirname "$0")/build-custom.sh" --desktop "$@"
