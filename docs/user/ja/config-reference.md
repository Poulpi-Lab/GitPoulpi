[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · **日本語** · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# 設定リファレンス

どの設定ファイルに何が入るか、ファイルの場所、値がどう決まるかを説明します。各キーの既定値と働きは、そのファイルのページにあります：[`config.toml`](config-toml.md)、[`tui.toml`](tui-toml.md) と [`desktop.toml`](desktop-toml.md)。ファイルを手で編集する必要はほとんどありません。[設定画面](settings.md)（`Ctrl+,`）が変更に合わせて書き込み、`gitpoulpi config set` でも書き込めます。

## 2つのファイル：`config.toml` と `tui.toml`

設定は、同じフォルダーにある 2つのファイルに保存されます。

| ファイル | 内容 |
|---|---|
| `config.toml` | GitPoulpi のどの使い方にも共通するすべて：リポジトリ、アカウントと連携、git の動作、AI、MCP、更新、インストール、外部ツール、そして [`config.toml` の `[ui]`](config-toml.md#configtoml-の-ui) に挙げた少数の `[ui]` キー。 |
| `tui.toml` | ターミナル UI のインターフェース設定：`[ui]` の大部分（テーマ、レイアウト、列、diff と画像の表示、言語、マウスとターミナルのオプションなど）、`[keybindings]` テーブル全体、`merge.side_by_side_min_width`。これらは [`tui.toml` の `[ui]`](tui-toml.md#tuitoml-の-ui)、[`[keybindings]`](tui-toml.md#keybindings)、[`[merge]`](tui-toml.md#merge) に挙げています。 |

[GitPoulpi Desktop](desktop.md) には、同じフォルダーに 3 つ目のファイル [`desktop.toml`](desktop-toml.md) があります。インターフェースごとの `[ui]` キーと `[keybindings]` の独自のコピーに、独自のキー（ウィンドウのサイズ、ズーム、メニューバー）がいくつか加わります。`tui.toml` を読み書きすることはありません。[設定：共有ファイル 1 つと、インターフェースごとのファイル](desktop.md#設定共有ファイル-1-つとインターフェースごとのファイル)を参照してください。

- **`tui.toml` が作られるとき。** GitPoulpi が自動的に作成します。`config.toml` にあるインターフェース設定のコピーとして、`config.toml` が存在する状態でターミナル UI が起動したとき、またはインターフェース設定を最初に変更したときに作られます。それによって `config.toml` が変更されることはありません。
- **作られた後は、そのファイルが唯一の情報源**になります（そのファイルが持つキーについて）。記載のないキーは既定値になり、古い `config.toml` にまだ残っている値は使われません。そのようなキーをリセットするには、`tui.toml` から削除してください。
- **古い GitPoulpi** が同じマシンにインストールされている場合、そちらは自分の完全な `config.toml` を読み続けます。その後に古いバージョンで変更した設定は新しいバージョンには反映されず、その逆も同様です。
- **キーがどのファイルにあるか。** `gitpoulpi config get <key>` は（`--json` を付けると）JSON のフィールド `file` にそのファイルを表示し、`gitpoulpi config set <key> <value>` はそのファイルに書き込み、`gitpoulpi config path` は `path`（`config.toml`）と `tui_file`（`tui.toml`）を表示します。`gitpoulpi config get`、`set`、`GITPOULPI_UI_*` 変数は、キーをどちらのファイルが持っていても同じキー名（`ui.theme`）を使います。変数は引き続き両方のファイルより優先されます。
- **インストール。** プライマリ以外のインストールの見た目は、`config.toml` のその `[installation.settings.<id>]` 項目に残ります（[`[installation]`](config-toml.md#installationこのマシンの-gitpoulpi-ごとに1項目)を参照）。

## 保存場所と値の決まり方

| | |
|---|---|
| ファイル | `%APPDATA%\GitPoulpi\config.toml`（Windows）、`~/.config/gitpoulpi/config.toml`（Linux）、`~/Library/Application Support/GitPoulpi/config.toml`（macOS）、およびその隣の `tui.toml` と `desktop.toml`。`gitpoulpi config path` でそれらを表示できます。 |
| 別のフォルダー | `GITPOULPI_CONFIG_DIR=<dir>` で設定フォルダー全体（各ファイル、`sessions/`、デーモンのポートファイル）を移せます。ポータブルインストール、テスト、自分の設定に触れさせたくないエージェントに使えます。 |
| 優先順位 | 組み込みの既定値、次に `config.toml`（そのファイルが持つキーは `tui.toml`）、次に `GITPOULPI_*` 変数、最後にコマンドラインフラグの順で、後のものが優先されます。誤った値（ファイル内の選択肢の綴り間違い、不正な変数）はエラーになり、黙って無視されることはありません。 |
| 変数 | キーを大文字にし、ドットをアンダースコアに替えます。`general.auto_prune` は `GITPOULPI_GENERAL_AUTO_PRUNE` です。GitPoulpi が実際に読むキーだけが対象です（[`config.toml`](config-toml.md) と [`tui.toml`](tui-toml.md) のページで「*未使用*」とされているキーや、`ui.log_columns_hidden` のようなリストは対象外です）。 |
| フラグ | `--backend git2\|system` は、ファイルの内容にかかわらず、そのコマンドが起動するデーモンのメインの git バックエンド（`git_backend.main`）を設定します。 |
| トークンと鍵 | このファイルには決して保存されません。ホスティングのトークンと AI の API キーはシステムの認証情報ヘルパー（Git Credential Manager、libsecret / `pass`、キーチェーン）に保存され、ファイルには参照（`token_ref`）だけが残ります。ヘルパーがない場合、トークンの保存はメッセージとともに失敗し、トークンはそのセッションの間だけ保持されます。 |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set` はファイルを疎な状態（誰かが設定したキーだけ）に保ち、指定されなかったキーはそのまま残しますが、コメントは消えます。リストとテーブル全体は拒否しますが、`keybindings.*` は例外です（複数のキー入力は空白で区切り、空にすると割り当てを解除します）。`[[profiles]]`、`[[integrations]]`、`[[ai.profiles]]` は設定画面か手作業で編集してください。

## リポジトリごとの設定：`.gitpoulpi/repo-state.toml`

リポジトリの中に保存されます。このフォルダーは自分自身を無視する（`*` だけの `.gitignore`）ため、変更として表示されることはありません。TUI と CLI が書き込み、手で編集することはほとんどありません。

| キー | 内容 | 設定方法 |
|---|---|---|
| `[preferences] encoding` | ここでの `git.default_encoding` を上書き | 設定 > Git とエンコード |
| `[preferences] lfs_enabled` | ここでの `git.lfs_enabled` を上書き | 設定 > Git とエンコード |
| `[preferences.git_backend]` | `main` と `[preferences.git_backend.operations]`：このリポジトリ独自の git バックエンドの選択で、[`[git_backend]`](config-toml.md#git_backendgit-の処理をどの実装が行うか) と同じ形。グローバルの選択より優先されます | 設定 > Git とエンコード（**git バックエンド**、メインのもの） |
| `[preferences] profile` | ここで commit に署名する `[[profiles]]` の ID。なしの場合は `general.active_profile` | ツールバーのプロファイルのコンボボックス、**リポジトリ: プロファイルを変更...** |
| `[preferences] autocrlf`、`eol` | *まだ使われていません* | 設定 > Git とエンコード |
| `[preferences] push_after_commit` | commit のたびに、ブランチをアップストリームへ push します（なければオフ） | 設定 > リポジトリ別の設定 > commit |
| `[preferences] skip_hooks_by_default` | commit フォームの「フックをスキップ」が最初からオンになります（なければオフ） | 設定 > リポジトリ別の設定 > commit |
| `[preferences] squash_merge` | ローカルブランチの merge が squash になります：ステージだけで merge commit は作りません（なければオフ） | 設定 > リポジトリ別の設定 > merge オプション |
| `[preferences] template_apply`、`template_strip_comments` | 空の commit フォームにテンプレートを入れる。commit 時に `#` のコメント行を取り除く（どちらもなければオフ） | 設定 > リポジトリ別の設定 > メッセージテンプレート |
| `[preferences] conflict_detection` | このリポジトリの競合の事前検出。なければ `general.conflict_detection` に従います | 設定 > リポジトリ別の設定 > 競合の予防 |
| `[preferences] conflict_base_branches` | リポジトリ自身のベースブランチのパターン（1 行に 1 つ。**独自の一覧**として引き続き使われます） | 設定 > リポジトリ別の設定 > 競合の予防 |
| `[preferences] conflict_base_source` | ベースブランチの取得元：`default`（全体の既定の一覧）、`list`（`conflict_base_list`）、`own`（`conflict_base_branches`）。なければ、独自のパターンがあればそれ、なければ既定 | 設定 > リポジトリ別の設定 > 競合の予防 |
| `[preferences] conflict_base_list` | 取得元が `list` のときにこのリポジトリが従う `[conflict_prevention.lists.<name>]`。削除された一覧は既定に戻ります | 設定 > リポジトリ別の設定 > 競合の予防 |
| `commit-template.txt`（`repo-state.toml` の隣のファイル） | commit テンプレート。git の `commit.template` がこれを指します | 設定 > リポジトリ別の設定 > メッセージテンプレート |
| `[preferences.ai_instructions]` | `text`、`mode = "add" \| "replace"`：このリポジトリの AI への指示 | 設定 > リポジトリ別の設定 > AI |
| `[preferences.ai_overrides.<action>]` | ここでの 1 つのアクションの `profile`、`instructions` | 設定 > リポジトリ別の設定 > AI |
| `default_remote` | ワンクリックの Push/Pull/Fetch が使うリモート | リモートのメニュー、`gitpoulpi remote default <name>` |
| `hosting_integration` | ここに固定された `[[integrations]]` のプロファイル | `gitpoulpi hosting use --id` |
| `pulls_source`、`issues_source` | PR / Issue の一覧が読むプロバイダーのプロジェクトで、`{ integration, project, filter }` の形です。`filter` は省略可能で、プロバイダー固有の追加条件（Jira の JQL の断片、Azure の WIQL の条件、Trello のリスト名）を一覧のクエリに AND で加えます。GitHub と GitLab は無視します。 | サイドバーのセクション、`gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | ここでの `git.merge_fast_forward` を上書きします：`never`、`allowed`、`only` | 設定 > リポジトリ別の設定 > merge オプション |
| `[preferences] default_push_targets` | 新しいブランチが追加で push するリモートで、ブランチが最初に upstream を持つときにブランチへコピーされます | 設定 > リポジトリ別の設定 > Git とエンコード。[複数のリモート](multiple-remotes.md)を参照 |
| `[preferences.ai_review]`、`[preferences.ai_hosting_reply]` | `[ai.review]` と `[ai.hosting_reply]` の各キーに対する、このリポジトリ独自の値です。省略したキーはグローバルの値を引き継ぎます | 設定 > リポジトリ別の設定 > AI |
| `hosting_post_as`、`hosting_identity` | このリポジトリで、ホストへのメッセージの投稿者として使う名前（`general.hosting_post_as` を上書き）と、未設定のときに bot トークンで最初に投稿したメッセージから GitPoulpi が学習するログイン名 | 設定 > リポジトリ別の設定 > SSH と認証情報。[会話](conversations.md#投稿者名)を参照 |
| `assignment_blocked` | このリポジトリの Issue と PR で、GitPoulpi からは何も割り当てられません | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | ワークフローを持たないホストで、Issue ボードの列になるラベルを、ボードの順に並べたもの | ボードの**列**ボタン |
| `conversation_seen`、`conversation_events`、`posted_comment_ids` | 各会話の最後に読んだ位置（それ以降は未読）、システムイベントを表示するかどうか、このインストールが投稿したコメント（bot が編集または削除できるもの） | 会話ビューが書き込みます |
| `reviews` | アプリ内レビューのリクエストごとのローカルな状態：保留中のコメント、閲覧済みのファイル | レビュービューが書き込みます |
| `ref_visibility` | 非表示 / ソロ表示の参照 | Refs サイドバー、`gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | グラフからまるごと非表示にしたリモート（すべてのブランチ。あとで fetch したものも） | リモートの ⊙ とメニュー、`gitpoulpi refs hide --remote` |
| `folds`、`collapsed_*_ref_folders` | 折りたたんだサイドバーのセクションと、ブランチおよびタグのフォルダー。`[folds]` には、`status_folders`（Unstaged / Staged のファイルツリーの折りたたんだフォルダー）と `commit_folders`（commit の変更ファイルツリーの折りたたんだフォルダーで、すべての commit で共通）も含まれ、それぞれ最大 500 パスで、古いものから捨てられます | サイドバー、ファイルツリー |
| `pending_auto_stash` | GitPoulpi が作成し、まだ戻していない stash | デーモンが書き込みます。[自動 stash](log-and-history.md)を参照 |

## その他の環境変数

| 変数 | 効果 |
|---|---|
| `GITPOULPI_CONFIG_DIR` | 設定フォルダー（上記を参照）。 |
| `GITPOULPI_TOKEN_<ID>` | プロファイル `<ID>` のホスティングトークンで、保存済みのものより優先されます（CI や一度限りの利用向け）。 |
| `GITPOULPI_GIT` | 実行する `git` の実行ファイル（既定：`PATH` 上の `git`。Windows では Git for Windows の `cmd\git.exe` シムの背後にある本物の `mingw64\bin\git.exe` で、呼び出しごとのプロセスを 1 つ節約できます）。 |
| `GITPOULPI_LANG=fr` | `ui.language` より優先されるインターフェース言語（`ui.language` の任意の値。`qps` は翻訳者向けの疑似ロケール）。未知の値や空の値は無視されます。 |
| `GITPOULPI_TERMINAL_IMAGE=off` | 設定にかかわらず、画像をまったく使いません。 |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`、`GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | 画像の解像度のヒント（セルのピクセルサイズ、オーバーサンプリング。既定は 2 で、`1` にすると CPU を節約できます）。 |
| `GITPOULPI_NO_BROWSER=1` | Web ブラウザーを起動しません（URL は表示されます）。 |
| `GITPOULPI_TIMING=1` | リクエストの所要時間を一時フォルダーの `gitpoulpi-timing.log` に書き込みます（性能レポート用）。 |
| `GITPOULPI_NO_EXIT_PAUSE=1` | エラーで TUI が終了した後に、Enter を待ちません。 |
