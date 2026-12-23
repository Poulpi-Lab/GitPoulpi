**English** · [Čeština](cs/desktop.md) · [Deutsch](de/desktop.md) · [Español](es/desktop.md) · [Français](fr/desktop.md) · [Italiano](it/desktop.md) · [日本語](ja/desktop.md) · [한국어](ko/desktop.md) · [Nederlands](nl/desktop.md) · [Polski](pl/desktop.md) · [Português (Brasil)](pt-BR/desktop.md) · [Português (Portugal)](pt-PT/desktop.md) · [Русский](ru/desktop.md) · [Svenska](sv/desktop.md) · [Türkçe](tr/desktop.md) · [Українська](uk/desktop.md) · [简体中文](zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop is GitPoulpi in its own native window. It is not a separate product: it has the same
features, the same names, the same command palette and the same shortcuts as the
terminal UI, and it talks to the same per-session background process, so a
change made from the desktop window, the terminal UI, the CLI or an AI agent
(MCP) shows up in the others at once.

Everything else in this documentation applies to the desktop window too. This
page lists only what is specific to it: how to get it, where its settings live,
the desktop conventions it adds, and the few terminal features it leaves out.
Where a gesture or a screen really differs, the other pages carry a short
**Desktop** note that links here.

## What it adds to the terminal UI

![The desktop window on a repository: the Refs sidebar, the commit graph and the working changes with the commit form](images/desktop-main.png)

The window keeps the terminal UI's layout (tabs, toolbar, Refs sidebar, Log,
right pane, status line) and every command, and adds the conventions of a
desktop application:

- **A menu bar**: File, Edit, View, Repository, Branch, Git, Hosting, Tools and
  Help. Every item is a command of the palette, with its shortcut on the right;
  the commands of a group sit in a submenu that opens beside it. An item that
  cannot run now is dimmed, and resting the pointer on it says why. By default
  the bar is hidden until you press `Alt` or `F10`; `Alt` + the underlined
  letter opens a menu directly. **Settings > Appearance > Menu bar** keeps it
  always visible, or never shows it. The shortcut column holds key chords only:
  a command reached in one place only (a key of the management tab, a
  double-click) shows none, and resting the pointer on it says where.
- **Zoom**: `Ctrl+Plus`, `Ctrl+Minus` and `Ctrl+0` (also on the keypad) scale
  the text of the whole window; the View menu and the palette have the same
  rows. **Settings > Appearance > Zoom (%)** sets it from 50 to 300.
- **The mouse everywhere**, with the system pointer shapes: a hand on controls,
  an I-beam wherever a drag selects text, resize shapes on dividers and column
  borders. Nothing depends on a terminal's support.
- **Drag and drop**: refs onto refs, files between the Unstaged and Staged
  boxes, rows of the rebase plan and of the Settings lists, board cards between
  columns. What you carry follows the pointer as a faded copy of itself: the
  same ref pill, row, tab or column header.
