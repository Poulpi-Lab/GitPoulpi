[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · **日本語** · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# `tui.toml` リファレンス

`tui.toml` のすべてのキーについて、既定値と働きを説明します。ターミナル UI のインターフェース設定です。ファイルの場所、ファイルが作られる仕組み、値の決まり方は[設定リファレンス](config-reference.md)を参照してください。共通の設定は [`config.toml`](config-toml.md) にあります。

表中の **再起動が必要** は、値が起動時に読み込まれることを意味します。それ以外はすぐに反映されます（または次の更新、fetch、設定を閉じたときに反映されます）。

## `tui.toml` の `[ui]`

**ログとグラフ**

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto`（ターミナルが描画できる場合は画像、そうでなければ文字）、`image`、`text`。**再起動が必要。** |
| `ui.image_protocol` | `"auto"` | 画像（グラフ、アバター）をターミナルへ送る方法：`auto`、`kitty`、`iterm2`、`sixel`、`none`。`auto` は、kitty、Ghostty、iTerm2 3.7.7 以降、および `kitty_graphics = true` の herdr では Kitty プロトコル、WezTerm と Rio（透明を合成）、古い iTerm2 と mintty（不透明な背景）では iTerm2 プロトコル、Windows Terminal、foot、Tabby、Konsole、mlterm、背後のターミナルが sixel に対応している tmux、および起動時の応答が sixel を示すすべてのターミナル（`-ti vt340` で起動した xterm、画像をオンにした VS Code のターミナル）では sixel（グラフ列とアバター）、zellij、screen と未知のターミナルでは文字になります。tmux で kitty の画像を使うには、ここを `kitty` にして `allow-passthrough on` も必要です（[マルチプレクサ](multiplexers.md)）。ターミナルの疑似コンソールが画像を落としたり位置をずらしたりする環境（Windows 上の WezTerm 20240203、Rio、mintty）では `ui.graph_renderer = "text"` を使ってください（[ターミナルの選び方](terminals.md#windows)）。**再起動が必要。** |
| `ui.theme` | `"system"` | 配色テーマです。組み込みのスラッグ（`gitpoulpi theme list` で一覧表示）、`<config>/themes/` 内のファイルのスラッグ、または `system`（起動時に検出したターミナルの明るい／暗い背景に従います。古い値 `default` も同じ意味です）。`config set` は未知の名前を拒否します。[テーマ](themes.md)を参照してください。 |
| `ui.graph_color_theme` | `"theme"` | レーンのパレット：`theme`（テーマに従う）または任意のレーンパレット名：`gitpoulpi`、`light`、`material`、`serie`、および他のテーマのパレット。 |
| `ui.graph_lane_background` | `"off"` | `off` または `row_tint`（グラフの背後にレーン色の淡い帯と、その端のバーを描きます）。**アプリ: グラフの行の色付けを切り替え**（`Ctrl+N Shift+Y`）で切り替わり、**アプリ: グラフのカラーテーマを変更...**（`Ctrl+N Shift+T`）で `ui.graph_color_theme` を選べます。 |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`、`medium`、`subtle`（`row_tint` のときのみ）。 |
| `ui.toolbar_position` | `"bottom"` | `top`、`bottom`、`left`、`right`。`left` と `right` は縦の列として描画し、80 列未満のウィンドウでは `bottom` に戻ります。 |
| `ui.dialog_geometry` | `"session"` | `session`、`saved`、`never`：移動またはサイズ変更したダイアログ（タイトルバーか枠をドラッグ、または `Ctrl+N m`）がその位置を保つかどうか。すべてのダイアログに共通の設定で（各ダイアログがそれぞれの位置とサイズを保ちます）、GitPoulpi を閉じるまで（既定）、次回の起動まで保存（すべてのダイアログがデータフォルダーの 1 つの `dialog_geometry.txt` に入ります）、または保持しない（どのダイアログも既定の位置とサイズで開く）。 |
| `ui.toolbar_align` | `"start"` | `start`、`center`、`end`：ツールバー上でのボタンの位置（行では左・中央・右、列では上・中央・下）。 |
| `ui.toolbar_pr_pinned` | `true` | プルリクエストのボタンをツールバーの末端に固定します。`false` にすると他のボタンと一緒に並びます。 |
| `ui.statusbar_position` | `"bottom"` | `top`（リポジトリのタブの上）または `bottom`。 |
| `ui.tabs_position` | `"top"` | `top`、`bottom`（ウィンドウの最終行、ステータスバーの下）、`left`（左端の列。80 列未満では上に残ります）。 |
| `ui.graph_show_stashes` | `true` | ログに stash ごとの行を表示します。 |
| `ui.ref_connector` | `true` | 参照のピルからその commit へ細い線を引きます。 |
| `ui.column_resize` | `"line"` | Log、Radar、diff・ファイル・Blame の各ビューの commit 列で、列の境界をどうつかむか。`line`：各境界は 1 セル幅の隙間で、ヘッダーに小さな目印があります。ポインターが境界にある間（ヘッダー上でも表のどこでも）、アクセント色の細い線が全高にわたって描かれ、その線に沿ってどこからでもドラッグしてサイズを変えられます。`header`：隙間も目印もなく、境界の次のヘッダーセルの最初の文字が光り、そこからドラッグしてサイズを変えます（ヘッダーのみ）。キーボードのサイズ変更キーとパレットの項目は、どちらのモードでも同じです。 |
| `ui.ref_tree` | `true` | Refs サイドバーで、`/` を含むブランチ名とタグ名をフォルダーにまとめます（`y` で切り替え）。 |
| `ui.tree_folders_first` | `true` | ファイルペイン（変更、詳細、比較）のツリー表示で、フォルダー内のサブフォルダーをファイルより先に並べます。`false` ならパス順のままです。フラット表示は変わりません（設定 > ログとグラフ）。 |
| `ui.graph_ghost_ref` | `true` | Log の Ref 列は、自分の ref を持たないホバー中の commit に、列に余裕があれば、所属ブランチ（なければリモートブランチ）の名前を淡いピルで表示します。tag は仮表示されません。削除されたブランチは、それを merge した merge commit の件名から推定され、取り消し線付きで描かれます。ピルにホバーすると種類が表示されます。 |
| `ui.reveal_on_ref_click` | `true` | Refs ペインで参照（ブランチ、tag、リモートブランチ、stash）を 1 回クリックすると、ログがその commit までスクロールして行が点滅します。commit の選択は動きません。 |
| `ui.log_wip_counts_in_message` | `true` | 変更列が非表示のとき、WIP のメッセージに WIP の変更数を表示します。 |
| `ui.log_columns_layout` | `"fit"` | ログの列の並べ方。`fit`：表示中のすべての列がペインにぴったり収まり、`message` だけが伸縮します。ペインが狭いときは列ごと省かれます。`scroll`：`message` を含め列は幅を保ち、何も省かれず、ペインより広いときは表が横にスクロールします。 |
| `ui.log_column_widths_scroll` | 空 | 旧設定：ログの列幅はリポジトリごとになり、その `repo-state.toml`（`[log_columns]`、`fit` と `scroll` のマップ、名前 -> セル数。`scroll` は `message` を持てますが、`fit` は持ちません）に保存されます。保存された幅のないリポジトリは、あれば旧設定の `ui.log_column_widths` / `ui.log_column_widths_scroll` を使い、なければ初回に開いたとき内容に合わせて調整されます。 |
| `ui.log_columns_hidden`、`ui.log_columns_order` | 空 | 表示するログの列（`ref`、`graph`、`message`、`author`、`date`、`sha`、`changes`）とその順序です。列を非表示にしたりドラッグしたりすると書き込まれ、すべてのリポジトリで共有されます。`message` は非表示にできません。`ui.log_column_widths` は旧設定です（上を参照）。 |
| `ui.commit_column_columns_visible`、`ui.commit_column_columns_order`、`ui.commit_column_columns_widths` | 空 | diff の横にある [commit 列](interface-tour.md#commit列)の欄で、ログの欄とは別に持ちます。表示する欄を名前で（`ref`、`graph`、`message`、`author`、`date`、`changes`、`sha`。空ならレーン、メッセージ、作成者、日付）、同じ名前で指定する左から右への順序（空なら今挙げた順。省いた名前はその順で後ろに続きます）、ドラッグした幅を欄ごとのセル数で（省略した欄は自動）保存します。欄を選んだり、移動したり、幅を変えたりすると書き込まれます。`message` は非表示にできません。これらのキーができる前に書かれたセッションファイルは、一度だけここに読み込まれます。 |
| `ui.sidebar_sections_hidden` | 空 | 非表示にした左ペインのセクション（`local`、`remote`、`worktrees`、`stashes`、`tags`、`pull_requests`、`issues`、`submodules`）で、ペインの右クリックメニューまたはパレットから書き込まれます。存在するセクションが少なくとも 1 つは必ず表示されます。これは既定値です。各リポジトリは独自にセクションを非表示にでき（そのリポジトリの状態ファイルに保存）、このキーは独自の選択がないリポジトリに適用されます。*すべてのリポジトリに使う*がこのキーを書き込みます。 |
| `ui.sidebar_sections_scope` | `"repository"` | 左ペインのセクションを誰の設定にするか：`repository`（各リポジトリが独自の設定を持ち、`ui.sidebar_sections_hidden` が既定値になります）または `global`（すべてのリポジトリが `ui.sidebar_sections_hidden` を使い、変更もそこに書き込まれます）。切り替えても、どちらの設定も失われません。`global` の間も、リポジトリごとの設定は状態ファイルに残ります。設定：*左ペインのセクション*。 |
| `ui.language` | `"auto"` | インターフェースの言語：`auto`（システムのロケール、なければ英語）、`en`、`fr`、`es`、`pt-BR`、`pt-PT`、`it`、`de`、`zh-CN`、`ja`、`ko`、`ru`、`uk`、`pl`、`cs`、`nl`、`sv`、`tr`。**即時反映。** `GITPOULPI_LANG` が優先されます。このビルドに含まれていない言語は英語で表示されます。**アプリ: 言語を変更...**（`Ctrl+N l`）でも、ライブプレビュー付きで設定できます。CLI と MCP の出力は英語のままです。 |
| `ui.translate_git_terms` | `false` | `false`：commit、push、pull、stash、tag... はどの言語でも英語のままです。`true`：選んだ言語の git 用語を使います（日本語ではコミット、プッシュ、スタッシュなど）。**即時反映。** |
| `ui.git_terms_english` | `false` | ja、ko、zh-CN のみ：git 用語（stage、unstage、staged、unstaged...）を音訳ではなく英語で表示します。`ui.translate_git_terms` が `true` の間は効果がありません。**即時反映。** |
| `ui.mouse_enabled` | `true` | `false` にすると、マウス（とテキスト選択）をターミナルに任せます。**再起動が必要。** |
| `ui.mouse_scroll_lines` | `3` | ホイール 1 ノッチあたりのログの行数（1〜20）。**再起動が必要。** |
| `ui.kitty_keyboard` | `"auto"` | `auto` はターミナルに kitty キーボードプロトコルを要求します（`Ctrl+,`、`Ctrl+Enter`、`Ctrl+Shift+N` が届くようになります。Unix のみ。tmux は応答しません：[マルチプレクサ](multiplexers.md#tmux)を参照）。`off` は要求しません。**再起動が必要。** |
| `ui.text_cursor` | `"terminal"` | テキスト欄のキャレットをどこに表示するか：`terminal` はターミナル自身のカーソルをそこに置きます（点滅するバーなので、ターミナルのカーソル設定と入力メソッドの候補ウィンドウが追従します。どの欄にもキーボードがないときは非表示になり、終了時にあなたのカーソル形状に戻ります）。`drawn` は GitPoulpi 独自のキャレットの字形を描画し、ターミナルのカーソルは非表示のままにします。即時反映。 |

**アバター**（既定ではオフです。オンにすると、作者のメールアドレスの SHA-256 ハッシュが Gravatar に送られ、接続済みの GitHub / GitLab アカウントにも問い合わせます）

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.avatars` | `"off"` | `graph`（画像グラフの commit の円の中）、`author`（作成者列）、`both`（両方：commit の円と作成者列）、`off`。古い `ui.show_avatars`（`true`）は、`ui.avatars` がない間は `author` として読まれます。 |
| `ui.avatar_fallback` | `"identicon"` | `identicon`（ローカルで生成）または `initials`。画像プロトコルのないターミナルでは、常にイニシャルのバッジが使われます。 |
| `ui.author_tooltip_avatar` | `false` | `true` にすると、Log の作成者セル（およびグラフ内の画像）のツールチップで、名前とメールアドレスの横に作成者のアバターを表示します。画像を描画できないターミナルでは、代わりにアバターのフォールバックを表示します。`ui.avatars` が `off` の間は効果がありません。 |

**diffとエディターの表示**

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` または `split`（diff 内の `m`）。 |
| `ui.diff_hunks_only` | `true` | `false` にすると、ファイル全体を変更箇所付きで表示します（`H`）。 |
| `ui.diff_whitespace_glyphs` | `false` | WS（`s`）：diff とファイルビューの行で、スペースを `·`、タブを `→`、行末を `¬` として淡い色で描きます。コピーすると常に実際のテキストになります。 |
| `ui.diff_ignore_whitespace` | `false` | 空白を無視（diff バーの `⋯` メニュー、`Shift+S`）：削除された行と、それが変わった追加行が、空白を除けば同じとき、1 つの変更のない行として表示し、ほかの変更のない hunk は消えます。オフでは空白だけの変更が表示されます。 |
| `ui.diff_word_wrap` | `false` | 長い diff の行を折り返します（`w`。設定 > diffとエディター）。 |
| `ui.diff_intraline` | `true` | 変更された行の変更された単語を、より濃い背景色で塗ります（パレットの `Diff: 変更された単語のハイライトを切り替え`。設定 > diffとエディター）。 |
| `ui.minimap` | `false` | diffとエディターのスクロールバーの横にミニマップを表示します（`M`）。 |
| `ui.color_depth` | `"auto"` | `auto`、`truecolor`、`256`、`16`：描画に使う色数です。`auto` は、Apple Terminal（256）、Linux コンソール（16）、`COLORTERM` のない `*-256color` ターミナル（256）を除いて truecolor です。即時反映。[テーマ](themes.md)を参照してください。 |
| `ui.input_color` | `"theme"` | テキスト入力欄の背景：`theme`（テーマ自身の色）、`gray`、`blue`、`slate`、`dark`、`custom`。 |
| `ui.input_color_custom` | `"#2a2a2a"` | `custom` の色（`#rrggbb`）。 |
| `ui.composer_files` | `"expanded"` | AI commit コンポーザーが、各提案のファイルを `expanded`（展開）または `collapsed`（折りたたみ）で開きます。 |
| `ui.blame_side` | `"right"` | Blame ビューで注釈列（アバター、作成者、経過時間、要約）を置く側：`right`（既定）または `left`。 |
| `ui.blame_width` | `46` | Blame の注釈列の幅（セル単位、24 から 90）。境界をドラッグするか、ビューで `<` / `>` を押します。新しい幅はここに保存されます。 |
| `ui.pr_terminology` | `"auto"` | `auto`（GitHub では Pull Request、GitLab では Merge Request）、`pull_request`、`merge_request`。 |
| `ui.hide_finished_pr_chip` | `true` | チェックアウト中のブランチの最新の pull request または merge request が、クローズまたはマージされたあとに、ツールバーのチップを非表示にします。代わりに薄い「+ PR」チップ（新しく作成）が表示され、ブランチに何もないときと同じ見た目になります。`false`：状態にかかわらず、常に最新のリクエストのチップを表示します。 |

diff の中で切り替えたトグルはここにすぐ保存され、その後に開くすべての diff で使われます。

**日付**：`ui.date_format`（`"YYYY-MM-DD"`。Blame / ファイル履歴の日付列）、`ui.date_time_format`（`"YYYY-MM-DD HH:mm"`。ログの日付列）、`ui.date_verbose_format`（`"D MMMM YYYY HH:mm"`。commit の詳細、Date のツールチップ、*コピー > 日付*）。トークンは `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D` `dddd` `ddd`（曜日、フル / 省略形）`HH` `mm` `ss` で、それ以外の文字はそのままコピーされます。月名と曜日名は `ui.language` に従い、日付の数字の後ろに書く月は、その言語に属格がある場合（ロシア語、ウクライナ語、ポーランド語、チェコ語）は属格になります。`D MMMM YYYY` の並びは、日本語、中国語、韓国語では年が先頭になります（`2024年3月5日`）。`ui.date_locale`（既定は `"system"`、または `"english"`）は、言語にかかわらず名前を英語のままにします。

**エージェント、ターミナル、タブのフォルダー**

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | ウィンドウがエージェントからの `ui show` / `ui propose` を受け付けるかどうかです（設定 > エージェントと MCP > *AI エージェントによる表示の操作を許可*）。オフの場合、どのエージェントも届きません。[MCP とエージェント](mcp-and-agents.md)を参照してください。 |
| `ui.launch` | `"off"` | GitPoulpi のウィンドウが開いていないときに、エージェントがウィンドウを開いてよいかどうか：`off`、プリセット（`kitty`、`foot`、`alacritty`、`wezterm`、`wezterm-tab`、`ghostty`、`gnome-terminal`、`xdg-terminal-exec`、`windows-terminal`、`windows-terminal-tab`、`tmux`、`zellij`、`cmux`）、または `custom`。 |
| `ui.launch_command` | `""` | `custom` のテンプレート：`{repo}`、`{session}`、`{gitpoulpi}`。引数に分割され、シェルは介しません。 |
| `ui.tab_dir_follow` | `"buttons"` | `buttons`（タブバーに*終了して cd*を表示）または `auto`（終了のたびにシェルのフォルダーを変更し、新しいタブでは既定の*開く場所*のエントリを実行）。[タブのフォルダーを追従する](following-the-tab-folder.md)を参照してください。 |
| `ui.launch_terminal` | `"auto"` | デスクトップのショートカット（設定 > ランチャー）と、Windows での開き直しが GitPoulpi を起動するターミナルです。`auto` はインストール済みのものから選びます（Windows：Windows Terminal、なければ WezTerm、Alacritty、通常のコンソール。Linux：`xdg-terminal-exec`、なければ最初に見つかったターミナル。macOS：iTerm2、Ghostty、WezTerm、kitty のいずれかがあればそれ、なければ Terminal）。`default` は OS 自身の既定です。`windows-terminal`、`wezterm`、`alacritty`、`console`、`kitty`、`foot`、`ghostty`、`gnome-terminal`、`konsole`、`iterm`、`apple-terminal` のようなターミナル ID も指定できます。 |
| `ui.relaunch_in_terminal` | `true` | Windows のみ：exe がダブルクリックで専用のコンソールに起動された場合、GitPoulpi は `ui.launch_terminal` で開き直して終了します。exe を直接実行するターミナル（`wezterm-gui start -- gitpoulpi.exe`、`wt.exe gitpoulpi.exe`、Rio、Tabby、Alacritty の `-e`）も専用のコンソールですが、従来のコンソールウィンドウではないため、開き直されることはありません。オフの場合はそのコンソールにとどまります。 |
| `ui.reuse_window` | `true` | GitPoulpi のショートカット（`gitpoulpi launch`）をクリックすると、新しく起動せず、すでに開いている GitPoulpi のウィンドウを表示します。オフ：クリックのたびに新しいウィンドウを起動します。 |

### 画像

| キー | 既定値 | 意味 |
|---|---|---|
| `ui.image_view` | `true` | 画像であるバイナリファイル（PNG、JPEG、GIF、WebP、BMP など）を、Diff ビューとファイルビューで画像として表示します。オフの場合は、ふつうのバイナリの通知になります。 |
| `ui.image_view_max_mib` | `32` | これ（MiB）より大きい画像はデコードされず、代わりに情報カードが表示されます。 |
| `ui.image_view_max_unit` | `"auto"` | 設定が上限を表示する単位：`mib`、`gib`（1024 MiB）、`auto`。表示専用で、上限は常に `image_view_max_mib` MiB（1〜1024）です。 |
| `ui.image_view_text_fallback` | `"halfblock"` | 画像プロトコルのないターミナルで：`halfblock`（色付きの半ブロック文字）または `card`（情報カードのみ）。 |
| `ui.image_view_pixelated_from` | `"2x"` | これ以上の拡大で、滑らかにせず四角いピクセルで表示します：`1x`、`2x`、`never`。 |
| `ui.image_view_sync` | `true` | 変更前と変更後のペインで、ズームとスクロール位置を共有します。 |

**まだ使われていません**（受け付けられ、保存されますが、何も読み取りません）：`ui.graph_colorization`（設定から削除済みで、読み込み時には受け付けます）、`ui.date_word_format`（設定から削除済みで、読み込み時には受け付けます）。古い `ui.diff_view_mode` は一度だけ読まれ、`diff_layout` / `diff_hunks_only` になります。
古い `ui.diff_show_whitespace`（「空白だけの変更を表示する」という意味でした）は、値が `false` でファイル自体が `diff_ignore_whitespace` を設定していないとき、`diff_ignore_whitespace = true` として読まれます。記号をオンにすることはなく、書き直されることもありません。環境変数 `GITPOULPI_UI_DIFF_SHOW_WHITESPACE` も同じように読まれます。

## `[merge]`

ファイル：`tui.toml`。

merge エディター（[merge の競合を解決する](merge-conflicts.md)）の設定です。設定 > diffとエディターに表示されます。

| キー | 既定値 | 意味 |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | エディター領域の幅（桁数）がこの値以上のとき、A と B を左右に並べて表示します（長い行は横にスクロールします：Shift+ホイール、Shift+矢印）。これより狭い場合は、タブで一度に片側ずつ表示します。最小値は `40` で、`0` は常に左右に並べます（40 桁未満の通知は残ります）。エディターを開いている間は Refs と Status のパネルが隠れるため、エディター領域は通常ウィンドウ全体になります。 |

## `[keybindings]`

ファイル：`tui.toml`。

TUI のショートカットを割り当て直します。設定 > キーボードとマウスで編集できます。

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # default Ctrl+G
nav_prefix = "Alt+n"             # default Ctrl+N
settings   = ["Ctrl+,", "F2"]    # a list = alternatives
tab_menu   = []                  # unbound

[keybindings.git_prefix]         # the key pressed after the git prefix
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`：値はそのアクションの既定値を置き換え、行を削除すると既定値に戻ります。キー入力の書き方：`Ctrl+Shift+N`、`Alt+n`、`F2`、`PageDown`、`Space`、`,`、`P`（= `Shift+p`）。不正なエントリが何かを妨げることはありません。TUI はそれを無視して既定値を保ち、ステータスバーでそのことを知らせます。`[keybindings.sequence]` は、[`[[sequences]]`](config-toml.md#sequences) を id で割り当てます。コンテキスト、アクション ID、既定値、競合のルール：[キー割り当て](keybindings.md)。
