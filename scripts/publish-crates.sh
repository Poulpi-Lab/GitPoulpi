#!/usr/bin/env bash
# Publishes the GitPoulpi crates to crates.io, in dependency order (the release workflow's `crates` job).
#
# Needs CARGO_REGISTRY_TOKEN in the environment (a token, or the short-lived one that
# rust-lang/crates-io-auth-action produces from Trusted Publishing; TRUSTED_PUBLISHING=true then says so, and a
# crate not yet on crates.io stops the run with an explanation). Idempotent: a version that is already on
# crates.io is skipped, so a failed run can simply be started again. Each crate is retried a few times because
# the index of a just-published dependency takes a moment to show up. A 429 "too many new crates" is waited out
# (until the date crates.io names, plus 15 s, capped at 20 min) and does not count as an attempt.
#
# `xtask`, `gitpoulpi-testkit` and `gitpoulpi-updater` are never published (`publish = false`).
# The order is checked against `cargo metadata` by `xtask/tests/crates_io.rs`: add a new crate here.
# GitPoulpi Desktop (`desktop/`, its own workspace and lock file) comes last, from its own manifest: it depends
# on the crates above at the same version, so they must be on crates.io first. Its verification build links the
# window's system libraries (xcb, xkbcommon: the `crates` job installs them).
#
#   scripts/publish-crates.sh            publish
#   scripts/publish-crates.sh --dry-run  `cargo publish --dry-run` of each crate (needs the previous ones on crates.io,
#                                        so only the first crate really verifies; use `cargo publish --workspace --dry-run`)
#   ... --terminal / --desktop           only the terminal workspace's crates / only the desktop's (default: both). The
#                                        release job runs them as two steps, each with a fresh Trusted Publishing token
#                                        (it lives 30 minutes, and the desktop's verification build is long).
#   scripts/publish-crates.sh --list     the crates, in publishing order
set -euo pipefail

CRATES=(
  gitpoulpi-core
  gitpoulpi-i18n
  gitpoulpi-logo-build
  gitpoulpi-pty
  gitpoulpi-secrets
  gitpoulpi-cli-backend
  gitpoulpi-config
  gitpoulpi-git2-backend
  gitpoulpi-hosting
  gitpoulpi-ipc
  gitpoulpi-log
  gitpoulpi-session
  gitpoulpi-app
  gitpoulpi-update
  gitpoulpi-ai
  gitpoulpi-daemon
  gitpoulpi-link
  gitpoulpi-tui
  gitpoulpi-commands
  gitpoulpi-mcp
  gitpoulpi-cli
)

# The desktop workspace's published crates (from desktop/Cargo.toml), after every crate of CRATES.
DESKTOP=(
  gitpoulpi-desktop
)

ATTEMPTS=6
PAUSE=30
MAX_WAIT=1200 # longest single wait for the new-crate rate limit (20 min)

extra=()
terminal=1
desktop=1
for arg in "$@"; do
  case "$arg" in
    --list)
      printf '%s\n' "${CRATES[@]}" "${DESKTOP[@]}"
      exit 0
      ;;
    --dry-run) extra=(--dry-run) ;;
    --terminal) desktop=0 ;;
    --desktop) terminal=0 ;;
    *)
      echo "unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done
if [ ${#extra[@]} -eq 0 ] && [ -z "${CARGO_REGISTRY_TOKEN:-}" ]; then
  echo "CARGO_REGISTRY_TOKEN is not set" >&2
  exit 1
fi

version=$(cargo metadata --format-version 1 --no-deps |
  python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="gitpoulpi-core"))')

published() {
  # 200 = this version exists; the API asks for a User-Agent.
  [ "$(curl -s -o /dev/null -w '%{http_code}' -A 'gitpoulpi-release' "https://crates.io/api/v1/crates/$1/$version")" = "200" ]
}

# Seconds to sleep after a 429: until the date in the message plus 15 s, at most MAX_WAIT, at least 15.
rate_limit_wait() {
  local when now target secs
  when=$(sed -n 's/.*try again after \(.*\) GMT.*/\1/p' "$1" | head -n 1)
  secs=$MAX_WAIT
  if [ -n "$when" ] && target=$(date -u -d "$when GMT" +%s 2>/dev/null); then
    now=$(date -u +%s)
    secs=$((target - now + 15))
  fi
  [ "$secs" -lt 15 ] && secs=15
  [ "$secs" -gt "$MAX_WAIT" ] && secs=$MAX_WAIT
  echo "$secs"
}

# publish_one <crate> [cargo args]: one crate, skipped when its version is already on crates.io, else retried.
publish_one() {
  local crate=$1 attempt log wait_secs
  shift
  if [ ${#extra[@]} -eq 0 ] && published "$crate"; then
    echo "== $crate $version is already on crates.io, skipped"
    return 0
  fi
  # A Trusted Publishing token cannot create a crate: say so instead of cargo's authorization error.
  if [ ${#extra[@]} -eq 0 ] && [ "${TRUSTED_PUBLISHING:-}" = "true" ] &&
    [ "$(curl -s -o /dev/null -w '%{http_code}' -A 'gitpoulpi-release' "https://crates.io/api/v1/crates/$crate")" = "404" ]; then
    echo "::error::$crate is not on crates.io yet: its first version is published by hand with a token, then its Trusted Publishing is configured (docs/developer/releasing.md, crates.io)" >&2
    exit 1
  fi
  attempt=1
  while [ "$attempt" -le "$ATTEMPTS" ]; do
    echo "== $crate $version (attempt $attempt of $ATTEMPTS)"
    log=$(mktemp)
    if cargo publish -p "$crate" "$@" "${extra[@]}" 2>&1 | tee "$log"; then
      rm -f "$log"
      return 0
    fi
    # crates.io rate-limits NEW crates (429 "... try again after <RFC 2822 date> GMT"): wait until that
    # moment and retry without using up an attempt.
    if [ ${#extra[@]} -eq 0 ] && grep -q 'published too many new crates' "$log"; then
      wait_secs=$(rate_limit_wait "$log")
      rm -f "$log"
      echo "::notice::$crate: crates.io new-crate rate limit, waiting ${wait_secs}s before retrying"
      sleep "$wait_secs"
      continue
    fi
    rm -f "$log"
    # An upload that went through but whose answer was lost: nothing left to retry.
    if [ ${#extra[@]} -eq 0 ] && published "$crate"; then
      return 0
    fi
    if [ "$attempt" = "$ATTEMPTS" ]; then
      echo "::error::$crate could not be published" >&2
      exit 1
    fi
    sleep "$PAUSE"
    attempt=$((attempt + 1))
  done
}

if [ "$terminal" = 1 ]; then
  for crate in "${CRATES[@]}"; do
    publish_one "$crate"
  done
fi
if [ "$desktop" = 1 ]; then
  for crate in "${DESKTOP[@]}"; do
    publish_one "$crate" --manifest-path desktop/Cargo.toml
  done
fi
