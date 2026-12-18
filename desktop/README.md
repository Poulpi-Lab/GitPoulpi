# GitPoulpi desktop: developer notes

The native desktop frontend of GitPoulpi. What it is and how to use it is user documentation:
[docs/user/desktop.md](../docs/user/desktop.md). This page is for working on the code.

## Architecture

- **Why and how a second frontend**: [ADR 0011](../docs/architecture/decisions/0011-a-second-native-desktop-frontend.md).
  The terminal UI stays the base interface; the desktop is another IPC client of the same per-session daemon.
- **Shared logic** lives in the main workspace and is used by both frontends: `gitpoulpi-app` (graph lanes,
  Log rows, the action registry, keymap, palette, Settings model, parity rows) and `gitpoulpi-link` (the daemon
  client, the hosting, Radar, history and launcher models). The desktop crate draws; it decides as little as
  possible. A feature with a neutral part goes into those crates, not here.
- **Commands**: every toolbar button, menu item, palette row and key resolves a shared registry id through one
  dispatcher, `crates/gitpoulpi-desktop/src/commands/` (`ops.rs` maps ids to `Op`s, `exec.rs` runs them). The
  menu bar (`src/menu/`) is generated from the palette catalogue.
- **Settings**: `src/settings/` builds the Settings screen from `gitpoulpi_app::settings`; which rows a desktop
  window offers is `gitpoulpi_app::settings::rows::offered_to`, the desktop-only rows are
  `gitpoulpi_app::settings::desktop_only`. Writes go through `PrefsStore::set_setting` (`src/prefs/`): a
  `desktop.ui.*` key to `desktop.toml`, anything else to `config.toml`, never `tui.toml`. The schema is
  `gitpoulpi_config::DesktopConfig` (`crates/gitpoulpi-config/src/schema/desktop_ui.rs`), the file split
  `crates/gitpoulpi-config/src/split.rs`.
- **Parity with the terminal UI** is tracked in [parity/](parity/README.md); the generated table is
  [docs/parity.md](docs/parity.md).

## Layout

`desktop/` is its own cargo workspace with its own `Cargo.lock`; the root workspace excludes it, so the UI
toolkit's dependency tree never enters the terminal builds. The crate is `crates/gitpoulpi-desktop` (binary
`gitpoulpi-desktop`) and depends on the shared crates by path. The workspace version is kept equal to the root
one.

## Build and run

From this folder:

```sh
cargo build
cargo run -- [REPO] [--session NAME] [--theme SLUG] [--lane-theme SLUG] [--lang CODE] [--launcher]
```

`REPO` is a repository or a folder inside one; it defaults to the current directory. `--launcher` is what the
launcher shortcuts pass (the start tab of a start from a shortcut). `GITPOULPI_CONFIG_DIR` points the program at
another config directory; use a temporary one to keep your own settings out of a test run.

## Checks

```sh
scripts/check-desktop.sh   # from the repository root: fmt, clippy -D warnings, a no-default-features check, tests
```

The first build compiles the UI toolkit and takes several minutes.

The integration tests live in `crates/gitpoulpi-desktop/tests/` and are grouped into a few binaries, because
every test binary links the whole toolkit (hundreds of MB, most of the link time): `ai`, `dialogs`, `diff`,
`hosting`, `log`, `settings` and `shell`, each a `tests/<group>/main.rs` that declares its files as modules
(`autotests = false` plus a `[[test]]` entry per binary in `Cargo.toml`; a new test file goes into a group
and gets a `mod` line there). Two files keep their own binary because they change process-wide state:
`crash_hook` (the panic hook) and `workspaces_window` (the config directory). The shared helper folders
(`*_common/`) sit beside the groups and are included by `#[path]`; a helper that another one uses
(`crate::refs_ops_common`) must be declared in the group's `main.rs` too.

Run one test on its own:

```sh
cargo test -p gitpoulpi-desktop --test log -- --exact <module>::<test_name> --test-threads=1
```

`check-desktop.sh` reruns only the tests that failed, each alone, and counts them green when that passes.

## Fonts

The UI and monospace fonts are compiled into the binary. Their licences are in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Packaging and releases

GitPoulpi Desktop ships in every release, with the root workspace's version, as the product `gitpoulpi-desktop`
(the user side: [Installation](../docs/user/installation.md#gitpoulpi-desktop); the release jobs:
[Releasing](../docs/developer/releasing.md)).

- **Version**: keep `[workspace.package] version` here equal to the root `Cargo.toml`; `cargo run -p xtask --
  dist` (from the root) refuses to pack when they differ.
- **Archive**: `xtask dist` builds `-p gitpoulpi-desktop --profile dist --locked` here (into
  `$CARGO_TARGET_DIR/desktop`, else `desktop/target`) and packs `gitpoulpi-desktop-<version>-<target>` with the
  window, every terminal program (`gitpoulpi_config::release::DESKTOP_BINARIES`), a marker that says
  `product=desktop`, and per system: on Linux `share/applications/gitpoulpi-desktop.desktop`
  (`packaging/linux/`) and the hicolor icons; on Windows `gitpoulpi-desktop.ico`; on macOS the unsigned
  `GitPoulpi Desktop.app` bundle (Info.plist, an icns, the programs in `Contents/MacOS`). Not built for Linux
  arm64.
- **Icons**: the packages carry `assets/logo/gitpoulpi-desktop-256.png`, `-512.png` (also the icns entries
  and the Chocolatey `iconUrl`), `.ico` (16 to 256 px) and `.svg` (the hicolor scalable entry): the octopus
  this app draws, at rest, in the default colourway. The test `package_icon` fails when they differ from the
  drawing; `GITPOULPI_WRITE_DESKTOP_ICONS=1 cargo test -p gitpoulpi-desktop --lib package_icon` (here)
  writes them again.
- **Licences**: `cargo run -p xtask -- licenses` writes [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt)
  from this workspace's lock file (`--check` fails when it is stale); the archive carries it as
  `THIRD-PARTY-LICENSES-DESKTOP.txt`, with the terminal programs' file and the fonts' notices
  (`THIRD-PARTY-NOTICES-DESKTOP.md`). The cargo-deny policy is [deny.toml](deny.toml).
- **Installers**: `gitpoulpi-desktop --shortcut install|remove [launcher|desktop|startmenu]` makes the window's
  shortcut with no window (`src/shortcut_cmd.rs`); the Windows installer and `install.sh --product desktop` call
  it, so their shortcut is the one Settings > Launcher manages.
- **Updates**: the shared update code reads `product=desktop` from the marker and takes the desktop archive or
  package (`gitpoulpi_update::plan`, `gitpoulpi-updater`), and the updater starts the window again directly
  (never through the terminal launcher).
