[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · **简体中文**

# `desktop.toml` 参考

`desktop.toml` 的每一个键、它的默认值以及作用：[GitPoulpi Desktop](desktop.md) 的界面设置。文件在哪里、值如何确定：见[配置参考](config-reference.md)。共有设置在 [`config.toml`](config-toml.md) 中；终端界面在 [`tui.toml`](tui-toml.md) 中保存自己的一份界面设置。

只有桌面窗口会写入这个文件。没有这个文件时，窗口以内置默认值启动：它从不从 `tui.toml` 复制。在 CLI 中，这些键写作 `desktop.ui.<键>`（`gitpoulpi config set desktop.ui.theme nord`），`gitpoulpi config path` 以 `desktop_file` 显示该文件，变量 `GITPOULPI_DESKTOP_UI_<KEY>` 可在一次运行中覆盖某个键。从外部（文本编辑器、CLI）做的修改在一秒内生效。

在表格中，**重启**表示该值在启动时读取；其余的都会立即生效（或在下一次刷新、fetch 或关闭设置时生效）。

## `desktop.toml` 中的 `[ui]`

这些键的名称、取值和含义与 `tui.toml` 中相同，除 `ui.avatars` 外默认值也相同。每个界面各自保存自己的值。

**日志与图**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.theme` | `"system"` | 配色主题：内置的 slug（`gitpoulpi theme list` 列出全部）、`<config>/themes/` 中某个文件的 slug，或 `system`（按系统外观使用 GitPoulpi Dark 或 Light，并实时跟随）。终端界面的 **Terminal (16 colors)** 主题（`terminal`）不提供：指定它的文件会得到 `system`。见[主题](themes.md)。 |
| `ui.graph_color_theme` | `"theme"` | 泳道调色板：`theme`（跟随主题）或任意泳道调色板名称。 |
| `ui.graph_lane_background` | `"off"` | `off` 或 `row_tint`（图后方有一条淡淡的泳道颜色带，边缘还有一道竖条）。 |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`、`medium`、`subtle`（仅配合 `row_tint`）。 |
| `ui.toolbar_position` | `"bottom"` | `top`、`bottom`、`left`、`right`。`left` 和 `right` 画成一列。 |
| `ui.toolbar_align` | `"start"` | `start`、`center`、`end`：按钮在工具栏上的位置。 |
| `ui.toolbar_pr_pinned` | `true` | 拉取请求按钮固定在工具栏的最末端；`false` 则让它与其他按钮一起排列。 |
| `ui.statusbar_position` | `"bottom"` | `top`（在仓库标签页上方）或 `bottom`。 |
| `ui.tabs_position` | `"top"` | `top`、`bottom` 或 `left`（左边缘的一列）。 |
| `ui.dialog_geometry` | `"session"` | `session`、`saved`、`never`：你移动过或改过大小的对话框，是保持位置到 GitPoulpi 关闭（默认）、保存到磁盘供下次启动使用，还是完全不保持。 |
| `ui.graph_show_stashes` | `true` | Log 中每个 stash 占一行。 |
| `ui.ref_connector` | `true` | 从引用标签到其 commit 画一条细线。 |
| `ui.ref_tree` | `true` | 在引用侧栏中按 `/` 将分支和 tag 分组为文件夹。 |
| `ui.tree_folders_first` | `true` | 在文件窗格的树形视图中，文件夹先列出子文件夹再列出文件；`false` 保持普通的路径顺序。 |
| `ui.graph_ghost_ref` | `true` | 当指针悬停的 commit 没有自己的引用时，Log 的 Ref 列用淡色标签显示该 commit 所属的分支。 |
| `ui.reveal_on_ref_click` | `true` | 在引用窗格中单击某个引用，会将 Log 滚动到其 commit 并让该行闪烁；选择不会移动。 |
| `ui.log_wip_counts_in_message` | `true` | 在更改列隐藏时，在 WIP 消息中显示 WIP 的更改计数。 |
| `ui.log_columns_layout` | `"fit"` | `fit`：每个可见列都正好放进窗格，只有 `message` 伸缩。`scroll`：各列保持宽度，表格比窗格宽时可横向滚动。 |
| `ui.log_columns_hidden`, `ui.log_columns_order` | 空 | 显示哪些 Log 列（`ref`、`graph`、`message`、`author`、`date`、`sha`、`changes`）及其顺序，在你隐藏或拖动某一列时写入。`message` 不能被隐藏。宽度在 [`ui.column_widths_px`](#log-列与-commit-列) 中。 |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | 空 | diff 旁边 [commit 列](interface-tour.md#commit-列)的各部分，与 Log 的列分开：按名称列出显示的部分（为空时是泳道、消息、作者和日期）及其顺序。`message` 不能被隐藏。宽度在 [`ui.commit_column_widths_px`](#log-列与-commit-列) 中。 |
| `ui.sidebar_sections_hidden` | 空 | 你在左侧窗格中隐藏的分区（`local`、`remote`、`worktrees`、`stashes`、`tags`、`pull_requests`、`issues`、`submodules`）。没有自己选择的仓库使用此默认值。 |
| `ui.sidebar_sections_scope` | `"repository"` | `repository`（每个仓库保留自己的选择）或 `global`（所有仓库都显示 `ui.sidebar_sections_hidden`）。 |
| `ui.language` | `"auto"` | 界面语言：`auto`（系统区域设置，否则英语）、`en`、`fr`、`es`、`pt-BR`、`pt-PT`、`it`、`de`、`zh-CN`、`ja`、`ko`、`ru`、`uk`、`pl`、`cs`、`nl`、`sv`、`tr`。**即时生效。** `GITPOULPI_LANG` 和 `--lang` 优先。 |
| `ui.translate_git_terms` | `false` | `true`：使用所选语言的 git 术语，而不是英文单词。**即时生效。** |
| `ui.git_terms_english` | `false` | 仅 ja、ko 和 zh-CN：显示英文 git 术语而不是其音译。`ui.translate_git_terms` 为 `true` 时无效。**即时生效。** |

**头像**（开启后会把作者邮箱的 SHA-256 哈希发送给 Gravatar，并查询你已连接的 GitHub/GitLab 账户）

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph`（在图中 commit 的圆圈内；`ui.log_node_style = "avatar"` 时合并提交也显示）、`author`（在作者列中）、`both`（两处：commit 圆圈和作者列）、`off`。桌面版默认是 `graph`，终端界面默认是 `off`。旧的 `ui.show_avatars`（`true`）在没有 `ui.avatars` 时按 `author` 读取。 |
| `ui.avatar_fallback` | `"identicon"` | `identicon`（本地生成）或 `initials`。 |
| `ui.author_tooltip_avatar` | `false` | Log 行作者的悬停提示在姓名和地址旁显示作者头像。关闭时只显示姓名和地址。设置 > 外观 > **在作者悬停提示中显示头像**。 |

**diff 与编辑器显示**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` 或 `split`。 |
| `ui.diff_hunks_only` | `true` | `false` 显示整个文件，改动留在原处。 |
| `ui.diff_whitespace_glyphs` | `false` | WS：以较淡的颜色把空格画成 `·`、制表符画成 `→`、行尾画成 `¬`。复制时始终得到真实文本。 |
| `ui.diff_ignore_whitespace` | `false` | 忽略空白字符（diff 栏的 `...` 菜单，`Shift+S`）：仅在空白字符上不同的更改显示为未更改的行。只要缺少此键，旧的 `ui.diff_show_whitespace` 为 `false` 时在这里读作 `true`；旧键从不被重写，也从不开启符号显示。 |
| `ui.diff_word_wrap` | `false` | 对 diff 的长行自动换行。 |
| `ui.diff_intraline` | `true` | 用更深的背景标出改动行中改动的词。 |
| `ui.minimap` | `false` | 在 diff 和编辑器的滚动条旁显示缩略图。 |
| `ui.input_color` | `"theme"` | 文本框背景：`theme`、`gray`、`blue`、`slate`、`dark`、`custom`。 |
| `ui.input_color_custom` | `"#2a2a2a"` | `custom` 的颜色，`#rrggbb`。 |
| `ui.composer_files` | `"expanded"` | AI commit 编写器打开时，每个提案的文件为 `expanded` 或 `collapsed`。 |
| `ui.blame_side` | `"right"` | Blame 视图中注释列所在的一侧：`right` 或 `left`。 |
| `ui.pr_terminology` | `"auto"` | `auto`（GitHub 上叫 pull request，GitLab 上叫 merge request）、`pull_request`、`merge_request`。 |
| `ui.hide_finished_pr_chip` | `true` | 已检出分支最新的请求一旦关闭或 merge，就隐藏工具栏上显示它的徽章，改为显示暗淡的 `+ PR` 徽章。 |

你在 diff 中切换的 diff 选项会立即保存在这里。

**日期**：`ui.date_format`（`"YYYY-MM-DD"`，Blame / 文件历史的日期列）、`ui.date_time_format`（`"YYYY-MM-DD HH:mm"`，Log 的日期列）和 `ui.date_verbose_format`（`"D MMMM YYYY HH:mm"`，commit 详情）。占位符与 [`tui.toml`](tui-toml.md#tuitoml-中的-ui) 相同。`ui.date_locale`（默认 `"system"`，或 `"english"`）可让月份和星期名称无论何种语言都保持英文。

**代理与窗口**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | 窗口接受代理发来的 `ui show` / `ui propose`。见 [MCP 与代理](mcp-and-agents.md#向用户展示内容)。 |
| `ui.reuse_window` | `true` | **复用已打开的窗口**（设置 > 启动器）。桌面版已有窗口打开时再次启动它，会把该文件夹作为那个窗口的标签页打开，并把该窗口带到前台。关闭：每次启动都打开新窗口。`gitpoulpi-desktop --add` 总是使用已打开的窗口。 |

**图像**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.image_view` | `true` | 在 Diff 视图和文件视图中把属于图片的二进制文件显示为图片。 |
| `ui.image_view_max_mib` | `32` | 大于此值（MiB，1 到 1024）的图片不解码，改为显示信息卡片。 |
| `ui.image_view_max_unit` | `"auto"` | 设置中显示上限所用的单位：`mib`、`gib` 或 `auto`。仅影响显示。 |
| `ui.image_view_pixelated_from` | `"2x"` | 从哪个缩放倍数起，放大时显示方形像素而不是平滑处理：`1x`、`2x`、`never`。 |
| `ui.image_view_sync` | `true` | 改动前和改动后的窗格共用同一缩放和滚动位置。 |

**保留但桌面窗口不读取**：`ui.graph_colorization`（加载时接受，但没有任何地方读取）和 `ui.tab_dir_follow`（跟随标签页的文件夹需要 GitPoulpi 外面有一个 shell，而桌面窗口没有）。

## 桌面版专有的键

这些 `[ui]` 键只存在于 `desktop.toml` 中。尺寸和位置以逻辑像素为单位（随缩放而变化）。文件中超出范围的值在读取时会被拉回范围内；`gitpoulpi config set desktop.ui.<键>` 则会拒绝它。

### 菜单栏与缩放

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `auto`：菜单栏隐藏，直到按下 `Alt` 或 `F10`（轻按一下 `Alt` 会显示它并把键盘焦点交给它）。`always`：始终可见。`never`：从不显示，`Alt` 和 `F10` 不起作用，命令面板仍可使用所有命令。设置 > 外观 > **菜单栏**。 |
| `ui.zoom_percent` | `100` | 整个窗口的缩放（界面比例和字号），50 到 300。`Ctrl+Plus`、`Ctrl+Minus` 和 `Ctrl+0` 也可更改。设置 > 外观 > **缩放（%）**。 |

### 字体

窗口的五个部分各有自己的字体，每个部分有三个键：`ui.font_<area>_family`、`ui.font_<area>_size` 和 `ui.font_<area>_weight`，其中 `<area>` 是下面的某个词。它们位于设置 > 外观的 **字体** 下，立即生效。缺少的键取默认值。无法读取的值（不是五个词之一的字重、不是数字或超出范围的字号、空白或跨多行的字体族）也取默认值，不会影响文件的其余部分；`gitpoulpi config set` 则会拒绝它。本机未安装的字体族会用内置字体绘制。

| 部分 | 涵盖范围 | 默认字号 | 字号范围 |
|---|---|---|---|
| `ui` | 工具栏、菜单、标签页、对话框、设置和状态栏：窗口的基础文字，较小的标签据此确定大小 | `16` | 12 到 22 |
| `log` | Log 的各行（消息、作者、日期、SHA）及其列标题 | `13` | 10 到 18 |
| `sidebar` | 引用窗格和右侧窗格的列表（它们的基础文字） | `16` | 12 到 22 |
| `details` | 所选 commit 的详情和消息（消息的文字） | `13` | 10 到 20 |
| `code` | diff、文件视图、编辑器和merge 编辑器（等宽；行高随文字增长） | `12` | 9 到 24 |

| 键 | 默认值 | 取值与效果 |
|---|---|---|
| `ui.font_ui_family`、`ui.font_log_family`、`ui.font_sidebar_family`、`ui.font_details_family`、`ui.font_code_family` | `""` | 本机已安装的字体族；为空则使用内置字体（Adwaita Sans，`code` 为 JetBrains Mono）。 |
| `ui.font_ui_size`、`ui.font_log_size`、`ui.font_sidebar_size`、`ui.font_details_size`、`ui.font_code_size` | 见上文 | 100 % 缩放时的逻辑像素大小（缩放会按比例调整它）。 |
| `ui.font_ui_weight`、`ui.font_log_weight`、`ui.font_sidebar_weight`、`ui.font_details_weight`、`ui.font_code_weight` | `"regular"` | `light`、`regular`、`medium`、`semibold` 或 `bold`。因某种原因加粗的文字（标题、已检出的分支）保持加粗。 |

### Log 外观

位于设置 > 日志与图；立即生效。无法读取的值取默认值。

| 键 | 默认值 | 取值与效果 |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | 两行 Log 之间的空间：`compact`（22 px 的行）、`comfortable`（多 4 px）或 `spacious`（多 8 px）。文字、图的泳道和圆圈以及 ref 连接线保持居中。设置 > 日志与图 > **行间距**。 |
| `ui.log_node_size` | `"normal"` | 图中圆圈及其中头像的大小：`small`、`normal` 或 `large`。圆圈永远不会超出所在的行：大圆圈在更宽松的行间距下才有完整大小。设置 > 日志与图 > **图形圆圈大小**。 |
| `ui.log_node_style` | `"dot"` | 图形绘制合并提交的方式：`ringed`（外面有一圈环的小圆点）、`dot`（用所在线路颜色填充的圆点，比小圆圈略大）或 `avatar`（与其他提交一样显示作者图片，仅当 `ui.avatars` 为 `graph` 或 `both` 时生效；否则为 `dot`）。其他提交不受此设置影响：是否显示图片只由 `ui.avatars` 决定。旧值仍可读取：`dots` 和 `large_dots` 按 `dot`，`avatars` 按 `avatar`。设置 > 日志与图 > **merge commit 的样式**。 |
| `ui.log_commit_style` | `"ring"` | 图形绘制没有头像的提交的方式，即 `ui.avatars` 既不为 `graph` 也不为 `both` 时，除合并提交以外的所有提交：`ring`（空心的小圆环）、`dot`（用所在线路颜色填充的小圆点，与圆环一样宽）或 `ringed`（外面有一圈环的小圆点）。`ui.avatars = "graph"` 或 `"both"` 时，提交改为显示作者图片；合并提交遵循 `ui.log_node_style`。设置 > 日志与图 > **commit 的样式**。 |

### 窗口与窗格

在你移动、调整大小或最大化窗口，或拖动分隔条时写入。

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | 窗口大小，从 900 x 560 到 16000 x 16000。**重启。** |
| `ui.window_x`, `ui.window_y` | 无 | 窗口左上角，-32000 到 32000。没有时由窗口管理器放置。**重启。** |
| `ui.window_maximized` | `false` | 窗口以最大化状态打开。**重启。** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | 是否显示引用侧栏和右侧窗格。 |
| `ui.left_pane_width` | `260` | 引用侧栏的宽度，180 到 520。 |
| `ui.right_pane_width` | `380` | 右侧窗格的宽度，280 到 760。 |

### Log 列与 commit 列

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | Log 的 Ref 列，64 到 420。 |
| `ui.column_widths_px.graph_w` | `180` | 图列，48 到 700。 |
| `ui.column_widths_px.author_w` | `130` | 作者列，72 到 400。 |
| `ui.column_widths_px.date_w` | `132` | 日期列，124 到 240。 |
| `ui.column_widths_px.sha_w` | `72` | SHA 列，72 到 160。 |
| `ui.column_widths_px.message_w` | 不存在 | Log `scroll` 布局中的消息列，80 到 4000，在那里拖动或适配后才有；不存在时它占用其他列剩下的空间。`fit` 布局忽略它。 |
| `ui.commit_column` | `"auto"` | diff、文件或 blame 视图旁的 commit 列：`auto`（窗口足够宽时显示）、`on`、`off`。 |
| `ui.commit_column_mode` | `"file"` | 显示哪个列表：`file`（当前打开文件的 commit）或 `all`（全部 commit，带图）。 |
| `ui.commit_column_widths_px` | 空 | 拖动得到的 commit 列各部分宽度，按名称（`ref`、`graph`、`message`、`author`、`date`、`changes`、`sha`），24 到 800；未写出的部分自动决定，未知名称会被丢弃。 |

消息列占用其他列剩下的空间，但在 `scroll` 布局中设定过宽度后除外。`ui.column_widths_px` 保存没有自己列宽的仓库所用的宽度（见下文）。

## `[repos."<path>"]`

窗口按仓库记住的内容，放在仓库路径之下：`column_widths_px`（与 [`ui.column_widths_px`](#log-列与-commit-列) 相同的五个键，范围也相同），即该仓库自己的 Log 列宽。没有时，仓库使用 `ui.column_widths_px`。无法通过 `gitpoulpi config get|set` 访问。

## `[keybindings]`

桌面窗口自己的快捷键；在设置 > 键盘与鼠标（其 **键位绑定** 标签页）中编辑。语法和规则与 `tui.toml` 相同：`[keybindings.<context>] <action> = "<chord>"`，用列表表示备选按键，`[]` 表示解除绑定，删除某一行则恢复默认值。

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

上下文、动作 id、默认值和冲突：[键盘快捷键](keybindings.md#重新绑定)。
