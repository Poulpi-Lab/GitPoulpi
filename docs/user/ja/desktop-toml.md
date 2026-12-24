[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · **日本語** · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# `desktop.toml` リファレンス

`desktop.toml` のすべてのキーについて、既定値と働きを説明します。[GitPoulpi Desktop](desktop.md) のインターフェース設定です。ファイルの場所と値の決まり方は[設定リファレンス](config-reference.md)を参照してください。共通の設定は [`config.toml`](config-toml.md) にあります。ターミナル UI はインターフェース設定の独自のコピーを [`tui.toml`](tui-toml.md) に持っています。

このファイルを書き込むのはデスクトップのウィンドウだけです。ファイルがないとき、ウィンドウは組み込みの既定値で起動します。`tui.toml` からコピーされることはありません。CLI ではキーを `desktop.ui.<キー>` と書き（`gitpoulpi config set desktop.ui.theme nord`）、`gitpoulpi config path` はファイルを `desktop_file` として表示し、変数 `GITPOULPI_DESKTOP_UI_<KEY>` は 1 回の起動のあいだだけキーを上書きします。外部（テキストエディター、CLI）からの変更は 1 秒以内に反映されます。

表中の **再起動が必要** は、値が起動時に読み込まれることを意味します。それ以外はすぐに反映されます（または次の更新、fetch、設定を閉じたときに反映されます）。

## `desktop.toml` の `[ui]`

これらのキーは `tui.toml` と同じ名前、値、意味を持ち、既定値も `ui.avatars` を除いて同じです。値はインターフェースごとに別々に保持されます。

**ログとグラフ**

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.theme` | `"system"` | カラーテーマ：組み込みのスラッグ（`gitpoulpi theme list` ですべて表示）、`<config>/themes/` にあるファイルのスラッグ、または `system`（システムの外観に合わせて GitPoulpi Dark か Light を使い、変化にすぐ追従します）。ターミナル UI のテーマ **Terminal (16 colors)**（`terminal`）は選べません。これを指定したファイルは `system` になります。[テーマ](themes.md)を参照してください。 |
| `ui.graph_color_theme` | `"theme"` | レーンのパレット：`theme`（テーマに従う）または任意のレーンパレット名。 |
| `ui.graph_lane_background` | `"off"` | `off` または `row_tint`（グラフの背後にレーン色の淡い帯と、その端のバーを描きます）。 |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`、`medium`、`subtle`（`row_tint` のときのみ）。 |
| `ui.toolbar_position` | `"bottom"` | `top`、`bottom`、`left`、`right`。`left` と `right` は縦の列として描きます。 |
| `ui.toolbar_align` | `"start"` | `start`、`center`、`end`：ツールバー上でボタンを置く位置。 |
| `ui.toolbar_pr_pinned` | `true` | プルリクエストのボタンをツールバーの末端に固定します。`false` にすると他のボタンと一緒に並びます。 |
| `ui.statusbar_position` | `"bottom"` | `top`（リポジトリのタブの上）または `bottom`。 |
| `ui.tabs_position` | `"top"` | `top`、`bottom`、または `left`（左端の縦の列）。 |
| `ui.dialog_geometry` | `"session"` | `session`、`saved`、`never`：移動またはサイズ変更したダイアログの位置を、GitPoulpi を閉じるまで保つか（既定）、次回の起動のためにディスクに保存するか、まったく保たないか。 |
| `ui.graph_show_stashes` | `true` | ログに stash ごとの行を表示します。 |
| `ui.ref_connector` | `true` | ref のラベルからその commit まで細い線を引きます。 |
| `ui.ref_tree` | `true` | Refs サイドバーで、`/` を含むブランチ名とタグ名をフォルダーにまとめます。 |
| `ui.tree_folders_first` | `true` | ファイルペインのツリー表示で、フォルダーの中のサブフォルダーをファイルより先に並べます。`false` はパスの順のままにします。 |
| `ui.graph_ghost_ref` | `true` | ポインターを合わせた commit に独自の ref がないとき、ログの Ref 列にその commit が属するブランチを薄いラベルで表示します。 |
| `ui.reveal_on_ref_click` | `true` | Refs ペインの ref を 1 回クリックすると、ログがその commit までスクロールし、行が点滅します。選択は動きません。 |
| `ui.log_wip_counts_in_message` | `true` | 変更列が非表示のとき、WIP メッセージに WIP の変更数を表示します。 |
| `ui.log_columns_layout` | `"fit"` | `fit`：表示中の列がすべてペインに収まり、幅が変わるのは `message` だけです。`scroll`：列は幅を保ち、表がペインより広いときは横にスクロールします。 |
| `ui.log_columns_hidden`、`ui.log_columns_order` | 空 | 表示するログの列（`ref`、`graph`、`message`、`author`、`date`、`sha`、`changes`）とその順序です。列を非表示にしたりドラッグしたりすると書き込まれます。`message` は非表示にできません。幅は [`ui.column_widths_px`](#ログの列と-commit-列) にあります。 |
| `ui.commit_column_columns_visible`、`ui.commit_column_columns_order` | 空 | diff の横にある [commit 列](interface-tour.md#commit列)の部分で、ログの列とは別です。表示する部分の名前（空のときはレーン、メッセージ、作成者、日付）とその順序です。`message` は非表示にできません。幅は [`ui.commit_column_widths_px`](#ログの列と-commit-列) にあります。 |
| `ui.sidebar_sections_hidden` | 空 | 左ペインで非表示にしたセクション（`local`、`remote`、`worktrees`、`stashes`、`tags`、`pull_requests`、`issues`、`submodules`）。独自の選択がないリポジトリの既定値です。 |
| `ui.sidebar_sections_scope` | `"repository"` | `repository`（リポジトリごとに独自の選択を保つ）または `global`（すべてのリポジトリが `ui.sidebar_sections_hidden` を表示）。 |
| `ui.language` | `"auto"` | インターフェースの言語：`auto`（システムのロケール、なければ英語）、`en`、`fr`、`es`、`pt-BR`、`pt-PT`、`it`、`de`、`zh-CN`、`ja`、`ko`、`ru`、`uk`、`pl`、`cs`、`nl`、`sv`、`tr`。**即時反映。** `GITPOULPI_LANG` と `--lang` が優先されます。 |
| `ui.translate_git_terms` | `false` | `true`：英語の語の代わりに、選んだ言語の git 用語を使います。**即時反映。** |
| `ui.git_terms_english` | `false` | ja、ko、zh-CN のみ：音訳の代わりに英語の git 用語を表示します。`ui.translate_git_terms` が `true` のあいだは効果がありません。**即時反映。** |

**アバター**（有効にすると、作成者のメールアドレスの SHA-256 ハッシュが Gravatar に送られ、接続済みの GitHub/GitLab アカウントにも問い合わせます）

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph`（グラフの commit の円の中。`ui.log_node_style = "avatar"` ならマージのコミットにも表示）、`author`（作成者列）、`both`（両方：commit の円と作成者列）、`off`。デスクトップの既定値は `graph`、ターミナル UI の既定値は `off` です。古い `ui.show_avatars`（`true`）は、`ui.avatars` がないあいだ `author` として読み込まれます。 |
| `ui.avatar_fallback` | `"identicon"` | `identicon`（ローカルで生成）または `initials`。 |
| `ui.author_tooltip_avatar` | `false` | ログの行の作成者のツールチップで、名前とアドレスの横に作成者のアバターを表示します。オフでは名前とアドレスだけです。設定 > 外観 > **作成者のツールチップにアバターを表示**。 |

**diff とエディターの表示**

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` または `split`。 |
| `ui.diff_hunks_only` | `true` | `false` にすると、変更をその場に表示したままファイル全体を表示します。 |
| `ui.diff_whitespace_glyphs` | `false` | WS：スペースを `·`、タブを `→`、行末を `¬` として淡い色で描きます。コピーすると常に実際のテキストになります。 |
| `ui.diff_ignore_whitespace` | `false` | 空白を無視（diff バーの `...` メニュー、`Shift+S`）：空白だけが異なる変更を、変更のない行として表示します。このキーがない間は、古い `ui.diff_show_whitespace` が `false` ならここでは `true` として読まれます。古いキーが書き直されることはなく、記号をオンにすることもありません。 |
| `ui.diff_word_wrap` | `false` | diff の長い行を折り返します。 |
| `ui.diff_intraline` | `true` | 変更された行のうち、変更された単語を濃い背景で塗ります。 |
| `ui.minimap` | `false` | diff とエディターのスクロールバーの横にミニマップを表示します。 |
| `ui.input_color` | `"theme"` | テキスト欄の背景：`theme`、`gray`、`blue`、`slate`、`dark`、`custom`。 |
| `ui.input_color_custom` | `"#2a2a2a"` | `custom` の色、`#rrggbb`。 |
| `ui.composer_files` | `"expanded"` | AI の commit コンポーザーを開いたとき、各提案のファイルを `expanded` か `collapsed` で表示します。 |
| `ui.blame_side` | `"right"` | Blame ビューの注釈列を置く側：`right` または `left`。 |
| `ui.pr_terminology` | `"auto"` | `auto`（GitHub では pull request、GitLab では merge request）、`pull_request`、`merge_request`。 |
| `ui.hide_finished_pr_chip` | `true` | チェックアウト中のブランチの最新のリクエストがクローズまたは merge されたあと、ツールバーのチップを非表示にし、代わりに薄い「+ PR」チップを表示します。 |

diff の中で切り替えた diff の設定は、すぐにここに保存されます。

**日付**：`ui.date_format`（`"YYYY-MM-DD"`、Blame / ファイル履歴の日付列）、`ui.date_time_format`（`"YYYY-MM-DD HH:mm"`、ログの日付列）、`ui.date_verbose_format`（`"D MMMM YYYY HH:mm"`、commit の詳細）。トークンは [`tui.toml`](tui-toml.md#tuitoml-の-ui) と同じです。`ui.date_locale`（既定の `"system"`、または `"english"`）を使うと、言語にかかわらず月名と曜日名を英語のままにします。

**エージェントとウィンドウ**

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | ウィンドウがエージェントからの `ui show` / `ui propose` を受け付けます。[MCP とエージェント](mcp-and-agents.md#ユーザーに表示する)を参照してください。 |
| `ui.reuse_window` | `true` | **既存のウィンドウを再利用**（設定 > ランチャー）。デスクトップ版のウィンドウが開いているあいだにもう一度起動すると、フォルダーをそのウィンドウのタブとして開き、そのウィンドウを前面に出します。オフ：起動のたびに新しいウィンドウを開きます。`gitpoulpi-desktop --add` は常に開いているウィンドウを使います。 |

**画像**

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.image_view` | `true` | 画像であるバイナリファイルを、Diff ビューとファイルビューで画像として表示します。 |
| `ui.image_view_max_mib` | `32` | これより大きい画像（MiB、1 から 1024）はデコードせず、代わりに情報カードを表示します。 |
| `ui.image_view_max_unit` | `"auto"` | 設定画面で上限を表示する単位：`mib`、`gib`、`auto`。表示のみです。 |
| `ui.image_view_pixelated_from` | `"2x"` | 拡大時に、なめらかにする代わりに四角いピクセルを見せ始めるズーム：`1x`、`2x`、`never`。 |
| `ui.image_view_sync` | `true` | 変更前と変更後のペインでズームとスクロール位置を共有します。 |

**保持されるが、デスクトップのウィンドウは読まないキー**：`ui.graph_colorization`（読み込み時に受け付けますが、何も読みません）と `ui.tab_dir_follow`（タブのフォルダーに追従するには GitPoulpi の周りにシェルが必要ですが、デスクトップのウィンドウにはありません）。

## デスクトップ専用のキー

これらの `[ui]` キーは `desktop.toml` にだけあります。サイズと位置は論理ピクセル単位です（ズームに合わせて拡大縮小します）。ファイル内の範囲外の値は読み込み時に範囲内に戻されます。`gitpoulpi config set desktop.ui.<キー>` は範囲外の値を拒否します。

### メニューバーとズーム

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`：常に表示します。`auto`：`Alt` か `F10` を押すまでメニューバーを隠します（`Alt` を軽く押すと、キーボードがバーに移った状態で表示されます）。`never`：一切表示せず、`Alt` と `F10` は何もしません。コマンドパレットからはすべてのコマンドを引き続き使えます。設定 > 外観 > **メニューバー**。 |
| `ui.zoom_percent` | `100` | ウィンドウ全体のズーム（インターフェースの拡大率とフォントサイズ）、50 から 300。`Ctrl+Plus`、`Ctrl+Minus`、`Ctrl+0` でも変わります。設定 > 外観 > **ズーム（%）**。 |

### フォント

ウィンドウの 5 つの部分にはそれぞれ独自のフォントがあり、各部分に 3 つのキーがあります：`ui.font_<area>_family`、`ui.font_<area>_size`、`ui.font_<area>_weight`。`<area>` は下の語のどれかです。設定 > 外観の **フォント** にあり、すぐに反映されます。キーがなければ既定値です。読み取れない値（5 つの語のどれでもない太さ、数値でないか範囲外のサイズ、空や複数行のファミリー）も既定値になり、ファイルのほかの部分には影響しません。`gitpoulpi config set` はそのような値を拒否します。このコンピューターにインストールされていないファミリーは、組み込みフォントで描かれます。

| 部分 | 対象 | 既定のサイズ | サイズ |
|---|---|---|---|
| `ui` | ツールバー、メニュー、タブ、ダイアログ、設定、ステータス行：ウィンドウの基本の文字で、小さいラベルのサイズはここから決まります | `16` | 12〜22 |
| `log` | ログの行（メッセージ、作成者、日付、SHA）と列ヘッダー | `13` | 10〜18 |
| `sidebar` | Refs ペインと右ペインのリスト（その基本の文字） | `16` | 12〜22 |
| `details` | 選択した commit の詳細とメッセージ（メッセージの文字） | `13` | 10〜20 |
| `code` | diff、ファイルビュー、エディター、merge エディター（等幅。行は文字に合わせて高くなります） | `12` | 9〜24 |

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.font_ui_family`、`ui.font_log_family`、`ui.font_sidebar_family`、`ui.font_details_family`、`ui.font_code_family` | `""` | このコンピューターにインストールされたフォントファミリー。空は組み込みフォントです（Adwaita Sans、`code` は JetBrains Mono）。 |
| `ui.font_ui_size`、`ui.font_log_size`、`ui.font_sidebar_size`、`ui.font_details_size`、`ui.font_code_size` | 上を参照 | ズーム 100 % での論理ピクセル単位のサイズ（ズームに合わせて拡大縮小されます）。 |
| `ui.font_ui_weight`、`ui.font_log_weight`、`ui.font_sidebar_weight`、`ui.font_details_weight`、`ui.font_code_weight` | `"regular"` | `light`、`regular`、`medium`、`semibold`、`bold` のいずれか。理由があって太字の文字（見出し、チェックアウト中のブランチ）は太字のままです。 |

### ログの見た目

設定 > ログとグラフにあり、すぐに反映されます。読み取れない値は既定値になります。

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | ログの 2 行の間の余白：`compact`（22 px の行）、`comfortable`（4 px 広い）、`spacious`（8 px 広い）。文字、グラフのレーンと円、ref のコネクターは中央に揃ったままです。設定 > ログとグラフ > **行の間隔**。 |
| `ui.log_node_size` | `"normal"` | グラフの円とその中のアバターの大きさ：`small`、`normal`、`large`。円が行より大きくなることはありません。大きい円は、より広い間隔で本来の大きさになります。設定 > ログとグラフ > **グラフの円の大きさ**。 |
| `ui.log_node_style` | `"dot"` | グラフがマージのコミットをどう描くか：`ringed`（小さな点をリングで囲む）、`dot`（レーンの色で塗りつぶした点。小さな円より少し大きい）、`avatar`（ほかのコミットと同じく作者の画像。`ui.avatars` が `graph` または `both` のときだけで、それ以外は `dot`）。ほかのコミットはこの設定に従わず、画像を表示するかどうかは `ui.avatars` だけで決まります。以前の値も読み込めます：`dots` と `large_dots` は `dot`、`avatars` は `avatar` になります。設定 > ログとグラフ > **merge commitの表示**。 |
| `ui.log_commit_style` | `"ring"` | グラフでアバターのないコミットをどう描くか。`ui.avatars` が `graph` でも `both` でもないあいだは、マージ以外のすべてのコミットが対象です：`ring`（中が空いた小さなリング）、`dot`（レーンの色で塗りつぶした小さな点で、リングと同じ幅）、`ringed`（小さな点をリングで囲む）。`ui.avatars = "graph"` または `"both"` のときは、コミットに作者の画像が表示されます。マージのコミットは `ui.log_node_style` に従います。設定 > ログとグラフ > **commitの表示**。 |

### ウィンドウとペイン

ウィンドウを移動、サイズ変更、最大化したとき、または区切りをドラッグしたときに書き込まれます。

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.window_width`、`ui.window_height` | `1500`、`900` | ウィンドウのサイズ、900 x 560 から 16000 x 16000 まで。**再起動が必要。** |
| `ui.window_x`、`ui.window_y` | なし | ウィンドウの左上の角、-32000 から 32000。ないときはウィンドウマネージャーが配置します。**再起動が必要。** |
| `ui.window_maximized` | `false` | ウィンドウを最大化して開きます。**再起動が必要。** |
| `ui.left_pane_visible`、`ui.right_pane_visible` | `true`、`true` | Refs サイドバーと右ペインを表示するかどうか。 |
| `ui.left_pane_width` | `260` | Refs サイドバーの幅、180 から 520。 |
| `ui.right_pane_width` | `380` | 右ペインの幅、280 から 760。 |

### ログの列と commit 列

| キー | 既定値 | 値と効果 |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | ログの Ref 列、64 から 420。 |
| `ui.column_widths_px.graph_w` | `180` | グラフ列、48 から 700。 |
| `ui.column_widths_px.author_w` | `130` | 作成者列、72 から 400。 |
| `ui.column_widths_px.date_w` | `132` | 日付列、124 から 240。 |
| `ui.column_widths_px.sha_w` | `72` | SHA 列、72 から 160。 |
| `ui.column_widths_px.message_w` | なし | ログの `scroll` レイアウトでのメッセージ列。80〜4000 で、そこでドラッグするか合わせたときに設定されます。ないときはほかの列が残した幅を使います。`fit` レイアウトでは無視されます。 |
| `ui.commit_column` | `"auto"` | diff、ファイル、blame の各ビューの横の commit 列：`auto`（ウィンドウが十分に広いときに表示）、`on`、`off`。 |
| `ui.commit_column_mode` | `"file"` | 表示する一覧：`file`（開いているファイルの commit）または `all`（すべての commit、グラフ付き）。 |
| `ui.commit_column_widths_px` | 空 | commit 列の各部分をドラッグして決めた幅で、名前（`ref`、`graph`、`message`、`author`、`date`、`changes`、`sha`）ごとに 24 から 800。書かれていない部分は自動で、不明な名前は捨てられます。 |

メッセージ列はほかの列が残した幅を使います。ただし `scroll` レイアウトで幅を決めたあとは除きます。`ui.column_widths_px` には、独自の幅を持たないリポジトリの幅が入ります（下を参照）。

## `[repos."<path>"]`

ウィンドウがリポジトリごとに、そのリポジトリのパスの下に記憶するもの：`column_widths_px`（[`ui.column_widths_px`](#ログの列と-commit-列) と同じ 5 つのキーで、範囲も同じ）、つまりそのリポジトリ独自のログの列幅です。ないときは `ui.column_widths_px` を使います。`gitpoulpi config get|set` からは操作できません。

## `[keybindings]`

デスクトップのウィンドウ独自のショートカットです。設定 > キーボードとマウス（**キー割り当て**タブ）で編集します。構文と規則は `tui.toml` と同じです：`[keybindings.<context>] <action> = "<chord>"`、代替キーはリストで、`[]` で割り当てを解除し、行を削除すると既定値に戻ります。

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

コンテキスト、アクション ID、既定値、競合：[キー割り当て](keybindings.md#再割り当て)。
