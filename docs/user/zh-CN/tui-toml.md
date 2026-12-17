[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · **简体中文**

# `tui.toml` 参考

`tui.toml` 的每一个键、它的默认值以及作用：终端界面的界面设置。文件在哪里、如何生成、值如何确定：见[配置参考](config-reference.md)。共有设置在 [`config.toml`](config-toml.md) 中。

在表格中，**重启**表示该值在启动时读取；其余的都会立即生效（或在下一次刷新、fetch 或关闭设置时生效）。

## `tui.toml` 中的 `[ui]`

**Log 与图**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto`（终端能绘制图片时用图片，否则用字符）、`image`、`text`。**重启。** |
| `ui.image_protocol` | `"auto"` | 图片（图、头像）如何传送到终端：`auto`、`kitty`、`iterm2`、`sixel`、`none`。`auto` = 在 kitty、Ghostty、iTerm2 3.7.7 及更高版本以及设置了 `kitty_graphics = true` 的 herdr 中使用 Kitty 协议；在 WezTerm 和 Rio（透明度混合）、旧版 iTerm2 和 mintty（不透明背景）中使用 iTerm2 协议；在 Windows Terminal、foot、Tabby、Konsole、mlterm、背后的终端支持 sixel 的 tmux，以及启动应答中声明支持 sixel 的任何终端（以 `-ti vt340` 启动的 xterm、开启图像的 VS Code 终端）中使用 sixel（图所在的列和头像）；在 zellij、screen 和未知终端中使用字符。在 tmux 中，kitty 图片需要此处设为 `kitty`，并配合 `allow-passthrough on`（[多路复用器](multiplexers.md)）。当终端的伪控制台丢弃或错放图片时（Windows 上的 WezTerm 20240203、Rio 和 mintty），请使用 `ui.graph_renderer = "text"`（[选择终端](terminals.md#windows)）。**重启。** |
| `ui.theme` | `"system"` | 配色主题：内置的 slug（`gitpoulpi theme list` 会列出全部）、`<config>/themes/` 中某个文件的 slug，或 `system`（跟随终端的浅色或深色背景，在启动时检测；旧值 `default` 含义相同）。`config set` 会拒绝未知的名称。参见[主题](themes.md)。 |
| `ui.graph_color_theme` | `"theme"` | 泳道调色板：`theme`（跟随主题）或任意泳道调色板名称：`gitpoulpi`、`light`、`material`、`serie`，以及其他主题的调色板。 |
| `ui.graph_lane_background` | `"off"` | `off` 或 `row_tint`（图后方有一条淡淡的泳道颜色带，边缘还有一道竖条）。**应用：切换图行着色**（`Ctrl+N Shift+Y`）可切换它；**应用：更改图配色主题…**（`Ctrl+N Shift+T`）可选择 `ui.graph_color_theme`。 |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`、`medium`、`subtle`（仅配合 `row_tint`）。 |
| `ui.toolbar_position` | `"bottom"` | `top`、`bottom`、`left`、`right`。`left` 和 `right` 绘制为一列；窗口窄于 80 列时回退为 `bottom`。 |
| `ui.toolbar_align` | `"start"` | `start`、`center`、`end`：按钮在工具栏上的位置（一行的左、中、右；一列的上、中、下）。 |
| `ui.dialog_geometry` | `"session"` | `session`、`saved`、`never`：你移动或调整过大小的对话框（拖动标题栏或边框，或按 `Ctrl+N m`）是否保持其位置。对所有对话框统一生效的一项设置（每个对话框在其下各自保持自己的位置和大小）：保持到 GitPoulpi 关闭（默认）、保存在磁盘上留到下次启动（所有对话框都在数据文件夹中的同一个 `dialog_geometry.txt` 里），或完全不保持（每个对话框都在默认位置以默认大小打开）。 |
| `ui.toolbar_pr_pinned` | `true` | 拉取请求按钮固定在工具栏的最末端；`false` 则让它与其他按钮一起排列。 |
| `ui.statusbar_position` | `"bottom"` | `top`（仓库标签页上方）或 `bottom`。 |
| `ui.tabs_position` | `"top"` | `top`、`bottom`（窗口最后一行，位于状态栏下方）或 `left`（左边缘的一列；窄于 80 列时仍在顶部）。 |
| `ui.graph_show_stashes` | `true` | Log 中每个 stash 占一行。 |
| `ui.ref_connector` | `true` | 从引用标签到其 commit 的一条细线。 |
| `ui.column_resize` | `"line"` | 在 Log、Radar 以及 diff、文件和 Blame 视图的 commit 列中如何抓取列边界。`line`：每条边界是一个单元格宽的间隙，表头中带一个小刻度；指针位于边界上时（在表头或表格中的任意位置），会在全高范围内画出一条细的强调色线，从线上任意位置拖动都可调整宽度。`header`：没有间隙和刻度；边界之后的表头单元格的第一个字符会亮起，从那里拖动即可调整（仅限表头）。键盘调整键和命令面板中的各行在两种模式下相同。 |
| `ui.ref_tree` | `true` | 在引用侧栏中按 `/` 将分支和 tag 分组为文件夹（`y` 可切换）。 |
| `ui.tree_folders_first` | `true` | 在文件窗格（更改、详情、比较）的树视图中，文件夹先列出其子文件夹，再列出文件；`false` 保持普通的路径顺序。平铺列表不变（设置 > 日志与图）。 |
| `ui.graph_ghost_ref` | `true` | Log 的 Ref 列会为没有自身 ref 的悬停 commit，在列里有空间时，显示一个淡色药丸，内含它所属分支（否则为远程分支）的名称；绝不显示 tag。已删除的分支由合并它的 merge commit 的标题推断，并以删除线绘制。悬停在药丸上会显示其类型。 |
| `ui.reveal_on_ref_click` | `true` | 在引用窗格中点击某个引用（分支、tag、远程分支、stash）会将 Log 滚动到其 commit 并让该行闪烁；commit 的选择不会移动。 |
| `ui.log_wip_counts_in_message` | `true` | 更改列被隐藏时，在 WIP 消息中显示 WIP 的更改数量。 |
| `ui.log_columns_layout` | `"fit"` | Log 各列的布局方式。`fit`：每个可见列都恰好适应窗格，只有 `message` 伸缩；窗格较窄时整列会让出空间。`scroll`：各列保持宽度（`message` 也是），不会让出空间，表格比窗格宽时可横向滚动。 |
| `ui.log_column_widths_scroll` | 空 | 旧键：Log 的列宽现在按仓库保存，在它的 `repo-state.toml` 中（`[log_columns]`，`fit` 和 `scroll` 两张表，名称 -> 单元格数；`scroll` 可以包含 `message`，`fit` 从不包含）。没有已保存列宽的仓库，若你有旧的 `ui.log_column_widths` / `ui.log_column_widths_scroll` 就使用它们，否则首次打开时按内容调整。 |
| `ui.log_columns_hidden`, `ui.log_columns_order` | 空 | 显示哪些 Log 列（`ref`、`graph`、`message`、`author`、`date`、`sha`、`changes`）及其顺序，在你隐藏或拖动某一列时写入；所有仓库共用。`message` 不能被隐藏。`ui.log_column_widths` 是旧键（见上）。 |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | 空 | diff 旁 [Commit 列](interface-tour.md#commit-列)自己的各栏，与 Log 的列相互独立：显示的栏按名称列出（`ref`、`graph`、`message`、`author`、`date`、`changes`、`sha`；为空表示泳道、消息、作者和日期），它们从左到右的顺序，用同样的名称表示（为空表示刚才列出的顺序；漏掉的名称按该顺序排在后面），以及拖动得到的各栏宽度（以单元格计，未列出的栏为自动宽度），在你选择、移动或调整各栏时写入。`message` 不能被隐藏。在这些键出现之前写入的会话文件会被读取一次并导入其中。 |
| `ui.sidebar_sections_hidden` | 空 | 你隐藏的左侧窗格分区（`local`、`remote`、`worktrees`、`stashes`、`tags`、`pull_requests`、`issues`、`submodules`），通过窗格的右键菜单或命令面板写入。至少始终会保留一个存在的分区。这是默认值：每个仓库可以隐藏自己的分区（保存在该仓库的状态文件中），此键适用于没有自己选择的仓库；*用于所有仓库* 会写入它。 |
| `ui.sidebar_sections_scope` | `"repository"` | 左侧窗格分区由谁决定：`repository`（每个仓库各自保存，`ui.sidebar_sections_hidden` 是默认值）或 `global`（所有仓库都显示 `ui.sidebar_sections_hidden`，更改也写入它）。来回切换不会丢失任何一套：开启 `global` 期间，各仓库自己的选择仍保存在它们的状态文件中。设置：*左侧窗格分区*。 |
| `ui.language` | `"auto"` | 界面语言：`auto`（系统区域设置，否则为英语）、`en`、`fr`、`es`、`pt-BR`、`pt-PT`、`it`、`de`、`zh-CN`、`ja`、`ko`、`ru`、`uk`、`pl`、`cs`、`nl`、`sv`、`tr`。**即时生效。** `GITPOULPI_LANG` 会覆盖它。本构建中没有的语言会显示英语。**应用：更改语言…**（`Ctrl+N l`）也可以设置它，并带有实时预览。CLI 和 MCP 的输出始终是英语。 |
| `ui.translate_git_terms` | `false` | `false`：commit、push、pull、stash、tag…… 在所有语言中都保持英语。`true`：使用所选语言的 git 词汇（法语的 “remiser”“étiquette”“valider”……）。**即时生效。** |
| `ui.git_terms_english` | `false` | 仅限 ja、ko 和 zh-CN：显示英文的 git 词汇（stage、unstage、staged、unstaged……），而不是它们的音译或翻译。`ui.translate_git_terms` 为 `true` 时无效。**即时生效。** |
| `ui.mouse_enabled` | `true` | `false` 会把鼠标（以及文本选择）留给终端。**重启。** |
| `ui.mouse_scroll_lines` | `3` | 滚轮每格滚动的 Log 行数，1 到 20。**重启。** |
| `ui.kitty_keyboard` | `"auto"` | `auto` 会向终端请求 kitty 键盘协议（这样 `Ctrl+,`、`Ctrl+Enter`、`Ctrl+Shift+N` 才能送达；仅限 Unix，tmux 从不应答：见[多路复用器](multiplexers.md#tmux)）；`off` 从不请求。**重启。** |

**头像**（默认关闭；开启后会把作者邮箱的 SHA-256 哈希发送给 Gravatar，并向你已连接的 GitHub/GitLab 账号查询）

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.avatars` | `"off"` | `graph`（在图片图的 commit 圆圈中）、`author`（在作者列中）、`both`（两处：commit 圆圈和作者列）、`off`。在 `ui.avatars` 不存在时，旧的 `ui.show_avatars`（`true`）仍按 `author` 读取。 |
| `ui.avatar_fallback` | `"identicon"` | `identicon`（在本地生成）或 `initials`。在没有图片协议的终端上，始终使用首字母徽章。 |
| `ui.author_tooltip_avatar` | `false` | `true` 会在 Log 的作者单元格（以及图中图片）的悬停提示中，于姓名和邮箱旁显示作者头像；终端无法绘制图像时，改为显示头像回退。`ui.avatars` 为 `off` 时无效。 |

**Diff 与编辑器显示**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` 或 `split`（在 diff 中按 `m`）。 |
| `ui.diff_hunks_only` | `true` | `false` 会显示整个文件并在原位显示更改（`H`）。 |
| `ui.diff_whitespace_glyphs` | `false` | WS（`s`）：在 diff 和文件视图的行上，以较淡的颜色把空格画成 `·`、制表符画成 `→`、行尾画成 `¬`。复制时始终得到真实文本。 |
| `ui.diff_ignore_whitespace` | `false` | 忽略空白字符（diff 栏的 `⋯` 菜单，`Shift+S`）：一行被删除的行和它变成的新增行，去掉空白字符后相同时，显示为一行未更改的行，没有其他更改的 hunk 会消失。关闭时显示仅空白字符的更改。 |
| `ui.diff_word_wrap` | `false` | 对过长的 diff 行自动换行（`w`；设置 > Diff 与编辑器）。 |
| `ui.diff_intraline` | `true` | 用更深的背景色标出变更行中变更的词（命令面板 `Diff：切换变更词高亮`；设置 > Diff 与编辑器）。 |
| `ui.minimap` | `false` | 在 diff 和编辑器的滚动条旁显示缩略图（`M`）。 |
| `ui.text_cursor` | `"terminal"` | 获得焦点的文本框的插入符显示在哪里：`terminal` 把终端自身的光标放在那里（闪烁的竖线，因此终端的光标设置和输入法的候选窗口会跟随它；没有文本框拥有键盘时隐藏，退出时恢复为你自己的光标样式），`drawn` 绘制 GitPoulpi 自己的插入符字形并保持终端光标隐藏。实时生效。 |
| `ui.color_depth` | `"auto"` | `auto`、`truecolor`、`256` 或 `16`：使用多少种颜色绘制。`auto` 为 truecolor，但 Apple Terminal（256）、Linux 控制台（16）以及没有 `COLORTERM` 的 `*-256color` 终端（256）除外。即时生效。参见[主题](themes.md)。 |
| `ui.input_color` | `"theme"` | 文本框背景：`theme`（主题自带的）、`gray`、`blue`、`slate`、`dark`、`custom`。 |
| `ui.input_color_custom` | `"#2a2a2a"` | `custom` 颜色，`#rrggbb`。 |
| `ui.composer_files` | `"expanded"` | AI commit 编辑区打开时，每个方案的文件为 `expanded`（展开）或 `collapsed`（折叠）。 |
| `ui.blame_side` | `"right"` | Blame 视图中注释列（头像、作者、年龄、摘要）所在的一侧：`right`（默认）或 `left`。 |
| `ui.blame_width` | `46` | Blame 注释列的宽度，以单元格计（24 到 90）。拖动其边框，或在视图中按 `<` / `>`；新宽度会保存在这里。 |
| `ui.pr_terminology` | `"auto"` | `auto`（GitHub 上称 Pull Request，GitLab 上称 Merge Request）、`pull_request`、`merge_request`。 |
| `ui.hide_finished_pr_chip` | `true` | `true`：已检出分支最新的 pull request 或 merge request 一旦关闭或 merge，就隐藏工具栏上显示它的徽章；改为显示暗淡的 `+ PR` 徽章（发起新的请求），就像该分支没有请求一样。`false`：徽章始终显示最新的请求，无论其状态如何。 |

你在 diff 中切换的各项设置会立即保存在此处，并用于之后打开的每一个 diff。

**日期**：`ui.date_format`（`"YYYY-MM-DD"`，Blame / 文件历史的日期列）、`ui.date_time_format`（`"YYYY-MM-DD HH:mm"`，Log 的日期列）和 `ui.date_verbose_format`（`"D MMMM YYYY HH:mm"`，commit 详情、日期提示以及*复制 > 日期*）。标记：`YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D` `dddd` `ddd`（星期，全称 / 缩写）`HH` `mm` `ss`；其他内容原样复制。月份和星期的名称跟随 `ui.language`；在日期数字之后书写的月份，在有属格形式的语言（俄语、乌克兰语、波兰语、捷克语）中使用属格。`D MMMM YYYY` 在日语、中文和韩语中按年份在前书写（`2024年3月5日`）。`ui.date_locale`（`"system"` 为默认值，或 `"english"`）会让名称无论使用何种语言都保持英语。

**代理、终端与标签页文件夹**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | 窗口是否接受来自代理的 `ui show` / `ui propose`（设置 > 代理与 MCP > *允许 AI 代理控制视图*）。关闭后，没有任何代理能触及它。参见 [MCP 与代理](mcp-and-agents.md#向用户展示内容)。 |
| `ui.launch` | `"off"` | 在没有窗口打开时，代理是否可以打开 GitPoulpi 窗口：`off`、一个预设（`kitty`、`foot`、`alacritty`、`wezterm`、`wezterm-tab`、`ghostty`、`gnome-terminal`、`xdg-terminal-exec`、`windows-terminal`、`windows-terminal-tab`、`tmux`、`zellij`、`cmux`）或 `custom`。 |
| `ui.launch_command` | `""` | `custom` 模板：`{repo}`、`{session}`、`{gitpoulpi}`。会被拆分为参数，不涉及 shell。 |
| `ui.tab_dir_follow` | `"buttons"` | `buttons`（标签页行提供*退出并 cd 到此*）或 `auto`（每次退出都会更改 shell 的文件夹，新标签页会运行默认的*打开方式*条目）。参见[跟随标签页文件夹](following-the-tab-folder.md)。 |
| `ui.launch_terminal` | `"auto"` | 桌面快捷方式（设置 > 启动器）和 Windows 上的重新打开用来启动 GitPoulpi 的终端。`auto` 从已安装的终端中选择（Windows：Windows Terminal，否则依次为 WezTerm、Alacritty、普通控制台；Linux：`xdg-terminal-exec`，否则为找到的第一个终端；macOS：如果安装了 iTerm2、Ghostty、WezTerm 或 kitty 则使用它，否则使用 Terminal），`default` 为系统自身的默认终端，也可以是终端 ID，例如 `windows-terminal`、`wezterm`、`alacritty`、`console`、`kitty`、`foot`、`ghostty`、`gnome-terminal`、`konsole`、`iterm`、`apple-terminal`。 |
| `ui.relaunch_in_terminal` | `true` | 仅限 Windows：当 exe 通过双击在自己的控制台中启动时，GitPoulpi 会在 `ui.launch_terminal` 中重新打开并退出。直接运行 exe 的终端（`wezterm-gui start -- gitpoulpi.exe`、`wt.exe gitpoulpi.exe`、Rio、Tabby、Alacritty `-e`）同样是自己的控制台，但不是传统的控制台窗口：它们绝不会被重新启动。关闭：留在该控制台中。 |
| `ui.reuse_window` | `true` | 点击 GitPoulpi 快捷方式（`gitpoulpi launch`）时，显示已打开的 GitPoulpi 的窗口，而不是再启动一个。关闭：每次点击都会启动新窗口。 |

### 图像

| 键 | 默认值 | 含义 |
|---|---|---|
| `ui.image_view` | `true` | 在 Diff 视图和文件视图中，将属于图像的二进制文件（PNG、JPEG、GIF、WebP、BMP 等）显示为图片。关闭：显示普通的二进制提示。 |
| `ui.image_view_max_mib` | `32` | 大于此值（MiB）的图像不会被解码；改为显示信息卡片。 |
| `ui.image_view_max_unit` | `"auto"` | 设置中显示该上限所用的单位：`mib`、`gib`（1024 MiB）或 `auto`。仅影响显示：上限始终是 `image_view_max_mib` MiB，范围 1 到 1024。 |
| `ui.image_view_text_fallback` | `"halfblock"` | 在没有图像协议的终端上：`halfblock`（彩色半块字符）或 `card`（仅信息卡片）。 |
| `ui.image_view_pixelated_from` | `"2x"` | 从该缩放比例起，放大时显示方形像素而不是平滑处理：`1x`、`2x`、`never`。 |
| `ui.image_view_sync` | `true` | 更改前和更改后的窗格共用同一个缩放比例和滚动位置。 |

**尚未使用**（会被接受和保存，但没有任何东西读取它们）：`ui.graph_colorization`（已从设置中移除；加载时仍被接受）、`ui.date_word_format`（已从设置中移除；加载时仍被接受）。旧的 `ui.diff_view_mode` 会被一次性读取为 `diff_layout` / `diff_hunks_only`。
旧的 `ui.diff_show_whitespace`（意为“显示仅空白字符的更改”）为 `false` 且文件本身未设置 `diff_ignore_whitespace` 时，读作 `diff_ignore_whitespace = true`；它从不开启符号显示，也从不被重写。它的环境变量 `GITPOULPI_UI_DIFF_SHOW_WHITESPACE` 也按同样方式读取。

## `[merge]`

文件：`tui.toml`。

merge 冲突编辑器（[解决 merge 冲突](merge-conflicts.md)）。设置 > Diff 与编辑器中会显示它。

| 键 | 默认值 | 含义 |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | 编辑器区域的宽度（以列计），达到该宽度时 A 和 B 并排显示（长行可横向滚动：Shift+滚轮、Shift+方向键）。更窄时，一次只显示一侧，并用标签页切换。`40` 是最小值，`0` 表示始终并排显示（40 列以下的提示仍会保留）。编辑器打开时会隐藏引用面板和状态窗格，所以它的区域通常就是整个窗口。 |

## `[keybindings]`

文件：`tui.toml`。

重新绑定 TUI 的快捷键；设置 > 键盘与鼠标可编辑它。

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # default Ctrl+G
nav_prefix = "Alt+n"             # default Ctrl+N
settings   = ["Ctrl+,", "F2"]    # a list = alternatives
tab_menu   = []                  # unbound

[keybindings.git_prefix]         # the key pressed after the git prefix
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`；设置的值会替换该操作的默认值，删除该行即可恢复默认值。组合键写法：`Ctrl+Shift+N`、`Alt+n`、`F2`、`PageDown`、`Space`、`,`、`P`（= `Shift+p`）。错误的条目绝不会阻塞任何东西：TUI 会忽略它，保留默认值，并在状态栏上说明。`[keybindings.sequence]` 按 id 绑定你的 [`[[sequences]]`](config-toml.md#sequences)。上下文、操作 id、默认值和冲突规则：[键盘快捷键](keybindings.md)。
