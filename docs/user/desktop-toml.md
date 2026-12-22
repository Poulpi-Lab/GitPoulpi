**English** · [Čeština](cs/desktop-toml.md) · [Deutsch](de/desktop-toml.md) · [Español](es/desktop-toml.md) · [Français](fr/desktop-toml.md) · [Italiano](it/desktop-toml.md) · [日本語](ja/desktop-toml.md) · [한국어](ko/desktop-toml.md) · [Nederlands](nl/desktop-toml.md) · [Polski](pl/desktop-toml.md) · [Português (Brasil)](pt-BR/desktop-toml.md) · [Português (Portugal)](pt-PT/desktop-toml.md) · [Русский](ru/desktop-toml.md) · [Svenska](sv/desktop-toml.md) · [Türkçe](tr/desktop-toml.md) · [Українська](uk/desktop-toml.md) · [简体中文](zh-CN/desktop-toml.md)

# `desktop.toml` reference

Every key of `desktop.toml`, its default and what it does: the interface settings of [GitPoulpi Desktop](desktop.md). Where the file is and how a value is chosen: [Configuration reference](config-reference.md). The common settings are in [`config.toml`](config-toml.md); the terminal UI keeps its own copy of the interface settings in [`tui.toml`](tui-toml.md).

The desktop window alone writes this file. Without it the window starts with the built-in defaults: the file is never copied from `tui.toml`. From the CLI the keys are `desktop.ui.<key>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` prints the file as `desktop_file`, and the variable `GITPOULPI_DESKTOP_UI_<KEY>` overrides a key for one run. An edit made from outside (a text editor, the CLI) applies within a second.

In the tables, **Restart** means the value is read at start-up; everything else
applies at once (or at the next refresh, fetch or Settings close).

## `[ui]` in `desktop.toml`

These keys have the same names, values and meaning as in `tui.toml`, and the same defaults except `ui.avatars`. Each interface keeps its own value.

**Log and graph**

