#!/usr/bin/env sh
# Shortcut for scripts/build-desktop-custom.sh: the interactive custom build of
# the desktop window (pick languages, themes, logo colors and features).
exec "$(dirname "$0")/scripts/build-desktop-custom.sh" "$@"
