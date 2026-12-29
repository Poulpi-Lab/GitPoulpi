#!/usr/bin/env bash
# Checks the desktop frontend (desktop/, its own cargo workspace): format, lints, tests.
# Honours CARGO_TARGET_DIR like cargo itself.
#
# The integration tests are grouped into a few binaries (desktop/crates/gitpoulpi-desktop/tests/<group>/main.rs),
# so a failure names a test, not a binary. Every binary runs (no fail-fast). Each FAILED TEST is then run
# once more on its own (`--exact <name> --test-threads=1`) with nothing else testing at the same time: window
# tests wait on real threads and can time out on a loaded machine. A test red twice fails the check.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/../desktop"

# One crate at a time: `--all` puts every source file, the path crates' included, on one rustfmt command
# line, which is longer than Windows allows (os error 206). The path crates are checked by their own workspace.
for manifest in crates/*/Cargo.toml; do
    echo "== cargo fmt --check ($manifest)"
    cargo fmt --manifest-path "$manifest" --check
done

echo "== cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

echo "== cargo check -p gitpoulpi-desktop --no-default-features (every optional feature off)"
cargo check -p gitpoulpi-desktop --no-default-features

echo "== cargo test --workspace --no-fail-fast"
# The run gets its own temp folder, removed at exit: whatever a test (or the program under test) leaves in
# the temp folder goes with it, the reruns below included.
run_tmp=$(mktemp -d "${TMPDIR:-/tmp}/gp-desktop-check.XXXXXX")
trap 'rm -rf "$run_tmp"' EXIT
log=$run_tmp/test.log
export TMPDIR=$run_tmp TMP=$run_tmp TEMP=$run_tmp
if cargo test --workspace --no-fail-fast 2>&1 | tee "$log"; then
    echo "desktop checks passed"
    exit 0
fi

# For every failed binary cargo prints `error: test failed, to rerun pass `-p krate --test group``; the
# `test name ... FAILED` lines just above it name the tests. Emit "<args><TAB><test name>" per failed test
# ("<args><TAB>" alone when the binary failed without a named test, e.g. it crashed: rerun it whole).
mapfile -t again < <(awk '
    /^test .* \.\.\. FAILED$/ { n = $0; sub(/^test /, "", n); sub(/ \.\.\. FAILED$/, "", n); names[++k] = n }
    /to rerun pass `/ {
        a = $0; sub(/^.*to rerun pass `/, "", a); sub(/`.*$/, "", a)
        if (k == 0) print a "\t"
        for (i = 1; i <= k; i++) print a "\t" names[i]
        k = 0
    }' "$log" | sort -u)
if [ "${#again[@]}" -eq 0 ]; then
    echo "desktop checks failed (no test to rerun: a build error?)"
    exit 1
fi

failed=()
for entry in "${again[@]}"; do
    args=${entry%%$'\t'*}
    name=${entry#*$'\t'}
    if [ -z "$name" ]; then
        echo "== rerun alone: cargo test $args (no test named: the whole binary)"
        # shellcheck disable=SC2086 # `-p krate --test group` is several words on purpose.
        cargo test $args --no-fail-fast -- --test-threads=1 || failed+=("$args")
    else
        echo "== rerun alone: cargo test $args -- --exact $name --test-threads=1"
        # shellcheck disable=SC2086
        cargo test $args -- --exact "$name" --test-threads=1 || failed+=("$args $name")
    fi
done

if [ "${#failed[@]}" -gt 0 ]; then
    echo "desktop checks failed:"
    printf '  %s\n' "${failed[@]}"
    exit 1
fi
echo "saved by the alone rerun: ${#again[@]} test(s)"
echo "desktop checks passed"
