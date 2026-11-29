#!/usr/bin/env bash
# Checks the desktop frontend (desktop/, its own cargo workspace): format, lints, tests.
# Honours CARGO_TARGET_DIR like cargo itself.
#
# Every test binary runs (no fail-fast). A binary that fails is run once more on its own,
# with nothing else testing at the same time: window tests wait on real threads and can time
# out on a loaded machine. A binary red twice fails the check.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../desktop"

echo "== cargo fmt --all --check"
cargo fmt --all --check

echo "== cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

echo "== cargo check -p gitpoulpi-desktop --no-default-features (every optional feature off)"
cargo check -p gitpoulpi-desktop --no-default-features

echo "== cargo test --workspace --no-fail-fast"
log=$(mktemp)
trap 'rm -f "$log"' EXIT
if cargo test --workspace --no-fail-fast 2>&1 | tee "$log"; then
    echo "desktop checks passed"
    exit 0
fi

# `error: test failed, to rerun pass `--test name`` (or `--lib`, `--bin name`, `--doc`).
mapfile -t again < <(grep -o 'to rerun pass `[^`]*`' "$log" | sed 's/^to rerun pass `//; s/`$//' | sort -u)
if [ "${#again[@]}" -eq 0 ]; then
    echo "desktop checks failed (no test binary to rerun: a build error?)"
    exit 1
fi

failed=()
for target in "${again[@]}"; do
    echo "== rerun alone: cargo test -p gitpoulpi-desktop $target"
    # shellcheck disable=SC2086 # `--test name` is two words on purpose.
    if ! cargo test -p gitpoulpi-desktop $target; then
        failed+=("$target")
    fi
done

if [ "${#failed[@]}" -gt 0 ]; then
    echo "desktop checks failed: ${failed[*]}"
    exit 1
fi
echo "saved by the alone rerun: ${again[*]}"
echo "desktop checks passed"