| Key | Default | Values and effect |
|---|---|---|
| `ui.theme` | `"system"` | The color theme: a built-in slug (`gitpoulpi theme list` lists them all), the slug of a file in `<config>/themes/`, or `system` (GitPoulpi Dark or Light as the system appearance is, followed live). The terminal UI's **Terminal (16 colors)** theme (`terminal`) is not offered: a file that names it gets `system`. See [Themes](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Lane palette: `theme` (follow the theme) or any lane palette name. |
| `ui.graph_lane_background` | `"off"` | `off` or `row_tint` (a faint band of the lane color behind the graph, plus a bar at its edge). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (only with `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` and `right` draw a column. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: where the buttons sit along the toolbar. |
| `ui.toolbar_pr_pinned` | `true` | The pull request button is pinned to the far end of the toolbar; `false` lets it flow with the other buttons. |
| `ui.statusbar_position` | `"bottom"` | `top` (above the repository tabs) or `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` or `left` (a column at the left edge). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: whether a dialog you moved or resized keeps its place until GitPoulpi closes (default), on disk for the next launch, or not at all. |
| `ui.graph_show_stashes` | `true` | A row per stash in the Log. |
| `ui.ref_connector` | `true` | A thin line from a ref pill to its commit. |
| `ui.ref_tree` | `true` | Group branches and tags on `/` into folders in the Refs sidebar. |
| `ui.tree_folders_first` | `true` | In the tree view of the file panes a folder lists its sub-folders before its files; `false` keeps the plain path order. |
| `ui.graph_ghost_ref` | `true` | The Log's Ref column shows a faded pill with the branch a hovered commit belongs to, when the commit has no ref of its own. |
| `ui.reveal_on_ref_click` | `true` | A single click on a ref in the Refs pane scrolls the Log to its commit and flashes the row; the selection does not move. |
| `ui.log_wip_counts_in_message` | `true` | WIP change counts in the WIP message while the Changes column is hidden. |
| `ui.log_columns_layout` | `"fit"` | `fit`: every visible column fits the pane and only `message` flexes. `scroll`: columns keep their widths and the table scrolls sideways when it is wider than the pane. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | empty | The Log columns (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) shown and their order, written when you hide or drag a column. `message` cannot be hidden. Their widths are in [`ui.column_widths_px`](#log-columns-and-commit-column). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | empty | The parts of the [commit column](interface-tour.md#the-commit-column) beside a diff, apart from the Log's: the shown parts by name (empty is lanes, message, author and date) and their order. `message` cannot be hidden. Their widths are in [`ui.commit_column_widths_px`](#log-columns-and-commit-column). |
| `ui.sidebar_sections_hidden` | empty | The left-pane sections you hid (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). The default for a repository with no choice of its own. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (each repository keeps its own choice) or `global` (every repository shows `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | The interface language: `auto` (the system locale, else English), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Live.** `GITPOULPI_LANG` and `--lang` override it. |
| `ui.translate_git_terms` | `false` | `true`: the chosen language's git vocabulary instead of the English words. **Live.** |
| `ui.git_terms_english` | `false` | Only ja, ko and zh-CN: the English git words instead of their transcription. No effect while `ui.translate_git_terms` is `true`. **Live.** |

**Avatars** (turning them on sends a SHA-256 hash of author emails to Gravatar,
and asks your connected GitHub/GitLab account)

| Key | Default | Values and effect |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (in the commit circle of the graph; on merge commits too with `ui.log_node_style = "avatar"`), `author` (in the Author column), `both` (the commit circle and the Author column), `off`. The desktop default is `graph`; the terminal UI's is `off`. The old `ui.show_avatars` (`true`) reads as `author` while `ui.avatars` is absent. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generated locally) or `initials`. |
| `ui.author_tooltip_avatar` | `false` | The tooltip of a Log row's author shows the author's avatar beside the name and address. Off, the name and address only. Settings > Appearance > **Show the avatar in the author tooltip**. |

**Diff and editor display**

| Key | Default | Values and effect |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` or `split`. |
| `ui.diff_hunks_only` | `true` | `false` shows the whole file with the changes in place. |
| `ui.diff_whitespace_glyphs` | `false` | WS: draw a space as `·`, a tab as `→` and the end of a line as `¬`, in a muted color. A copy still gives the real text. |
| `ui.diff_ignore_whitespace` | `false` | Ignore whitespace (the diff bar's `...` menu, `Shift+S`): changes that only differ in whitespace show as unchanged lines. The old `ui.diff_show_whitespace` set to `false` reads as `true` here while this key is absent; the old key is never written back and never turns the glyphs on. |
| `ui.diff_word_wrap` | `false` | Wrap long diff lines. |
| `ui.diff_intraline` | `true` | Paint the changed words of a changed line with a stronger background. |
| `ui.minimap` | `false` | A minimap beside the scrollbar of the diff and the editor. |
| `ui.input_color` | `"theme"` | Text-field background: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | The `custom` color, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | The AI commit composer opens with each proposal's files `expanded` or `collapsed`. |
| `ui.blame_side` | `"right"` | Which side of the Blame view holds the annotation column: `right` or `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request on GitHub, merge request on GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Hides the toolbar chip of the checked-out branch's latest request once it is closed or merged; the dim "+ PR" chip shows instead. |

The diff toggles you change inside a diff are saved here at once.

**Dates**: `ui.date_format` (`"YYYY-MM-DD"`, the Blame / File History date column),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, the Log's Date column) and
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, the commit details). The tokens
are those of [`tui.toml`](tui-toml.md#ui-in-tuitoml). `ui.date_locale`
(`"system"`, the default, or `"english"`) keeps month and weekday names English
whatever the language.

**Agents and windows**

| Key | Default | Values and effect |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | The window accepts `ui show` / `ui propose` from agents. See [MCP and agents](mcp-and-agents.md#showing-things-to-the-user). |
| `ui.reuse_window` | `true` | **Reuse an existing window** (Settings > Launcher). Starting the desktop again while one of its windows is open opens the folder as a tab of that window and brings the window forward. Off: every start opens a new window. `gitpoulpi-desktop --add` always uses the open window. |

**Images**

| Key | Default | Values and effect |
|---|---|---|
| `ui.image_view` | `true` | Show a binary file that is an image as a picture in the Diff view and the File View. |
| `ui.image_view_max_mib` | `32` | Images bigger than this (MiB, 1 to 1024) are not decoded; an info card shows instead. |
| `ui.image_view_max_unit` | `"auto"` | The unit Settings shows the limit in: `mib`, `gib` or `auto`. Display only. |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom from which enlarging shows square pixels instead of smoothing: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | The before and after panes share one zoom and scroll position. |

**Kept but not read by the desktop window**: `ui.graph_colorization` (accepted on
load, nothing reads it) and `ui.tab_dir_follow` (following the tab's folder needs
a shell around GitPoulpi, which a desktop window does not have).

## Desktop-only keys

These `[ui]` keys exist only in `desktop.toml`. Sizes and positions are in
logical pixels (they scale with the zoom). A value out of range in the file is
pulled back into its range when it is read; `gitpoulpi config set desktop.ui.<key>`
refuses it instead.

### Menu bar and zoom

| Key | Default | Values and effect |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`: always visible. `auto`: hidden until `Alt` or `F10` (a tap on `Alt` shows it with the keyboard on it). `never`: never shown, `Alt` and `F10` do nothing, the command palette still reaches every command. Settings > Appearance > **Menu bar**. |
| `ui.zoom_percent` | `100` | The zoom of the whole window (interface scale and font size), 50 to 300. `Ctrl+Plus`, `Ctrl+Minus` and `Ctrl+0` change it. Settings > Appearance > **Zoom (%)**. |

### Fonts

Five parts of the window have a font of their own, each with three keys:
`ui.font_<area>_family`, `ui.font_<area>_size` and `ui.font_<area>_weight`, where
`<area>` is one of the words below. They are on Settings > Appearance, under
**Fonts**, and apply at once. A missing key is the default. A value that cannot
be read (a weight that is not one of the five words, a size that is not a number
or is out of its range, a family that is blank or on several lines) is the
default too, without touching the rest of the file; `gitpoulpi config set`
refuses it instead. A family that is not installed on this computer draws in
the built-in font.

| Area | What it covers | Default size | Sizes |
|---|---|---|---|
| `ui` | The toolbar, menus, tabs, dialogs, Settings and the status line: the window's base text, the one smaller labels are sized from | `16` | 12 to 22 |
| `log` | The Log's rows (Message, Author, Date, SHA) and its column headers | `13` | 10 to 18 |
| `sidebar` | The Refs pane and the right pane's lists (its base text) | `16` | 12 to 22 |
| `details` | The selected commit's details and message (the message's text) | `13` | 10 to 20 |
| `code` | Diffs, file views, the editor and the merge editor (monospace; rows grow with the text) | `12` | 9 to 24 |

| Key | Default | Values and effect |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | A font family installed on this computer; empty is the built-in font (Adwaita Sans, JetBrains Mono for `code`). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | see above | The size in logical pixels at 100% zoom (the zoom scales it). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` or `bold`. Text that is bold for a reason (a heading, the checked-out branch) stays bold. |

### Log look

On Settings > Log & graph; they apply at once. A value that cannot be read is the
default.

| Key | Default | Values and effect |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | The space between two Log rows: `compact` (22 px rows), `comfortable` (4 px more) or `spacious` (8 px more). The text, the graph's lanes and circles and the ref connectors stay centered. Settings > Log & graph > **Row spacing**. |
| `ui.log_node_size` | `"normal"` | The size of the graph's circles and of the avatars in them: `small`, `normal` or `large`. A circle never outgrows its row: a large one gets its whole size with a roomier spacing. Settings > Log & graph > **Graph circle size**. |
| `ui.log_node_style` | `"dot"` | How the graph draws a merge commit: `ringed` (a small dot with a ring around it), `dot` (a dot filled with the lane's color, a little larger than the small circles) or `avatar` (the author's picture, as on the other commits, only while `ui.avatars` is `graph` or `both`; otherwise `dot`). The other commits do not follow it: `ui.avatars` alone decides whether they show a picture. The earlier values still read: `dots` and `large_dots` as `dot`, `avatars` as `avatar`. Settings > Log & graph > **Merge commit look**. |
| `ui.log_commit_style` | `"ring"` | How the graph draws a commit without an avatar, that is every commit but the merges while `ui.avatars` is neither `graph` nor `both`: `ring` (a small hollow ring), `dot` (a small dot filled with the lane's color, as wide as the ring) or `ringed` (a small dot with a ring around it). With `ui.avatars = "graph"` or `"both"` the commits show their author's picture instead; the merges follow `ui.log_node_style`. Settings > Log & graph > **Commit look**. |

### Window and panes

Written as you move, resize and maximize the window or drag a divider.

| Key | Default | Values and effect |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | The window size, from 900 x 560 up to 16000 x 16000. **Restart.** |
| `ui.window_x`, `ui.window_y` | absent | The window's top-left corner, -32000 to 32000. Absent: the window manager places it. **Restart.** |
| `ui.window_maximized` | `false` | The window opens maximized. **Restart.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Whether the Refs sidebar and the right pane are shown. |
| `ui.left_pane_width` | `260` | The Refs sidebar's width, 180 to 520. |
| `ui.right_pane_width` | `380` | The right pane's width, 280 to 760. |

### Log columns and commit column

| Key | Default | Values and effect |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | The Log's Ref column, 64 to 420. |
| `ui.column_widths_px.graph_w` | `180` | The Graph column, 48 to 700. |
| `ui.column_widths_px.author_w` | `130` | The Author column, 72 to 400. |
| `ui.column_widths_px.date_w` | `132` | The Date column, 124 to 240. |
| `ui.column_widths_px.sha_w` | `72` | The SHA column, 72 to 160. |
| `ui.column_widths_px.message_w` | absent | The Message column in the `scroll` Log layout, 80 to 4000, once dragged or fitted there; absent, it takes what the others leave. The `fit` layout ignores it. |
| `ui.commit_column` | `"auto"` | The commit column beside a diff, file or blame view: `auto` (shown when the window is wide enough), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Which list it shows: `file` (the commits of the open file) or `all` (every commit, with the graph). |
| `ui.commit_column_widths_px` | empty | The dragged widths of the commit column's parts, by name (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), 24 to 800; a part left out is automatic and an unknown name is dropped. |

The Message column takes what the others leave, except in the `scroll` layout once sized. `ui.column_widths_px` holds the
widths of a repository with none of its own (see below).

## `[repos."<path>"]`

What the window remembers per repository, under the repository's path:
`column_widths_px` (the same five keys as [`ui.column_widths_px`](#log-columns-and-commit-column),
with the same limits), the repository's own Log column widths. Without it the
repository uses `ui.column_widths_px`. Not reachable from `gitpoulpi config get|set`.

## `[keybindings]`

The desktop window's own shortcuts; Settings > Keyboard & mouse (its
**Keybindings** tab) edits them. The syntax and rules are those of `tui.toml`:
`[keybindings.<context>] <action> = "<chord>"`, a list for alternatives, `[]`
to unbind, and removing a line restores the defaults.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Contexts, action ids, defaults and conflicts: [Keybindings](keybindings.md#rebinding).
