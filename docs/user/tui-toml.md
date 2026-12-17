**English** · [Čeština](cs/tui-toml.md) · [Deutsch](de/tui-toml.md) · [Español](es/tui-toml.md) · [Français](fr/tui-toml.md) · [Italiano](it/tui-toml.md) · [日本語](ja/tui-toml.md) · [한국어](ko/tui-toml.md) · [Nederlands](nl/tui-toml.md) · [Polski](pl/tui-toml.md) · [Português (Brasil)](pt-BR/tui-toml.md) · [Português (Portugal)](pt-PT/tui-toml.md) · [Русский](ru/tui-toml.md) · [Svenska](sv/tui-toml.md) · [Türkçe](tr/tui-toml.md) · [Українська](uk/tui-toml.md) · [简体中文](zh-CN/tui-toml.md)

# `tui.toml` reference

Every key of `tui.toml`, its default and what it does: the terminal UI's interface settings. Where the file is, how it appears and how a value is chosen: [Configuration reference](config-reference.md). The common settings are in [`config.toml`](config-toml.md).

In the tables, **Restart** means the value is read at start-up; everything else
applies at once (or at the next refresh, fetch or Settings close).

## `[ui]` in `tui.toml`

**Log and graph**

| Key | Default | Values and effect |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (a picture where the terminal can draw one, characters elsewhere), `image`, `text`. **Restart.** |
| `ui.image_protocol` | `"auto"` | How pictures (graph, avatars) reach the terminal: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = Kitty protocol in kitty, Ghostty, iTerm2 3.7.7 or newer and a herdr with `kitty_graphics = true`; the iTerm2 protocol in WezTerm and Rio (transparency blended), older iTerm2 and mintty (opaque backdrop); sixel (the graph column and avatars) in Windows Terminal, foot, Tabby, Konsole, mlterm, in tmux when the terminal behind it takes sixel, and in any terminal whose start-up answers name sixel (an xterm started with `-ti vt340`, a VS Code terminal with images on); characters in zellij, screen and unknown terminals. In tmux, kitty pictures need `kitty` here plus `allow-passthrough on` ([Multiplexers](multiplexers.md)). Where the terminal's pseudo-console drops or misplaces pictures (WezTerm 20240203, Rio and mintty on Windows) use `ui.graph_renderer = "text"` ([Choosing a terminal](terminals.md#windows)). **Restart.** |
| `ui.theme` | `"system"` | The color theme: a built-in slug (`gitpoulpi theme list` lists them all), the slug of a file in `<config>/themes/`, or `system` (follows the terminal's light or dark background, detected at start-up; the old value `default` means the same). `config set` rejects unknown names. See [Themes](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Lane palette: `theme` (follow the theme) or any lane palette name: `gitpoulpi`, `light`, `material`, `serie`, and the palettes of the other themes. |
| `ui.graph_lane_background` | `"off"` | `off` or `row_tint` (a faint band of the lane color behind the graph, plus a bar at its edge). **App: Toggle Graph Row Tints** (`Ctrl+N Shift+Y`) flips it; **App: Change Graph Color Theme...** (`Ctrl+N Shift+T`) picks `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (only with `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` and `right` draw a column; a window under 80 columns falls back to `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: whether a dialog you moved or resized (drag its title bar or borders, or `Ctrl+N m`) keeps its place. One setting for every dialog (each keeps its own place and size under it): until GitPoulpi closes (default), on disk for the next launch (every dialog in the one `dialog_geometry.txt` in the data folder), or not at all (every dialog opens at its default place and size). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: where the buttons sit along the toolbar (left, middle, right of a row; top, middle, bottom of a column). |
| `ui.toolbar_pr_pinned` | `true` | The pull request button is pinned to the far end of the toolbar; `false` lets it flow with the other buttons. |
| `ui.statusbar_position` | `"bottom"` | `top` (above the repository tabs) or `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (the last row of the window, below the status line) or `left` (a column at the left edge; under 80 columns it stays on top). |
| `ui.graph_show_stashes` | `true` | A row per stash in the Log. |
| `ui.ref_connector` | `true` | A thin line from a ref pill to its commit. |
| `ui.column_resize` | `"line"` | How a column boundary is grabbed in the Log, the Radar and the commit column of the diff, file and blame views. `line`: each boundary is a one-cell gap with a small tick in the header; while the pointer is on the boundary, in the header or anywhere down the table, a thin accent line is drawn over the full height and a drag from anywhere along it resizes. `header`: no gap and no tick; the first character of the header cell after the boundary lights up and a drag from there resizes (only the header). The keyboard sizing keys and the palette rows are the same in both modes. |
| `ui.ref_tree` | `true` | Group branches and tags on `/` into folders in the Refs sidebar (`y` toggles it). |
| `ui.tree_folders_first` | `true` | In the tree view of the file panes (Changes, details, compare) a folder lists its sub-folders before its files; `false` keeps the plain path order. The flat list is unchanged (Settings > Log & graph). |
| `ui.graph_ghost_ref` | `true` | The Log's Ref column shows a faded pill with the name of the branch (else remote branch) a hovered commit belongs to, when the commit has no ref of its own and the column has room; never a tag. A deleted branch is inferred from the merge commit subject that merged it and drawn struck through. Hovering the pill names its kind. |
| `ui.reveal_on_ref_click` | `true` | A single click on a ref (branch, tag, remote branch, stash) in the Refs pane scrolls the Log to its commit and flashes the row; the commit selection does not move. |
| `ui.log_wip_counts_in_message` | `true` | WIP change counts in the WIP message while the Changes column is hidden. |
| `ui.log_columns_layout` | `"fit"` | How the Log lays its columns out. `fit`: every visible column fits the pane exactly and only `message` flexes; when the pane is narrow whole columns give way. `scroll`: columns keep their widths (`message` too), nothing gives way, and the table scrolls sideways when it is wider than the pane. |
| `ui.log_column_widths_scroll` | empty | Legacy: the Log's column widths are now per repository, in its `repo-state.toml` (`[log_columns]`, `fit` and `scroll` maps, name -> cells; `scroll` may hold `message`, `fit` never does). A repository with none saved uses the legacy `ui.log_column_widths` / `ui.log_column_widths_scroll` if you have them, else it is fitted to its content on first open. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | empty | The Log columns (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) shown and their order, written when you hide or drag a column; shared by every repository. `message` cannot be hidden. `ui.log_column_widths` is legacy (see above). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | empty | The parts of the [commit column](interface-tour.md#the-commit-column) beside a diff, on their own, apart from the Log's: the shown parts by name (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; empty is lanes, message, author and date), their order left to right by the same names (empty is the order just listed; a name left out follows in that order) and the dragged widths in cells per part (a part left out is automatic), written when you choose, move or size the parts. `message` cannot be hidden. A session file written before these keys existed is read once into them. |
| `ui.sidebar_sections_hidden` | empty | The left-pane sections you hid (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), written from the pane's right-click menu or the palette. At least one existing section always stays shown. This is the default: each repository can hide its own sections (kept in its state file), and this key applies to a repository with no choice of its own; *Use for all repositories* writes it. |
| `ui.sidebar_sections_scope` | `"repository"` | Whose choice the left-pane sections are: `repository` (each repository keeps its own, `ui.sidebar_sections_hidden` being the default) or `global` (every repository shows `ui.sidebar_sections_hidden`, and a change is written there). Switching never loses either set: the per-repository choices stay in their state files while `global` is on. Settings: *Left pane sections*. |
| `ui.language` | `"auto"` | The interface language: `auto` (the system locale, else English), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Live.** `GITPOULPI_LANG` overrides it. A language that is not in this build shows English. **App: Change Language...** (`Ctrl+N l`) sets it too, with a live preview. CLI and MCP output stays in English. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... stay English in every language. `true`: the chosen language's git vocabulary (French "remiser", "étiquette", "valider"...). **Live.** |
| `ui.git_terms_english` | `false` | Only ja, ko and zh-CN: show the English git words (stage, unstage, staged, unstaged...) instead of their transcription. No effect while `ui.translate_git_terms` is `true`. **Live.** |
| `ui.mouse_enabled` | `true` | `false` leaves the mouse (and text selection) to the terminal. **Restart.** |
| `ui.mouse_scroll_lines` | `3` | Log rows per wheel notch, 1 to 20. **Restart.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` asks the terminal for the kitty keyboard protocol (so `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N` arrive; Unix only, tmux never answers: see [Multiplexers](multiplexers.md#tmux)); `off` never asks. **Restart.** |

**Avatars** (off by default; turning them on sends a SHA-256 hash of author
emails to Gravatar, and asks your connected GitHub/GitLab account)

| Key | Default | Values and effect |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (in the commit circle of the picture graph), `author` (in the Author column), `both` (the commit circle and the Author column), `off`. The old `ui.show_avatars` (`true`) still reads as `author` while `ui.avatars` is absent. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generated locally) or `initials`. On a terminal with no picture protocol the initials badge is always used. |
| `ui.author_tooltip_avatar` | `false` | `true` shows the author's avatar in the tooltip of the Log's Author cell (and of the picture in the graph), beside the name and email; where the terminal cannot draw images, the avatar fallback instead. No effect while `ui.avatars` is `off`. |

**Diff and editor display**

| Key | Default | Values and effect |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` or `split` (`m` in a diff). |
| `ui.diff_hunks_only` | `true` | `false` shows the whole file with the changes in place (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS (`s`): draw a space as `·`, a tab as `→` and the end of a line as `¬`, in a muted color, on diff and File View lines. A copy still gives the real text. |
| `ui.diff_ignore_whitespace` | `false` | Ignore whitespace (the diff bar's `⋯` menu, `Shift+S`): a removed line and the added line it became, equal once their blanks are taken out, show as one unchanged line, and a hunk with no other change disappears. Off: whitespace-only changes show. |
| `ui.diff_word_wrap` | `false` | Wrap long diff lines (`w`; Settings > Diff & editor). |
| `ui.diff_intraline` | `true` | Paint the changed words of a changed line with a stronger background (palette `Diff: Toggle Changed Words Highlight`; Settings > Diff & editor). |
| `ui.minimap` | `false` | A minimap beside the scrollbar of the diff and the editor (`M`). |
| `ui.text_cursor` | `"terminal"` | Where the caret of a focused text field is shown: `terminal` puts the terminal's own cursor there (a blinking bar, so the terminal's cursor settings and an input method's candidate window follow it; hidden when no field has the keyboard and restored to your own cursor style on exit), `drawn` paints GitPoulpi's own caret glyph and keeps the terminal cursor hidden. Live. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` or `16`: how many colors to draw with. `auto` is truecolor except on Apple Terminal (256), the Linux console (16) and `*-256color` terminals without `COLORTERM` (256). Live. See [Themes](themes.md). |
| `ui.input_color` | `"theme"` | Text-field background: `theme` (the theme's own), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | The `custom` color, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | The AI commit composer opens with each proposal's files `expanded` or `collapsed`. |
| `ui.blame_side` | `"right"` | Which side of the Blame view holds the annotation column (avatar, author, age, summary): `right` (default) or `left`. |
| `ui.blame_width` | `46` | The Blame annotation column's width in cells (24 to 90). Drag its border, or press `<` / `>` in the view; the new width is saved here. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request on GitHub, merge request on GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Hides the toolbar chip of the checked-out branch's latest pull or merge request once it is closed or merged; the dim "+ PR" chip (start a new one) shows instead, as if the branch had none. `false`: the chip always shows the latest request, whatever its state. |

The diff toggles you change inside a diff are saved here at once and used by
every diff opened afterwards.

**Dates**: `ui.date_format` (`"YYYY-MM-DD"`, the Blame / File History date column),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, the Log's Date column) and
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, the commit details, the Date
tooltip and *Copy > Date*). Tokens: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (weekday, full / abbreviated) `HH` `mm` `ss`; anything else is
copied as is. Month and weekday names follow `ui.language`, and a month written
after a day number is the genitive form where the language has one (Russian,
Ukrainian, Polish, Czech). A `D MMMM YYYY` run is written year-first in Japanese,
Chinese and Korean (`2024年3月5日`). `ui.date_locale` (`"system"`, the default, or
`"english"`) keeps the names English whatever the language.

**Agents, terminals and the tab folder**

| Key | Default | Values and effect |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | The window accepts `ui show` / `ui propose` from agents at all (Settings > Agents & MCP > *Allow AI agents to drive the view*). Off, no agent reaches it. See [MCP and agents](mcp-and-agents.md#showing-things-to-the-user). |
| `ui.launch` | `"off"` | Whether an agent may open a GitPoulpi window when none is open: `off`, a preset (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) or `custom`. |
| `ui.launch_command` | `""` | The `custom` template: `{repo}`, `{session}`, `{gitpoulpi}`. Split into arguments, no shell. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (the tab row offers *Quit & cd here*) or `auto` (every quit changes the shell's folder, and a new tab runs the default *Open in* entry). See [Following the tab folder](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | The terminal the desktop shortcuts (Settings > Launcher) and the Windows relaunch start GitPoulpi in. `auto` picks from what is installed (Windows: Windows Terminal, else WezTerm, Alacritty, the plain console; Linux: `xdg-terminal-exec`, else the first terminal found; macOS: iTerm2, Ghostty, WezTerm or kitty if installed, else Terminal), `default` is the OS's own, or a terminal id such as `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Windows only: when the exe is started by a double-click into a console of its own, GitPoulpi reopens itself in `ui.launch_terminal` and exits. A terminal that runs the exe directly (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) is a console of its own too, but not a classic console window: it is never relaunched. Off: it stays in that console. |
| `ui.reuse_window` | `true` | A click on a GitPoulpi shortcut (`gitpoulpi launch`) shows the window of a GitPoulpi that is already open instead of starting another one. Off: every click starts a new window. |

### Images

| Key | Default | Meaning |
|---|---|---|
| `ui.image_view` | `true` | Show a binary file that is an image (PNG, JPEG, GIF, WebP, BMP, ...) as a picture in the Diff view and the File View. Off: the plain binary notice. |
| `ui.image_view_max_mib` | `32` | Images bigger than this (MiB) are not decoded; an info card shows instead. |
| `ui.image_view_max_unit` | `"auto"` | The unit Settings shows the limit in: `mib`, `gib` (1024 MiB) or `auto`. Display only: the limit is always `image_view_max_mib` MiB, 1 to 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | On a terminal without an image protocol: `halfblock` (colored half-block characters) or `card` (info card only). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom from which enlarging shows square pixels instead of smoothing: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | The before and after panes share one zoom and scroll position. |

**Not used yet** (accepted, saved, but nothing reads them):
`ui.graph_colorization` (removed from Settings;
still accepted on load), `ui.date_word_format` (removed from Settings; still
accepted on load). The old `ui.diff_view_mode`
is read once as `diff_layout` / `diff_hunks_only`. The old
`ui.diff_show_whitespace` (which meant "show whitespace-only changes") is read
as `diff_ignore_whitespace = true` when it is `false` and the file does not set
`diff_ignore_whitespace` itself; it never turns the glyphs on, and is never
written back. Its environment variable `GITPOULPI_UI_DIFF_SHOW_WHITESPACE` is read the same way.

## `[merge]`

File: `tui.toml`.

The merge conflict editor ([Resolving merge conflicts](merge-conflicts.md)). Settings > Diff & editor shows it.

| Key | Default | Meaning |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | The width, in columns, of the editor's area from which A and B are shown side by side (long lines scroll sideways: Shift+wheel, Shift+arrows). Narrower, it shows one side at a time behind tabs. `40` is the lowest value, `0` means always side by side (the notice under 40 columns stays). The editor hides the Refs and Status panels while it is open, so its area is usually the whole window. |

## `[keybindings]`

File: `tui.toml`.

Rebinds the TUI's shortcuts; Settings > Keyboard & mouse edits it.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # default Ctrl+G
nav_prefix = "Alt+n"             # default Ctrl+N
settings   = ["Ctrl+,", "F2"]    # a list = alternatives
tab_menu   = []                  # unbound

[keybindings.git_prefix]         # the key pressed after the git prefix
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; a value replaces that action's
defaults, removing the line restores them. Chords: `Ctrl+Shift+N`, `Alt+n`,
`F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). A bad entry never blocks
anything: the TUI ignores it, keeps the default and says so on the status line.
`[keybindings.sequence]` binds your [`[[sequences]]`](config-toml.md#sequences) by id.
Contexts, action ids, defaults and the conflict rules: [Keybindings](keybindings.md).
