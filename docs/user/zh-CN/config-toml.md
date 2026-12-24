[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · **简体中文**

# `config.toml` 参考

`config.toml` 的每一个键、它的默认值以及作用：使用 GitPoulpi 的每种方式共有的设置。文件在哪里、值如何确定：见[配置参考](config-reference.md)。终端界面的界面设置在 [`tui.toml`](tui-toml.md) 中。

在表格中，**重启**表示该值在启动时读取；其余的都会立即生效（或在下一次刷新、fetch 或关闭设置时生效）。

## `[general]`

| 键 | 默认值 | 取值与作用 |
|---|---|---|
| `general.default_backend` | `"git2"` | 主 Git 后端的旧写法：`git2` 或 `system`。未设置 `git_backend.main` 时仍会读取（并且它的环境变量或 `--backend` 仍优先于文件中的 `git_backend.main`）。设置会写入 `git_backend.main` 并移除此键。见 [`[git_backend]`](#git_backend由哪种实现完成-git-的工作)。 |
| `general.auto_stash` | `"ask"` | 当本地更改妨碍 checkout（包括新分支的 checkout）、pull、merge、rebase、cherry-pick、revert 或 stash 的 pop/apply 时：`ask`（TUI 中弹出对话框；CLI 和 MCP 会失败并提示 `--autostash`）、`always`（stash、执行、pop）或 `never`（拒绝）。参见[自动 stash](log-and-history.md#自动-stash)。 |
| `general.include_untracked_in_autostash` | `false` | 自动 stash 也会包含未跟踪的文件。 |
| `general.initial_commits_in_graph` | `5000` | Log 首先加载的 commit 数（至少 500）。设得更高会在超大仓库上消耗更多内存和绘制时间。 |
| `general.lazy_load_commits_in_graph` | `true` | 滚动到接近末尾时加载更早的 commit。关闭后：Log 停在初始数量。 |
| `general.commits_per_lazy_page` | `1000` | 每个后台页面加载的 commit 数（至少 50）。 |
| `general.max_commits_in_graph` | `100000` | 延迟加载停止的位置（每个 commit 约 300 字节）；`0` = 不限制。 |
| `general.auto_fetch_interval_minutes` | `5` | 每 N 分钟在后台 Fetch All，范围 0 到 60；`0` = 关闭。**重启。** |
| `general.auto_fetch_interval_unit` | `"auto"` | 设置中显示该间隔所用的单位：`minutes`、`hours` 或 `auto`。仅影响显示：间隔始终是 `auto_fetch_interval_minutes` 分钟。`auto`（以及没有这个键的配置）会选出能整除分钟数的最大单位（60 显示为“1 小时”，45 显示为“45 分钟”）；不合适的单位会被忽略。设置会同时写入两个键；旧版 GitPoulpi 会忽略单位，仍然读取分钟数。 |
| `general.fetch_on_tab_open` | `true` | 打开标签页时 Fetch All（如果 GitPoulpi 在不到 60 秒前刚 fetch 过该仓库，则跳过）。 |
| `general.post_quantum_tls` | `true` | 在 GitPoulpi 自身的安全连接（托管平台与议题跟踪器、AI 提供商、头像、字体和更新下载）上提供混合后量子密钥交换 X25519MLKEM768。默认开启。如果代理或旧服务器拒绝连接，请关闭。git 自身的流量（包括 SSH）不受影响。更改从下一次连接起生效。 以管理员权限运行的更新步骤不会读取此文件，并始终提供混合组。 |
| `general.auto_prune` | `true` | fetch 时也会 prune 已不存在的远程跟踪分支。不可撤销：如果该分支重新出现，被 prune 的引用会在下一次 fetch 时回来。设为 `false` 可保留它们。 |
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
| `general.dev_mode` | 不存在（自动） | 供从源码检出构建 GitPoulpi 的人使用；从不在设置中显示。不存在时：正在运行的可执行文件位于 `<checkout>/target/<profile>/` 中（`target` 旁边有 `Cargo.toml` 和 `crates/gitpoulpi-tui`）时开启。`true` / `false` 强制设定。开发模式只解锁 `ui.launcher_build`。检出目录的桌面工作区中的构建也算：`<checkout>/desktop/target/<profile>/`。 |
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

## `config.toml` 中的 `[ui]`

无论使用哪种界面都相同的少数几个 `[ui]` 键：这台电脑的外部工具、此安装的身份、向哪些网络服务查询头像，以及 `log --format mermaid` 的默认值。它们只从 `config.toml` 读取；其余的 `[ui]` 键在 [`tui.toml`](tui-toml.md#tuitoml-中的-ui) 中。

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
| `ui.launcher_build` | `"current"` | 仅限开发模式（见 `general.dev_mode`；只有这时才在设置 > 启动器中显示，否则会被忽略）。`"current"`：快捷方式和命令别名启动创建它们的那个构建。`"newest"`：它们启动检出目录中 `target/dist` 和 `target/release` 里最近构建的那一个，每次点击时决定，并且启动任何一个构建都不会改写它们。对于桌面程序，`"newest"` 在 `desktop/target/dist` 和 `desktop/target/release` 之间选择，从不选终端构建。 |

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
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *未使用*：仓库的 `core.autocrlf` / `core.eol` 是 git 自己的设置，在设置 > Git 与编码（或 `gitpoulpi repo-config`）中编辑。`core.fsmonitor` 和 `core.untrackedCache` 同理（该页面的开关会写入 `true` 或移除该键）。 |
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
| `git_backend.main` | 未设置（libgit2） | `libgit2`（在进程内，大多数读取不启动进程；它无法做得与 git 完全一致的工作，仍会交给 `git` 程序）、`system-git`（已安装的 `git`）或 `wsl`（WSL 发行版中的 git，仅 Windows，见 [WSL 中的 git](#wsl-中的-git)）。旧的 `git2` 和 `system` 仍被接受。 |
| `git_backend.wsl_distro` | `""` | `wsl` 运行 git 所在的 WSL 发行版，按 `wsl --list` 的名称；为空：WSL 的默认发行版。仓库自己的值优先。 |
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

上面每个 `git_backend.operations.*` 键都接受 `inherit`、`libgit2`、`system-git` 或 `wsl`（仅 Windows）。

只有 git 程序才能执行的类别接受 `inherit`、`system-git` 或 `wsl`（仅 Windows）；`libgit2` 也被接受，但从不负责这些操作。`inherit` 在主后端是 git 程序（`system-git` 或 `wsl`）时使用主后端，否则使用 `system-git`。

| 键 | 默认值 | 涵盖内容 |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | fetch、pull、push、clone、远程检查和远程 ref。 |
| `git_backend.operations.checkout` | `"inherit"` | checkout、已检出的跟踪分支、`reset --keep`。 |
| `git_backend.operations.merge` | `"inherit"` | merge。 |
| `git_backend.operations.rebase` | `"inherit"` | rebase。 |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | cherry-pick 和 revert。 |
| `git_backend.operations.stash` | `"inherit"` | stash。 |
| `git_backend.operations.worktrees` | `"inherit"` | worktree。 |
| `git_backend.operations.submodules` | `"inherit"` | 子模块。 |
| `git_backend.operations.rewrite` | `"inherit"` | 历史改写、commit 拆分、mailmap 编辑。 |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS。 |
| `git_backend.operations.patches` | `"inherit"` | 补丁文件、`git am`、hunk 丢弃。 |
| `git_backend.operations.file_history` | `"inherit"` | 文件历史。 |
| `git_backend.operations.patch_ids` | `"inherit"` | patch-id 等价（`git cherry`）。libgit2 的 patch-id 与 git 所比较的不同。 |
| `git_backend.operations.remotes` | `"inherit"` | 添加、重命名、移除远程。 |
| `git_backend.operations.conflict_resolution` | `"inherit"` | 解决冲突。 |
| `git_backend.operations.sparse_checkout` | `"inherit"` | 稀疏检出。 |
| `git_backend.operations.file_edits` | `"inherit"` | 忽略、属性和行尾的编辑，删除文件。 |
| `git_backend.operations.recovery` | `"inherit"` | 中断的操作、索引锁、丢失的 commit。 |

`gitpoulpi config set` 在 Windows 以外会拒绝 `wsl`；指定了它的文件（从 Windows 机器同步而来）仍会加载，在那里由系统 git 完成这项工作。`--backend` 标志只认识 `git2` 和 `system`。

仓库可以在自己的 `repo-state.toml` 中覆盖这些值（`[preferences.git_backend]`，结构
相同）。从强到弱：仓库针对该操作的选择、仓库的 `main`、全局针对该操作的选择、
全局的 `main`。

### WSL 中的 git

`wsl` 在适用于 Linux 的 Windows 子系统的 Linux 发行版中运行 git。它需要 WSL、一个发行版以及其中 git 2.34 或更高版本；否则发送到那里的每个操作都会失败，并给出说明缺少什么的消息，设置中也不提供这个选项。GitPoulpi 为每个发行版只启动一个 `wsl.exe`，用于它的所有 git 命令（启动 `wsl.exe` 的代价远高于大多数 git 命令），并运行首次使用时复制到发行版 `~/.cache/gitpoulpi/` 中的一个小助手。WSL 1 和 WSL 2 发行版都可以使用：GitPoulpi 只与 `wsl.exe` 通信。对于位于 Windows 驱动器上的仓库，WSL 1 通常对 git 更快（它直接读取驱动器，而 WSL 2 要经过文件共享层）；对于位于发行版自身文件系统内的仓库，则是 WSL 2 更快。

| 主题 | 会发生什么 |
|---|---|
| 路径 | Windows 路径与 WSL 路径互相转换：`C:\x` 是 `/mnt/c/x`，`\\wsl.localhost\<distro>\x`（或 `\\wsl$\...`）是该发行版中的 `/x`。位于另一个发行版或网络共享上的仓库无法访问。 |
| 行尾 | Git for Windows 通常在自己的配置中设置 `core.autocrlf`，WSL 中的 git 不会读取它。对于位于 Windows 驱动器上的工作区，GitPoulpi 把 Windows 的 `core.autocrlf` 和 `core.eol` 作为系统配置交给 WSL 中的 git，使两者看到相同的文件；你的 WSL `~/.gitconfig` 和仓库自己的配置仍然优先。 |
| 文件模式 | 在 Windows 驱动器上，文件对 Linux 显示为可执行；Git for Windows 创建的仓库带有 `core.filemode = false`，WSL 中的 git 会遵循。在 Windows 驱动器上由 WSL 中的 git 创建的仓库，会从 git 本身得到相同的答案。 |
| 每个仓库只用一侧 | Git for Windows 和 WSL 中的 git 在索引中记录的文件细节不同，所以一方刷新索引后，另一方会重新读取每个文件。请让一个仓库只留在一侧：当某个仓库的索引操作分散在两者之间时，设置和日志会发出警告。 |
| 远程与配置 | 写入仓库配置的值保持原来的写法，因此 Windows 工具仍可使用：以 `C:\x\repo.git` 添加的远程保持原样，WSL 中的 git 通过 GitPoulpi 为每个网络命令交给它的 URL 重写来访问它（Git LFS 的 `file:///C:/...` 形式也一样）。其他包含 Windows 路径的配置值（凭据助手或钩子命令、签名密钥、`lfs.url`）不会被转换。 |
| 索引刷新 | 在那些不经检查就信任索引中文件细节的命令（`reset`、`read-tree`、`sparse-checkout`）之前，GitPoulpi 会为 WSL 中的 git 刷新索引，这样 Git for Windows 记录的细节就不会让它把某个文件当作已修改而拒绝。 |
| worktree | 由 WSL 中的 git 创建的 worktree 会在其 `.git` 文件中记录 Linux 路径，Windows 工具无法跟随（反之亦然）。 |
| Reftable | 使用 reftable 格式的仓库需要发行版中有 git 2.45 或更高版本。 |
| 凭据 | WSL 中的 git 使用它自己配置中的凭据助手。要共用 Git for Windows 的 Credential Manager，请在 WSL 中设置 `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`。在 GitPoulpi 中为仓库设置的专属登录仍然适用，其程序路径会被转换。 |
| SSH | 使用发行版自己的 `ssh`、密钥和代理。位于 Windows 驱动器上的密钥文件通常会被那里的 ssh 拒绝（其权限看起来过于开放）。 |
| 钩子、LFS、签名 | 钩子在 Linux 中运行（使用 Linux 工具）；Git LFS 需要在发行版中安装 `git-lfs`；签名使用发行版的 `gpg` 或 ssh。 |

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
| `ai.review.include_claude_md` | `true` | 将仓库的 `CLAUDE.md` 提供给代码评审草稿（根目录，在请求所针对的分支上读取；在 200 KB 处截断）。 |
| `ai.review.include_agents_md` | `true` | `AGENTS.md` 同理。 |
| `ai.review.extra_file` | `""` | 代码评审草稿的另一个文件：相对于仓库根目录的路径、绝对路径，或指向代码托管平台上某文件的链接（通过匹配的集成配置读取，否则匿名读取）。所有文件合计在 200 KB 处截断。 |
| `ai.privacy.redact_secrets` | `true` | 在请求离开之前，把扫描器识别出的请求中的每个密钥（令牌、私钥块、URL 中的密码、看起来随机的 `password = ...` 值）替换为 `[REDACTED:<rule>]`。关闭期间，设置 > AI 会显示红色警告。 |
| `ai.privacy.exclude_sensitive_files` | `true` | 把每个匹配 `privacy.sensitive_patterns` 的文件的 diff 从所发送的内容中排除。在仓库文件夹中工作的本地代理仍然可以自己读取文件：见 [AI > 隐私](ai.md#隐私)。 |
| `ai.limits.conflict_bytes` | `40000` | “建议解决方案”发送一个 merge 冲突（它的 base、当前和传入代码块合计）时，该冲突最多可有的字节数。超过时 GitPoulpi 不会失败：它会给出警告，并提供 *仍然发送*（仅限这一次请求）、*打开设置* 和 *取消*；冲突绝不会被截断。该限制是 GitPoulpi 自己的保护措施，不是模型的限制：模型容量足够时请调高。取值限制在 1000 到 50000000 之间；可在 设置 > AI > 限制 中设置。下面其他上限的工作方式相同，且都在该分组中。 |
| `ai.limits.diff_bytes` | `200000` | commit 消息、解释、stash 名称、pull request 描述、commit 计划或 commit 拆分所用的 diff 最多可有的字节数，以及代码评审整个 diff 的字节数。超过时不会悄悄截断：在 TUI 中，*超出 AI 限制* 会提供 *全部发送*（仅限这一次请求，不截断）、*发送截断版本*（末尾被省略，和以前一样）、*打开设置* 和 *取消*；CLI 和 MCP 会截断并在 `truncated` 中报告（`--send-all` 发送全部内容）。取值限制在 1000 到 50000000 之间。 |
| `ai.limits.review_file_bytes` | `200000` | 代码评审中单个文件的 diff 最多可有的字节数。超过时，同样的询问和同样的两种回答；*发送截断版本* 会缩短该文件，并附上可见的说明。范围相同。 |
| `ai.limits.review_text_bytes` | `200000` | 被评审的 pull request 的描述最多可有的字节数。超过时，*发送截断版本* 会截断描述，并附上 `[text cut]` 说明。范围相同。 |
| `ai.limits.review_threads_bytes` | `200000` | 已存在的评审评论列表（提供给模型，免得它重复）最多可有的字节数。超过时，*发送截断版本* 会截断该列表。范围相同。 |
| `ai.limits.review_context_file_bytes` | `200000` | 提供给代码评审的单个项目上下文文件（`CLAUDE.md`、`AGENTS.md`、额外文件）最多可有的字节数。超过时，*发送截断版本* 会缩短该文件并附上说明。范围相同。 |
| `ai.limits.review_context_bytes` | `200000` | 所有上下文文件合计最多可有的字节数。超过时，*发送截断版本* 会缩短越过限制的那个文件，并省略其后的文件。范围相同。 |
| `ai.limits.hosting_reply_context_bytes` | `49152` | 起草回复（或议题描述）时，除你自己的文本之外所给内容的字节数上限：条目及其对话。超过时先省略最旧的评论，并在 `truncated` 中报告截断。范围与其他字节上限相同。 |
| `ai.limits.hosting_reply_file_bytes` | `8192` | 起草回复时给出的单个仓库文件的字节数上限。AI 读取仓库时使用。范围相同。 |
| `ai.limits.hosting_reply_map_bytes` | `6144` | 起草回复时给出的仓库地图的字节数上限。AI 读取仓库时使用。范围相同。 |
| `ai.limits.hosting_reply_hits_per_term` | `20` | 起草回复时每个搜索词保留的搜索结果数上限。AI 读取仓库时使用。限制在 1 到 200 之间。 |
| `ai.limits.hosting_reply_terms` | `8` | 起草回复时查找的搜索词数量上限。AI 读取仓库时使用。限制在 1 到 50 之间。 |
| `ai.limits.<limit>_enabled` | `true` | 同名限制是否生效，上面每个限制各有一个键（`conflict_bytes_enabled`、`diff_bytes_enabled`、...、`hosting_reply_terms_enabled`）：即 设置 > AI > 限制 中数字前面的复选框。`false` 表示该输入没有限制：不经询问完整发送，也不会报告任何截断（CLI 和 MCP 也一样）。数字仍保留在文件中，因此改回 `true` 即恢复同样的限制。缺省时为 `true`。 |
| `ai.hosting_reply.base_prompt` | `""` | 两个写作操作（`hosting_reply`、`issue_body`）的基础提示词。留空则使用内置提示词；此处的文本会取代它，各级指令仍会附在其后。在设置 > AI > 托管平台上的回复 中编辑。 |
| `ai.hosting_reply.read_repository` | `false` | “允许 AI 读取仓库”是否默认处于勾选状态。默认关闭：只有在你为那次使用勾选时才会读取仓库。之后本地代理或 API 配置按 [AI 一章](ai.md#仓库访问) 所述读取。 |
| `ai.hosting_reply.reuse_agent_session` | `true` | 在其运行框架支持时，于两次回复之间保留本地代理的会话。在 AI 获准读取仓库后生效。 |
| `ai.hosting_reply.context_ttl_minutes` | `30` | 为回复构建的仓库上下文复用多久。限制在 1 到 1440 之间。在 AI 获准读取仓库后生效。 |
| `ai.sent_preview.<action>` | `true` | 每个操作一个键（`commit_message`、`explain_changes`、`stash_message`、`pull_request_description`、`commit_composer`、`conflict_resolve`、`code_review`、`split_commit`、`rewrite_script`、`rewrite_rules`、`worktree_name`、`hosting_reply`、`issue_body`、`sequence_draft`）：在请求发出之前显示“发送的内容”。对话框中的“不再为……显示”会写入 `false`；设置 > AI > *发送前显示所发内容…* 会把它们重新打开。`rewrite_script` 和 `rewrite_rules` 会被接受，但没有效果：历史重写对话框总是显示它们自己的窗格。`worktree_name` 会被接受，但同样没有效果：它只发送你在“创建 worktree”对话框中输入的内容和本地分支名称。 |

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
| `log.git_timings` | `false` | “在活动日志中显示 git 耗时”：窗口的每一次 git 调用都会被列出，连同执行它的后端（`git2`：libgit2，libgit2 不做的部分由其背后的系统 git 完成；`system`：系统 git；`wsl`：WSL 中的 git）、每个 git 进程及运行它的 git（`system git` 或 `wsl`）、其参数和耗时、进程内耗时、它所属的操作以及往返时间。每次调用是应用程序日志中的一行（活动日志的“应用程序”标签页）；“Git 操作”标签页为每个操作记一条（它的调用），并为操作后的每次刷新记一条（从操作应答到重绘的时间，拆分为等待、读取和绘制，然后是每次读取）。一个进程的耗时计到下一个进程开始为止，因此包括读取其输出的时间。立即生效。 |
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
| `installation.settings.<id>` | 无 | 每个安装一张表：`path`（它的文件夹，移动后会刷新）、`kind`（`dev`、`install`、`cargo`、`portable`、`pinned`）、`channel`（仅供参考）、`name`（启动器名称，`GitPoulpi (<label>)`，首次运行时固定）、`desktop_name`（桌面程序的启动器名称；为空：`GitPoulpi Desktop`，另一个安装已使用该名称时编号为 `GitPoulpi Desktop 2`，由计算得出，从不保存）、`name_with_version`（关闭：在名称中加入 `<major>.<minor>`，桌面程序则为 `GitPoulpi Desktop 1.5`）、`logo_color`（终端界面的章鱼颜色）、`desktop_logo_color`（桌面程序的章鱼颜色，在其“关于”窗口或设置中选择；留空：在终端颜色第一次改变之前沿用 `logo_color`，之后保留自己的颜色：一个程序里的选择永远不会重新着色另一个）、`command_alias`、`command_alias_add`、`folder_menu_submenu`（为空：文件夹菜单项位于根菜单）、`env`（为空：使用它自己的 id；名称相同的安装共享守护进程、会话和撤销历史）、`mcp_bind`（为空：使用 `mcp.bind`）。空值对主安装回退到 `ui.*`，否则回退到该类型的默认值（开发版检出使用 `sun`）。 |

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
