#!/usr/bin/env bash
# Retakes the desktop window's user-guide screenshots
# (docs/user/images/desktop-*.png, used by docs/user/desktop.md and its
# translations) from a reproducible state.
#
#   scripts/desktop-screenshots.sh [--list] [--keep] [--out DIR] [--lang CODE] [shot ...]
#
# With no shot names it takes every shot. --lang takes them in another interface
# language (a catalog of crates/gitpoulpi-i18n/locales, default en), set as
# `ui.language` in the temp desktop.toml; give it an --out of its own, the
# translated pictures are not kept in this repository. Same approach as
# scripts/docs-screenshots.sh (the terminal UI's shots), whose helpers it uses:
#   1. builds the demo repositories (docs-screenshots/fixture.sh) under a temp
#      root, with a temp GITPOULPI_CONFIG_DIR, HOME and XDG_* dirs (never yours);
#   2. starts a private *headless sway* (1400x900, nothing on your desktop);
#   3. runs gitpoulpi-desktop full screen in it, in the dark theme (set in the
#      temp desktop.toml: the default, `system`, follows the machine's appearance),
#      types keys with wtype against that compositor only, moves the view with
#      `gitpoulpi ui show` (the desktop's daemon namespace, GITPOULPI_ENV=desktop)
#      and captures the headless output with grim;
#   4. stops the window, its daemon and sway (by the pids it started).
#
# Needs: sway (headless only; user-space recipe in docs-screenshots.sh),
# wtype, grim, git, and the release builds of the desktop and of `gitpoulpi`:
#   (cd desktop && cargo build --release) && cargo build --release -p gitpoulpi-cli
# found under CARGO_TARGET_DIR when set (one for both), else desktop/target and
# target, or wherever GPD_DESKTOP / GPD_CLI point.
# Optional: oxipng (lossless recompression of the PNGs; OXIPNG=path if it is
# not on PATH, e.g. extracted from `pacman -Sp oxipng` like sway).
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/.." && pwd)
: "${GPD_W:=1400}"
: "${GPD_H:=900}"
# shellcheck source=docs-screenshots/lib.sh
source "$here/docs-screenshots/lib.sh"

ALL_SHOTS=(desktop-main desktop-menu-bar desktop-palette desktop-settings desktop-settings-sync desktop-diff)

keep=0; list=0; GPD_OUT="$repo/docs/user/images"; GPD_LANG=en; wanted=()
while [ $# -gt 0 ]; do
  case $1 in
    --keep) keep=1 ;;
    --list) list=1 ;;
    --out) GPD_OUT=$2; shift ;;
    --lang) GPD_LANG=$2; shift ;;
    -h|--help) sed -n '2,29p' "$0"; exit 0 ;;
    *) wanted+=("$1") ;;
  esac
  shift
