#!/usr/bin/env sh
# Shortcut for scripts/build-desktop-opti.sh: the optimized build of the
# desktop window (dist profile, thin LTO), with its size.
exec "$(dirname "$0")/scripts/build-desktop-opti.sh" "$@"
