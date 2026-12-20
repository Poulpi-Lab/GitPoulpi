#!/usr/bin/env bash
# Packages gitpoulpi-desktop (the desktop/ workspace) and builds the package, as `cargo publish` would, but
# against the shared crates of this checkout instead of crates.io: a `[patch.crates-io]` entry per shared crate,
# given on the command line, so no manifest changes. This is the release dry run's check (and the one to run
# before publishing by hand): during a release the desktop needs the shared crates of the same version, which
# reach crates.io only in the `crates` job, just before it.
#
#   scripts/package-desktop.sh [cargo package args]     e.g. --list, --no-verify, --allow-dirty
#
# Honours CARGO_TARGET_DIR. Prints the path and size of the .crate (crates.io refuses more than 10 MB).
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
patches=()
for crate in $(bash "$root/scripts/publish-crates.sh" --list); do
  [ -d "$root/crates/$crate" ] || continue
  # Only the shared crates the desktop's graph holds: an unused patch would be written into its Cargo.lock.
  grep -q "^name = \"$crate\"$" "$root/desktop/Cargo.lock" || continue
  patches+=(--config "patch.crates-io.$crate.path=\"$root/crates/$crate\"")
done

cd "$root/desktop"
cargo package -p gitpoulpi-desktop "${patches[@]}" "$@"

for arg in "$@"; do
  [ "$arg" = "--list" ] && exit 0
done
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
crate_file="${CARGO_TARGET_DIR:-target}/package/gitpoulpi-desktop-$version.crate"
size=$(wc -c < "$crate_file")
echo "$crate_file: $size bytes"
if [ "$size" -ge 10000000 ]; then
  echo "gitpoulpi-desktop-$version.crate is over crates.io's 10 MB limit" >&2
  exit 1
fi