- **Movable and resizable dialogs**: drag a dialog by its title bar, resize the
  larger ones by any of their four borders and four corners, and double-click the
  title bar to put a dialog back at its own size and place. The keyboard twin is
  the same as in the terminal UI (`Ctrl+N` then `m`). See
  [Moving and resizing dialogs](mouse-and-gestures.md#moving-and-resizing-dialogs).
- **Text selection** with the mouse in the diff, the commit message of the
  commit details and the editor, copied to the system clipboard with `Ctrl+C`
  (or `y` in the diff).
- **Window controls in the title bar**: minimize, maximize and close, and a
  **Palette** button left of Global search that opens the command palette
  (`Ctrl+P`); the tab row keeps its `…` tab list but has no `⌘` button.
- **Its own fonts**: the interface and monospace fonts are built into the
  program, so no Nerd Font or emoji font is needed for the icons. Five parts of
  the window (interface, Log, sidebar, details, code) can each have their own
  family, size and weight.
- **Pictures drawn by the window**: the commit graph, the author avatars and the
  image view need no terminal graphics protocol.

![The menu bar shown with F10, the Git menu open: each item with its shortcut, the items that cannot run now dimmed](images/desktop-menu-bar.png)

The same keyboard-first design stays: `?` lists every key, `Ctrl+P` finds every
command, `Ctrl+,` opens the Settings.

![The command palette filtered on "stage"](images/desktop-palette.png)

## Getting it

Every release ships GitPoulpi Desktop next to the terminal product, with the
same version: a release archive per system (Windows x86_64, Linux x86_64, macOS
on Apple silicon and Intel), a Windows installer and an MSI, `install.sh
--product desktop` for Linux and macOS, and the package `gitpoulpi-desktop` for
Chocolatey, Scoop, apt and Homebrew (a cask), `GitPoulpi.GitPoulpiDesktop` for
winget and `gitpoulpi-desktop-bin` on the AUR. The table and the steps are in
[Installation](installation.md#gitpoulpi-desktop). Each of them installs the
window with its own copy of the `gitpoulpi` program, beside (never over) a
terminal install, and updates through its own channel like the terminal product
(see [Updates](updates.md)).

You need what the terminal UI needs (a system `git` 2.34 or newer, see
[What you need](installation.md#what-you-need)), except the terminal and the
Nerd Font.

### From crates.io

With a recent stable Rust toolchain:

```
cargo install --locked gitpoulpi-desktop
```

This compiles the `gitpoulpi-desktop` program into Cargo's `bin` folder. It
needs nothing beside it: the window starts its own background service. The
terminal UI launchers of its Settings look for `gitpoulpi` in the same folder;
`cargo install --locked gitpoulpi-cli` puts it there. On Linux the build needs
the development files of xcb and xkbcommon (Debian and Ubuntu:
`libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
libvulkan-dev libfontconfig-dev`). To update, run the same command again; the
update panel shows it when a new release is out.

### Building it from source

You also need a recent stable Rust toolchain. Then, from a clone of the
repository:

```
cd desktop
cargo build --release
```

The program is `desktop/target/release/gitpoulpi-desktop` (`.exe` on Windows).
From the root of the clone, `./build-desktop.sh` (Windows: `build-desktop`)
does the same and prints its size; `build-desktop-opti` and
`build-desktop-custom` make the optimized and the custom builds (see
[Custom builds](custom-builds.md#the-desktop-window)).
The first build compiles the user interface toolkit and takes several minutes.
The desktop code has its own Cargo workspace in `desktop/`, so it is not part of
the build of the root folder. A build made from source does not update itself
(see [Updates](updates.md)).

## First start

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (or `--repo PATH`, the terminal UI's spelling) is a repository or a
  folder inside one; without it, the current folder. Which tab opens follows the
  same rules as the terminal UI (the **Start tab** settings of
  [Settings > General](settings.md#general)).
- One window: starting the desktop again while one of its windows is open (from
  a terminal, a command alias or a shortcut) opens the folder as a tab of that
  window, shows the tab when the folder is already open, brings the window
  forward and ends. A start from a shortcut, or from a folder outside any
  repository, only brings the window forward. **Reuse an existing window**
  (Settings > Launcher, [`ui.reuse_window`](desktop-toml.md#ui-in-desktoptoml),
  on by default) turns this off: every start then opens a window of its own.
- `-a`, `--add [PATH]` opens PATH (default: the current folder) as a tab of the
  open window even when **Reuse an existing window** is off; with no window
  open it starts one on that folder. `--no-raise` leaves the window where it
  is, `--new-window` opens a window of its own once.
- `-s`, `--session NAME` joins another named session, as `--session` does for
  the CLI (see the [CLI reference](cli-reference.md)); with one of the options
  above, only a window of that session is used.
- `--theme`, `--lane-theme` and `--lang` override the theme, the graph color
  palette and the language for this run only. `-h` prints the options, `-V`
  the version; an unknown option is refused with the list.
- `--shortcut install|remove [launcher|desktop|startmenu]` creates or removes
  the window's shortcut, exactly as **Settings > Launcher** does, and ends
  without opening a window. The installers use it; `launcher` (the default) is
  the application menu, the Start menu or Applications.
- On macOS, opening the `GitPoulpi Desktop.app` bundle from the Finder or the
  Dock counts as a start from a shortcut (`--launcher`).

The window comes forward on Windows. On Linux it asks the desktop environment
to bring it forward; depending on the desktop it comes forward or is only
marked as wanting attention. Only desktop windows are ever used: a terminal UI
that is open is never given the tab.

The desktop window needs no other GitPoulpi program: it starts the session's
background process itself when none is running. The desktop and the terminal UI
are two separate programs, each with its own background processes, so neither
finds, brings forward or stops the other, even when both come from one
installation or one source checkout. A `gitpoulpi` CLI or AI agent started from
the desktop window (a terminal or an agent it opens) joins the desktop's
session, so what the agent does shows up in the window; one started elsewhere
works with the terminal UI's sessions.

## The launcher entry

**Settings > Launcher** works as in the terminal UI (see
[Settings](settings.md#launcher)), with one difference: the shortcuts created
from the desktop window start the desktop window. **Launcher: Create Shortcut**
and **Launcher: Create Desktop Shortcut** write the desktop program's own entry,
named `GitPoulpi Desktop` (`GitPoulpi Desktop (dev)` for a build from a
source checkout, a number after it when another installation already has the
name; the **Launcher name** row of **Settings > Launcher** renames it), in the app launcher or Start menu and on the Desktop. The
entry runs `gitpoulpi-desktop --launcher` directly, with no terminal, so
**Start tab from the launcher** applies to it. Its files have their own names,
so the terminal UI's shortcuts are never touched. On Linux the entry carries
the window's class (`gitpoulpi-desktop`), so a dock groups the window under it. Like the terminal UI's, the entry follows a
moved program or a new octopus color by itself, at each start. The desktop
program has its own octopus color: the **Octopus color** row of its Settings
and its About window set it (`desktop_logo_color`), and neither the terminal
UI's color nor the desktop's ever changes the other.

The command aliases, the PATH entry and the file manager's **Open in
GitPoulpi** menu are the installation's own and start the terminal UI, as they
do from the terminal UI's Settings.

## Settings: one shared file, one file per interface

The desktop window opens the same Settings screen as the terminal UI (same
pages, names, search and palette rows) and writes to three files of the same
config folder:

| File | Holds | Written by |
|---|---|---|
| `config.toml` | Everything common: repositories, accounts and integrations, git behavior, AI, MCP, updates, installations, external tools. | Both interfaces, the CLI. |
| `tui.toml` | The terminal UI's interface settings and its `[keybindings]`. | The terminal UI only. |
| [`desktop.toml`](desktop-toml.md) | The desktop window's interface settings and its `[keybindings]`. | The desktop window only. |

An interface setting (language, theme, graph colors, layout, columns, diff and
image display, dates, keybindings...) therefore has **one value per
interface**: changing the theme in the desktop window does not change the
terminal UI's, and the other way round. The classification of every key is
`KEY_HOME` in `crates/gitpoulpi-config/src/split.rs`.

- **A first start uses the built-in defaults.** `desktop.toml` is not copied
  from `tui.toml`: without the file the window starts with the language **Auto**
  and the theme **System** (`DesktopUiConfig::default()` in
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, which takes every shared
  default from `UiConfig::default()` in `crates/gitpoulpi-config/src/schema/ui.rs`).
  One default differs from the terminal UI's: **Author avatars**
  ([`ui.avatars`](desktop-toml.md#ui-in-desktoptoml)) is **graph** (the terminal UI's is off). An explicit value in the file wins.
- **Terminal (16 colors) stays in the terminal UI.** That theme (`terminal`)
  uses only the terminal's own 16 colors and is not readable in a window, so
  the desktop window does not list it, and
  `gitpoulpi config set desktop.ui.theme terminal` refuses it. A `desktop.toml`
  or a `--theme` that still names it gets the default theme **System**; the
  file is left as it is.
- **Edits made elsewhere apply within a second**: a text editor, the CLI or
  another window.
- **From the CLI**, the desktop keys are `desktop.ui.<key>`:
  `gitpoulpi config set desktop.ui.theme nord` writes `desktop.toml`, and
  `gitpoulpi config path` prints its path as `desktop_file`. The variable
  `GITPOULPI_DESKTOP_UI_<KEY>` overrides a key for one run, like
  `GITPOULPI_UI_<KEY>` for the terminal UI.
- **Keybindings**: **Settings > Keyboard & mouse** edits the
  [`[keybindings]`](desktop-toml.md#keybindings) table of `desktop.toml`, with the same syntax and rules as the terminal UI's
  (see [Keybindings](keybindings.md#rebinding)).
- `GITPOULPI_CONFIG_DIR` points the window at another config folder, as for
  every GitPoulpi program.

### Settings only the desktop window has

- **Menu bar** (Settings > Appearance): Always visible, When Alt is pressed (the
  default: hidden until `Alt` or `F10`), or Never (the command palette still
  reaches every command). Key:
  [`ui.menu_bar`](desktop-toml.md#menu-bar-and-zoom).
- **Zoom (%)** (Settings > Appearance): the zoom of the whole window, from 50 to
  300. Key: [`ui.zoom_percent`](desktop-toml.md#menu-bar-and-zoom).
- **Fonts** (Settings > Appearance): a family, a size and a weight for each of
  the interface, the Log, the sidebar, the details and the code. Keys:
  [`ui.font_<area>_*`](desktop-toml.md#fonts).
- **Chinese, Japanese and Korean text**: in these three languages the window
  draws the characters and their punctuation with one font of the right region,
  the first installed among the system's usual ones (Microsoft YaHei, PingFang
  SC or Noto Sans CJK SC for Chinese, for example). A font you choose under
  **Fonts** always comes first. For each of these languages GitPoulpi also
  offers one font known to draw it well: Noto Sans SC (8 MB), Noto Sans JP (5
  MB) or Noto Sans KR (5 MB), from `raw.githubusercontent.com` (the Noto CJK
  project, SIL Open Font License). It is optional. A strip over the Log offers
  it once, as a recommendation when no suitable font is installed; nothing is
  downloaded without your click, and **No thanks** is remembered.
  **Details...** opens the full explanation in Settings. Once downloaded, it
  comes before the system's fonts. Only GitPoulpi uses it: it is not installed
  on the system. On Windows and macOS it also draws the Latin letters of the
  interface, and code keeps the system's fonts. **Settings > Appearance >
  Fonts** and the `Fonts:` rows of the command palette still download the font
  later, or remove it. The file is checked before use and kept with its license
  in `~/.local/share/gitpoulpi/fonts` (Linux), `%APPDATA%\GitPoulpi\data\fonts`
  (Windows) or `~/Library/Application Support/GitPoulpi/fonts` (macOS). On a
  computer without a network, put the same file there yourself, from the [Noto
  CJK 2.004
  release](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF),
  under its own name (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` or
  `NotoSansKR-Regular.otf`), and restart the window.
- **Row spacing** and **Graph circle size** (Settings > Log & graph): the space
  between two Log rows and the size of the graph's circles. Keys:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#log-look).
- **Merge commit look** (Settings > Log & graph): how the graph draws a merge
  commit: Ringed dot (a small dot with a ring around it), Filled dot (the
  default, a dot filled with its lane's color, a little larger than the small
  circles) or Avatar (the author's picture, as on the other commits, only when
  **Author avatars** is graph or graph and author; otherwise the filled dot). The other commits do
  not follow it: **Author avatars** alone decides whether they show their
  author's picture. Key:
  [`ui.log_node_style`](desktop-toml.md#log-look).
- **Commit look** (Settings > Log & graph): how the graph draws a commit without
  an avatar, that is every commit but the merges while **Author avatars** is set
  to neither graph nor graph and author: Ring (the default, a small hollow
  ring), Filled dot (a small dot filled with its lane's color, as wide as the
  ring) or Ringed dot (a small dot with a ring around it). With **Author
  avatars** set to graph or graph and author, the commits show their author's
  picture instead; merge commits follow **Merge commit look**. Key:
  [`ui.log_commit_style`](desktop-toml.md#log-look).

![Settings > Appearance in the desktop window, with the Menu bar and Zoom (%) rows](images/desktop-settings.png)

The window also remembers, in `[ui]` of `desktop.toml`, what you set by
dragging: the [window size and position, whether it is maximized, and whether
the Refs sidebar and the right pane are shown and how wide](desktop-toml.md#window-and-panes),
the [Log column widths and the commit column beside a diff](desktop-toml.md#log-columns-and-commit-column).
Log column widths can also be kept [per repository](desktop-toml.md#repospath).
A value out of range in the file is pulled back into its range. Every key, its
default and its range: [`desktop.toml` reference](desktop-toml.md).

### Settings the desktop window does not show

These settings exist only because of what a terminal is, so the desktop
Settings leave them out (`offered_to()` in
`crates/gitpoulpi-app/src/settings/rows.rs`, from `TERMINAL_ONLY_SETTINGS` in
`crates/gitpoulpi-app/src/surface.rs` and the `tui.toml`-only keys of
`KEY_HOME`). [Settings](settings.md) marks each of them *(terminal UI only)*.

| Page | Settings |
|---|---|
| Launcher | Terminal for shortcuts, Reopen in that terminal on double-click |
| Agents & MCP | Open a window for agents, Launch command (custom) |
| Appearance | Text cursor, Color depth |
| Log & graph | Graph renderer, Image protocol, Column resizing |
| Diff & editor | Blame annotation width, Merge editor: side by side from (columns) |
| Open in | Follow the active tab's folder |
| Images | Without an image protocol |
| Keyboard & mouse | Kitty keyboard protocol, Mouse enabled, Mouse wheel lines |

**Column resizing** only picks how a column boundary is grabbed. The desktop
window resizes the columns of the Log, the Radar and the commit column by
dragging too, always with the **line** grab.

Since every row of the **General** tab of **Keyboard & mouse** is a terminal
setting, the desktop window does not list that tab: the page opens straight on
its **Keybindings**. The same goes for any Settings tab with no rows.

## What stays in the terminal UI

A few commands only make sense in a terminal and are absent from the desktop
window, its menus and its palette:

- **Scrolling a pane sideways** (`Alt+Left` / `Alt+Right` in the Refs sidebar,
  the commit details, the changed files and the working changes, and
  **View: Scroll the Pane Left/Right**): desktop panes shorten long names with
  an ellipsis and are resized by dragging their divider instead.
- **Tab: Quit and cd Here** and **Follow the active tab's folder**: they leave
  your shell in the repository's folder when GitPoulpi quits, and a desktop
  window has no shell around it. See
  [Following the active tab's folder](following-the-tab-folder.md).
- The terminal settings listed above (color depth, keyboard protocol, mouse
  reporting, image protocols and the text stand-in for pictures, text cursor
  shape, the terminal the launcher starts).

Everything else, from staging single lines to the history rewrite workbench,
the merge editor, reviews, the Radar and AI help, is in both.

A refusal that proposes actions instead (see [Proposed actions instead of
refusals](log-and-history.md#proposed-actions-instead-of-refusals)) opens its
menu at the **Push** button, as in the terminal UI. *Create a branch here...*
and *Choose another name...* ask for the name in a small dialog.

![The diff of an unstaged file, with the Stage hunk and Discard hunk buttons](images/desktop-diff.png)

## Gestures that differ

The mouse rules of [Mouse and gestures](mouse-and-gestures.md) hold, with these
differences:

- **Settings dropdowns pick on a single click**: a click on an entry chooses it
  and closes the list, also in the dropdowns that have a search field.
- **The pointer always changes shape**: no terminal support is needed (the
  terminal UI's pointer shapes depend on the terminal, see
  [Mouse pointer shape](mouse-and-gestures.md#mouse-pointer-shape)).
- **Copy goes to the system clipboard** directly; the terminal clipboard
  sequence (OSC 52) and its limits over SSH do not apply.
- **Long names are shortened, not scrolled**: where the terminal UI scrolls a
  pane sideways, drag the pane's divider to see more.
- **Typing goes through the system's text input**, so dead keys and input
  method composition work in the editor.
- **`Alt` and `F10`** show the menu bar while it is hidden. A tap on `Alt` puts
  the keyboard on the bar: the arrows move, `Down` or `Enter` opens a menu, and
  `Esc` or a click elsewhere hides it again. With the menu bar set to Never they
  do nothing.

## Developers

How the desktop window is built, run and tested is in
[`desktop/README.md`](../../desktop/README.md); the design decision is
[ADR 0011](../architecture/decisions/0011-a-second-native-desktop-frontend.md).
