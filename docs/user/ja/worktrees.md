[English](../worktrees.md) · [Čeština](../cs/worktrees.md) · [Deutsch](../de/worktrees.md) · [Español](../es/worktrees.md) · [Français](../fr/worktrees.md) · [Italiano](../it/worktrees.md) · **日本語** · [한국어](../ko/worktrees.md) · [Nederlands](../nl/worktrees.md) · [Polski](../pl/worktrees.md) · [Português (Brasil)](../pt-BR/worktrees.md) · [Português (Portugal)](../pt-PT/worktrees.md) · [Русский](../ru/worktrees.md) · [Svenska](../sv/worktrees.md) · [Türkçe](../tr/worktrees.md) · [Українська](../uk/worktrees.md) · [简体中文](../zh-CN/worktrees.md)

# worktree

worktree は、リポジトリのもう 1 つのチェックアウト済みコピーです。別のフォルダーで別のブランチを開きながら、
同じ履歴を共有します。Refs ペインの **WORKTREE** セクションに一覧が出ます。メインのものには `（メイン）` が付きます。

![2 つのリンクされた worktree があるリポジトリの Refs ペイン：WORKTREE セクションに main（メイン）、hotfix/axis-labels、feature/legend が並び、その下にサブモジュールのセクションがある](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ja/worktrees.png)

## セクションを表示する

リンクされた worktree がまだないリポジトリでは、セクションは非表示です。それでも表示するには
（「worktree はまだありません：+ で作成」と出ます）、パレットのコマンド
**サイドバー: worktree セクションを表示** を使うか、サイドバーの表示/非表示の一覧で **WORKTREE** にチェックを付けるか
（セクションの見出しを右クリック）、下の作成コマンドのどれかを実行します。GitPoulpi はこれをそのリポジトリ
ごとに記憶します（[設定](settings.md)の **左ペインのセクション** を参照）。worktree のない別のリポジトリでは、
引き続きセクションは非表示で始まります。

## worktree を作成する

WORKTREE 見出しの **+**（キーボード：セクション内で `+`、パレット：**Refs: worktree を作成...**）でメニューが開きます。

- **現在のブランチから**：そのブランチはメインのフォルダーでチェックアウト済みなので、ダイアログはその上に
  新しいブランチ（`worktree-<id>`）を提案します。
- **選択中のcommitから**：Log で commit を選ぶまでグレーアウトします。ダイアログは、そこを起点とする新しい
  ブランチ `worktree-<id>` を提案します。HEAD を切り離した worktree にするには、ブランチ欄を空にします。
- **ブランチを選択...**：ダイアログが **worktree のブランチ** の一覧に合わせて開きます。すでにあるブランチを
  開くときに使います。

パレットにも同じ 3 つがあります（**Refs: 現在のブランチから worktree を作成**、
**Git: 選択中のCommitに worktree を作成...**、**Refs: ブランチを選んで worktree を作成**）。従来の項目も使えます。
ブランチ、tag、commit のメニューの **<名前> から worktree を作成...** です。

![worktree の作成ダイアログ：名前、フォルダー、起点、Worktree のブランチの各欄、「main から新しいブランチ」の行、「新しい worktree をタブで開く」のボックス、キャンセルと作成のボタン](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ja/worktree-create.png)

ダイアログはすべてを提案し、変更もできます。**名前**と新しいブランチは、どちらも `worktree-<id>` で始まります。
`<id>` は 16 進数 8 桁のランダムな値（両方で同じ）なので、2 つの worktree が衝突することはありません。

| フィールド | 意味 |
|---|---|
| **名前** | フォルダー名はこれから付きます。**ブランチ名に合わせる**（`Alt+N`）で `worktree-<ブランチ>` に設定します。スラッシュは `-` になり、語は重ねません（`worktree-foo` と `feature/worktree-x` はそのまま、`feature/login` は `worktree-feature-login` になります）。 |
| **フォルダー** | リポジトリと同じ階層の `<リポジトリ>-<名前>`。フォルダー欄に入力するまでは名前に追従します。**参照...** で場所を選びます。 |
| **起点** | *新しい*ブランチの開始点となるブランチまたは commit（一覧。入力で検索）。既存のブランチを選んでいる間は使われず、その旨が表示されます。 |
| **worktree のブランチ** | 1 つの欄に 2 つの意味があり、下に表示されます。ローカルブランチにない名前は、起点から新しいブランチを作ります（**main から新しいブランチ**）。ほかでチェックアウトされていないローカルブランチ（一覧から選ぶか、名前を入力）は、そのままそこでチェックアウトされます（**このブランチをチェックアウト**）。一覧の先頭の項目か空欄なら、起点のブランチをチェックアウトします（commit の場合は HEAD を切り離します）。そのブランチがすでにチェックアウト済みなら拒否されます。 |
| **再生成** | `Alt+R`。新しい `<id>` を引き直し、名前とブランチをそれに置き換えます。ただし自分で入力したもの（自分で書いた名前やブランチ）と既存のブランチは置き換えません。**ブランチ名に合わせる**や AI による名前は、生成されたものとして扱います。 |
| **AI で命名** | AI がオンのときだけ表示されます（下を参照）。 |
| **新しい worktree をタブで開く** | 既定でオンです。 |

空でないフォルダー、無効な名前、git が受け付けないブランチ名、別の worktree が使っているブランチは、
ダイアログ自身の行に表示され、**作成** はグレーのままです。

