**English** · [Čeština](cs/config-toml.md) · [Deutsch](de/config-toml.md) · [Español](es/config-toml.md) · [Français](fr/config-toml.md) · [Italiano](it/config-toml.md) · [日本語](ja/config-toml.md) · [한국어](ko/config-toml.md) · [Nederlands](nl/config-toml.md) · [Polski](pl/config-toml.md) · [Português (Brasil)](pt-BR/config-toml.md) · [Português (Portugal)](pt-PT/config-toml.md) · [Русский](ru/config-toml.md) · [Svenska](sv/config-toml.md) · [Türkçe](tr/config-toml.md) · [Українська](uk/config-toml.md) · [简体中文](zh-CN/config-toml.md)

# `config.toml` reference

Every key of `config.toml`, its default and what it does: the settings common to every way of using GitPoulpi. Where the file is and how a value is chosen: [Configuration reference](config-reference.md). The terminal UI's interface settings are in [`tui.toml`](tui-toml.md).

In the tables, **Restart** means the value is read at start-up; everything else
applies at once (or at the next refresh, fetch or Settings close).

## `[general]`

| Key | Default | Values and effect |
|---|---|---|
| `general.default_backend` | `"git2"` | The older spelling of the main Git backend: `git2` or `system`. Still read when `git_backend.main` is not set (and its variable or `--backend` still win over a `git_backend.main` in the file). Settings writes `git_backend.main` and removes this key. See [`[git_backend]`](#git_backend-which-implementation-does-the-git-work). |
| `general.auto_stash` | `"ask"` | When local changes block a checkout (including a new branch's), pull, merge, rebase, cherry-pick, revert or stash pop/apply: `ask` (a dialog in the TUI; the CLI and MCP fail and name `--autostash`), `always` (stash, run, pop) or `never` (refuse). See [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | The auto-stash also takes untracked files. |
| `general.initial_commits_in_graph` | `5000` | Commits the Log loads first (at least 500). Higher costs memory and drawing time on huge repositories. |
| `general.lazy_load_commits_in_graph` | `true` | Load older commits as you scroll near the end. Off: the Log stops at the initial count. |
| `general.commits_per_lazy_page` | `1000` | Commits per background page (at least 50). |
| `general.max_commits_in_graph` | `100000` | Where lazy loading stops (about 300 bytes per commit); `0` = no limit. |
| `general.auto_fetch_interval_minutes` | `5` | Background Fetch All every N minutes, 0 to 60; `0` = off. **Restart.** |
| `general.auto_fetch_interval_unit` | `"auto"` | The unit Settings shows the interval in: `minutes`, `hours` or `auto`. Display only: the interval is always `auto_fetch_interval_minutes` minutes. `auto` (and a config without the key) picks the largest unit that divides the minutes evenly (60 reads "1 hour", 45 "45 minutes"); a unit that does not fit is ignored. Settings writes both keys; an older GitPoulpi ignores the unit and still reads the minutes. |
| `general.fetch_on_tab_open` | `true` | Fetch All when a tab opens (skipped if GitPoulpi fetched that repository less than 60 s ago). |
| `general.post_quantum_tls` | `true` | Offers the hybrid post-quantum key exchange X25519MLKEM768 on GitPoulpi's own secure connections: hosting and issue trackers, AI providers, avatars, fonts and update downloads. On by default. Turn it off if a proxy or an old server refuses the connection. The traffic of git itself (SSH included) is not affected. A change applies from the next connection. The administrator step of an update (the copy installed in Program Files) never reads this file and always offers the hybrid group. |
| `general.auto_prune` | `true` | Fetches also prune remote-tracking branches that are gone. Not undoable: a pruned ref comes back on the next fetch if the branch reappears. Set `false` to keep them. |
| `general.auto_prune_tags` | `false` | A fetch also deletes the local tags the remote has deleted (only tags that were on it; a tag you never pushed is kept). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Refresh of the pull request / issue lists and the toolbar chip, 0 to 120; `0` = only on demand and on events. |
| `general.hosting_refresh_unit` | `"auto"` | The unit Settings shows the refresh in: `minutes`, `hours` or `auto`, read like `general.auto_fetch_interval_unit`. Display only. |
| `general.hosting_post_as` | `""` | The name messages to a host are posted as when the repository's token is a bot's (a GitHub App token), e.g. `my-app[bot]`: shown in every composer and used to recognize your own comments. Empty: asked from the host, else learned from the first post. A repository can override it (Settings, repository SSH and credentials). |
| `general.keep_submodules_up_to_date` | `false` | After a checkout or pull, `git submodule update --init --recursive` when a submodule is out of step. See [Submodules](submodules.md). |
| `general.default_branch_name` | `"main"` | First branch of a repository created with Init; empty lets git decide. Renames nothing. |
| `general.delete_orig_files_after_merge` | `false` | After a merge that lands, delete the `*.orig` backup files. |
| `general.optimistic_display` | `false` | "Show ref changes at once": a branch delete, rename, create or fast-forward and a tag create, move or delete show their expected result at once (the pill gone, moved or added, in italics as pending) until the real refs arrive; a failed action is taken back and the status line says so. An action on a pending ref is refused with the reason until then. Applies live. |
| `general.remember_tabs` | `true` | Reopen last session's tabs. Off, a launch inside a repository opens only that repository, and a launch outside one opens only Home. **Restart.** |
| `general.radar_enabled` | `true` | The [Radar](radar.md): its tab, palette commands, `Alt+R` and its background fetching. Off hides all of it and nothing is fetched for it. Applies at once; not shown in a build without the `radar` feature. |
| `general.startup_tab_in_repo` | `"current-repo"` | The tab a start opens on when the folder it starts in is inside a repository: `"current-repo"` (that repository's tab, opened if needed), `"last"` (the tab that was active at the last quit), `"home"` or `"radar"`. A repository given with `--repo` always opens its own tab. `"last"` is Home with `remember_tabs` off or when nothing is remembered; `"radar"` is Home when the Radar is off or not built. Read once at startup; needs a restart. |
| `general.startup_tab_outside_repo` | `"home"` | The tab a start opens on when the folder it starts in is not a repository (a user folder, for example): `"home"`, `"last"` or `"radar"`. `"last"` is Home with `remember_tabs` off or when nothing is remembered; `"radar"` is Home when the Radar is off or not built. Read once at startup; needs a restart. |
| `general.startup_tab_launcher` | `"last"` | The tab a start opens on when GitPoulpi is started from the desktop or Start menu shortcut it wrote (they pass `--launcher`), whatever the folder: `"home"`, `"last"` or `"radar"`. Wins over the two settings above. `"last"` is Home with `remember_tabs` off or when nothing is remembered; `"radar"` is Home when the Radar is off or not built. Read once at startup; needs a restart. |
| `general.group_worktree_tabs` | `true` | Keep the tabs of a repository's linked worktrees right after that repository's tab: when a worktree opens, when a worktree tab is dragged away (it snaps back next to its group; the repository tab is the group's head and its worktrees follow it) and when the setting is turned on. Off leaves tabs where you put them. |
| `general.undo_depth` | `100` | How many operations Undo can step back; `0` = unlimited. |
| `general.conflict_detection` | `true` | Proactive conflict detection: a badge on the Log when merging the current branch into the branch it started from would conflict, computed in the background (an in-memory merge: nothing in your files, index or refs changes). A repository can turn it off for itself (`[preferences] conflict_detection`). The base branches it compares with have their own lists: [`[conflict_prevention]`](#conflict_prevention-base-branch-lists). See [Resolving merge conflicts](merge-conflicts.md#conflict-prevention). |
| `general.dev_mode` | absent (automatic) | For people who build GitPoulpi from a checkout; never shown in Settings. Absent: on when the running exe sits in `<checkout>/target/<profile>/` (`Cargo.toml` and `crates/gitpoulpi-tui` next to `target`), or in the checkout's desktop workspace, `<checkout>/desktop/target/<profile>/`. `true` / `false` forces it. Dev mode only unlocks `ui.launcher_build`. |
| `general.journal_outside` | `true` | Record what a shell or an AI agent does to branches, tags, stashes and HEAD as entries of the undo history, marked outside, so `Ctrl+Z` can take it back. Edits to files are never captured. Needs `undo_enabled`. See [Undo and redo](undo-redo.md#changes-made-outside-gitpoulpi). |
| `general.undo_enabled` | `true` | `false`: no undo bookkeeping at all (fastest), the undo history is erased, the Undo/Redo buttons disappear. See [Undo and redo](undo-redo.md). |
| `general.active_profile` | `""` | Id of the `[[profiles]]` identity commits are made with. Empty, or a profile with a blank name or email: git's `user.name` / `user.email`. |
| `general.external_editor` | `""` | Command for a file's *Open in editor*, e.g. `code -r {file}`. Empty: VS Code when installed, else the system default. |
| `general.external_diff_tool` | `""` | Command for *Open in external diff tool*: `{local}` (committed / HEAD version), `{remote}` (working-tree / index version). Empty: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Command for *Open in external merge tool* on a conflict card (a binary, LFS or too large file): `{base}`, `{local}` (A, current), `{remote}` (B, incoming) and `{merged}` (the file the tool writes the result to; GitPoulpi stages it when the tool exits successfully). Empty: `git mergetool --no-prompt`. |
| `general.file_explorer` | per OS | Command for *Show in folder*: `{path}` (the file), `{dir}` (its folder). Defaults: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

The three command templates are split into arguments first (`"..."` groups a
word), then the placeholders are filled in, so paths with spaces stay one
argument. No shell is involved.

```toml
[[profiles]]                # commit identities (Settings > Profiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` in `config.toml`

The few `[ui]` keys that are the same whichever interface you use: external tools of this machine, the identity of this installation, which network services are asked for avatars, and the defaults of `log --format mermaid`. They are read from `config.toml` only; the other `[ui]` keys are in [`tui.toml`](tui-toml.md#ui-in-tuitoml).

**Opening a folder elsewhere**

| Key | Default | Values and effect |
|---|---|---|
| `ui.open_in` | *(absent)* | The [Open in](open-in.md) list, an array of tables `[[ui.open_in]]` with `label` and `command`. Absent means "not configured yet": the list is computed from the legacy `ui.terminal_launch*` keys (a non-`auto` value becomes the first entry), the OS file explorer, the multiplexers and terminals detected from the environment (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) and the editors found on `PATH`. The first save from Settings writes the list. `open_in = []` is an empty list. Not settable with `config set` (edit the file). |
| `ui.open_in_default` | `""` | Label of the entry "Open in default" runs; empty or unknown means the first entry. |
| `ui.terminal_launch` | `"auto"` | Legacy, see below and [Open in](open-in.md). How the old *Terminal here* opened a terminal: `auto` (the `ui.launch` preset, else `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), a preset, or `custom`. |
| `ui.terminal_launch_command` | `""` | The `custom` template; `{repo}` is the folder. |

**`ui.open_in` commands** are split into arguments first (whitespace, `'...'`, `"..."`), then the variables are substituted inside each argument, so a folder with spaces stays one argument; no shell is involved unless the command starts one (`sh -c '... "$GITPOULPI_CWD"'`). Variables: `${cwd}` (the tab's folder), `${repo}` (repository root), `${name}` (folder base name), `${branch}` (empty when detached), `${web_url}` (the `origin` remote's web page when it is a GitHub or GitLab project, else empty; an entry using it refuses to run when empty), `${env:NAME}` (empty when unset). The old `{repo}` still means `${cwd}`. Any other `${...}` is an error naming it. Example:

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

Legacy: `ui.terminal_launch` and `ui.terminal_launch_command` are still read (they seed the list while `ui.open_in` is absent: `custom` becomes "Terminal (custom)" with `{repo}` rewritten to `${cwd}`, a preset id becomes that preset) but are superseded by `ui.open_in`.

**Image editors**

| Key | Default | Values and effect |
|---|---|---|
| `ui.image_editors` | *(absent)* | The "Edit in" image editors, an array of tables `[[ui.image_editors]]` with `label` and `command`. Absent means "not configured yet": the list is the editors detected on this machine (programs on `PATH`, Flatpak installs, known install folders on Windows, `/Applications` on macOS), then the OS default app. The first save from Settings writes the list. `image_editors = []` is an empty list. Not settable with `config set` (edit the file). |
| `ui.image_editor_default` | `""` | Label of the editor "Edit in default" runs; empty or unknown means the first entry. |

**`ui.image_editors` commands** are split into arguments first (whitespace, `'...'`, `"..."`), then the variables are substituted inside each argument, so a path with spaces stays one argument; no shell is involved. Variables: `${file}` (the image's absolute path), `${dir}` (its folder), `${name}` (its file name), `${repo}` (the repository root, empty for a temp copy), `${env:NAME}` (empty when unset). Any other `${...}` is an error naming it. An image that is not the working-tree file (a commit's version, the index, a deleted file) is opened as a **read-only temp copy**, so an editor cannot touch the repository. Editors with no command line (Affinity Photo from the Microsoft Store, some Photoshop installs) are not in the presets: write a custom entry. Example:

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

**Launcher and identity**

| Key | Default | Values and effect |
|---|---|---|
| `ui.logo_color` | `""` | Colorway of the logo in the About window, a slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); empty or unknown means the build's default (`lavender`). Written when you click the logo or pick a color in About. |
| `ui.command_alias` | `""` | The name of the command that starts GitPoulpi from a terminal, for example `gp` (Settings > Launcher, `gitpoulpi alias create`). Empty: none. Letters, digits, `-`, `_` and `.` only. It is only the name the **Create: command alias** button uses; nothing exists until you create it. |
| `ui.command_alias_add` | `""` | The name of the second command, for example `gpa`, that runs `gitpoulpi --add`: it opens the current folder as a new tab of the GitPoulpi that is already running (Settings > Launcher, `gitpoulpi alias create gpa --add`). Empty: none. Same name rules; created together with `ui.command_alias` by the **Create** button. |
| `ui.launcher_build` | `"current"` | Dev mode only (see `general.dev_mode`; shown in Settings > Launcher only then, ignored otherwise). `"current"`: shortcuts and the command alias start the build that made them. `"newest"`: they start the most recently built of `target/dist` and `target/release` of the checkout (for the desktop program, of `desktop/target/dist` and `desktop/target/release`: never a terminal build), decided at each click, and starting either build never rewrites them. |

**Avatar lookup**

| Key | Default | Values and effect |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Lookup order: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. A GitLab host is only asked through a connected profile. |

**Mermaid defaults** (`log --format mermaid`; the Log's Copy as Mermaid gitGraph remembers its choices from the popup)

| Key | Default | Values and effect |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Detail of the Log's Copy as Mermaid gitGraph: `structure`, `refs`, `subjects`, `full` (remembered from the popup; the default of `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Direction of that graph: `lr` (left to right) or `tb` (top to bottom). |
| `ui.mermaid_fence` | `false` | Wrap the copied Mermaid script in a `mermaid` code fence. |
| `ui.mermaid_subject_width` | `40` | Commit subjects are cut to this many characters in the Mermaid ids (`subjects`, `full`). |

## `[editor]`

| Key | Default | Values and effect |
|---|---|---|
| `editor.tab_size` | `4` | Columns per tab stop, 1 to 8 (editor and diffs). |
| `editor.eol` | `"auto"` | Line ending the built-in editor writes: `auto` (keep the file's), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Language colors in the editor. |
| `editor.line_numbers` | `true` | Line numbers in the editor and the diffs. |
| `editor.follow_selection` | `true` | With the editor open, selecting another file in the right pane opens it in the editor (asking to save first); a file of a commit leaves the editor for its diff. |

## `[git]`, `[credentials]`, `[ssh]`

| Key | Default | Values and effect |
|---|---|---|
| `git.pull_mode` | `"merge"` | What Pull (button, `Ctrl+G p`, `Git: Pull`) does: `merge` (fast-forward when possible), `ff_only`, `rebase`. Always passed to git explicitly. The old `fetch_all` reads as `merge`. |
| `git.push_behavior` | `"direct"` | `direct` pushes to the default remote; `ask` shows the remote menu first. |
| `git.push_group_preflight` | `true` | Before pushing a branch to several remotes, check every target first (`ls-remote`, plus a fetch of that remote only when it differs), so a problem on a later remote is found before the first push. |
| `git.commit_graph_maintenance` | `true` | Keep git's commit-graph file (`objects/info/commit-graph`, the single file libgit2 reads too) of each open repository current: the daemon writes it with `git commit-graph write --reachable --changed-paths` when it is missing or a branch tip is not in it (new commits, a fetch), a few seconds after a request for the repository, at a low priority, one write at a time, never over another writer's lock. Respects `core.commitGraph = false`. `false`: never written by GitPoulpi. Default on because git itself keeps the file by default (`gc.writeCommitGraph`) and it is a cache, not a setting: nothing in your config changes. Live. |
| `git.merge_fast_forward` | `"never"` | What a merge you start (branch menu, drag and drop, palette, `gitpoulpi merge`) does when the branch could be fast-forwarded: `never` always makes a merge commit (`--no-ff`), `allowed` fast-forwards when possible (git's default, `merge.ff` applies), `only` fast-forwards or refuses. A repository's own choice (Settings > Merge options, `merge_fast_forward` in its `repo-state.toml`) wins; the CLI's `--ff`, `--no-ff` and `--ff-only` win over both. Live. |
| `git.default_encoding` | `"utf-8"` | Encoding for text that is **not** valid UTF-8 (file contents, blame, diffs, commit messages without an `encoding` header): any WHATWG label (`windows-1252`, `shift_jis`, ...). Display only; staging never re-encodes. A repository can override it. |
| `git.lfs_enabled` | `true` | Show and drive Git LFS. A repository can override it. See [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Before a pull or push of a repository that uses LFS, install its LFS filters / pre-push hook (`git lfs install --local`, this repository only) when missing. See [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Not used*: a repository's `core.autocrlf` / `core.eol` are git's own settings, edited in Settings > Git & encoding (or `gitpoulpi repo-config`). The same goes for `core.fsmonitor` and `core.untrackedCache` (the page's switches write `true` or remove the key). |
| `credentials.https_mode` | `"credential_helper"` | HTTPS authentication for fetch, pull, push, clone: `credential_helper` (git's), `prompt` (ignore helpers; git asks on a terminal, so it fails in the background daemon), `none` (public remotes only). Old `encrypted_file` values read as `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Type made by *Generate key pair*: `ed25519`, `rsa` (4096 bits), `ecdsa` (NIST P-256); the file is `gitpoulpi_<type>`. SSH itself always uses your ssh-agent and ssh config. |
| `ssh.private_key_path`, `ssh.public_key_path` | unset | Recorded by *Generate key pair*. When `ssh.private_key_path` is set, fetch, pull, push and clone run git with `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`; `ssh.public_key_path` does the same (ssh picks the matching agent key) when the private path is empty. A `GIT_SSH_COMMAND`/`GIT_SSH` in the environment or a `core.sshCommand` in git config (the per-repository pin, `gitpoulpi ssh-command set --key`) wins. Read before each transfer, so changes apply to the next one. |

## `[git_backend]` (which implementation does the git work)

Settings > **Git backend**. Live: the daemon reads these with every request, so a
change applies to the next operation without a restart (a `--backend` flag the
daemon was started with still wins for the main backend).

```toml
[git_backend]
main = "system-git"           # absent: general.default_backend, else libgit2

[git_backend.operations]
status = "libgit2"            # absent or "inherit": the main backend
```

| Key | Default | Values and effect |
|---|---|---|
| `git_backend.main` | unset (libgit2) | `libgit2` (in process, no process for most reads; it still hands what it cannot do exactly like git to the `git` program), `system-git` (the installed `git`) or `wsl` (git inside a WSL distribution, Windows only, see [Git in WSL](#git-in-wsl)). The older words `git2` and `system` are accepted. |
| `git_backend.wsl_distro` | `""` | The WSL distribution `wsl` runs git in, as `wsl --list` names it; empty: WSL's default distribution. A repository's own value wins. |
| `git_backend.operations.repository` | `"inherit"` | Opening and creating repositories (no repository yet, so a repository's own choice does not apply). |
| `git_backend.operations.status` | `"inherit"` | Status and the rebase state. libgit2 still uses `git` in an LFS repository and while a rebase is in progress. |
| `git_backend.operations.log` | `"inherit"` | The Log, commit messages and stats, reflog, mailmap names. libgit2 still uses `git` for a path-filtered log. The total commit count is `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Diffs. libgit2 still uses `git` for working-tree and index diffs in an LFS repository. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | File contents, tree listings, tree search, LFS pointer lists. |
| `git_backend.operations.refs` | `"inherit"` | Branch, tag, remote, stash, worktree and submodule lists; revision lookup, merge bases, ahead/behind. |
| `git_backend.operations.conflicts` | `"inherit"` | Conflict lists and stages, conflict prediction. Once there are conflicts, listing them and the 3-way merge of a file use `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, discard. Hunks and lines, and everything in an LFS repository, use `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. With commit hooks, or when finishing a merge, cherry-pick or revert, libgit2 hands the commit to `git`. |
| `git_backend.operations.branches` | `"inherit"` | Create, rename, delete, set upstream, fast-forward. Fast-forwarding the checked-out branch, and everything in an LFS repository, use `git`. |
| `git_backend.operations.tags` | `"inherit"` | Create, delete, annotate, move tags. |
| `git_backend.operations.reset` | `"inherit"` | Reset: only `soft` is done by libgit2; `mixed` and `hard` always use `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword and amend. |
| `git_backend.operations.config` | `"inherit"` | The repository's git config, its SSH command, remote URLs (a remote with no URL yet uses `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | The undo history's snapshots; the undo history itself tries libgit2 first whatever is chosen. |

Each `git_backend.operations.*` key above takes `inherit`, `libgit2`, `system-git` or
`wsl` (Windows only).

The families only a git program does take `inherit`, `system-git` or `wsl` (Windows
only); `libgit2` is accepted but never answers for them. `inherit` uses the main
backend when it is a git program (`system-git` or `wsl`), else `system-git`.

| Key | Default | What it covers |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, remote checks and remote refs. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, a tracking branch checked out, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick and revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktrees. |
| `git_backend.operations.submodules` | `"inherit"` | Submodules. |
| `git_backend.operations.rewrite` | `"inherit"` | History rewrite, split commit, mailmap edits. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Patch files, `git am`, hunk discards. |
| `git_backend.operations.file_history` | `"inherit"` | The File History. |
| `git_backend.operations.patch_ids` | `"inherit"` | Patch-id equivalence (`git cherry`). libgit2's patch-id is not the one git compares. |
| `git_backend.operations.remotes` | `"inherit"` | Add, rename, remove remotes. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Conflict resolution. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Sparse checkout. |
| `git_backend.operations.file_edits` | `"inherit"` | Ignore, attribute and line-ending edits, deleting files. |
| `git_backend.operations.recovery` | `"inherit"` | Interrupted operations, the index lock, lost commits. |

`gitpoulpi config set` refuses `wsl` off Windows; a file that names it (synced from
a Windows machine) still loads, and there system git does that work. The
`--backend` flag knows only `git2` and `system`.

A repository overrides these in its `repo-state.toml` (`[preferences.git_backend]`,
same shape). Strongest first: the repository's choice for the operation, the
repository's `main`, the global choice for the operation, the global `main`.

### Git in WSL

`wsl` runs git inside a Linux distribution of the Windows Subsystem for Linux. It
needs WSL, a distribution, and git 2.34 or newer in it; otherwise each operation
sent there fails with a message saying what is missing, and Settings does not
offer the choice. GitPoulpi starts one `wsl.exe` per distribution for all its git
commands (starting `wsl.exe` costs far more than most git commands), running a
small helper it copies to `~/.cache/gitpoulpi/` in the distribution on first use.
WSL 1 and WSL 2 distributions both work: GitPoulpi only talks to `wsl.exe`. For a
repository on a Windows drive, WSL 1 is usually the faster of the two for git (it
reads the drive directly, where WSL 2 goes through a file-sharing layer); for a
repository inside the distribution's own file system, WSL 2 is.

| Topic | What happens |
|---|---|
| Paths | Windows paths become WSL paths and back: `C:\x` is `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (or `\\wsl$\...`) is `/x` in that distribution. A repository inside another distribution, or on a network share, cannot be reached. |
| Line endings | Git for Windows usually sets `core.autocrlf` in its own config, which git in WSL does not read. For a working tree on a Windows drive, GitPoulpi hands git in WSL the Windows `core.autocrlf` and `core.eol` as its system config, so both see the same files; your WSL `~/.gitconfig` and the repository's own config still win. |
| File modes | On a Windows drive files show as executable to Linux; repositories made by Git for Windows have `core.filemode = false`, which git in WSL follows. A repository made by git in WSL on a Windows drive gets the same answer from git itself. |
| One side per repository | Git for Windows and git in WSL record different file details in the index, so after one refreshes it the other re-reads every file. Keep a repository on one side: Settings and the log warn when a repository's index operations are split between the two. |
| Remotes and config | Values written to the repository's config keep their spelling, so Windows tools can still use them: a remote added as `C:\x\repo.git` stays so, and git in WSL reaches it through a URL rewrite GitPoulpi hands it for each network command (Git LFS's `file:///C:/...` form too). Other config values holding Windows paths (a credential helper or hook command, a signing key, an `lfs.url`) are not translated. |
| Index refresh | Before the commands that trust the index's file details without checking them (`reset`, `read-tree`, `sparse-checkout`), GitPoulpi refreshes the index for git in WSL, so details Git for Windows recorded do not make it refuse a file as modified. |
| Worktrees | A worktree created by git in WSL records Linux paths in its `.git` file, which Windows tools cannot follow (and the other way round). |
| Reftable | A repository using the reftable format needs git 2.45 or newer in the distribution. |
| Credentials | Git in WSL uses the credential helper of its own config. To share Git for Windows's Credential Manager, set in WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. A repository's own sign-in set in GitPoulpi still applies, its program paths translated. |
| SSH | The distribution's own `ssh`, keys and agent. A key file on a Windows drive is usually refused by ssh there (its permissions look too open). |
| Hooks, LFS, signing | Hooks run in Linux (with Linux tools); Git LFS needs `git-lfs` installed in the distribution; signing uses the distribution's `gpg` or ssh. |

## `[[integrations]]` (hosting and issue trackers)

Written by Settings > Integrations or `gitpoulpi hosting integrations add`. Every
kind has a client (personal tokens only, no OAuth).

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

A self-hosted server can be plain http: `url = "http://localhost:3000"` is kept
as typed (the scheme and port reach every request, and a remote on that host
matches the profile). A token sent over plain http travels unencrypted, so use
http only on a local or trusted network.

`kind` also accepts `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` and `gerrit`
(Gitea and Forgejo share one client; a Forgejo profile defaults to `https://codeberg.org`). Jira,
Trello, Linear, YouTrack and Redmine are issue trackers only; Gerrit is review only (its changes are the
pull requests, it has no issues). Bitbucket Cloud has no issue tracker.

`account` is the non-secret identity next to the token, empty and omitted for
most kinds: the Atlassian account email for `jira_cloud` and `bitbucket` (an
empty Bitbucket account means a workspace or repository access token, sent as a
Bearer), the API key for `trello`, the user name for `gerrit` (the token is its HTTP
password, sent as HTTP basic). The token itself stays the only secret. For
`azure_devops` the `url` is `https://dev.azure.com/<organization>`; an
`https://<organization>.visualstudio.com` URL is read as the same organization.
For `azure_devops_server` it is the collection root, such as
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (the connected account) and `ssh` (the profile's key choice) are written
for you. The token comes from `GITPOULPI_TOKEN_<ID>` (id uppercased,
non-alphanumerics as `_`), else the stored token, else your credential helper
for that host when only one profile uses it (GitHub and GitLab profiles only: the
other kinds never read the credential helper). Details: [Hosting and issue-tracker
integrations](hosting-integration.md). The old `[[hosting]]` table is *not used*.

For `local_markdown` (a folder of Markdown notes as the issue source) `url` is the
folder, relative to each repository or absolute, and there is no token. Its
optional `[integrations.local]` table sets `statuses` (the board's column order,
default `todo`, `doing`, `done`), `done_status` (default `done`),
`reference_prefix` (`LOC` shows `LOC-12`) and `me` (who "assigned to me" means).
See [Local issues and Obsidian](local-issues.md).

### `git_https` (use this account for git over HTTPS)

Optional key of a code-host profile, `false` (and omitted) by default:

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull and push of https:// remotes on gitlab.example.com sign in with this token
```

On, every repository with an `https://` remote on the profile's host uses the
profile's token for git instead of the system credential helper (no Git
Credential Manager window). Precedence, highest first: the repository's own
`repo-auth` HTTPS setting, then this default, then the system helpers.
`gitpoulpi repo-auth show` names the effective source (`https_source`:
`repository`, `integration_default` or `system`, and `https_source_text`, for
example `integration default: gitlab`). The same refusals as an explicit
`repo-auth set --https integration:<id>` hold: the token is sent only to the
profile's own host, only over `https`, and a profile that is disabled, not
trusted or without a token refuses the transfer instead of falling back to the
machine's credentials. A repository whose remotes are ssh, on another host or on
plain `http` is not affected. Only one profile per host can have it on: turning
it on for a second one is refused (a hand-edited file with two is read as the
first in file order, and `repo-auth show` warns). Set it with
`gitpoulpi hosting integrations git-https <id> --enabled on|off` or in
Settings > Integrations (the checkbox of a connected profile). A repository that
also has remotes on another host should keep an explicit `repo-auth` setting:
under the default, that other host gets no credential from this profile and no
prompt.

### `[integrations.radar]` (account-wide lists)

Optional table of a code-host profile (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; not Bitbucket Cloud). Absent
means every key off. Written by `gitpoulpi hosting integrations radar`; read by
`gitpoulpi hosting radar` and the Radar, and edited in Settings > Integrations (the Radar block of a connected profile).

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

| Key | Default | Meaning |
|---|---|---|
| `review_requests` | `false` | Open requests that ask for your review, whether or not the repository is cloned |
| `open_requests` | `false` | Every open request of your own namespace and of each org or group you belong to (or of `namespaces`), never "everything the token sees" |
| `include_drafts` | `false` | Draft requests are left out of these lists unless this is on |
| `assigned_issues` | `false` | Open issues assigned to you, every repository |
| `namespaces` | `[]` | Which repositories every list keeps (review requests, assigned issues, open requests); empty means no limit, and `open_requests` then searches your own namespace plus every membership (GitHub: at most 12 are searched, GitLab: 10 groups and 10 owned projects, Gitea, Forgejo and Gerrit: 10). An entry matches a repository's full path (`group/sub/project`, Azure DevOps `Project/repo`, Bitbucket Data Center `KEY/repo`) when it equals it or is a path prefix ending at a `/`: `orbit` keeps `orbit/products/x`, not `orbitx/y`; case is ignored. Settings shows one entry per line; an older file may hold one comma-separated string (`"orbit, formation"`), which still loads and is saved back as a list |
| `namespaces_regex` | `false` | Read each `namespaces` entry as a regular expression matched against the full repository path, as you write it (so `^orbit/(products\|infra)/` anchors at the start; without `^` or `$` it matches anywhere in the path; add `(?i)` to ignore case). `open_requests` then searches your memberships and the expressions filter the rows. An invalid expression is shown under the field in Settings and not saved; in a hand-edited file it leaves the lists empty with a note |
| `review_mode` | `"ask"` | What reviewing a request whose repository is not cloned does: `ask`, `clone` (clone it, then review) or `api` (review through the host's API) |

The answers are cached per profile in `radar-account.json` next to
`config.toml` for five minutes; the file is a cache, safe to delete.

### The trust store (not in `config.toml`)

What each integration and API-key AI profile was trusted for (its address, the
account id, a pinned certificate key, whether plain http was allowed) lives in
`trust.toml` in the user-only private data folder (`<data>/private/trust.toml`:
`%APPDATA%\GitPoulpi\private\` on Windows, `~/.local/share/gitpoulpi/private/`
on Linux). It is deliberately not part of `config.toml`: whoever can edit the
configuration must not be able to widen trust by editing it. Change it with
`gitpoulpi hosting integrations trust` and `gitpoulpi ai trust` (see
[the security check](hosting-integration.md#the-security-check)); the file is
rewritten by GitPoulpi, not by hand.

## `[mcp]` (what AI agents may do)

| Key | Default | Values and effect |
|---|---|---|
| `mcp.allow_mutations` | `false` | Off: MCP tools that change anything are refused; reads, `ui_*` and proposals keep working. `true` lets agents change the repository. |
| `mcp.mutation_allowlist` | `[]` | Non-empty: only these tool names may change things (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: refuse the `ui_*` tools that move your window (not `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (the window shows a chip you confirm), `auto` (applied unless you are busy), `off`. `--ui-control` on the server command overrides it per agent. Also applies to `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | Allow `ui_propose_*` / `gitpoulpi ui propose`: pre-filled dialogs you confirm yourself. |
| `mcp.allow_history_purge` | `false` | Only in `config.toml` (no Settings row). `true` lists the tool `rewrite_purge` for agents (it still needs `allow_mutations`). Off, an agent does not see the tool at all: a purge deletes the old history of a history rewrite, the undo of it and its reflogs for good. The CLI and the TUI are not gated by it. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (and its `gitpoulpi-mcp` alias) refuse to start, with a message naming this key. Settings > Agents & MCP > *MCP server*. Read when an agent starts the server. |
| `mcp.bind` | `"127.0.0.1:8808"` | The address `--http` listens on when you give none (`--http ADDR` / `--bind` win). Loopback only unless `--allow-remote`. Empty or the old `"stdio"` mean the default. Settings > Agents & MCP > *MCP server port* edits the port and keeps the host. |
| `mcp.http_auth` | `true` | `--http` answers only a request with `Authorization: Bearer <token>` (the token of `gitpoulpi mcp token`). `false` removes the check; the server then warns on stderr, and `--allow-remote` is refused. Settings > Agents & MCP > *HTTP authentication*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (a certificate generated once under the private data folder, its SHA-256 fingerprint printed at start) or `files` (`tls_cert` and `tls_key`). With TLS on, the server terminates TLS itself and no plain listener exists. Settings > Agents & MCP > *TLS*. |
| `mcp.tls_cert` | `""` | PEM certificate chain used with `tls = "files"`. |
| `mcp.tls_key` | `""` | PEM private key used with `tls = "files"`. |
| `mcp.behind_proxy` | `false` | You state that a tunnel or reverse proxy in front of the endpoint carries the encryption. It cannot be checked from inside the server, so `--allow-remote` without TLS needs it set. The hop between the proxy and the server is plain text on that network. Settings > Agents & MCP > *Behind a tunnel or reverse proxy*. |
| `mcp.allow_sensitive_staging` | `false` | Only in `config.toml`. Off, the MCP stage tools do not offer `allow_sensitive`, and a stage that would add a flagged file (see `[privacy]`) is refused with a message telling the agent to ask you. On, an agent may pass `allow_sensitive`. The CLI and the TUI are not gated by it: they ask you. |

`allow_mutations`, `mutation_allowlist` and `allow_ui` gate the MCP server only;
the CLI is your own shell and is not gated by them. See [MCP and
agents](mcp-and-agents.md#permissions).

## `[ai]` (built-in AI, off by default)

| Key | Default | Values and effect |
|---|---|---|
| `ai.enabled` | `false` | The switch. Off, nothing AI shows anywhere and nothing is sent. |
| `ai.default_profile` | `"default"` | Id of the profile actions use when they name none. |
| `ai.global_instructions` | `""` | Text added to every action's prompt. May use `${repo}`, `${uilang}`, ... (see [AI > Prompt variables](ai.md#prompt-variables)); same for the per-action and repository instructions. |
| `ai.actions.<action>.profile` | `""` | Profile for one action; empty = the default. Actions: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. A workspace (`workspaces.toml`, `[workspace.ai_instructions]` and `[workspace.ai_overrides.<action>]`) and a repository can add to or replace these instructions: see [AI](ai.md#instructions). |
| `ai.actions.<action>.instructions` | `""` | Text added for that action only. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` or `no`: whether the local agent of a code review draft works inside the repository for that run, overriding the AI profile's `workdir`. A repository can set its own (`gitpoulpi ai review-context --repo`). See [AI > Review context](ai.md#review-context). |
| `ai.review.include_claude_md` | `true` | Give a code review draft the repository's `CLAUDE.md` (root, read at the branch the request targets; cut at 200 KB). |
| `ai.review.include_agents_md` | `true` | Same for `AGENTS.md`. |
| `ai.review.extra_file` | `""` | One more file for a code review draft: a path relative to the repository root, an absolute path, or a link to a file of a code host (read through the matching integration profile, else anonymously). All the files together are cut at 200 KB. |
| `ai.privacy.redact_secrets` | `true` | Replace every secret the scanner recognizes in a request (a token, a private key block, a password in a URL, a `password = ...` value that looks random) with `[REDACTED:<rule>]` before it leaves. Settings > AI shows a red warning while it is off. |
| `ai.privacy.exclude_sensitive_files` | `true` | Leave out the diff of every file matching `privacy.sensitive_patterns` from what is sent. A local agent that works in the repository folder can still read files itself: see [AI > Privacy](ai.md#privacy). |
| `ai.limits.conflict_bytes` | `40000` | Most bytes one merge conflict (its base, current and incoming blocks together) may be when "Suggest a resolution" sends it. Over it, GitPoulpi does not fail: it warns, and offers *Send anyway* (this request only), *Open setting* and *Cancel*; a conflict is never cut. The limit is GitPoulpi's own guard, not the model's: raise it when your model has the room. Kept between 1000 and 50000000; settable in Settings > AI > Limits. The other caps below work the same way and are all in that group. |
| `ai.limits.diff_bytes` | `200000` | Most bytes of the diff a message for a commit, an explanation, a stash name, a pull request description, a commit plan or a commit split may carry, and of the whole diff of a code review. Over it nothing is cut silently: in the TUI *Over the AI limit* offers *Send all* (this request only, nothing cut), *Send truncated* (the end is left out, as before), *Open setting* and *Cancel*; the CLI and MCP truncate and report it in `truncated` (`--send-all` sends everything). Kept between 1000 and 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Most bytes of one file's diff in a code review. Over it, the same question and the same two answers; *Send truncated* shortens that file with a visible note. Same range. |
| `ai.limits.review_text_bytes` | `200000` | Most bytes of the description of the reviewed pull request. Over it, *Send truncated* cuts the description with a `[text cut]` note. Same range. |
| `ai.limits.review_threads_bytes` | `200000` | Most bytes of the list of review comments that already exist (given so the model does not repeat them). Over it, *Send truncated* cuts the list. Same range. |
| `ai.limits.review_context_file_bytes` | `200000` | Most bytes of one project context file (`CLAUDE.md`, `AGENTS.md`, the extra file) given to a code review. Over it, *Send truncated* shortens the file with a note. Same range. |
| `ai.limits.review_context_bytes` | `200000` | Most bytes of all the context files together. Over it, *Send truncated* shortens the file that crosses it and leaves out the ones after it. Same range. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Most bytes of everything a drafted reply (or issue description) is given besides your own text: the item and its conversation. Over it, the oldest comments are left out first and the cut is reported in `truncated`. Same range as the other byte limits. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Most bytes of one repository file given to a drafted reply. Used when the AI reads the repository. Same range. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Most bytes of the repository map given to a drafted reply. Used when the AI reads the repository. Same range. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Most search hits kept per search term of a drafted reply. Used when the AI reads the repository. Kept between 1 and 200. |
| `ai.limits.hosting_reply_terms` | `8` | Most search terms a drafted reply looks up. Used when the AI reads the repository. Kept between 1 and 50. |
| `ai.limits.<limit>_enabled` | `true` | Whether the limit of the same name applies, one key per limit above (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): the checkbox just before its number in Settings > AI > Limits. `false` means no limit for that input: it is sent whole, nobody is asked and nothing is reported as cut (the CLI and MCP included). The number stays in the file, so `true` brings the same limit back. Absent means `true`. |
| `ai.hosting_reply.base_prompt` | `""` | The base prompt of the two writing actions (`hosting_reply`, `issue_body`). Empty uses the built-in one; text here replaces it, and the instruction levels still follow it. Edited in Settings > AI > Replies on a host. |
| `ai.hosting_reply.read_repository` | `false` | Whether "Let the AI read the repository" starts checked. Off by default: the repository is read only when you check it for that use. A local agent or an API profile then reads it as described in [the AI chapter](ai.md#repository-access). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Keep a local agent's session between two replies when its harness supports it. Takes effect once the AI may read the repository. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | How long a repository context built for a reply is reused. Kept between 1 and 1440. Takes effect once the AI may read the repository. |
| `ai.sent_preview.<action>` | `true` | One key per action (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): show "What is sent" before the request goes out. The dialog's "Don't show again for ..." writes `false`; Settings > AI > *Show what is sent before...* turns them back on. `rewrite_script` and `rewrite_rules` are accepted but have no effect: the history rewrite dialogs always show their own pane. `worktree_name` is accepted but has no effect either: it sends only what you typed in the Create worktree dialog and the local branch names. |

A repository's own `[preferences.ai_review]` table (in its `repo-state.toml`, or the entry of a repository that is
not cloned in `remote-reviews.toml`) takes the same keys, all optional, plus `no_extra_file = true`: no extra file for
that repository, whatever `ai.review.extra_file` says. An unset key, an unset `extra_file` and a missing
`no_extra_file` inherit the global value; setting `extra_file` to a file clears the switch and the other way round.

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

`harness` picks the suggestions Settings > AI offers (headless arguments,
options, model flag and list, environment variables) independently of
`command`; both keys are omitted from the file when empty. Environment values
are never logged and are hidden in Settings when they look like secrets.

Settings > AI offers presets for `harness`/`command`/`args`/`env` (the common agent CLIs, with
their headless flags, model flag and useful environment variables) and for `kind`/`base_url`/`model` (the
hosted and local HTTP providers); see [AI > Configure](ai.md#configure-the-ai).

A profile named *Default* is created when there is none. Old `[[ai.presets]]` /
`[ai.defaults]` files are migrated on load and kept in `[[ai.legacy_presets]]`.
Everything else: [AI assistance](ai.md).

## `[repos]`, `[session]`

| Key | Default | Values and effect |
|---|---|---|
| `repos.clone_root` | `""` | Where the Clone dialog starts; empty = `%USERPROFILE%\source\repos` or `~/src`. |
| `repos.clone_start_source` | `"last"` | The source the Clone dialog opens on: `last` (default, or empty) = the one it showed when it was last closed, `url` = always Clone with URL, or an integration profile id (`id` in its `[[integrations]]` entry). A profile that is gone, disabled or not connected falls back to Clone with URL. The last source itself is state, kept in `clone-source.toml` in the config folder, not here. |
| `repos.browse_root` | `""` | Where Browse opens; empty = the last folder chosen, then home. |
| `repos.show_hidden` | `false` | The folder picker shows hidden folders (`Alt+H` toggles and saves it). |
| `repos.show_siblings` | `false` | The folder picker's left tree also lists the other folders of every open level, as a real hierarchy (`Alt+S` toggles and saves it). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Where GitPoulpi keeps what it remembers about one repository (ref filters, fold state, the personal workflow override, the hosting cache): `in_git_dir` = `<git dir>/gitpoulpi` (shared by all worktrees, never shows in `git status`), `in_worktree` = `<repo>/.gitpoulpi` (the only place a team can commit `workflow.toml`), `user_data` = `<OS data folder>/repos/<name>-<id>` (`%APPDATA%\GitPoulpi\data` on Windows, `$XDG_DATA_HOME/gitpoulpi` on Linux, `~/Library/Application Support/GitPoulpi` on macOS). The old value `".gitpoulpi"` still means `in_worktree`. Changing it moves nothing back: data found in a legacy `<repo>/.gitpoulpi` is moved to the chosen place the first time it is needed. |

## `[log]` (the application log)

What the Activity Log's "Application" tab shows and "Copy diagnostics" quotes. Details: [When something fails](troubleshooting.md#when-something-fails).

| Key | Default | Values and effect |
|---|---|---|
| `log.level` | `"info"` | The most verbose line that is recorded: `error`, `warn`, `info`, `debug` or `trace`. The level box in the Activity Log changes it (and saves it here). |
| `log.retention_days` | `7` | Days of log files kept, today included: 1 to 3650, ten years (a larger or smaller value is clamped). Always a number of days, whatever unit Settings shows it in. Older files are deleted when GitPoulpi starts. A day's file is also capped by `log.max_file_mb`, so the worst case is about `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | The unit Settings shows `log.retention_days` in: `days`, `weeks`, `months`, `years` or `auto`. Display only, it never changes how long files are kept. A week is 7 days, a month is 30 days (not a calendar month, so the same number of days whenever it is applied) and a year is 365 days. `auto`, and a config written before this key existed, picks the largest unit that divides the days evenly (14 days read "2 weeks", 45 days "45 days"). A unit that does not divide the days (`retention_days = 10` with `weeks`) is ignored and the days are shown. Settings writes both keys; an older GitPoulpi ignores the unit and still reads the days. |
| `log.max_file_mb` | `5` | A day's file is rotated to one `.old` backup at this size, so a day never takes more than twice this. |
| `log.max_file_unit` | `"auto"` | The unit Settings shows the size in: `mib`, `gib` (1024 MiB) or `auto`. Display only: the size is always `max_file_mb` MiB, 1 to 1024. |
| `log.timings` | `true` | The Activity Log's Git operations tab shows how long each operation took (`Push - 123 ms`: open a repository, refresh, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). The durations are measured by the window, from the request to the daemon's answer, so they include the IPC round trip. Off hides the durations and the entries for successful operations. Failures are always listed. |
| `log.extended` | `false` | "Use extended logging": the Git operations tab also lists the background operations (the periodic refresh that polls the status, auto-fetch) with their durations. They are always written to the application log at `debug` level. |
| `log.git_timings` | `false` | "Show git timings in the Activity Log": every git call of the window is listed with the backend that ran it (`git2`: libgit2, with system git behind it for what libgit2 does not do; `system`: system git; `wsl`: git in WSL), each git process with the git that ran it (`system git` or `wsl`), its arguments and duration, the time in process, the operation it belongs to and the round trip. Each call is a line of the application log (the Activity Log's Application tab); the Git operations tab gets one entry per action (its calls) and one per refresh after an action (the time from the action's answer to the repaint, split into the wait, the reads and the drawing, then each read). A process's duration runs to the start of the next one, so it includes reading its output. Applies live. |
| `log.commit_count` | `"system-git"` | How the status line's `loaded / total` learns the total. `"system-git"` runs `git rev-list --count` (one process, fastest on a normal machine: git reads the commit-graph file). `"libgit2"` counts in-process with a libgit2 revwalk and spawns nothing: pick it where starting a process is slow; on 50,000 commits it takes about 200 ms in the background instead of 12 ms, but no process is started. `"off"` never counts: the bar shows only the loaded commits. Applies live. A path-filtered count always uses system git. |
| `log.use_mailmap` | `true` | Show each author as the repository's `.mailmap` (and `mailmap.file`) names them in the Log, in blame and in file history: the daemon asks git for `%aN`/`%aE` (the system backend) or applies the same files itself (the libgit2 backend), so the answer is identical. The stored commits are not changed and nothing is rewritten. Searching the Log by author matches the names as shown. Applies live; the Log re-reads within its 2 s poll. |

Files are `gitpoulpi-YYYY-MM-DD.log` in the OS state folder (`~/.local/state/gitpoulpi/logs` on Linux; `<cache>\logs` on Windows and macOS; `<config>/cache/logs` under `GITPOULPI_CONFIG_DIR`). Tokens, passwords and `Authorization` headers are masked before anything is written.

## `[search]` (the workspace search)

What `gitpoulpi search` (and its MCP tool) looks through. Details: [Workspaces and search in the CLI](cli-reference.md#workspaces-and-search).

| Key | Default | Values and effect |
|---|---|---|
| `search.commit_limit` | `200000` | Commits (newest first, over every branch, remote branch and tag) whose messages the search index keeps in memory per repository, about 100 bytes plus the message each. A larger history is cut there and the answer says it is `partial`. `0` turns commit search off (branches, tags, stashes and worktrees are still searched). Read live: the next search obeys a change. |

## `[rewrite]` (history rewrite)

What `gitpoulpi rewrite` and the history rewrite workbench protect. Details: [History rewrite](history-rewrite.md).

| Key | Default | Values and effect |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Branches (names, or patterns where `*` matches any text) that a rewrite leaves alone when they are already pushed, unless the run lists them (`--include-protected BRANCH`; `--include-all-protected` for the push; the checkbox per branch in the workbench). Added to the bases that a repository's `workflow.toml` marks `protected`. The push of a rewrite skips them the same way. This is GitPoulpi's own guard: the host's branch protection still decides whether the force push is accepted. Read live: the next preview obeys a change. |
| `rewrite.external_scripts` | `["shell"]` | Which external script languages the Script rule may use: any of `"shell"` (bash or sh; pwsh or powershell for PowerShell scripts), `"python"`, `"lua"` (an installed Lua; the embedded Lua is always on and needs no entry). **An external script is not sandboxed: it runs with your rights.** A language that is not listed is grayed out in the workbench and refused (`scripts_disabled`) by the CLI, MCP and daemon. Even when listed, an external script that comes from the repository or a shared recipe runs only after you trusted it (`gitpoulpi rewrite script trust FILE`, or the question in the workbench); the trust is keyed by the script's content hash, so a changed script asks again. Switch Python on by editing `config.toml` (a list cannot be set with `config set`): `[rewrite]` then `external_scripts = ["shell", "python"]`. Read live. |
| `rewrite.script_timeout_ms` | `5000` | How long an external script gets to answer one commit. On a timeout the whole process tree is killed and the rewrite fails (`script_failed`, naming the commit); nothing has moved. `0` reads as the default. Read live. |
| `rewrite.script_timeout_unit` | `"auto"` | The unit Settings shows the time limit in: `milliseconds`, `seconds` or `auto`. Display only: the limit is always `script_timeout_ms` milliseconds. Settings accepts 1 to 600000 (ten minutes); `0` still reads as the default. Read live. |
| `rewrite.script_total_timeout_s` | `3600` | How long one pass of an external script may take in all. `0` reads as the default. Read live. |
| `rewrite.script_total_timeout_unit` | `"auto"` | The unit Settings shows the time limit in: `seconds`, `minutes`, `hours` or `auto`. Display only: the limit is always `script_total_timeout_s` seconds. Settings accepts 1 to 86400 (a day); `0` still reads as the default. Read live. |

## `[updates]` (looking for a newer release)

What the title bar's version chip does about newer releases. Details: [Updates](updates.md).

| Key | Default | Values and effect |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` asks GitHub once a day, in the background, whether a newer release exists, and turns the version chip into `vX.Y.Z available`. `"auto"` also downloads and stages the update by itself when this build came from a release archive (it still asks before restarting); for any other build it behaves like `"notify"`. `"off"` never makes a request. Applies live. |
| `updates.channel` | `"stable"` | `"stable"` considers only full releases; `"prerelease"` also offers release candidates (`-rc.1`). Applies live. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | The `owner/name` on github.com whose releases are checked. While that repository is private GitHub answers 404 unless a token is stored for github.com (Settings > Integrations); without one the check fails quietly and writes one line to the application log. |

An administrator can set `mode`, `channel` (as `release_channel`) and `repo`, plus a few more update options, in a machine-wide policy file or the Windows registry. A key the policy sets wins over `config.toml` and shows in Settings as **Set by your administrator**. `mode` in the policy is a ceiling: you can pick a lower value, never a higher one. See [Enterprise distribution](enterprise-distribution.md#the-policy-file-and-the-registry).

## `[privacy]` (sensitive files)

| Key | Default | Values and effect |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Gitignore-style path patterns. A pattern without a `/` matches the file name at any depth, one with a `/` the whole path (a leading `/` anchors it at the root); `*` and `?` stay inside one folder, `**` crosses folders; a `!` re-allows what an earlier pattern matched and the last match wins; case is ignored. Used by the staging guard and by `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Staging a file that matches a pattern, or whose content holds a recognized secret, asks first (TUI), is refused unless `--allow-sensitive` is given (CLI) or unless `mcp.allow_sensitive_staging` lets the agent pass `allow_sensitive` (MCP). Text files up to 1 MiB each and 32 MiB in all are read; binary files are only matched by name. See [Staging and committing](staging-and-committing.md#sensitive-files). |

## `[conflict_prevention]` (base branch lists)

Which branches proactive conflict detection may take as the base of the current branch is a list of patterns (see [Resolving merge conflicts](merge-conflicts.md#conflict-prevention)). Lists can be named and shared; Settings > Conflict prevention edits them.

| Key | Default | Values and effect |
|---|---|---|
| `conflict_prevention.default_list` | `""` | The name of the list a repository uses when it has no list of its own. Empty, or a name no list has, means the built-in `**` (every branch). Read again with every check, so a change applies to open repositories without a restart. |
| `conflict_prevention.lists` | none | The named lists, one table each: `[conflict_prevention.lists.release]` with `patterns = ["origin/release/**", "!origin/release/old"]`. An empty `patterns` allows every branch. Editing a list applies to every repository that follows it. |

Which list a repository follows is in its `repo-state.toml` (below). Precedence: the repository's own patterns, then the named list it follows, then `default_list`, then `**`.

## `[installation]` (one entry per GitPoulpi on this machine)

Several installations can share one `config.toml` (a package, a dev checkout, a cargo build, an unpacked archive). Each is identified by its folder (a 16-digit hex id) and keeps its own look and names in `[installation.settings.<id>]`, so one installation's color or aliases never change another's. Nobody is the primary installation until you choose one; the primary owns the plain `GitPoulpi` launcher names and the shared `ui.logo_color`, `ui.command_alias` and `ui.command_alias_add` keys, which older builds read. Written by GitPoulpi itself (and `set_installation_in_file`), not by `config set`.

| Key | Default | Values and effect |
|---|---|---|
| `installation.primary` | absent | The id of the primary installation. Absent: none. |
| `installation.settings.<id>` | none | One table per installation: `path` (its folder, refreshed when it moves), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (informative), `name` (the launcher name, `GitPoulpi (<label>)`, frozen at first run), `desktop_name` (the desktop program's launcher name; empty: `GitPoulpi Desktop`, numbered `GitPoulpi Desktop 2` when another installation has it, computed and never stored), `name_with_version` (off by default; on adds `<major>.<minor>` to the name, `GitPoulpi Desktop 1.5` for the desktop), `logo_color` (the terminal UI's octopus color), `desktop_logo_color` (the desktop program's octopus color, picked in its About or Settings; empty: it wears `logo_color` until the terminal color is first changed, then keeps its own: neither program's pick repaints the other), `command_alias`, `command_alias_add`, `folder_menu_submenu` (empty: the folder-menu entry sits at the root), `env` (empty: its own id; installations that share a name share daemons, sessions and undo history), `mcp_bind` (empty: `mcp.bind`). An empty value falls back to `ui.*` for the primary, else to the kind's default (a dev checkout wears `sun`). |

## `[[sequences]]`

Named action sequences: a list of palette commands run one after the other
(for example Backup: stage everything, write the message with the AI, commit,
push). One table per sequence, its steps as `[[sequences.steps]]`.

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

| Key | Meaning |
|---|---|
| `scope` | `installation`: only the installation whose id is `owner` sees it. `machine`: every installation sharing this `config.toml`. `repo`: stored in the repository at `.gitpoulpi/sequences.toml` (same `[[sequences]]` shape), visible only there, and only after you trust that file, because a committed file is someone else's commands. |
| `steps[].run` | A palette command id, the snake-cased name shown in `[keybindings.palette]`. Only a fixed allowlist is accepted: staging, commit, stash push, new branch / tag, fetch, pull, push (and the push-to-all, pull-all, push-tags variants), the AI message and commit-composer commands, worktree creation, opening a tab or terminal, and force push with lease. Destructive commands (discard, reset, deletes, worktree remove, stash drop, history rewrite, quit, Settings) and other sequences cannot be steps. A step this version does not know is kept in the file and reported. |
| `steps[].pause` | `default`: the step stops on its usual dialog when it needs input. `always`: stop before it and ask to continue. `never`: never stop; the step then needs the options its dialog would have asked for (a `name` for a new branch or worktree). Force push with lease cannot be `never`. |
| `steps[].options` | Per-step answers: `name` (new branch, tag, worktree), `branch` (worktree from a chosen branch), `open_tab` (open the new worktree in a tab), `message` (commit), `label` (Open in entry), `profile` (agent profile). |
| at most 32 steps | A sequence has between 1 and 32 steps. |

Unknown keys on a sequence or a step are kept when GitPoulpi rewrites the
file. Duplicate ids among the sequences you can see are reported. Bind one with
`[keybindings.sequence] <id> = "<chord>"`, for example
`backup = "Ctrl+G b"`.