done
if [ $list = 1 ]; then printf '%s\n' "${ALL_SHOTS[@]}"; exit 0; fi
[ ${#wanted[@]} -eq 0 ] && wanted=("${ALL_SHOTS[@]}")
[ -f "$repo/crates/gitpoulpi-i18n/locales/$GPD_LANG.toml" ] || die "unknown language: $GPD_LANG (see crates/gitpoulpi-i18n/locales)"

# one CARGO_TARGET_DIR for both, else each workspace's own target folder
DESKTOP="${GPD_DESKTOP:-${CARGO_TARGET_DIR:-$repo/desktop/target}/release/gitpoulpi-desktop}"
CLI="${GPD_CLI:-${CARGO_TARGET_DIR:-$repo/target}/release/gitpoulpi}"
for t in "$DESKTOP" "$CLI"; do [ -x "$t" ] || die "missing $t (see the header for the build commands)"; done
command -v wtype >/dev/null && command -v grim >/dev/null || die "need wtype and grim"
mkdir -p "$GPD_OUT"

GPD_ROOT=${GPD_ROOT:-/tmp/gp-desk}   # fixed: it shows in the window's title bar
rm -rf "$GPD_ROOT"; mkdir -p "$GPD_ROOT"
GPD_WORK="$GPD_ROOT/work"
SESSION=gpdesk
REPO_DIR="$GPD_ROOT/fx/orbit"
export GITPOULPI_CONFIG_DIR="$GPD_ROOT/config"
DESKTOP_PID=""

# The environment of every program started here: the fixture's HOME, temp XDG
# dirs, no machine git config, no route to the real session (no Hyprland, X11
# or D-Bus session bus: the window reads no portal, sends no notification).
run_env() {
  env -u HYPRLAND_INSTANCE_SIGNATURE -u DISPLAY -u DBUS_SESSION_BUS_ADDRESS -u SWAYSOCK \
    -u GITPOULPI_ENV -u GIT_AUTHOR_NAME -u GIT_AUTHOR_EMAIL -u GIT_COMMITTER_NAME -u GIT_COMMITTER_EMAIL \
    WAYLAND_DISPLAY="$GPD_WAYLAND" \
    HOME="$GPD_ROOT/fx/home" GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null \
    LC_ALL=C.UTF-8 TZ=UTC GITPOULPI_CONFIG_DIR="$GITPOULPI_CONFIG_DIR" \
    XDG_DATA_HOME="$GPD_ROOT/xdg/data" XDG_CONFIG_HOME="$GPD_ROOT/xdg/config" \
    XDG_DATA_DIRS="$GPD_ROOT/xdg/data" XDG_CONFIG_DIRS="$GPD_ROOT/xdg/config" \
    XDG_CACHE_HOME="$GPD_ROOT/xdg/cache" XDG_STATE_HOME="$GPD_ROOT/xdg/state" \
    "$@"
}
# The CLI joins the desktop's daemon (its own namespace, src/namespace.rs).
gp() { (cd "$REPO_DIR" && run_env GITPOULPI_ENV=desktop "$CLI" -s "$SESSION" "$@"); }

seed_config() {
  mkdir -p "$GITPOULPI_CONFIG_DIR" "$GPD_ROOT/xdg/data" "$GPD_ROOT/xdg/config" "$GPD_ROOT/xdg/cache" "$GPD_ROOT/xdg/state"
  cat > "$GITPOULPI_CONFIG_DIR/config.toml" <<T
[general]
auto_fetch_interval_minutes = 0
fetch_on_tab_open = false
remember_tabs = false

[ui]
language = "$GPD_LANG"

[updates]
mode = "off"

# "ui show" (the diff shot) applies at once instead of asking the user
[mcp]
ui_control = "auto"
T
  # The desktop's own interface file: the dark theme of the guide's pictures
  # (the default, `system`, would follow the machine's appearance) and the
  # language (the default, `auto`, would follow the machine's locale).
  printf '[ui]\ntheme = "dark"\nlanguage = "%s"\n' "$GPD_LANG" > "$GITPOULPI_CONFIG_DIR/desktop.toml"
}

# --- input: wtype against the private compositor only -----------------------
# Each wtype run is a new virtual keyboard; the window may miss a key sent at
# once with the new keymap, so every run waits 300 ms first.
wt() { WAYLAND_DISPLAY="$GPD_WAYLAND" wtype -s 300 "$@"; settle; }
press() { wt -k "$1"; }                          # press F10
chord() { wt -M "$1" -k "$2" -m "$1"; }          # chord ctrl p
type_text() { wt -d 40 "$1"; }
esc_all() { press Escape; press Escape; press Escape; }

# wait_state <fixed string> [seconds]: polls `ui state` (what the window reports:
# its tab, central view, open overlay, diff...) until the JSON holds the string.
wait_state() {
  local want=$1 limit=${2:-20} i
  for i in $(seq 1 $((limit * 5))); do
    gp --json ui state 2>/dev/null | tr -d ' \n' | grep -qF -- "$want" && return 0
    sleep 0.2
  done
  WAYLAND_DISPLAY="$GPD_WAYLAND" grim "$GPD_WORK/timeout.png" || true
  echo "timed out waiting for: $want (window: $GPD_WORK/timeout.png)" >&2; gp --json ui state >&2 || true; return 1
}
# Dialogs, the palette and menus animate in: give them time to land.
settle_anim() { sleep "${GPD_ANIM:-1.2}"; }
open_palette() { chord ctrl p; wait_state '"overlay":"palette"'; settle_anim; }

start_desktop() {
  seed_config
  run_env setsid "$DESKTOP" --session "$SESSION" --new-window "$REPO_DIR" \
    </dev/null >"$GPD_WORK/desktop.log" 2>&1 &
  DESKTOP_PID=$!
  wait_state '"central":"log"' 60 || { cat "$GPD_WORK/desktop.log" >&2; die "the desktop window never showed the Log"; }
  sleep 2
}
stop_desktop() {
  [ -n "$DESKTOP_PID" ] && kill "$DESKTOP_PID" 2>/dev/null || true
  DESKTOP_PID=""
  gp daemon stop >/dev/null 2>&1 || true
}
cleanup() {
  stop_desktop
  sway_down
  [ $keep = 1 ] && echo "kept $GPD_ROOT" || rm -rf "$GPD_ROOT"
}
trap cleanup EXIT

# --- shots -------------------------------------------------------------------
# Each leaves the window as the picture shows it, captures, and goes back to the
# plain main window (WIP row selected, as on start).
shot_desktop-main() { shot desktop-main; }
shot_desktop-menu-bar() {
  press F10; settle_anim                                         # the first menu, File
  # Left only ever steps to the previous heading (Right opens a row's submenu):
  # File -> Help Tools Hosting Git
  local i; for i in 1 2 3 4; do press Left; sleep 0.5; done
  press Right; settle_anim   # the Git menu's first row, its Git submenu

  shot desktop-menu-bar; esc_all
}
shot_desktop-palette() {
  open_palette
  type_text stage; settle_anim
  shot desktop-palette; esc_all
}
shot_desktop-settings() {
  # the palette's Settings row opens Settings on that very row, its list open
  open_palette
  type_text "Settings: Menu bar"; settle_anim
  press Return; wait_state '"overlay":"settings"'; settle_anim
  press Escape; press Down; settle_anim   # close the list; the Zoom row below scrolls into view
  shot desktop-settings; esc_all
}
shot_desktop-settings-sync() {
  # the palette's Settings row for GPD_SYNC_ROW (a choice row of the Synchronization page)
  # opens Settings on that row; GPD_SYNC_DOWN more Down presses move the selection below it
  open_palette
  type_text "${GPD_SYNC_ROW:-Settings: Update channel}"; settle_anim
  press Return; wait_state '"overlay":"settings"'; settle_anim
  press Escape; settle_anim
  local i; for i in $(seq 1 "${GPD_SYNC_DOWN:-0}"); do press Down; done
  settle_anim
  shot desktop-settings-sync; esc_all
}
shot_desktop-diff() {
  # a view change asked within 1.5 s of a key is deferred to the user (RECENT_INPUT)
  sleep 2
  gp ui show diff src/table.rs --unstaged >/dev/null
  # the "shown by cli" note on the status line ends at the first refresh at
  # least 3 s later (status::MIN_LIFETIME)
  sleep 3.5
  open_palette; type_text "View: Refresh"; settle_anim; press Return
  sleep 3
  shot desktop-diff; esc_all
}

"$here/docs-screenshots/fixture.sh" "$GPD_ROOT/fx" >/dev/null
sway_up
start_desktop
for s in "${wanted[@]}"; do
  echo "== $s"
  "shot_$s"
done
oxipng=${OXIPNG:-$(command -v oxipng || true)}
if [ -n "$oxipng" ]; then
  for s in "${wanted[@]}"; do "$oxipng" -q -o max --strip safe "$GPD_OUT/$s.png"; done
else
  echo "oxipng not found: the PNGs are not recompressed (OXIPNG=/path/to/oxipng)" >&2
fi
