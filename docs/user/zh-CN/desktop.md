[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · **简体中文**

# GitPoulpi Desktop

GitPoulpi Desktop 是运行在自己原生窗口中的 GitPoulpi。它不是一个独立的产品：它与终端界面拥有相同的功能、相同的名称、相同的命令面板和相同的快捷键，并与同一个会话后台进程通信，因此在桌面窗口、终端界面、CLI 或 AI 代理（MCP）中做出的修改会立即出现在其他界面中。

本文档的其余部分同样适用于桌面窗口。本页只列出它特有的内容：如何获取它、它的设置保存在哪里、它增加了哪些桌面惯例，以及它没有的少数终端功能。在某个手势或界面确实不同的地方，其他页面会附上一条简短的 **桌面版** 说明，并链接到这里。

## 它在终端界面之上增加了什么

![打开仓库的桌面窗口：引用侧栏、commit 图，以及带 commit 表单的工作区改动](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/zh-CN/desktop-main.png)

窗口保留了终端界面的布局（标签页、工具栏、引用侧栏、Log、右侧窗格、状态栏）和每一条命令，并增加了桌面应用的惯例：

- **菜单栏**：文件、编辑、视图、仓库、分支、Git、托管、工具和帮助。每个菜单项都是一条命令面板中的命令，快捷键显示在右侧；同一组的命令放在旁边展开的子菜单中。当前无法运行的菜单项会变暗，鼠标指针停在上面时会显示原因。菜单栏默认隐藏，按 `Alt` 或 `F10` 时才显示；`Alt` + 带下划线的字母可直接打开对应菜单。**设置 > 外观 > 菜单栏** 可让它始终可见，或从不显示。快捷键列只显示按键组合：只能在一个地方使用的命令（管理标签页的按键、双击）在这一列不显示任何内容，鼠标指针停在上面时会显示在哪里使用。
- **缩放**：`Ctrl+Plus`、`Ctrl+Minus` 和 `Ctrl+0`（小键盘上的同名键也可以）缩放整个窗口的文字；视图菜单和命令面板中有相同的条目。**设置 > 外观 > 缩放（%）** 可在 50 到 300 之间设置它。
- **鼠标随处可用**，并使用系统的指针形状：控件上显示手形，凡是拖动可以选择文字的地方显示 I 形光标，分隔条和列边框上显示调整大小的形状。这一切都不依赖终端的支持。
- **拖放**：把引用拖到引用上，在 Unstaged 和 Staged 列表之间拖动文件，拖动 rebase 计划和设置中各列表的行，在看板的列之间拖动卡片。拖动的对象会以自身的半透明副本跟随指针：同样的引用标签、行、标签页或列标题。
- **可移动、可调整大小的对话框**：拖动对话框的标题栏即可移动它，较大的对话框可以拖动四条边和四个角中的任意一处来调整大小，双击标题栏可让对话框回到它自己的大小和位置。键盘操作与终端界面相同（`Ctrl+N` 然后 `m`）。参见[移动对话框和调整对话框大小](mouse-and-gestures.md#移动对话框和调整对话框大小)。
- **用鼠标选择文字**：可在 diff、commit 详情中的 commit 消息以及编辑器中选择，用 `Ctrl+C`（在 diff 中也可用 `y`）复制到系统剪贴板。
- **标题栏中的窗口按钮**：最小化、最大化和关闭，以及紧挨在全局搜索左侧的 **命令面板** 按钮，用来打开命令面板（`Ctrl+P`）；标签页行保留 `…` 标签页列表，但没有 `⌘` 按钮。
- **自带字体**：界面字体和等宽字体内置在程序中，因此图标不需要 Nerd Font 或 emoji 字体。窗口的五个部分（界面、Log、侧栏、详情、代码）可以各自使用自己的字体族、字号和字重。
- **由窗口绘制的图片**：commit 图、作者头像和图像视图都不需要任何终端图形协议。

![按 F10 显示的菜单栏，打开了“Git”菜单：每一项都带有快捷键，当前无法运行的项显示为灰色](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/zh-CN/desktop-menu-bar.png)

同样的键盘优先设计保持不变：`?` 列出所有按键，`Ctrl+P` 查找任意命令，`Ctrl+,` 打开设置。

![按“stage”筛选的命令面板](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/zh-CN/desktop-palette.png)

## 获取方式

每个发布版本都会在终端产品旁边提供同一版本的 GitPoulpi Desktop：每个系统一个发布压缩包（Windows x86_64、Linux x86_64、Apple silicon 和 Intel 上的 macOS），一个 Windows 安装程序和一个 MSI，适用于 Linux 和 macOS 的 `install.sh --product desktop`，以及 Chocolatey、Scoop、apt 和 Homebrew（cask）上的软件包 `gitpoulpi-desktop`、winget 上的 `GitPoulpi.GitPoulpiDesktop` 和 AUR 上的 `gitpoulpi-desktop-bin`。表格和步骤见[安装](installation.md#gitpoulpi-desktop)。每种方式都会把窗口连同它自己的一份 `gitpoulpi` 程序安装在终端版安装旁边（绝不覆盖它），并像终端产品一样通过自己的通道更新（见[更新](updates.md)）。

你需要终端界面所需的一切（2.34 或更新版本的系统 `git`，见[你需要什么](installation.md#你需要什么)），但不需要终端和 Nerd Font。

### 从 crates.io 安装

有较新的稳定版 Rust 工具链时运行：

```
cargo install --locked gitpoulpi-desktop
```

这会把 `gitpoulpi-desktop` 程序编译到 Cargo 的 `bin` 文件夹中。它旁边不需要别的东西：窗口会自己启动后台进程。其设置中的终端界面启动器会在同一文件夹中查找 `gitpoulpi`；`cargo install --locked gitpoulpi-cli` 会把它放到那里。在 Linux 上，构建需要 xcb 和 xkbcommon 的开发文件（Debian 和 Ubuntu：`libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev`）。要更新，再次运行同一命令；有新版本发布时，更新面板会显示这条命令。

### 从源码构建

你还需要一个较新的稳定版 Rust 工具链。然后在仓库的克隆中运行：

```
cd desktop
cargo build --release
```

程序是 `desktop/target/release/gitpoulpi-desktop`（在 Windows 上为 `.exe`）。在克隆的根目录中，`./build-desktop.sh`（Windows：`build-desktop`）做同样的事并打印程序大小；`build-desktop-opti` 和 `build-desktop-custom` 分别生成优化构建和自定义构建（见[自定义构建](custom-builds.md#桌面窗口)）。第一次构建会编译用户界面工具包，需要几分钟。桌面代码在 `desktop/` 中有自己的 Cargo 工作区，因此不属于根目录的构建。从源码构建的程序不会自动更新（见[更新](updates.md)）。

## 首次启动

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO`（或终端界面的写法 `--repo PATH`）是一个仓库或仓库内的某个文件夹；不提供时使用当前文件夹。打开哪个标签页遵循与终端界面相同的规则（[设置 > 常规](settings.md#常规)中的**启动时的标签页**设置）。
- 单一窗口：桌面版已有窗口打开时再次启动它（从终端、命令别名或快捷方式），会把该文件夹作为那个窗口的标签页打开（文件夹已打开时则显示该标签页），把窗口带到前台，然后这次启动随即结束。从快捷方式启动，或从不属于任何仓库的文件夹启动时，只把窗口带到前台。**复用已打开的窗口**（设置 > 启动器，[`ui.reuse_window`](desktop-toml.md#desktoptoml-中的-ui)，默认开启）可关闭这一行为：之后每次启动都打开自己的窗口。
- `-a`、`--add [PATH]` 即使**复用已打开的窗口**已关闭，也会把 PATH（默认是当前文件夹）作为已打开窗口的标签页打开；没有打开的窗口时，则以该文件夹启动一个新窗口。`--no-raise` 让窗口留在原处，`--new-window` 仅这一次打开单独的窗口。
- `-s`、`--session NAME` 加入另一个具名会话，与 CLI 的 `--session` 相同（见 [CLI 参考](cli-reference.md)）；与上面的选项一起使用时，只使用该会话的窗口。
- `--theme`、`--lane-theme` 和 `--lang` 仅在本次运行中覆盖主题、图的配色和语言。`-h` 列出选项，`-V` 显示版本；未知选项会被拒绝，并列出可用选项。
- `--shortcut install|remove [launcher|desktop|startmenu]` 创建或移除窗口的快捷方式，效果与**设置 > 启动器**完全相同，并且不打开窗口就结束。安装程序会使用它；`launcher`（默认）指应用程序菜单、开始菜单或“应用程序”文件夹。
- 在 macOS 上，从 Finder 或程序坞打开 `GitPoulpi Desktop.app` 应用包，算作从快捷方式启动（`--launcher`）。

在 Windows 上窗口会来到前台。在 Linux 上它会请求桌面环境把它带到前台；视桌面环境而定，它会来到前台，或只被标记为需要关注。只会使用桌面版的窗口：已打开的终端界面永远不会接收该标签页。

桌面窗口不需要任何其他 GitPoulpi 程序：没有正在运行的会话后台进程时，它会自己启动一个。桌面版和终端界面是两个独立的程序，各有自己的后台进程，因此即使二者来自同一安装或同一份源码检出，也不会互相发现、互相带到前台或互相停止。从桌面窗口启动的 `gitpoulpi` CLI 或 AI 代理（它打开的终端或代理）会加入桌面版的会话，因此代理所做的操作会显示在窗口中；在别处启动的则使用终端界面的会话。

## 启动器条目

**设置 > 启动器** 的用法与终端界面相同（见[设置](settings.md#启动器)），只有一点不同：从桌面窗口创建的快捷方式会启动桌面窗口。**启动器：创建快捷方式** 和 **启动器：创建桌面快捷方式** 会写入桌面程序自己的条目，名为 `GitPoulpi Desktop`（从源码克隆构建的程序为 `GitPoulpi Desktop (dev)`；其他安装已占用该名称时在后面加一个编号；**设置 > 启动器** 中的 **启动器名称** 行可为它改名），位置是应用启动器或开始菜单以及桌面。该条目直接运行 `gitpoulpi-desktop --launcher`，不经过终端，因此**从启动器启动时的标签页**对它生效。它的文件有自己的名称，因此终端界面的快捷方式永远不会被改动。在 Linux 上，该条目带有窗口的类名（`gitpoulpi-desktop`），因此程序坞会把窗口归到它下面。与终端界面的条目一样，它会在每次启动时自动跟上被移动的程序或章鱼的新颜色。桌面程序有自己的章鱼颜色：它的设置中的 **章鱼颜色** 行和它的关于窗口会设置这个颜色（`desktop_logo_color`），终端界面的颜色和桌面的颜色永远不会互相改变。

命令别名、PATH 条目和文件管理器中的**在 GitPoulpi 中打开**菜单属于安装本身，它们启动的是终端界面，与在终端界面的设置中创建时一样。

## 设置：一个共享文件，每个界面一个文件

桌面窗口打开与终端界面相同的设置界面（相同的页面、名称、搜索和命令面板条目），并写入同一配置文件夹中的三个文件：

| 文件 | 内容 | 写入者 |
|---|---|---|
| `config.toml` | 所有共有内容：仓库、账户与集成、git 行为、AI、MCP、更新、安装、外部工具。 | 两个界面以及 CLI。 |
| `tui.toml` | 终端界面的界面设置及其 `[keybindings]`。 | 仅终端界面。 |
| [`desktop.toml`](desktop-toml.md) | 桌面窗口的界面设置及其 `[keybindings]`。 | 仅桌面窗口。 |

因此，界面设置（语言、主题、图的颜色、布局、列、diff 和图像的显示、日期、键位绑定……）**每个界面各有一个值**：在桌面窗口中更改主题不会改变终端界面的主题，反之亦然。每个键的归属由 `crates/gitpoulpi-config/src/split.rs` 中的 `KEY_HOME` 决定。

- **首次启动使用内置默认值。** `desktop.toml` 不会从 `tui.toml` 复制：没有这个文件时，窗口以**自动**语言和**系统**主题启动（`crates/gitpoulpi-config/src/schema/desktop_ui.rs` 中的 `DesktopUiConfig::default()`，它的每个共有默认值都取自 `crates/gitpoulpi-config/src/schema/ui.rs` 中的 `UiConfig::default()`）。有一个默认值与终端界面不同：**作者头像**（[`ui.avatars`](desktop-toml.md#desktoptoml-中的-ui)）为 **graph**（终端界面中为关闭）。文件中的显式值优先。
- **Terminal (16 colors) 只留在终端界面。** 这个主题（`terminal`）只使用终端自身的 16 种颜色，在窗口中无法看清，因此桌面窗口不列出它，`gitpoulpi config set desktop.ui.theme terminal` 也会拒绝它。仍然指定它的 `desktop.toml` 或 `--theme` 会得到默认的**系统**主题；文件保持原样。
- **在别处做的修改会在一秒内生效**：文本编辑器、CLI 或另一个窗口。
- **在 CLI 中**，桌面键写作 `desktop.ui.<键>`：`gitpoulpi config set desktop.ui.theme nord` 写入 `desktop.toml`，`gitpoulpi config path` 以 `desktop_file` 显示其路径。变量 `GITPOULPI_DESKTOP_UI_<KEY>` 可在一次运行中覆盖某个键，与终端界面的 `GITPOULPI_UI_<KEY>` 相同。
- **键位绑定**：**设置 > 键盘与鼠标** 编辑 `desktop.toml` 的 [`[keybindings]`](desktop-toml.md#keybindings) 表，语法和规则与终端界面相同（见[键盘快捷键](keybindings.md#重新绑定)）。
- `GITPOULPI_CONFIG_DIR` 让窗口使用另一个配置文件夹，与所有 GitPoulpi 程序一样。

### 只有桌面窗口才有的设置

- **菜单栏**（设置 > 外观）：始终显示、按下 Alt 时（默认：隐藏，按 `Alt` 或 `F10` 时显示）或从不（命令面板仍可使用所有命令）。键：[`ui.menu_bar`](desktop-toml.md#菜单栏与缩放)。
- **缩放（%）**（设置 > 外观）：整个窗口的缩放比例，从 50 到 300。键：[`ui.zoom_percent`](desktop-toml.md#菜单栏与缩放)。
- **字体**（设置 > 外观）：界面、Log、侧栏、详情和代码各部分各自的字体族、字号和字重。键：[`ui.font_<area>_*`](desktop-toml.md#字体)。
- **中文、日文和韩文文本**：在这三种语言中，窗口用同一款符合该地区字形的字体绘制文字及其标点，即系统常用字体中第一款已安装的（例如中文用 Microsoft YaHei、PingFang SC 或 Noto Sans CJK SC）。你在**字体**下选择的字体始终优先。对于每种语言，GitPoulpi 还提供一款确定能良好显示该语言的字体：来自 `raw.githubusercontent.com` 的 Noto Sans SC（8 MB）、Noto Sans JP（5 MB）或 Noto Sans KR（5 MB）（Noto CJK 项目，SIL Open Font License）。它是可选的。按钮位于**设置 > 常规**的**语言**下方，仅当界面使用这三种语言之一（手动选择或跟随系统）时显示；那里还会显示当前使用的字体，不点击就不会下载任何内容。下载后，它优先于系统字体。只有 GitPoulpi 使用它，不会安装到系统。在 Windows 和 macOS 上，它还会绘制界面中的拉丁字母，代码则继续使用系统字体。命令面板的 `字体：` 各行也可以下载或移除它。文件在使用前会经过校验，并与许可证一起保存在 `~/.local/share/gitpoulpi/fonts`（Linux）、`%APPDATA%\GitPoulpi\data\fonts`（Windows）或 `~/Library/Application Support/GitPoulpi/fonts`（macOS）中。在没有网络的电脑上，请自行把 [Noto CJK 2.004 版本](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF)中的同一文件以原文件名（`NotoSansSC-Regular.otf`、`NotoSansJP-Regular.otf` 或 `NotoSansKR-Regular.otf`）放到该处，然后重新启动窗口。
- **行间距** 和 **图形圆圈大小**（设置 > 日志与图）：两行 Log 之间的空间，以及图中圆圈的大小。键：[`ui.log_row_spacing`、`ui.log_node_size`](desktop-toml.md#log-外观)。
- **merge commit 的样式**（设置 > 日志与图）：图中合并提交的画法：带环圆点（外面有一圈环的小圆点）、实心圆点（默认，用所在线路颜色填充的圆点，比小圆圈略大）或头像（与其他提交一样显示作者图片，仅当**作者头像**设为 graph 或 图和作者 时生效；否则为实心圆点）。其他提交不受此设置影响：是否显示作者图片只由**作者头像**决定。键：[`ui.log_node_style`](desktop-toml.md#log-外观)。
- **commit 的样式**（设置 > 日志与图）：图中没有头像的提交的画法，即**作者头像**既未设为 graph 也未设为 图和作者 时，除合并提交以外的所有提交：圆环（默认，空心的小圆环）、实心圆点（用所在线路颜色填充的小圆点，与圆环一样宽）或带环圆点（外面有一圈环的小圆点）。**作者头像**设为 graph 或 图和作者 时，提交改为显示作者图片；合并提交遵循**merge commit 的样式**。键：[`ui.log_commit_style`](desktop-toml.md#log-外观).

![桌面窗口中的“设置 > 外观”，带有“菜单栏”和“缩放（%）”两行](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/zh-CN/desktop-settings.png)

窗口还会在 `desktop.toml` 的 `[ui]` 中记住你通过拖动设置的内容：[窗口的大小和位置、是否最大化，以及引用侧栏和右侧窗格是否显示、宽度多少](desktop-toml.md#窗口与窗格)，[Log 的列宽以及 diff 旁的 commit 列](desktop-toml.md#log-列与-commit-列)。Log 的列宽也可以[按仓库](desktop-toml.md#repospath)分别保存。文件中超出范围的值会被拉回到范围内。每个键、其默认值和范围：[`desktop.toml` 参考](desktop-toml.md)。

### 桌面窗口不显示的设置

这些设置只因终端本身的特性而存在，因此桌面版的设置会把它们略去（`crates/gitpoulpi-app/src/settings/rows.rs` 中的 `offered_to()`，依据 `crates/gitpoulpi-app/src/surface.rs` 中的 `TERMINAL_ONLY_SETTINGS` 以及 `KEY_HOME` 中仅属于 `tui.toml` 的键）。[设置](settings.md)把其中每一项都标注为 *（仅终端界面）*。

| 页面 | 设置 |
|---|---|
| 启动器 | 快捷方式使用的终端，双击时在该终端中重新打开 |
| 代理与 MCP | 为代理打开窗口，启动命令（自定义） |
| 外观 | 文本光标，色深 |
| 日志与图 | 图渲染器，图像协议，列宽调整 |
| Diff 与编辑器 | Blame 注释宽度，merge 编辑器：并排显示起始宽度（列） |
| 打开方式 | 跟随活动标签页的文件夹 |
| 图像 | 无图像协议时 |
| 键盘与鼠标 | Kitty 键盘协议，启用鼠标，鼠标滚轮行数 |

**列宽调整**只决定如何抓取列边界。桌面窗口同样可以拖动调整 Log、Radar 和 commit 列中各列的宽度，并且始终使用**线条**抓取方式。

由于**键盘与鼠标**页面中**常规**标签页的每一行都是终端设置，桌面窗口不会列出这个标签页：页面直接打开到**键位绑定**。没有任何行的设置标签页同样不会列出。

## 留在终端界面中的功能

有几条命令只在终端中才有意义，因此桌面窗口及其菜单和命令面板中都没有它们：

- **横向滚动窗格**（在引用侧栏、commit 详情、已更改文件和工作区更改中按 `Alt+Left` / `Alt+Right`，以及**视图：将窗格向左/向右滚动**）：桌面窗格会用省略号缩短长名称，并改为通过拖动分隔条来调整大小。
- **标签页：退出并 cd 到此处** 和 **跟随活动标签页的文件夹**：它们在 GitPoulpi 退出时让你的 shell 停留在仓库的文件夹中，而桌面窗口外面没有 shell。参见[跟随活动标签页的文件夹](following-the-tab-folder.md)。
- 上面列出的终端设置（色深、键盘协议、鼠标事件上报、图像协议和图片的文字替代、文本光标形状、启动器打开的终端）。

其余一切，从 stage 单独的行到历史重写工作台、merge 编辑器、评审、Radar 和 AI 帮助，两者都有。

改为建议操作的拒绝（见 [用建议的操作代替拒绝](log-and-history.md#用建议的操作代替拒绝)）会像终端界面一样，在 **Push** 按钮处打开菜单。*在此创建分支...* 和 *选择其他名称...* 会在一个小对话框中询问名称。

![一个未 stage 文件的 diff，带有“stage Hunk”和“丢弃 Hunk”按钮](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/zh-CN/desktop-diff.png)

## 不同的手势

[鼠标与手势](mouse-and-gestures.md)中的鼠标规则依然适用，但有以下不同：

- **设置中的下拉列表单击即可选择**：点击某个条目会选中它并关闭列表，带搜索框的下拉列表也是如此。
- **指针总会改变形状**：不需要终端的支持（终端界面的指针形状取决于终端，见[鼠标指针形状](mouse-and-gestures.md#鼠标指针形状)）。
- **复制直接进入系统剪贴板**；终端剪贴板序列（OSC 52）及其通过 SSH 时的限制在这里不适用。
- **长名称会被缩短，而不是滚动**：在终端界面横向滚动窗格的地方，拖动窗格的分隔条即可看到更多内容。
- **输入经过系统的文本输入**，因此死键和输入法组字在编辑器中都能正常工作。
- **`Alt` 和 `F10`** 在菜单栏隐藏时显示它。轻按一下 `Alt` 会把键盘焦点交给菜单栏：用方向键移动，`Down` 或 `Enter` 打开菜单，`Esc` 或点击别处会再次隐藏它。菜单栏设为“从不”时，它们不起作用。

## 开发者

桌面窗口如何构建、运行和测试，见 [`desktop/README.md`](../../../desktop/README.md)；设计决策见 [ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md)。
