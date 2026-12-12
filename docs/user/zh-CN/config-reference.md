[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · **简体中文**

# 配置参考

哪个配置文件存放什么、文件在哪里，以及值如何确定。每个键、它的默认值和作用都在其所属文件的页面中：[`config.toml`](config-toml.md)、[`tui.toml`](tui-toml.md) 和 [`desktop.toml`](desktop-toml.md)。你很少需要手动编辑文件：[设置界面](settings.md)（`Ctrl+,`）会在你更改时写入它们，`gitpoulpi config set` 也会。

## 两个文件：`config.toml` 和 `tui.toml`

设置保存在同一个文件夹中的两个文件里。

| 文件 | 内容 |
|---|---|
| `config.toml` | 使用 GitPoulpi 的每种方式共有的一切：仓库、账户与集成、git 行为、AI、MCP、更新、安装、外部工具，以及[`config.toml` 中的 `[ui]`](config-toml.md#configtoml-中的-ui)下列出的少数几个 `[ui]` 键。 |
| `tui.toml` | 终端界面的界面设置：`[ui]` 的大部分（主题、布局、列、diff 与图像显示、语言、鼠标与终端选项等）、整个 `[keybindings]` 表和 `merge.side_by_side_min_width`。它们列在 [`tui.toml` 中的 `[ui]`](tui-toml.md#tuitoml-中的-ui)、[`[keybindings]`](tui-toml.md#keybindings) 和 [`[merge]`](tui-toml.md#merge) 下。 |

[GitPoulpi Desktop](desktop.md) 在同一文件夹中有第三个文件 [`desktop.toml`](desktop-toml.md)：它是每个界面自有的 `[ui]` 键和 `[keybindings]` 的自己的副本，另有几个它独有的键（窗口大小、缩放、菜单栏）。它从不读取或写入 `tui.toml`。参见[设置：一个共享文件，每个界面一个文件](desktop.md#设置一个共享文件每个界面一个文件)。

- **`tui.toml` 如何出现。** GitPoulpi 会自己创建它，内容是 `config.toml` 中已有界面设置的副本：在终端界面启动且 `config.toml` 存在时，或在第一次更改界面设置时。`config.toml` 不会因此被修改。
- **一旦它存在，它就是它所拥有的键的唯一来源。** 它没有提到的键取默认值，而不是旧的 `config.toml` 可能仍带有的值。要重置这样的键，请把它从 `tui.toml` 中删除。
- **较旧的 GitPoulpi** 与此版本并存时，会继续读取它自己完整的 `config.toml`。之后在较旧版本中更改的设置不会被较新的版本采用，反过来也一样。
- **某个键在哪个文件中。** `gitpoulpi config get <key>` 会在 JSON 字段 `file` 中打印该文件（使用 `--json`），`gitpoulpi config set <key> <value>` 会写入它，`gitpoulpi config path` 会打印 `path`（`config.toml`）和 `tui_file`（`tui.toml`）。无论键在哪个文件中，`gitpoulpi config get`、`set` 和 `GITPOULPI_UI_*` 变量都使用相同的键名（`ui.theme`）；变量仍然优先于两个文件。
- **安装。** 主安装以外的安装，其外观保存在 `config.toml` 中它自己的 `[installation.settings.<id>]` 条目里（见 [`[installation]`](config-toml.md#installation这台电脑上每个-gitpoulpi-一条记录)）。

## 文件位置，以及取值如何确定

| | |
|---|---|
| 文件 | `%APPDATA%\GitPoulpi\config.toml`（Windows）、`~/.config/gitpoulpi/config.toml`（Linux）、`~/Library/Application Support/GitPoulpi/config.toml`（macOS），以及它旁边的 `tui.toml` 和 `desktop.toml`。`gitpoulpi config path` 会打印它们。 |
| 另一个文件夹 | `GITPOULPI_CONFIG_DIR=<dir>` 会移动整个配置文件夹（这些文件、`sessions/`、守护进程的端口文件）：用于便携安装、测试，或让代理远离你自己的设置。 |
| 优先级 | 内置默认值，然后是 `config.toml`（它所拥有的键则是 `tui.toml`），然后是 `GITPOULPI_*` 变量，然后是命令行标志。优先级最高者生效。错误的值（文件中拼错的选项、错误的变量）会报错，绝不会被悄悄忽略。 |
| 变量 | 将键名转为大写并把点号换成下划线：`general.auto_prune` 对应 `GITPOULPI_GENERAL_AUTO_PRUNE`。仅适用于 GitPoulpi 实际读取的键（不包括 [`config.toml`](config-toml.md) 和 [`tui.toml`](tui-toml.md) 页面上标注为*未使用*的键，也不包括 `ui.log_columns_hidden` 之类的列表）。 |
| 标志 | `--backend git2\|system` 会设置该命令所启动的守护进程的主 Git 后端（`git_backend.main`），不论文件中写的是什么。 |
| 令牌和密钥 | 绝不在此文件中。托管平台令牌和 AI API 密钥会交给你系统的凭据助手（Git Credential Manager、libsecret / `pass`、钥匙串）；文件中只保存一个引用（`token_ref`）。没有凭据助手时，保存令牌会失败并给出提示，令牌仅在本次会话中有效。 |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set` 会让文件保持精简（只保留有人设置过的键），并保留它未被要求处理的键，但会丢弃注释。它拒绝列表和整张表，`keybindings.*` 除外（多个组合键用空格分隔；留空表示解除绑定）。请在设置中或手动编辑 `[[profiles]]`、`[[integrations]]` 和 `[[ai.profiles]]`。

## 按仓库的设置：`.gitpoulpi/repo-state.toml`

保存在仓库内部；该文件夹会忽略自身（一个内容为 `*` 的 `.gitignore`），所以它不会显示为更改。由 TUI 和 CLI 写入；你很少需要编辑它。

| 键 | 它是什么 | 设置方式 |
|---|---|---|
| `[preferences] encoding` | 在此仓库中覆盖 `git.default_encoding` | 设置 > Git 与编码 |
| `[preferences] lfs_enabled` | 在此仓库中覆盖 `git.lfs_enabled` | 设置 > Git 与编码 |
| `[preferences.git_backend]` | `main` 和 `[preferences.git_backend.operations]`：此仓库自己的 Git 后端选择，结构同 [`[git_backend]`](config-toml.md#git_backend由哪种实现完成-git-的工作)；优先于全局选择 | 设置 > Git 与编码（**Git 后端**，即主后端） |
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
