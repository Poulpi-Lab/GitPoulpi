[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · **简体中文**

# 配置参考

配置文件的每一个键、它的默认值以及作用。你很少需要手动编辑文件：[设置界面](settings.md)（`Ctrl+,`）会在你更改时写入它们，`gitpoulpi config set` 也会。

## 两个文件：`config.toml` 和 `tui.toml`

设置保存在同一个文件夹中的两个文件里。

| 文件 | 内容 |
|---|---|
| `config.toml` | 使用 GitPoulpi 的每种方式共有的一切：仓库、账户与集成、git 行为、AI、MCP、更新、安装、外部工具，以及[`config.toml` 中的 `[ui]`](#configtoml-中的-ui)下列出的少数几个 `[ui]` 键。 |
| `tui.toml` | 终端界面的界面设置：`[ui]` 的大部分（主题、布局、列、diff 与图像显示、语言、鼠标与终端选项等）、整个 `[keybindings]` 表和 `merge.side_by_side_min_width`。它们列在 [`tui.toml` 中的 `[ui]`](#tuitoml-中的-ui)、[`[keybindings]`](#keybindings) 和 [`[merge]`](#merge) 下。 |

- **`tui.toml` 如何出现。** GitPoulpi 会自己创建它，内容是 `config.toml` 中已有界面设置的副本：在终端界面启动且 `config.toml` 存在时，或在第一次更改界面设置时。`config.toml` 不会因此被修改。
- **一旦它存在，它就是它所拥有的键的唯一来源。** 它没有提到的键取默认值，而不是旧的 `config.toml` 可能仍带有的值。要重置这样的键，请把它从 `tui.toml` 中删除。
- **较旧的 GitPoulpi** 与此版本并存时，会继续读取它自己完整的 `config.toml`。之后在较旧版本中更改的设置不会被较新的版本采用，反过来也一样。
- **某个键在哪个文件中。** `gitpoulpi config get <key>` 会在 JSON 字段 `file` 中打印该文件（使用 `--json`），`gitpoulpi config set <key> <value>` 会写入它，`gitpoulpi config path` 会打印 `path`（`config.toml`）和 `tui_file`（`tui.toml`）。无论键在哪个文件中，`gitpoulpi config get`、`set` 和 `GITPOULPI_UI_*` 变量都使用相同的键名（`ui.theme`）；变量仍然优先于两个文件。
- **安装。** 主安装以外的安装，其外观保存在 `config.toml` 中它自己的 `[installation.settings.<id>]` 条目里（见 [`[installation]`](#installation这台电脑上每个-gitpoulpi-一条记录)）。

下文的各节会说明各自在哪个文件中。展示表的示例（`[ui]`、`[[ui.open_in]]`）要写入节标题所指明的文件。

## 文件位置，以及取值如何确定

| | |
|---|---|
| 文件 | `%APPDATA%\GitPoulpi\config.toml`（Windows）、`~/.config/gitpoulpi/config.toml`（Linux）、`~/Library/Application Support/GitPoulpi/config.toml`（macOS），以及它旁边的 `tui.toml`。`gitpoulpi config path` 会打印这两个文件。 |
| 另一个文件夹 | `GITPOULPI_CONFIG_DIR=<dir>` 会移动整个配置文件夹（这些文件、`sessions/`、守护进程的端口文件）：用于便携安装、测试，或让代理远离你自己的设置。 |
| 优先级 | 内置默认值，然后是 `config.toml`（它所拥有的键则是 `tui.toml`），然后是 `GITPOULPI_*` 变量，然后是命令行标志。优先级最高者生效。错误的值（文件中拼错的选项、错误的变量）会报错，绝不会被悄悄忽略。 |
| 变量 | 将键名转为大写并把点号换成下划线：`general.auto_prune` 对应 `GITPOULPI_GENERAL_AUTO_PRUNE`。仅适用于 GitPoulpi 实际读取的键（不包括下文标注为*未使用*的键，也不包括 `ui.log_columns_hidden` 之类的列表）。 |
| 标志 | `--backend git2\|system` 会设置该命令所启动的守护进程的主 Git 后端（`git_backend.main`），不论文件中写的是什么。 |
| 令牌和密钥 | 绝不在此文件中。托管平台令牌和 AI API 密钥会交给你系统的凭据助手（Git Credential Manager、libsecret / `pass`、钥匙串）；文件中只保存一个引用（`token_ref`）。没有凭据助手时，保存令牌会失败并给出提示，令牌仅在本次会话中有效。 |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set` 会让文件保持精简（只保留有人设置过的键），并保留它未被要求处理的键，但会丢弃注释。它拒绝列表和整张表，`keybindings.*` 除外（多个组合键用空格分隔；留空表示解除绑定）。请在设置中或手动编辑 `[[profiles]]`、`[[integrations]]` 和 `[[ai.profiles]]`。

在表格中，**重启**表示该值在启动时读取；其余的都会立即生效（或在下一次刷新、fetch 或关闭设置时生效）。

## `[general]`

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `general.default_backend` | `"git2"` | 主 Git 后端的旧写法：`git2` 或 `system`。未设置 `git_backend.main` 时仍会读取（并且它的环境变量或 `--backend` 仍优先于文件中的 `git_backend.main`）。设置会写入 `git_backend.main` 并移除此键。见 [`[git_backend]`](#git_backend由哪种实现完成-git-的工作)。 |
| `general.auto_stash` | `"ask"` | 当本地更改妨碍 checkout、pull、merge 或 rebase 时：`ask`（TUI 中弹出对话框；CLI 和 MCP 会失败并提示 `--autostash`）、`always`（stash、执行、pop）或 `never`（拒绝）。参见[自动 stash](log-and-history.md#自动-stash)。 |
| `general.include_untracked_in_autostash` | `false` | 自动 stash 也会包含未跟踪的文件。 |
| `general.initial_commits_in_graph` | `5000` | Log 首先加载的 commit 数（至少 500）。设得更高会在超大仓库上消耗更多内存和绘制时间。 |
| `general.lazy_load_commits_in_graph` | `true` | 滚动到接近末尾时加载更早的 commit。关闭后：Log 停在初始数量。 |
| `general.commits_per_lazy_page` | `1000` | 每个后台页面加载的 commit 数（至少 50）。 |
| `general.max_commits_in_graph` | `100000` | 延迟加载停止的位置（每个 commit 约 300 字节）；`0` = 不限制。 |
| `general.auto_fetch_interval_minutes` | `5` | 每 N 分钟在后台 Fetch All，范围 0 到 60；`0` = 关闭。**重启。** |
| `general.auto_fetch_interval_unit` | `"auto"` | 设置中显示该间隔所用的单位：`minutes`、`hours` 或 `auto`。仅影响显示：间隔始终是 `auto_fetch_interval_minutes` 分钟。`auto`（以及没有这个键的配置）会选出能整除分钟数的最大单位（60 显示为“1 小时”，45 显示为“45 分钟”）；不合适的单位会被忽略。设置会同时写入两个键；旧版 GitPoulpi 会忽略单位，仍然读取分钟数。 |
| `general.fetch_on_tab_open` | `true` | 打开标签页时 Fetch All（如果 GitPoulpi 在不到 60 秒前刚 fetch 过该仓库，则跳过）。 |
| `general.auto_prune` | `true` | fetch 时也会 prune 已不存在的远程跟踪分支。 |
| `general.auto_prune_tags` | `false` | fetch 时也会删除远程已经删除的本地 tag（只涉及曾存在于远程的 tag；你从未 push 过的 tag 会保留）。需要 Git 2.41+。 |
| `general.hosting_refresh_minutes` | `5` | pull request / 议题列表和工具栏标签的刷新间隔，范围 0 到 120；`0` = 仅按需刷新以及在事件发生时刷新。 |
| `general.hosting_refresh_unit` | `"auto"` | 设置中显示该刷新间隔所用的单位：`minutes`、`hours` 或 `auto`，读取方式与 `general.auto_fetch_interval_unit` 相同。仅影响显示。 |
| `general.hosting_post_as` | `""` | 仓库的令牌是机器人的（GitHub App 令牌）时，发往托管平台的消息所用的名称，例如 `my-app[bot]`：显示在每个文本框中，并用于识别你自己的评论。留空：向托管平台查询，否则从第一条发布的消息中得知。仓库可以覆盖它（设置，仓库的 SSH 与凭据）。 |
| `general.keep_submodules_up_to_date` | `false` | 在 checkout 或 pull 之后，如果某个子模块不同步，则执行 `git submodule update --init --recursive`。参见[子模块](submodules.md)。 |
| `general.default_branch_name` | `"main"` | 通过初始化创建的仓库的第一个分支；留空则由 git 决定。不会重命名任何分支。 |
| `general.delete_orig_files_after_merge` | `false` | merge 成功完成后，删除 `*.orig` 备份文件。 |
| `general.optimistic_display` | `false` | “立即显示引用的变化”：删除、重命名、创建或快进分支，以及创建、移动或删除标签，会立即显示预期结果（标签消失、移动或新增，以斜体表示待定），直到真正的引用到来；失败的操作会被撤回，状态栏会说明。在此之前，针对待定引用的操作会被拒绝并说明原因。立即生效。 |
| `general.remember_tabs` | `true` | 重新打开上次会话的标签页；关闭时，在仓库内启动只打开该仓库，在仓库外启动只打开主页。**重启。** |
| `general.radar_enabled` | `true` | [Radar](radar.md)：它的标签页、命令面板命令、`Alt+R` 以及后台获取。关闭后这些全部隐藏，也不会再为它获取任何数据。立即生效；不含 `radar` 功能的构建不显示此项。 |
| `general.startup_tab_in_repo` | `"current-repo"` | 启动所在的文件夹位于仓库内时，打开哪个标签页：`"current-repo"`（该仓库的标签页，必要时打开）、`"last"`（上次退出时处于活动状态的标签页）、`"home"` 或 `"radar"`。用 `--repo` 指定的仓库总是打开自己的标签页。`"last"`：`remember_tabs` 关闭或没有记住任何标签页时为主页；`"radar"`：Radar 关闭或构建中没有时为主页。仅在启动时读取；需重启生效。 |
| `general.startup_tab_outside_repo` | `"home"` | 启动所在的文件夹不是仓库（例如用户文件夹）时，打开哪个标签页：`"home"`、`"last"` 或 `"radar"`。`"last"`：`remember_tabs` 关闭或没有记住任何标签页时为主页；`"radar"`：Radar 关闭或构建中没有时为主页。仅在启动时读取；需重启生效。 |
| `general.startup_tab_launcher` | `"last"` | 通过 GitPoulpi 创建的桌面或开始菜单快捷方式（会传入 `--launcher`）启动时，无论文件夹是什么，打开哪个标签页：`"home"`、`"last"` 或 `"radar"`。优先于上面两项设置。`"last"`：`remember_tabs` 关闭或没有记住任何标签页时为主页；`"radar"`：Radar 关闭或构建中没有时为主页。仅在启动时读取；需重启生效。 |
| `general.group_worktree_tabs` | `true` | 让仓库的关联 worktree 的标签页紧跟在该仓库的标签页之后：worktree 打开时、worktree 标签页被拖走时（它会自动回到所属分组旁边；仓库标签页是分组的头，它的 worktree 跟在后面）以及开启该设置时。关闭则标签页停留在你放置的位置。 |
| `general.undo_depth` | `100` | 撤销最多可以回退多少次操作；`0` = 不限制。 |
| `general.conflict_detection` | `true` | 主动冲突检测：当把当前分支 merge 到它的来源分支会产生冲突时，在 Log 上显示一个徽标，在后台计算（内存中的 merge：你的文件、索引和 ref 都不会改变）。仓库可以为自己关闭它（`[preferences] conflict_detection`）。它所比较的基础分支有自己的列表：[`[conflict_prevention]`](#conflict_prevention基础分支列表)。参见[解决 merge 冲突](merge-conflicts.md#冲突预防)。 |
| `general.dev_mode` | 不存在（自动） | 供从源码检出构建 GitPoulpi 的人使用；从不在设置中显示。不存在时：正在运行的可执行文件位于 `<checkout>/target/<profile>/` 中（`target` 旁边有 `Cargo.toml` 和 `crates/gitpoulpi-tui`）时开启。`true` / `false` 强制设定。开发模式只解锁 `ui.launcher_build`。 |
| `general.journal_outside` | `true` | 把 shell 或 AI 代理对分支、tag、stash 和 HEAD 所做的操作记为撤销历史中的条目，并标为外部，这样 `Ctrl+Z` 就能撤回它们。文件的修改绝不会被记录。需要 `undo_enabled`。参见[撤销与重做](undo-redo.md#在-gitpoulpi-之外所做的更改)。 |
| `general.undo_enabled` | `true` | `false`：完全不记录撤销信息（最快），撤销历史会被清除，撤销 / 重做按钮会消失。参见[撤销与重做](undo-redo.md)。 |
| `general.active_profile` | `""` | 用于创建 commit 的 `[[profiles]]` 身份的 id。留空，或所选配置的名称或邮箱为空时：使用 git 的 `user.name` / `user.email`。 |
| `general.external_editor` | `""` | 文件的*在编辑器中打开*所用的命令，例如 `code -r {file}`。留空：已安装 VS Code 时使用它，否则使用系统默认程序。 |
| `general.external_diff_tool` | `""` | *在外部 diff 工具中打开*所用的命令：`{local}`（已 commit / HEAD 版本）、`{remote}`（工作区 / 索引版本）。留空：`git difftool --no-prompt`。 |
| `general.external_merge_tool` | `""` | 冲突卡片（二进制、LFS 或过大的文件）上的*在外部 merge 工具中打开*所用的命令：`{base}`、`{local}`（A，当前）、`{remote}`（B，传入）和 `{merged}`（工具写入结果的文件；工具成功退出时 GitPoulpi 会将其 stage）。留空：`git mergetool --no-prompt`。 |
| `general.file_explorer` | 因操作系统而异 | *在文件夹中显示*所用的命令：`{path}`（文件）、`{dir}`（它所在的文件夹）。默认值：`explorer.exe /select,"{path}"`、`open -R "{path}"`、`xdg-open "{dir}"`。 |

这三个命令模板会先被拆分为参数（`"..."` 将一个词括在一起），然后再填入占位符，因此带空格的路径仍然是一个参数。不涉及 shell。

```toml
[[profiles]]                # commit identities (Settings > Profiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `tui.toml` 中的 `[ui]`

**Log 与图**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto`（终端能绘制图片时用图片，否则用字符）、`image`、`text`。**重启。** |
| `ui.image_protocol` | `"auto"` | 图片（图、头像）如何传送到终端：`auto`、`kitty`、`iterm2`、`sixel`、`none`。`auto` = 在 kitty、Ghostty、iTerm2 3.7.7 及更高版本以及设置了 `kitty_graphics = true` 的 herdr 中使用 Kitty 协议；在 WezTerm 和 Rio（透明度混合）、旧版 iTerm2 和 mintty（不透明背景）中使用 iTerm2 协议；在 Windows Terminal、foot、Tabby、Konsole、mlterm、背后的终端支持 sixel 的 tmux，以及启动应答中声明支持 sixel 的任何终端（以 `-ti vt340` 启动的 xterm、开启图像的 VS Code 终端）中使用 sixel（图所在的列和头像）；在 zellij、screen 和未知终端中使用字符。在 tmux 中，kitty 图片需要此处设为 `kitty`，并配合 `allow-passthrough on`（[多路复用器](multiplexers.md)）。当终端的伪控制台丢弃或错放图片时（Windows 上的 WezTerm 20240203、Rio 和 mintty），请使用 `ui.graph_renderer = "text"`（[选择终端](terminals.md#windows)）。**重启。** |
| `ui.theme` | `"system"` | 配色主题：内置的 slug（`gitpoulpi theme list` 会列出全部）、`<config>/themes/` 中某个文件的 slug，或 `system`（跟随终端的浅色或深色背景，在启动时检测；旧值 `default` 含义相同）。`config set` 会拒绝未知的名称。参见[主题](themes.md)。 |
| `ui.graph_color_theme` | `"theme"` | 车道调色板：`theme`（跟随主题）或任意车道调色板名称：`gitpoulpi`、`light`、`material`、`serie`，以及其他主题的调色板。 |
| `ui.graph_lane_background` | `"off"` | `off` 或 `row_tint`（图后方有一条淡淡的车道颜色带，边缘还有一道竖条）。**应用：切换图行着色**（`Ctrl+N Shift+Y`）可切换它；**应用：更改图配色主题…**（`Ctrl+N Shift+T`）可选择 `ui.graph_color_theme`。 |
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
| `ui.sidebar_sections_hidden` | 空 | 你隐藏的左侧窗格分区（`local`、`remote`、`worktrees`、`stashes`、`tags`、`pull_requests`、`issues`、`submodules`），通过窗格的右键菜单或命令面板写入。至少始终会保留一个存在的分区。 这是默认值：每个仓库可以隐藏自己的分区（保存在该仓库的状态文件中），此键适用于没有自己选择的仓库；*用于所有仓库* 会写入它。 |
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
| `ui.avatars` | `"off"` | `graph`（在图片图的 commit 圆圈中）、`author`（在作者列中）、`off`。在 `ui.avatars` 不存在时，旧的 `ui.show_avatars`（`true`）仍按 `author` 读取。 |
| `ui.avatar_fallback` | `"identicon"` | `identicon`（在本地生成）或 `initials`。在没有图片协议的终端上，始终使用首字母徽章。 |

**Diff 与编辑器显示**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` 或 `split`（在 diff 中按 `m`）。 |
| `ui.diff_hunks_only` | `true` | `false` 会显示整个文件并在原位显示更改（`H`）。 |
| `ui.diff_show_whitespace` | `true` | 显示仅空白字符的更改（`s`）。 |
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
| `ui.reuse_window` | `true` | 点击 GitPoulpi 快捷方式（`gitpoulpi launch`）时，显示已打开的 GitPoulpi 的窗口，而不是再启动一个。 关闭：每次点击都会启动新窗口。 |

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

## `config.toml` 中的 `[ui]`

无论使用哪种界面都相同的少数几个 `[ui]` 键：这台电脑的外部工具、此安装的身份、向哪些网络服务查询头像，以及 `log --format mermaid` 的默认值。它们只从 `config.toml` 读取；其余的 `[ui]` 键在 [`tui.toml`](#tuitoml-中的-ui) 中。

**在别处打开文件夹**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.open_in` | *（不存在）* | [打开方式](open-in.md)列表，由表组成的数组 `[[ui.open_in]]`，含 `label` 和 `command`。不存在表示“尚未配置”：列表由旧的 `ui.terminal_launch*` 键（非 `auto` 的值会成为第一项）、操作系统的文件管理器、从环境中检测到的多路复用器和终端（herdr、tmux、zellij、WezTerm、kitty、Windows Terminal 等）以及 `PATH` 上找到的编辑器计算得出。首次从设置保存时会写入该列表。`open_in = []` 是空列表。无法用 `config set` 设置（请编辑文件）。 |
| `ui.open_in_default` | `""` | “用默认方式打开”所运行条目的标签；留空或未知表示第一项。 |
| `ui.terminal_launch` | `"auto"` | 旧版，见下文以及[打开方式](open-in.md)。旧的*在此打开终端*如何打开终端：`auto`（`ui.launch` 预设，否则是 `$TERMINAL`、`xdg-terminal-exec`、Windows Terminal、Terminal）、一个预设，或 `custom`。 |
| `ui.terminal_launch_command` | `""` | `custom` 模板；`{repo}` 是文件夹。 |

**`ui.open_in` 命令**会先被拆分为参数（空白、`'...'`、`"..."`），然后在每个参数内部替换变量，因此带空格的文件夹仍然是一个参数；除非命令自己启动了 shell（`sh -c '... "$GITPOULPI_CWD"'`），否则不涉及 shell。变量：`${cwd}`（标签页的文件夹）、`${repo}`（仓库根目录）、`${name}`（文件夹的基本名称）、`${branch}`（分离 HEAD 时为空）、`${web_url}`（`origin` 远程的网页，当它是 GitHub 或 GitLab 项目时；否则为空；使用它的条目在其为空时会拒绝运行）、`${env:NAME}`（未设置时为空）。旧的 `{repo}` 仍表示 `${cwd}`。任何其他 `${...}` 都是错误，并会指出其名称。示例：

```toml
[ui]
open_in_default = "Herdr: new tab"

[[ui.open_in]]
label = "Herdr: new tab"
command = "herdr tab create --workspace ${env:HERDR_WORKSPACE_ID} --cwd ${cwd} --focus"

[[ui.open_in]]
label = "VS Code"
command = "code ${cwd}"
```

旧版：`ui.terminal_launch` 和 `ui.terminal_launch_command` 仍会被读取（在 `ui.open_in` 不存在时，它们用于生成列表：`custom` 会变成 “Terminal (custom)”，其中的 `{repo}` 会被改写为 `${cwd}`，预设 id 会变成对应的预设），但已被 `ui.open_in` 取代。

**图像编辑器**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.image_editors` | *（不存在）* | “编辑方式”图像编辑器，由表组成的数组 `[[ui.image_editors]]`，含 `label` 和 `command`。不存在表示“尚未配置”：列表是在这台机器上检测到的编辑器（`PATH` 上的程序、Flatpak 安装、Windows 上已知的安装文件夹、macOS 上的 `/Applications`），然后是操作系统的默认应用。首次从设置保存时会写入该列表。`image_editors = []` 是空列表。无法用 `config set` 设置（请编辑文件）。 |
| `ui.image_editor_default` | `""` | “用默认编辑器编辑”所运行编辑器的标签；留空或未知表示第一项。 |

**`ui.image_editors` 命令**会先被拆分为参数（空白、`'...'`、`"..."`），然后在每个参数内部替换变量，因此带空格的路径仍然是一个参数；不涉及 shell。变量：`${file}`（图像的绝对路径）、`${dir}`（它所在的文件夹）、`${name}`（它的文件名）、`${repo}`（仓库根目录；临时副本时为空）、`${env:NAME}`（未设置时为空）。任何其他 `${...}` 都是错误，并会指出其名称。不属于工作区文件的图像（某个 commit 的版本、索引、已删除的文件）会作为**只读临时副本**打开，因此编辑器无法触及仓库。没有命令行的编辑器（Microsoft Store 版的 Affinity Photo、某些 Photoshop 安装）不在预设中：请编写自定义条目。示例：

```toml
[ui]
image_editor_default = "GIMP"

[[ui.image_editors]]
label = "GIMP"
command = "gimp ${file}"

[[ui.image_editors]]
label = "Paint.NET"
command = "\"C:\\Program Files\\paint.net\\paintdotnet.exe\" ${file}"
```

**启动器与身份**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.logo_color` | `""` | “关于”窗口中徽标的配色方案，一个 slug（`violet`、`orange`、`teal`、`ocean`、`magenta`、`candy`、`coral`、`green`、`cyan`、`indigo`、`lavender`、`sun`、`mint`、`slate`）；留空或未知表示使用构建的默认值（`lavender`）。在你点击徽标或在“关于”中选择颜色时写入。 |
| `ui.command_alias` | `""` | 在终端中启动 GitPoulpi 的命令名称，例如 `gp`（设置 > 启动器，`gitpoulpi alias create`）。留空：无。只能使用字母、数字、`-`、`_` 和 `.`。它只是 **创建：命令别名** 按钮所用的名称；在你创建之前什么都不存在。 |
| `ui.command_alias_add` | `""` | 第二个命令的名称，例如 `gpa`，它运行 `gitpoulpi --add`：把当前文件夹作为新标签页在已运行的 GitPoulpi 中打开（设置 > 启动器，`gitpoulpi alias create gpa --add`）。留空：无。名称规则相同；由 **创建** 按钮与 `ui.command_alias` 一起创建。 |
| `ui.launcher_build` | `"current"` | 仅限开发模式（见 `general.dev_mode`；只有这时才在设置 > 启动器中显示，否则会被忽略）。`"current"`：快捷方式和命令别名启动创建它们的那个构建。`"newest"`：它们启动检出目录中 `target/dist` 和 `target/release` 里最近构建的那一个，每次点击时决定，并且启动任何一个构建都不会改写它们。 |

**头像查询**

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | 查询顺序：`hosting_gravatar`、`gravatar_hosting`、`gravatar`、`hosting`。GitLab 主机只会通过已连接的配置来查询。 |

**Mermaid 默认值**（`log --format mermaid`；Log 的“复制为 Mermaid gitGraph”会记住你在弹窗中的选择）

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Log 的“复制为 Mermaid gitGraph”的详细程度：`structure`、`refs`、`subjects`、`full`（会从弹窗中记住；也是 `log --format mermaid` 的默认值）。 |
| `ui.mermaid_orientation` | `lr` | 该图的方向：`lr`（从左到右）或 `tb`（从上到下）。 |
| `ui.mermaid_fence` | `false` | 用 `mermaid` 代码围栏包住所复制的 Mermaid 脚本。 |
| `ui.mermaid_subject_width` | `40` | Mermaid id 中的 commit 标题会截断到这么多个字符（`subjects`、`full`）。 |

## `[editor]`

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `editor.tab_size` | `4` | 每个制表位的列数，1 到 8（编辑器和 diff）。 |
| `editor.eol` | `"auto"` | 内置编辑器写入的行尾：`auto`（保持文件原有的）、`lf`、`crlf`。 |
| `editor.syntax_highlighting` | `true` | 编辑器中的语言配色。 |
| `editor.line_numbers` | `true` | 编辑器和 diff 中的行号。 |
| `editor.follow_selection` | `true` | 编辑器打开时，在右侧窗格中选择其他文件也会在编辑器中打开它，并会先询问是否保存未保存的更改。无法编辑的文件会在其常规视图中打开；某个 commit 的文件则会离开编辑器，显示其 diff。 |

## `[merge]`

文件：`tui.toml`。

merge 冲突编辑器（[解决 merge 冲突](merge-conflicts.md)）。设置 > Diff 与编辑器中会显示它。

| 键 | 默认值 | 含义 |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | 编辑器区域的宽度（以列计），达到该宽度时 A 和 B 并排显示（长行可横向滚动：Shift+滚轮、Shift+方向键）。更窄时，一次只显示一侧，并用标签页切换。`40` 是最小值，`0` 表示始终并排显示（40 列以下的提示仍会保留）。编辑器打开时会隐藏引用面板和状态窗格，所以它的区域通常就是整个窗口。 |

## `[git]`、`[credentials]`、`[ssh]`

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `git.pull_mode` | `"merge"` | Pull（按钮、`Ctrl+G p`、`Git：Pull`）的行为：`merge`（可能时快进）、`ff_only`、`rebase`。始终显式传给 git。旧的 `fetch_all` 按 `merge` 读取。 |
| `git.push_behavior` | `"direct"` | `direct` push 到默认远程；`ask` 会先显示远程菜单。 |
| `git.push_group_preflight` | `true` | 把分支 push 到多个远程之前，先检查每个目标（`ls-remote`，仅当该远程有差异时才再 fetch 它），这样后面某个远程上的问题会在第一次 push 之前就被发现。 |
| `git.commit_graph_maintenance` | `true` | 让每个已打开仓库的 git commit-graph 文件（`objects/info/commit-graph`，也是 libgit2 读取的唯一文件）保持最新：当该文件缺失或某个分支的末端不在其中时（有新 commit、fetch 之后），守护进程会用 `git commit-graph write --reachable --changed-paths` 写入它，时间在对该仓库的请求几秒之后，以低优先级，一次只写一个，绝不越过其他写入者的锁。遵守 `core.commitGraph = false`。`false`：GitPoulpi 从不写入。默认开启，因为 git 自己默认也会维护这个文件（`gc.writeCommitGraph`），而且它是缓存而不是设置：你的配置不会有任何改变。立即生效。 |
| `git.merge_fast_forward` | `"never"` | 当分支本可 fast-forward 时，你发起的 merge（分支菜单、拖放、命令面板、`gitpoulpi merge`）怎么做：`never` 始终生成 merge commit（`--no-ff`），`allowed` 可能时 fast-forward（git 的默认行为，`merge.ff` 生效），`only` 只 fast-forward，否则拒绝。仓库自己的选择（设置 > Merge 选项，其 `repo-state.toml` 中的 `merge_fast_forward`）优先；CLI 的 `--ff`、`--no-ff` 和 `--ff-only` 优先于两者。实时生效。 |
| `git.default_encoding` | `"utf-8"` | **不是**有效 UTF-8 的文本（文件内容、blame、diff、没有 `encoding` 头的 commit 消息）所用的编码：任何 WHATWG 标签（`windows-1252`、`shift_jis` 等）。仅用于显示；stage 时绝不会重新编码。仓库可以覆盖它。 |
| `git.lfs_enabled` | `true` | 显示并驱动 Git LFS。仓库可以覆盖它。参见 [Git LFS](lfs.md)。 |
| `git.lfs_autofix_filters` | `true` | 在对使用 LFS 的仓库执行 pull 或 push 之前，如果缺少 LFS 过滤器 / pre-push 钩子，则安装它们（`git lfs install --local`，仅限此仓库）。参见 [Git LFS](lfs.md)。 |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *未使用*：仓库的 `core.autocrlf` / `core.eol` 是 git 自己的设置，在设置 > Git 与编码（或 `gitpoulpi repo-config`）中编辑。 `core.fsmonitor` 和 `core.untrackedCache` 同理（该页面的开关会写入 `true` 或移除该键）。 |
| `credentials.https_mode` | `"credential_helper"` | fetch、pull、push、clone 的 HTTPS 认证：`credential_helper`（git 的）、`prompt`（忽略凭据助手；git 在终端中询问，因此在后台守护进程中会失败）、`none`（仅限公开远程）。旧的 `encrypted_file` 值按 `credential_helper` 读取。 |
| `ssh.key_type` | `"ed25519"` | *生成密钥对*所生成的类型：`ed25519`、`rsa`（4096 位）、`ecdsa`（NIST P-256）；文件名为 `gitpoulpi_<type>`。SSH 本身始终使用你的 ssh-agent 和 ssh 配置。 |
| `ssh.private_key_path`, `ssh.public_key_path` | 未设置 | 由*生成密钥对*记录。设置了 `ssh.private_key_path` 时，fetch、pull、push 和 clone 会以 `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes` 运行 git；私钥路径为空时，`ssh.public_key_path` 起同样的作用（ssh 会选取匹配的 agent 密钥）。环境中的 `GIT_SSH_COMMAND`/`GIT_SSH`，或 git 配置中的 `core.sshCommand`（按仓库固定，`gitpoulpi ssh-command set --key`）优先。每次传输之前都会读取，所以更改会应用于下一次传输。 |

## `[git_backend]`（由哪种实现完成 git 的工作）

设置 > **Git 后端**。立即生效：守护进程在每次请求时都会读取这些键，所以更改会从
下一个操作起生效，无需重启（守护进程启动时带的 `--backend` 标志对主后端仍然优先）。

```toml
[git_backend]
main = "system-git"           # 未设置：general.default_backend，否则 libgit2

[git_backend.operations]
status = "libgit2"            # 未设置或 "inherit"：主后端
```

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `git_backend.main` | 未设置（libgit2） | `libgit2`（在进程内，大多数读取不启动进程；它无法做得与 git 完全一致的工作，仍会交给 `git` 程序）或 `system-git`（已安装的 `git`）。也接受旧的写法 `git2` 和 `system`。 |
| `git_backend.operations.repository` | `"inherit"` | 打开和创建仓库（此时还没有仓库，所以仓库自己的选择不适用）。 |
| `git_backend.operations.status` | `"inherit"` | 状态和 rebase 状态。在 LFS 仓库中以及 rebase 进行期间，libgit2 仍会使用 `git`。 |
| `git_backend.operations.log` | `"inherit"` | Log、commit 消息和统计、reflog、mailmap 名字。带路径筛选的日志，libgit2 仍会使用 `git`。commit 总数由 `log.commit_count` 决定。 |
| `git_backend.operations.diff` | `"inherit"` | Diff。LFS 仓库中工作区和索引的 diff，libgit2 仍会使用 `git`。 |
| `git_backend.operations.blame` | `"inherit"` | Blame。 |
| `git_backend.operations.files` | `"inherit"` | 文件内容、树列表、树内搜索、LFS 指针列表。 |
| `git_backend.operations.refs` | `"inherit"` | 分支、标签、远程、stash、worktree 和子模块列表；版本查找、merge base、ahead/behind。 |
| `git_backend.operations.conflicts` | `"inherit"` | 冲突列表和阶段、冲突预测。一旦出现冲突，列出冲突和文件的三方 merge 都使用 `git`。 |
| `git_backend.operations.stage` | `"inherit"` | Stage、unstage、丢弃。hunk 和行，以及 LFS 仓库中的一切，都使用 `git`。 |
| `git_backend.operations.commit` | `"inherit"` | Commit。有 commit 钩子时，或完成 merge、cherry-pick、revert 时，libgit2 会把 commit 交给 `git`。 |
| `git_backend.operations.branches` | `"inherit"` | 创建、重命名、删除、设置上游、快进。快进已检出的分支，以及 LFS 仓库中的一切，都使用 `git`。 |
| `git_backend.operations.tags` | `"inherit"` | 创建、删除、附注、移动标签。 |
| `git_backend.operations.reset` | `"inherit"` | Reset：libgit2 只做 `soft`；`mixed` 和 `hard` 始终使用 `git`。 |
| `git_backend.operations.reword` | `"inherit"` | Reword 和 amend。 |
| `git_backend.operations.config` | `"inherit"` | 仓库的 git 配置、它的 SSH 命令、远程 URL（还没有 URL 的远程使用 `git`）。 |
| `git_backend.operations.snapshots` | `"inherit"` | 撤销历史的快照；无论选择什么，撤销历史本身都会先尝试 libgit2。 |

每个 `git_backend.operations.*` 键接受 `inherit`、`libgit2` 或 `system-git`。
网络操作、checkout、merge、rebase、cherry-pick 和 revert、stash、worktree、
子模块、历史改写、Git LFS、补丁、文件历史、patch-id 等价、添加/重命名/移除远程、
解决冲突、稀疏检出、忽略与属性的编辑以及恢复都没有键：它们只由 `git` 完成
（设置中以灰色列出，并附原因）。这些取值是枚举而不是开关，所以以后可以加入另一种
实现，而不会改变现有文件的含义。

仓库可以在自己的 `repo-state.toml` 中覆盖这些值（`[preferences.git_backend]`，结构
相同）。从强到弱：仓库针对该操作的选择、仓库的 `main`、全局针对该操作的选择、
全局的 `main`。

## `[[integrations]]`（托管平台与议题跟踪器）

由设置 > 集成或 `gitpoulpi hosting integrations add` 写入。每一种类型都有客户端（仅限个人令牌，不支持 OAuth）。

```toml
[[integrations]]
id = "corp"                         # what --id takes; the token is stored under integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # the API root is derived from it
token_ref = "integration:corp"      # a reference, never the token
name = "Corp GitLab"                # optional display name
account = "me@example.com"          # optional, see below
enabled = true                      # false: ignored for host matching
```

自托管服务器可以使用纯 http：`url = "http://localhost:3000"` 会按输入原样保留（协议和端口会用于每个请求，该主机上的远程也会匹配此配置）。通过纯 http 发送的令牌不加密传输，因此只在本地或可信网络中使用 http。

`kind` 还接受 `azure_devops`、`azure_devops_server`、`bitbucket`、`bitbucket_data_center`、`jira_cloud`、`jira_data_center`、`trello`、`gitea`、`forgejo`、`linear`、`youtrack`、`redmine` 和 `gerrit`（Gitea 和 Forgejo 共用一个客户端；Forgejo 配置默认使用 `https://codeberg.org`）。Jira、Trello、Linear、YouTrack 和 Redmine 仅是议题跟踪器；Gerrit 仅用于评审（它的变更就是 pull request，没有议题）。Bitbucket Cloud 没有议题跟踪器。

`account` 是令牌旁边的非机密身份信息，对大多数类型为空并省略：`jira_cloud` 和 `bitbucket` 的 Atlassian 账号邮箱（Bitbucket 的账号为空表示使用工作区或仓库访问令牌，以 Bearer 方式发送），`trello` 的 API 密钥，`gerrit` 的用户名（令牌是它的 HTTP 密码，以 HTTP basic 方式发送）。令牌本身仍是唯一的机密。对于 `azure_devops`，`url` 是 `https://dev.azure.com/<organization>`；`https://<organization>.visualstudio.com` 形式的 URL 会被读作同一个组织。对于 `azure_devops_server`，它是集合根，例如 `https://tfs.example.com/tfs/DefaultCollection`。

`user`（已连接的账号）和 `ssh`（该配置的密钥选择）由程序为你写入。令牌来自 `GITPOULPI_TOKEN_<ID>`（id 转为大写，非字母数字字符换成 `_`），其次是已保存的令牌，再其次是你的凭据助手为该主机提供的令牌（仅当只有一个配置使用该主机时；仅限 GitHub 和 GitLab 配置：其他类型从不读取凭据助手）。详情：[托管平台与议题跟踪器集成](hosting-integration.md)。旧的 `[[hosting]]` 表*未使用*。

对于 `local_markdown`（以一个 Markdown 笔记文件夹作为议题来源），`url` 是该文件夹，相对于每个仓库或为绝对路径，且没有令牌。它可选的 `[integrations.local]` 表设置 `statuses`（看板的列顺序，默认 `todo`、`doing`、`done`）、`done_status`（默认 `done`）、`reference_prefix`（`LOC` 会显示为 `LOC-12`）和 `me`（“指派给我”指的是谁）。见[本地议题与 Obsidian](local-issues.md)。

### `git_https`（用此账户进行 git over HTTPS）

代码托管平台配置的可选键，默认为 `false`（并省略）：

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # gitlab.example.com 上 https:// 远程的 fetch、pull 和 push 都用此令牌登录
```

开启后，在该配置主机上带有 `https://` 远程的每个仓库，都会用该配置的令牌进行 git 操作，而不是系统凭据助手（不会弹出 Git Credential Manager 窗口）。优先级从高到低：仓库自己的 `repo-auth` HTTPS 设置，然后是这个默认值，最后是系统助手。`gitpoulpi repo-auth show` 会指出实际生效的来源（`https_source`：`repository`、`integration_default` 或 `system`，以及 `https_source_text`，例如 `integration default: gitlab`）。与显式的 `repo-auth set --https integration:<id>` 相同的拒绝规则同样适用：令牌只发送给该配置自己的主机，且只通过 `https`；已禁用、未受信任或没有令牌的配置会拒绝该传输，而不是回退到本机的凭据。远程使用 ssh、位于另一个主机或使用纯 `http` 的仓库不受影响。每个主机只能有一个配置开启它：为第二个配置开启会被拒绝（手动编辑的文件里若有两个，则按文件顺序取第一个，`repo-auth show` 会给出警告）。可用 `gitpoulpi hosting integrations git-https <id> --enabled on|off` 设置，或在设置 > 集成中设置（已连接配置的复选框）。如果某个仓库还有位于另一个主机的远程，应为它保留显式的 `repo-auth` 设置：在这个默认值下，那个另一个主机不会从此配置得到任何凭据，也没有提示。

文件：`tui.toml`。

### `[integrations.radar]`（账户范围的列表）

代码托管平台配置的可选表（GitHub、GitLab、Gitea、Forgejo、Azure DevOps、Bitbucket Data Center、Gerrit；不含 Bitbucket Cloud）。省略表示所有键都关闭。
由 `gitpoulpi hosting integrations radar` 写入；由 `gitpoulpi hosting radar` 和 Radar 读取，并可在设置 > 集成中编辑（已连接配置的 Radar 块）。

```toml
[integrations.radar]
review_requests = true    # requests waiting for my review, every repository
open_requests = false     # every open request of my namespaces
include_drafts = false    # keep draft requests in these lists
assigned_issues = true    # open issues assigned to me, every repository
namespaces = ["acme", "orbit/products"]  # one entry per line in Settings; empty = no limit
namespaces_regex = false  # true: each entry is a regular expression over the full repository path
review_mode = "ask"       # ask | clone | api
```

| 键 | 默认值 | 含义 |
|---|---|---|
| `review_requests` | `false` | 请求你评审的未关闭请求，不论仓库是否已克隆 |
| `open_requests` | `false` | 你自己的命名空间以及你所属的每个组织或群组（或 `namespaces`）中所有未关闭的请求，绝不是“令牌能看到的一切” |
| `include_drafts` | `false` | 除非开启，否则这些列表不含草稿请求 |
| `assigned_issues` | `false` | 指派给你的未关闭议题，所有仓库 |
| `namespaces` | `[]` | 每个列表（评审请求、指派的议题、未关闭的请求）保留哪些仓库；留空表示不限制，此时 `open_requests` 会搜索你自己的命名空间加上你所属的每一个（GitHub：最多搜索 12 个；GitLab：10 个群组和 10 个自己的项目；Gitea、Forgejo 和 Gerrit：10 个）。条目与仓库的完整路径（`group/sub/project`，Azure DevOps 为 `Project/repo`，Bitbucket Data Center 为 `KEY/repo`）相等，或是以 `/` 结尾的路径前缀时即匹配：`orbit` 保留 `orbit/products/x`，不保留 `orbitx/y`；忽略大小写。设置中每行显示一个条目；旧文件可能是一个逗号分隔的字符串（`"orbit, formation"`），仍可加载，并会以列表形式存回 |
| `namespaces_regex` | `false` | 把每个 `namespaces` 条目当作正则表达式，按你输入的原样匹配完整的仓库路径（因此 `^orbit/(products\|infra)/` 锚定在开头；没有 `^` 或 `$` 时匹配路径中的任意位置；加上 `(?i)` 可忽略大小写）。此时 `open_requests` 会搜索你的所属范围，由这些表达式筛选行。无效的表达式会显示在设置中该字段下方且不会保存；在手工编辑的文件中，它会让列表为空并附一条说明 |
| `review_mode` | `"ask"` | 评审仓库未克隆的请求时怎么做：`ask`、`clone`（先克隆，再评审）或 `api`（通过托管平台的 API 评审） |

答复按配置缓存在 `config.toml` 旁边的 `radar-account.json` 中，保留五分钟；该文件只是缓存，可以放心删除。

### 信任存储（不在 `config.toml` 中）

每个集成和使用 API 密钥的 AI 配置被信任的内容（它的地址、账户 id、固定的证书密钥、是否允许了明文 http）保存在仅限该用户访问的私有数据文件夹里的 `trust.toml` 中（`<data>/private/trust.toml`：Windows 上是 `%APPDATA%\GitPoulpi\private\`，Linux 上是 `~/.local/share/gitpoulpi/private/`）。它刻意不属于 `config.toml`：能编辑配置的人不应当能通过编辑它来扩大信任。请用 `gitpoulpi hosting integrations trust` 和 `gitpoulpi ai trust` 来更改（见[安全检查](hosting-integration.md#安全检查)）；该文件由 GitPoulpi 重写，而不是手工编辑。

## `[mcp]`（AI 代理可以做什么）

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `mcp.allow_mutations` | `false` | 关闭：会更改任何内容的 MCP 工具都会被拒绝；读取、`ui_*` 和提议仍可使用。`true` 允许代理更改仓库。 |
| `mcp.mutation_allowlist` | `[]` | 非空：只有这些工具名称可以更改内容（`["stage", "commit"]`）。 |
| `mcp.allow_ui` | `true` | `false`：拒绝会移动你窗口的 `ui_*` 工具（`ui_state` / `ui_viewers` 除外）。 |
| `mcp.ui_control` | `"ask"` | `ask`（窗口显示一个由你确认的标签）、`auto`（除非你正忙，否则直接应用）、`off`。服务器命令上的 `--ui-control` 会按代理覆盖它。也适用于 `gitpoulpi ui show`。 |
| `mcp.allow_ui_propose` | `false` | 允许 `ui_propose_*` / `gitpoulpi ui propose`：预先填好的对话框，由你自己确认。 |
| `mcp.allow_history_purge` | `false` | 仅存在于 `config.toml`（设置中没有对应行）。`true` 会向代理列出工具 `rewrite_purge`（仍需要 `allow_mutations`）。关闭时，代理根本看不到这个工具：清除会永久删除历史重写留下的旧历史、它的撤销记录及其 reflog。CLI 和 TUI 不受它限制。 |
| `mcp.enabled` | `true` | `false`：`gitpoulpi mcp serve`（及其别名 `gitpoulpi-mcp`）拒绝启动，并给出点名此键的提示。设置 > 代理与 MCP > *MCP 服务器*。在代理启动服务器时读取。 |
| `mcp.bind` | `"127.0.0.1:8808"` | 未指定时 `--http` 监听的地址（`--http ADDR` / `--bind` 优先）。除非使用 `--allow-remote`，否则仅限回环地址。留空或旧的 `"stdio"` 表示默认值。设置 > 代理与 MCP > *MCP 服务器端口* 编辑端口并保留主机。 |
| `mcp.http_auth` | `true` | `--http` 只响应带有 `Authorization: Bearer <token>`（`gitpoulpi mcp token` 的令牌）的请求。`false` 会取消该检查；服务器随后会在 stderr 上警告，并且 `--allow-remote` 会被拒绝。设置 > 代理与 MCP > *HTTP 身份验证*。 |
| `mcp.tls` | `"off"` | `off`、`self_signed`（在私有数据文件夹下一次性生成的证书，启动时会打印其 SHA-256 指纹）或 `files`（`tls_cert` 和 `tls_key`）。开启 TLS 后，服务器自己终结 TLS，不存在纯文本监听器。设置 > 代理与 MCP > *TLS*。 |
| `mcp.tls_cert` | `""` | 与 `tls = "files"` 一起使用的 PEM 证书链。 |
| `mcp.tls_key` | `""` | 与 `tls = "files"` 一起使用的 PEM 私钥。 |
| `mcp.behind_proxy` | `false` | 你声明端点前面的隧道或反向代理负责加密。服务器内部无法检查这一点，所以不带 TLS 的 `--allow-remote` 需要设置它。代理与服务器之间的这一跳在该网络上是明文。设置 > 代理与 MCP > *位于隧道或反向代理之后*。 |
| `mcp.allow_sensitive_staging` | `false` | 仅存在于 `config.toml`。关闭时，MCP 的 stage 工具不提供 `allow_sensitive`，会加入被标记文件（见 `[privacy]`）的 stage 会被拒绝，并附一条让代理来问你的消息。开启时，代理可以传入 `allow_sensitive`。CLI 和 TUI 不受它限制：它们会询问你。 |

`allow_mutations`、`mutation_allowlist` 和 `allow_ui` 只限制 MCP 服务器；CLI 是你自己的 shell，不受它们限制。参见 [MCP 与代理](mcp-and-agents.md#权限)。

## `[ai]`（内置 AI，默认关闭）

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `ai.enabled` | `false` | 总开关。关闭时，任何地方都不会显示 AI 内容，也不会发送任何内容。 |
| `ai.default_profile` | `"default"` | 操作未指定配置时所使用的配置 id。 |
| `ai.global_instructions` | `""` | 添加到每个操作提示词中的文本。可以使用 `${repo}`、`${uilang}` 等（参见 [AI > 提示词变量](ai.md#提示词变量)）；按操作的指令和仓库指令同理。 |
| `ai.actions.<action>.profile` | `""` | 某个操作使用的配置；留空 = 默认配置。操作：`commit_message`、`explain_changes`、`stash_message`、`pull_request_description`、`commit_composer`、`conflict_resolve`、`code_review`、`split_commit`、`rewrite_script`、`rewrite_rules`、`worktree_name`、`sequence_draft`。工作空间（`workspaces.toml`，`[workspace.ai_instructions]` 和 `[workspace.ai_overrides.<action>]`）和仓库都可以追加或替换这些指令：见 [AI 辅助](ai.md#指令)。 |
| `ai.actions.<action>.instructions` | `""` | 仅为该操作添加的文本。 |
| `ai.review.run_in_repository` | `"profile"` | `profile`、`yes` 或 `no`：代码评审草稿的本地代理本次运行是否在仓库内工作，覆盖 AI 配置的 `workdir`。仓库可以设置自己的值（`gitpoulpi ai review-context --repo`）。见 [AI > 评审上下文](ai.md#评审上下文)。 |
| `ai.review.include_claude_md` | `true` | 将仓库的 `CLAUDE.md` 提供给代码评审草稿（根目录，在请求所针对的分支上读取；在 8 KB 处截断）。 |
| `ai.review.include_agents_md` | `true` | `AGENTS.md` 同理。 |
| `ai.review.extra_file` | `""` | 代码评审草稿的另一个文件：相对于仓库根目录的路径、绝对路径，或指向代码托管平台上某文件的链接（通过匹配的集成配置读取，否则匿名读取）。所有文件合计在 16 KB 处截断。 |
| `ai.privacy.redact_secrets` | `true` | 在请求离开之前，把扫描器识别出的请求中的每个密钥（令牌、私钥块、URL 中的密码、看起来随机的 `password = ...` 值）替换为 `[REDACTED:<rule>]`。关闭期间，设置 > AI 会显示红色警告。 |
| `ai.privacy.exclude_sensitive_files` | `true` | 把每个匹配 `privacy.sensitive_patterns` 的文件的 diff 从所发送的内容中排除。在仓库文件夹中工作的本地代理仍然可以自己读取文件：见 [AI > 隐私](ai.md#隐私)。 |
| `ai.limits.conflict_bytes` | `40000` | “建议解决方案”发送一个 merge 冲突（它的 base、当前和传入代码块合计）时，该冲突最多可有的字节数。超过时 GitPoulpi 不会失败：它会给出警告，并提供 *仍然发送*（仅限这一次请求）、*打开设置* 和 *取消*；冲突绝不会被截断。该限制是 GitPoulpi 自己的保护措施，不是模型的限制：模型容量足够时请调高。取值限制在 1000 到 50000000 之间；可在 设置 > AI > 限制 中设置。下面其他上限的工作方式相同，且都在该分组中。 |
| `ai.limits.diff_bytes` | `60000` | commit 消息、解释、stash 名称、pull request 描述、commit 计划或 commit 拆分所用的 diff 最多可有的字节数，以及代码评审整个 diff 的字节数。超过时不会悄悄截断：在 TUI 中，*超出 AI 限制* 会提供 *全部发送*（仅限这一次请求，不截断）、*发送截断版本*（末尾被省略，和以前一样）、*打开设置* 和 *取消*；CLI 和 MCP 会截断并在 `truncated` 中报告（`--send-all` 发送全部内容）。取值限制在 1000 到 50000000 之间。 |
| `ai.limits.review_file_bytes` | `12000` | 代码评审中单个文件的 diff 最多可有的字节数。超过时，同样的询问和同样的两种回答；*发送截断版本* 会缩短该文件，并附上可见的说明。范围相同。 |
| `ai.limits.review_text_bytes` | `4000` | 被评审的 pull request 的描述最多可有的字节数。超过时，*发送截断版本* 会截断描述，并附上 `[text cut]` 说明。范围相同。 |
| `ai.limits.review_threads_bytes` | `6000` | 已存在的评审评论列表（提供给模型，免得它重复）最多可有的字节数。超过时，*发送截断版本* 会截断该列表。范围相同。 |
| `ai.limits.review_context_file_bytes` | `8192` | 提供给代码评审的单个项目上下文文件（`CLAUDE.md`、`AGENTS.md`、额外文件）最多可有的字节数。超过时，*发送截断版本* 会缩短该文件并附上说明。范围相同。 |
| `ai.limits.review_context_bytes` | `16384` | 所有上下文文件合计最多可有的字节数。超过时，*发送截断版本* 会缩短越过限制的那个文件，并省略其后的文件。范围相同。 |
| `ai.limits.hosting_reply_context_bytes` | `49152` | 起草回复（或议题描述）时，除你自己的文本之外所给内容的字节数上限：条目及其对话。超过时先省略最旧的评论，并在 `truncated` 中报告截断。范围与其他字节上限相同。 |
| `ai.limits.hosting_reply_file_bytes` | `8192` | 起草回复时给出的单个仓库文件的字节数上限。AI 读取仓库时使用。范围相同。 |
| `ai.limits.hosting_reply_map_bytes` | `6144` | 起草回复时给出的仓库地图的字节数上限。AI 读取仓库时使用。范围相同。 |
| `ai.limits.hosting_reply_hits_per_term` | `20` | 起草回复时每个搜索词保留的搜索结果数上限。AI 读取仓库时使用。限制在 1 到 200 之间。 |
| `ai.limits.hosting_reply_terms` | `8` | 起草回复时查找的搜索词数量上限。AI 读取仓库时使用。限制在 1 到 50 之间。 |
| `ai.hosting_reply.base_prompt` | `""` | 两个写作操作（`hosting_reply`、`issue_body`）的基础提示词。留空则使用内置提示词；此处的文本会取代它，各级指令仍会附在其后。在设置 > AI > 托管平台上的回复 中编辑。 |
| `ai.hosting_reply.read_repository` | `false` | “允许 AI 读取仓库”是否默认处于勾选状态。默认关闭：只有在你为那次使用勾选时才会读取仓库。之后本地代理或 API 配置按 [AI 一章](ai.md#仓库访问) 所述读取。 |
| `ai.hosting_reply.reuse_agent_session` | `true` | 在其运行框架支持时，于两次回复之间保留本地代理的会话。在 AI 获准读取仓库后生效。 |
| `ai.hosting_reply.context_ttl_minutes` | `30` | 为回复构建的仓库上下文复用多久。限制在 1 到 1440 之间。在 AI 获准读取仓库后生效。 |
| `ai.sent_preview.<action>` | `true` | 每个操作一个键（`commit_message`、`explain_changes`、`stash_message`、`pull_request_description`、`commit_composer`、`conflict_resolve`、`code_review`、`split_commit`、`rewrite_script`、`rewrite_rules`、`worktree_name`、`hosting_reply`、`issue_body`、`sequence_draft`）：在请求发出之前显示“发送的内容”。对话框中的“不再为……显示”会写入 `false`；设置 > AI > *发送前显示所发内容…* 会把它们重新打开。`worktree_name` 会被接受，但同样没有效果：它只发送你在“创建 worktree”对话框中输入的内容和本地分支名称。 |

仓库自己的 `[preferences.ai_review]` 表（在其 `repo-state.toml` 中；未克隆仓库的条目在 `remote-reviews.toml` 中）接受相同的键，全部可选，另加 `no_extra_file = true`：此仓库不使用额外文件，不论 `ai.review.extra_file` 是什么。未设置的键、未设置的 `extra_file` 和缺失的 `no_extra_file` 都继承全局值；把 `extra_file` 设为某个文件会清除该开关，反之亦然。

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # empty = the kind's default
base_url = ""           # empty = the kind's default (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # where the API key is stored; never the key
command = ""            # local_agent only: the exact program ("claude", an alias, a wrapper, a path)
harness = ""            # local_agent only: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; empty = inferred from `command`
args = []               # local_agent only, e.g. ["-p", "--model", "haiku"]
run_mode = "headless"   # local_agent only: headless (default) | terminal (the agent's interactive screen in a virtual terminal)
terminal_args = []      # local_agent only: the arguments of the terminal mode (args keeps the headless set)
workdir = "default"     # local_agent only: default | dedicated | repository (default = dedicated folder in terminal mode, GitPoulpi's folder in headless mode)
timeout_secs = 0        # local_agent only: seconds before the agent is stopped; 0 = 120 headless, 180 terminal

[ai.profiles.env]       # local_agent only, optional: variables set for that process only
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = one of GitPoulpi's own variables
```

`harness` 决定设置 > AI 提供的建议（无头参数、选项、模型标志和列表、环境变量），与 `command` 无关；两个键为空时都会从文件中省略。环境变量的值绝不会被记录到日志，当它们看起来像机密时，在设置中会被隐藏。

设置 > AI 为 `harness`/`command`/`args`/`env`（常见的代理 CLI，附带其无头标志、模型标志和有用的环境变量）以及 `kind`/`base_url`/`model`（托管和本地的 HTTP 提供方）提供了预设；参见 [AI > 配置](ai.md#配置-ai)。

没有配置时，会创建一个名为 *Default* 的配置。旧的 `[[ai.presets]]` / `[ai.defaults]` 文件会在加载时迁移，并保留在 `[[ai.legacy_presets]]` 中。其余内容：[AI 辅助](ai.md)。

## `[repos]`、`[session]`

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `repos.clone_root` | `""` | 克隆对话框的起始位置；留空 = `%USERPROFILE%\source\repos` 或 `~/src`。 |
| `repos.clone_start_source` | `"last"` | 克隆对话框打开时所在的来源：`last`（默认，或留空）= 它上次关闭时显示的来源，`url` = 始终为“通过 URL 克隆”，或某个集成配置的 id（其 `[[integrations]]` 条目中的 `id`）。已不存在、已禁用或未连接的配置会回退到“通过 URL 克隆”。上次的来源本身属于状态，保存在配置文件夹的 `clone-source.toml` 中，而不是这里。 |
| `repos.browse_root` | `""` | “浏览”打开的位置；留空 = 上次选择的文件夹，然后是主目录。 |
| `repos.show_hidden` | `false` | 文件夹选择器显示隐藏文件夹（`Alt+H` 切换并保存）。 |
| `repos.show_siblings` | `false` | 文件夹选择器的左侧树还会以真实层级列出每一级已展开目录中的其他文件夹（`Alt+S` 切换并保存）。 |
| `session.per_repo_state_dir` | `"in_git_dir"` | GitPoulpi 在哪里保存它对某个仓库的记忆（引用筛选、折叠状态、个人的工作流覆盖项、托管平台缓存）：`in_git_dir` = `<git 目录>/gitpoulpi`（所有 worktree 共用，永远不会出现在 `git status` 中），`in_worktree` = `<仓库>/.gitpoulpi`（团队提交 `workflow.toml` 的唯一位置），`user_data` = `<操作系统数据文件夹>/repos/<name>-<id>`（Windows 为 `%APPDATA%\GitPoulpi\data`，Linux 为 `$XDG_DATA_HOME/gitpoulpi`，macOS 为 `~/Library/Application Support/GitPoulpi`）。旧值 `".gitpoulpi"` 仍表示 `in_worktree`。更改它不会把数据搬回去：在旧的 `<仓库>/.gitpoulpi` 中找到的数据，会在第一次需要时被移到所选位置。 |

## `[log]`（应用程序日志）

活动日志“应用程序”标签页显示的内容，也是“复制诊断信息”引用的内容。详情：[出错时](troubleshooting.md#出错时)。

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `log.level` | `"info"` | 记录的最详细的行：`error`、`warn`、`info`、`debug` 或 `trace`。活动日志中的级别框会修改它（并保存到这里）。 |
| `log.retention_days` | `7` | 保留日志文件的天数，含当天：1 到 3650（十年）（更大或更小的值会被限制到该范围）。无论设置用什么单位来显示，它始终是一个天数。更早的文件会在 GitPoulpi 启动时删除。一天的文件还受 `log.max_file_mb` 限制，所以最坏情况约为 `2 x max_file_mb x retention_days`。 |
| `log.retention_unit` | `"auto"` | 设置中显示 `log.retention_days` 所用的单位：`days`、`weeks`、`months`、`years` 或 `auto`。仅影响显示，绝不会改变文件保留多久。一周是 7 天，一个月是 30 天（不是日历月，所以无论何时应用，天数都相同），一年是 365 天。`auto`（以及在这个键出现之前写成的配置）会选出能整除天数的最大单位（14 天显示为“2 周”，45 天显示为“45 天”）。不能整除天数的单位（`retention_days = 10` 配 `weeks`）会被忽略，仍显示天数。设置会同时写入两个键；旧版 GitPoulpi 会忽略单位，仍然读取天数。 |
| `log.max_file_mb` | `5` | 一天的文件达到这个大小时会轮转为一个 `.old` 备份，所以一天的日志占用不会超过它的两倍。 |
| `log.max_file_unit` | `"auto"` | 设置中显示该大小所用的单位：`mib`、`gib`（1024 MiB）或 `auto`。仅影响显示：大小始终是 `max_file_mb` MiB，范围 1 到 1024。 |
| `log.timings` | `true` | 活动日志的“Git 操作”标签页显示每个操作花了多长时间（`Push - 123 ms`：打开仓库、刷新、fetch、pull、push、commit、checkout、merge、rebase、stash、clone）。耗时由窗口测量，从发出请求到守护进程应答，因此包含 IPC 往返。关闭后会隐藏耗时以及成功操作的条目。失败始终会列出。 |
| `log.extended` | `false` | “扩展日志”：“Git 操作”标签页还会列出后台操作（轮询状态的定期刷新、自动 fetch）及其耗时。它们始终以 `debug` 级别写入应用程序日志。 |
| `log.git_timings` | `false` | “在活动日志中显示 git 耗时”：窗口的每一次 git 调用都会被列出，连同执行它的后端（`git2`：libgit2，libgit2 不做的部分由其背后的系统 git 完成；`system`：系统 git）、每个 git 进程及其参数和耗时、进程内耗时、它所属的操作以及往返时间。每次调用是应用程序日志中的一行（活动日志的“应用程序”标签页）；“Git 操作”标签页为每个操作记一条（它的调用），并为操作后的每次刷新记一条（从操作应答到重绘的时间，拆分为等待、读取和绘制，然后是每次读取）。一个进程的耗时计到下一个进程开始为止，因此包括读取其输出的时间。立即生效。 |
| `log.commit_count` | `"system-git"` | 状态栏的 `已加载 / 总数` 如何得出总数。`"system-git"` 运行 `git rev-list --count`（一个进程，在普通机器上最快：git 会读取 commit-graph 文件）。`"libgit2"` 在进程内用 libgit2 的 revwalk 统计，不启动任何进程：在启动进程很慢的地方选它；对 50,000 个 commit，它在后台大约需要 200 毫秒，而不是 12 毫秒，但不会启动进程。`"off"` 从不统计：状态栏只显示已加载的 commit。立即生效。带路径筛选的统计始终使用 system git。 |
| `log.use_mailmap` | `true` | 在 Log、blame 和文件历史中，按仓库的 `.mailmap`（以及 `mailmap.file`）所指定的名字显示每位作者：守护进程向 git 请求 `%aN`/`%aE`（system 后端），或自行应用同样的文件（libgit2 后端），因此两者结果一致。已存储的 commit 不会改变，也不会重写任何内容。按作者搜索 Log 时匹配的是显示出来的名字。立即生效；Log 会在 2 秒的轮询内重新读取。 |

文件是操作系统状态文件夹中的 `gitpoulpi-YYYY-MM-DD.log`（Linux 上是 `~/.local/state/gitpoulpi/logs`；Windows 和 macOS 上是 `<cache>\logs`；使用 `GITPOULPI_CONFIG_DIR` 时是 `<config>/cache/logs`）。令牌、密码和 `Authorization` 头在写入任何内容之前都会被隐去。

## `[search]`（工作空间搜索）

`gitpoulpi search`（及其 MCP 工具）会查找的范围。详情：[CLI 中的工作空间与搜索](cli-reference.md#工作空间与搜索)。

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `search.commit_limit` | `200000` | 搜索索引在内存中为每个仓库保留其消息的 commit 数（从新到旧，覆盖所有分支、远程分支和 tag），每个约 100 字节加上消息本身。更长的历史会在此处截断，答复中会标明 `partial`。`0` 会关闭 commit 搜索（分支、tag、stash 和 worktree 仍会被搜索）。实时读取：下一次搜索就会遵循更改。 |

## `[rewrite]`（历史重写）

`gitpoulpi rewrite` 和历史重写工作台所保护的内容。详情：[重写历史](history-rewrite.md)。

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | 已经 push 过的分支（名称，或用 `*` 匹配任意文本的模式）会被重写绕开，除非本次运行明确列出它们（`--include-protected BRANCH`；push 时用 `--include-all-protected`；工作台中每个分支一个复选框）。它们会与仓库的 `workflow.toml` 标记为 `protected` 的基础分支合并计算。重写之后的 push 同样会跳过它们。这是 GitPoulpi 自己的防护：强制 push 是否被接受，仍由托管平台的分支保护决定。立即生效：下一次预览就会遵循修改。 |
| `rewrite.external_scripts` | `["shell"]` | 脚本规则可以使用哪些外部脚本语言：`"shell"`（bash 或 sh；PowerShell 脚本用 pwsh 或 powershell）、`"python"`、`"lua"`（已安装的 Lua；内嵌的 Lua 始终可用，无需列出）的任意组合。**外部脚本没有沙箱隔离：它以你的权限运行。** 未列出的语言在工作台里是灰色的，CLI、MCP 和守护进程会拒绝它（`scripts_disabled`）。即使已列出，来自仓库或共享方案的外部脚本也要在你信任之后才会运行（`gitpoulpi rewrite script trust FILE`，或工作台里的提问）；信任以脚本内容的哈希为键，所以脚本一旦改动就会再次询问。要启用 Python，请编辑 `config.toml`（列表无法用 `config set` 设置）：在 `[rewrite]` 下写 `external_scripts = ["shell", "python"]`。立即生效。 |
| `rewrite.script_timeout_ms` | `5000` | 外部脚本回答一个 commit 的时限。超时后整个进程树会被终止，重写失败（`script_failed`，并指出该 commit）；此时没有任何东西被移动。`0` 视为默认值。立即生效。 |
| `rewrite.script_timeout_unit` | `"auto"` | 设置中显示该时限所用的单位：`milliseconds`、`seconds` 或 `auto`。仅影响显示：时限始终是 `script_timeout_ms` 毫秒。设置接受 1 到 600000（十分钟）；`0` 仍视为默认值。立即生效。 |
| `rewrite.script_total_timeout_s` | `3600` | 外部脚本一次完整遍历的总时限。`0` 视为默认值。立即生效。 |
| `rewrite.script_total_timeout_unit` | `"auto"` | 设置中显示该时限所用的单位：`seconds`、`minutes`、`hours` 或 `auto`。仅影响显示：时限始终是 `script_total_timeout_s` 秒。设置接受 1 到 86400（一天）；`0` 仍视为默认值。立即生效。 |

## `[updates]`（查找更新的发布版本）

标题栏的版本标记如何处理更新的发布版本。详情：[更新](updates.md)。

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` 每天在后台向 GitHub 询问一次是否有更新的发布版本，并把版本标记变成 `vX.Y.Z 可用`。`"auto"` 在此构建来自发布压缩包时，还会自行下载并暂存更新（重启前仍会询问）；对其他任何构建，其行为与 `"notify"` 相同。`"off"` 从不发出请求。立即生效。 |
| `updates.channel` | `"stable"` | `"stable"` 只考虑正式发布的版本；`"prerelease"` 还会提供候选版本（`-rc.1`）。立即生效。 |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | 检查其发布版本的 github.com 上的 `owner/name`。在该仓库为私有期间，除非为 github.com 存储了令牌（设置 > 集成），否则 GitHub 会返回 404；没有令牌时检查会悄悄失败，并向应用程序日志写入一行。 |

管理员可以在整台机器范围的策略文件或 Windows 注册表中设置 `mode`、`channel`（写作 `release_channel`）和 `repo`，以及其他一些更新选项。策略设定的键优先于 `config.toml`，并在设置中显示为**由管理员设定**。策略中的 `mode` 是一个上限：你可以选更低的值，不能更高。见[企业分发](enterprise-distribution.md#策略文件和注册表)。

## `[privacy]`（敏感文件）

| 键 | 默认值 | 取值和效果 |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | gitignore 风格的路径模式。不含 `/` 的模式匹配任意深度的文件名，含 `/` 的匹配整个路径（开头的 `/` 把它锚定在根目录）；`*` 和 `?` 只在一个文件夹内，`**` 可以跨文件夹；`!` 重新允许前面某个模式匹配到的内容，最后一次匹配生效；忽略大小写。由 stage 防护和 `ai.privacy.exclude_sensitive_files` 使用。 |
| `privacy.staging_guard` | `true` | stage 匹配某个模式、或内容含有可识别密钥的文件时，会先询问（TUI），除非给出 `--allow-sensitive`（CLI）或 `mcp.allow_sensitive_staging` 允许代理传入 `allow_sensitive`（MCP），否则会被拒绝。每个文本文件最多读取 1 MiB、总共 32 MiB；二进制文件只按名称匹配。见 [stage 与 commit](staging-and-committing.md#敏感文件)。 |

## `[conflict_prevention]`（基础分支列表）

主动冲突检测可以把哪些分支当作当前分支的基础分支，是一个模式列表（参见[解决 merge 冲突](merge-conflicts.md#冲突预防)）。列表可以命名并共享；设置 > 冲突预防 可编辑它们。

| 键 | 默认值 | 取值和效果 |
|---|---|---|
| `conflict_prevention.default_list` | `""` | 仓库没有自己的列表时所使用的列表的名称。为空，或没有该名称的列表，表示内置的 `**`（所有分支）。每次检查都会重新读取，所以更改无需重启即可应用于已打开的仓库。 |
| `conflict_prevention.lists` | 无 | 命名列表，每个一张表：`[conflict_prevention.lists.release]`，其中 `patterns = ["origin/release/**", "!origin/release/old"]`。空的 `patterns` 允许所有分支。编辑列表会应用于每个沿用它的仓库。 |

仓库沿用哪个列表记录在它的 `repo-state.toml` 中（见下）。优先顺序：仓库自己的模式，然后是它沿用的命名列表，然后是 `default_list`，最后是 `**`。

## `[installation]`（这台电脑上每个 GitPoulpi 一条记录）

多个安装（软件包、开发版检出、cargo 构建、解压的压缩包）可以共用同一个 `config.toml`。每个安装由它的文件夹标识（16 位十六进制 id），并在 `[installation.settings.<id>]` 中保存自己的外观和名称，因此一个安装的颜色或别名绝不会改变另一个的。在你选定之前，没有主安装；主安装拥有纯名称 `GitPoulpi` 的启动器，以及旧版本读取的共享键 `ui.logo_color`、`ui.command_alias` 和 `ui.command_alias_add`。由 GitPoulpi 自己写入（以及 `set_installation_in_file`），不能用 `config set` 修改。

| 键 | 默认值 | 取值和效果 |
|---|---|---|
| `installation.primary` | 不存在 | 主安装的 id。不存在表示没有主安装。 |
| `installation.settings.<id>` | 无 | 每个安装一张表：`path`（它的文件夹，移动后会刷新）、`kind`（`dev`、`install`、`cargo`、`portable`、`pinned`）、`channel`（仅供参考）、`name`（启动器名称，`GitPoulpi (<label>)`，首次运行时固定）、`name_with_version`（关闭：在名称中加入 `<major>.<minor>`）、`logo_color`、`command_alias`、`command_alias_add`、`folder_menu_submenu`（为空：文件夹菜单项位于根菜单）、`env`（为空：使用它自己的 id；名称相同的安装共享守护进程、会话和撤销历史）、`mcp_bind`（为空：使用 `mcp.bind`）。空值对主安装回退到 `ui.*`，否则回退到该类型的默认值（开发版检出使用 `sun`）。 |

## `[[sequences]]`

具名的动作序列：由命令面板命令组成的列表，依次运行（例如 Backup：stage 全部更改、用 AI 写消息、commit、push）。每个序列一张表，它的步骤写成 `[[sequences.steps]]`。

```toml
[[sequences]]
id = "backup"                    # the slug: its key in [keybindings.sequence] and its CLI name
name = "Backup"                  # your text, never translated
description = "Stage, commit with an AI message, push"   # optional
scope = "installation"           # installation (default) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # the installation id; set with scope = "installation"

[[sequences.steps]]
run = "stage_all"                # a palette command id

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # a template: ${branch} ${date} (yyyy-mm-dd) ${time} (hh-mm) ${n} (first free number)
open_tab = true
```

| 键 | 含义 |
|---|---|
| `scope` | `installation`：只有 id 为 `owner` 的那个安装能看到它。`machine`：共用此 `config.toml` 的每个安装。`repo`：存放在仓库的 `.gitpoulpi/sequences.toml` 中（同样的 `[[sequences]]` 结构），只在该仓库中可见，并且只有在你信任该文件之后才生效，因为已提交的文件是别人的命令。 |
| `steps[].run` | 一个命令面板命令的 id，即 `[keybindings.palette]` 中显示的蛇形命名。只接受固定的允许列表：stage、commit、stash push、新建分支 / tag、fetch、pull、push（以及 push 到全部、pull 全部、push tag 等变体）、AI 消息和 commit 撰写器命令、创建 worktree、打开标签页或终端，以及带租约的强制 push。具有破坏性的命令（丢弃、reset、删除、移除 worktree、stash drop、历史重写、退出、设置）和其他序列都不能作为步骤。此版本不认识的步骤会保留在文件中并被报告。 |
| `steps[].pause` | `default`：步骤需要输入时，停在它通常的对话框上。`always`：在它之前停下并询问是否继续。`never`：从不停下；此时步骤需要它的对话框原本会询问的选项（新建分支或 worktree 的 `name`）。带租约的强制 push 不能是 `never`。 |
| `steps[].options` | 每步的回答：`name`（新建分支、tag、worktree）、`branch`（基于所选分支创建 worktree）、`open_tab`（在标签页中打开新 worktree）、`message`（commit）、`label`（“打开方式”条目）、`profile`（代理配置）。 |
| 最多 32 个步骤 | 一个序列有 1 到 32 个步骤。 |

序列或步骤上的未知键，在 GitPoulpi 重写文件时会保留。你能看到的序列之间如果有重复的 id，会被报告。用 `[keybindings.sequence] <id> = "<chord>"` 绑定一个序列，例如 `backup = "Ctrl+G b"`。

文件：`tui.toml`。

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

`[keybindings.<context>] <action> = "<chord>"`；设置的值会替换该操作的默认值，删除该行即可恢复默认值。组合键写法：`Ctrl+Shift+N`、`Alt+n`、`F2`、`PageDown`、`Space`、`,`、`P`（= `Shift+p`）。错误的条目绝不会阻塞任何东西：TUI 会忽略它，保留默认值，并在状态栏上说明。`[keybindings.sequence]` 按 id 绑定你的 [`[[sequences]]`](#sequences)。上下文、操作 id、默认值和冲突规则：[键盘快捷键](keybindings.md)。

## 按仓库的设置：`.gitpoulpi/repo-state.toml`

保存在仓库内部；该文件夹会忽略自身（一个内容为 `*` 的 `.gitignore`），所以它不会显示为更改。由 TUI 和 CLI 写入；你很少需要编辑它。

| 键 | 它是什么 | 设置方式 |
|---|---|---|
| `[preferences] encoding` | 在此仓库中覆盖 `git.default_encoding` | 设置 > Git 与编码 |
| `[preferences] lfs_enabled` | 在此仓库中覆盖 `git.lfs_enabled` | 设置 > Git 与编码 |
| `[preferences.git_backend]` | `main` 和 `[preferences.git_backend.operations]`：此仓库自己的 Git 后端选择，结构同 [`[git_backend]`](#git_backend由哪种实现完成-git-的工作)；优先于全局选择 | 设置 > Git 与编码（**Git 后端**，即主后端） |
| `[preferences] profile` | 在此仓库中为 commit 署名的 `[[profiles]]` id；不存在表示使用 `general.active_profile` | 工具栏的配置下拉框，**仓库：更改配置文件…** |
| `[preferences] autocrlf`, `eol` | *尚未使用* | 设置 > Git 与编码 |
| `[preferences] push_after_commit` | 每次 commit 后把分支 push 到它的上游（不存在时为关闭） | 设置 > 仓库专属设置 > Commit |
| `[preferences] skip_hooks_by_default` | commit 表单的“跳过钩子”默认勾选（不存在时为关闭） | 设置 > 仓库专属设置 > Commit |
| `[preferences] squash_merge` | 本地分支的 merge 改为 squash：只暂存，不生成 merge commit（不存在时为关闭） | 设置 > 仓库专属设置 > Merge 选项 |
| `[preferences] template_apply`, `template_strip_comments` | 用模板预填空的 commit 表单；commit 时移除 `#` 注释行（不存在时两者都为关闭） | 设置 > 仓库专属设置 > 消息模板 |
| `[preferences] conflict_detection` | 此仓库的主动冲突检测；不存在表示跟随 `general.conflict_detection` | 设置 > 仓库专属设置 > 冲突预防 |
| `[preferences] conflict_base_branches` | 仓库自己的“基础分支”模式，每行一个（仍作为 **自有列表** 使用） | 设置 > 仓库专属设置 > 冲突预防 |
| `[preferences] conflict_base_source` | 基础分支的来源：`default`（全局默认列表）、`list`（`conflict_base_list`）或 `own`（`conflict_base_branches`）。不存在时：有自有模式就用自有模式，否则用默认列表 | 设置 > 仓库专属设置 > 冲突预防 |
| `[preferences] conflict_base_list` | 来源为 `list` 时，此仓库沿用的 `[conflict_prevention.lists.<name>]`；已删除的列表会回落到默认列表 | 设置 > 仓库专属设置 > 冲突预防 |
| `[preferences] merge_fast_forward` | 在此仓库中覆盖 `git.merge_fast_forward`：`never`、`allowed` 或 `only` | 设置 > 仓库专属设置 > Merge 选项 |
| `[preferences] default_push_targets` | 新分支同时 push 到的远程，在分支首次有上游时复制到该分支中 | 设置 > 仓库专属设置 > Git 与编码；参见[一个分支对应多个远程](multiple-remotes.md) |
| `[preferences.ai_review]`、`[preferences.ai_hosting_reply]` | 此仓库自己对 `[ai.review]` 和 `[ai.hosting_reply]` 各键的取值；不存在的键沿用全局值 | 设置 > 仓库专属设置 > AI |
| `hosting_post_as`、`hosting_identity` | 你在此仓库中发给托管平台的消息所使用的名称（覆盖 `general.hosting_post_as`），以及未设置时 GitPoulpi 根据首条用机器人令牌发布的消息得知的登录名 | 设置 > 仓库专属设置 > SSH 与凭据；参见[对话](conversations.md#以谁的身份发布) |
| `assignment_blocked` | 在此仓库的议题和 PR 中，不能从 GitPoulpi 指派任何人 | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | 在没有工作流的托管平台上，作为议题看板各列的标签，按看板顺序排列 | 看板的**列**按钮 |
| `conversation_seen`、`conversation_events`、`posted_comment_ids` | 你上次读到每个对话的位置（其余为未读）、是否显示系统事件，以及此安装发布过的评论（机器人可以编辑或删除的那些） | 由对话视图写入 |
| `reviews` | 应用内评审对每个请求的本地状态：待发布的评论、已查看的文件 | 由评审视图写入 |
| `commit-template.txt`（`repo-state.toml` 旁边的文件） | commit 模板；git 的 `commit.template` 指向它 | 设置 > 仓库专属设置 > 消息模板 |
| `[preferences.ai_instructions]` | `text`，`mode = "add" \| "replace"`：此仓库的 AI 指令 | 设置 > 仓库专属设置 > AI |
| `[preferences.ai_overrides.<action>]` | 此处某个操作的 `profile`、`instructions` | 设置 > 仓库专属设置 > AI |
| `default_remote` | 一键 Push/Pull/Fetch 所使用的远程 | 远程菜单，`gitpoulpi remote default <name>` |
| `hosting_integration` | 固定在此处的 `[[integrations]]` 配置 | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | PR / 议题列表所读取的提供方项目，形式为 `{ integration, project, filter }`。`filter` 是可选的：提供方原生的附加子句（Jira JQL 片段、Azure WIQL 条件、Trello 列表名称），以 AND 方式附加到列表查询上；GitHub 和 GitLab 会忽略它。 | 侧栏分区，`gitpoulpi hosting link` |
| `ref_visibility` | 隐藏 / 单独显示的引用 | 引用侧栏，`gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | 被整体从图中隐藏的远程（每个分支，包括之后获取的） | 远程的 ⊙ 标记和菜单，`gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | 折叠的侧栏分区以及分支和 tag 文件夹。`[folds]` 还包含 `status_folders`（unstaged / staged 文件树中折叠的文件夹）和 `commit_folders`（某个 commit 已更改文件树中折叠的文件夹，对每个 commit 都相同），各自最多 500 个路径，超出时先丢弃最旧的 | 侧栏、文件树 |
| `pending_auto_stash` | GitPoulpi 创建但尚未放回的 stash | 由守护进程写入；参见[自动 stash](log-and-history.md#自动-stash) |

## 其他环境变量

| 变量 | 作用 |
|---|---|
| `GITPOULPI_CONFIG_DIR` | 配置文件夹（见上文）。 |
| `GITPOULPI_TOKEN_<ID>` | 配置 `<ID>` 的托管平台令牌，优先于已保存的令牌（CI、一次性使用）。 |
| `GITPOULPI_GIT` | 要运行的 `git` 可执行文件（默认：`PATH` 上的 `git`；在 Windows 上是 Git for Windows 的 `cmd\git.exe` 垫片背后真正的 `mingw64\bin\git.exe`，这样每次调用可节省一个进程）。 |
| `GITPOULPI_LANG=fr` | 界面语言，优先于 `ui.language`（任何 `ui.language` 的值；`qps` 是供翻译人员使用的伪区域设置）。未知或空值会被忽略。 |
| `GITPOULPI_TERMINAL_IMAGE=off` | 无论配置如何，都完全不显示图片。 |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | 图片分辨率提示（单元格的像素尺寸；过采样，默认 2，`1` 可节省 CPU）。 |
| `GITPOULPI_NO_BROWSER=1` | 从不启动网页浏览器（仍会显示 URL）。 |
| `GITPOULPI_TIMING=1` | 将请求耗时写入临时文件夹中的 `gitpoulpi-timing.log`（用于性能报告）。 |
| `GITPOULPI_NO_EXIT_PAUSE=1` | TUI 因错误退出后，不等待按下 Enter。 |
