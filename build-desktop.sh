#!/usr/bin/env sh
# Shortcut for scripts/build-desktop.sh: the daily build of the desktop window
# (release profile), with its size. Packaging: ./build-desktop-opti.sh.
exec "$(dirname "$0")/scripts/build-desktop.sh" "$@"