### AI で命名する

[AI](ai.md) がオンのとき、**AI で命名**（`Alt+A`）でダイアログの中にボックスが開きます：
*機能、バグ、作業内容を説明してください*。**命名する**を押すと、モデルが短い worktree 名と、
リポジトリ自身のブランチ名の付け方（`feature/`、`fix/`、小文字のケバブケース）に沿ったブランチ名を返します。
それらは名前（`worktree-<名前>` の形）とブランチ欄に入り、そのまま編集できます。すでに存在するブランチ名には
`-2` が付くので、回答で黙って何かがチェックアウトされることはありません。ボックスには処理中の状態が表示され、
**停止**（または `Esc`）でキャンセルでき、失敗はダイアログ内に表示されます。送られるのは、あなたの説明と
ローカルブランチの名前だけです。

## 行のメニュー

worktree を右クリックします（または選択してメニューキー、`Shift+F10`、`.`）。

- **新しいタブで開く**：ダブルクリックや `Enter` と同じです。
- **開く場所**：**ワークツリーを開ける** にチェックが付いた[開く場所](open-in.md)の項目です（設定 > 開く場所。
  既定ではすべての項目にチェックが付いています）。worktree のフォルダーを `${cwd}` として実行します。
- **<ブランチ> を別のブランチにmerge...**：merge 先のブランチを選びます（既定はメインの worktree のブランチ）。
  通常の merge が、そのブランチをチェックアウトしている worktree で、あなたの merge オプションで実行されます。
  競合は、そこで通常の競合の流れで解決します。どこにもチェックアウトされていないブランチは、理由付きで拒否されます。
  HEAD が切り離された worktree には表示されません。
- **worktree を削除...**：メインのものは削除できません。

![worktree の行の右クリックメニュー：新しいタブで開く、開く場所、hotfix/axis-labels を別のブランチに merge...、worktree を削除...](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ja/worktree-menu.png)

**新しいタブで開く**（またはダブルクリック、`Enter`）は、worktree のフォルダーを専用のタブで開きます。そのタブには独自の Log、ステータス、ブランチがあります。

![hotfix/axis-labels の worktree がメインのタブの隣に専用のタブとして開き、その commit と変更されたファイルが表示されている](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ja/worktree-tab.png)

パレットにも、選択中の行に対する同じ操作があります（**Refs: worktree を開く場所...**、
**Refs: worktree のブランチを別のブランチにmerge...**、**Refs: worktree を削除...**、
**Refs: Worktree をタブで開く**）。

## worktree を削除する

変更のない worktree では、通常の確認だけです。チェックボックス **ブランチ <b> も削除**
は、ブランチ自身の **削除** と同じ規則に従います。ブランチが merge 済み（すべての commit が
HEAD かその upstream にある）なら、既定でオンになります。ブランチが未 merge のとき、別の
worktree でチェックアウトされているとき、または worktree が切り離された HEAD のときは、
理由を添えてオフのまま無効になります。未 merge のブランチは、Refs ペインにあるそのブランチ
自身の **削除** でのみ削除でき、失われる commit の確認を求められます。
**mergeしてから削除...** は先に merge し、競合なく merge できた場合にだけ削除します。

未 commit の変更（追跡対象または未追跡）があると、ダイアログがそれを一覧表示し（件数付き、スクロール可）、次を提供します。

- **commitして削除**：ダイアログ内のメッセージ欄に入力します。すべての変更がステージされ
  （`.gitignore` は尊重されます）、その worktree のブランチに commit されてから、worktree が削除されます。
  HEAD が切り離された worktree では、同じダイアログで commit 用のブランチ名を指定します。
- **stashして削除**：未追跡ファイルを含むすべての変更を、編集できるメッセージ（既定は「{名前} の作業中 (WIP)」）で
  stash してから、worktree を削除します。stash の一覧はすべての worktree で共有されます。つまり、その stash は
  あとでメインのリポジトリの STASHES に入り、pop できる状態になります。
- **開いてcommit**：worktree をタブで開き、commit メッセージにフォーカスします。何も削除されません。
- **それでも削除**：2 回目の明示的な確認のあとで、変更を破棄します。

## 元に戻す

worktree の削除は undo できません。フォルダーがなくなるためです。先に保存したものは残ります。commit はそのブランチに、
stash は一覧に残ります。**ブランチ <b> も削除** が加えるブランチの削除は通常のジャーナル対象のもので、
**元に戻す** でブランチが戻ります（フォルダーは戻りません）。worktree の作成も履歴には含まれません。

## スクリプトやエージェントから

`gitpoulpi worktree changes <path>` は worktree の未 commit の変更を一覧表示します。
`gitpoulpi worktree remove <path> [--force] [--commit-message M
[--commit-branch B]] [--stash-message M] [--delete-branch]` は worktree を削除します。
`--delete-branch` を付けると、未 merge のブランチは何も削除する前に拒否され（終了コード 2）、
`--force-delete-branch` を付けると、それでも削除します。MCP ツールは
`worktree_changes` と `worktree_remove` です。`gitpoulpi ai worktree-name --describe "<task>"` は、AI が提案する
worktree 名とブランチ名（`{ name, worktree, branch }`）を表示するだけで、何も作成しません。MCP ツールは
`ai_worktree_name` です。[CLI リファレンス](cli-reference.md)を参照してください。
