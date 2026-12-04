**English** · [Čeština](cs/config-reference.md) · [Deutsch](de/config-reference.md) · [Español](es/config-reference.md) · [Français](fr/config-reference.md) · [Italiano](it/config-reference.md) · [日本語](ja/config-reference.md) · [한국어](ko/config-reference.md) · [Nederlands](nl/config-reference.md) · [Polski](pl/config-reference.md) · [Português (Brasil)](pt-BR/config-reference.md) · [Português (Portugal)](pt-PT/config-reference.md) · [Русский](ru/config-reference.md) · [Svenska](sv/config-reference.md) · [Türkçe](tr/config-reference.md) · [Українська](uk/config-reference.md) · [简体中文](zh-CN/config-reference.md)

# Configuration reference

Which configuration file holds what, where the files are and how a value is chosen. Each key, with its default and what it does, is on the page of its file: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) and [`desktop.toml`](desktop-toml.md). You rarely
need to edit a file by hand: the [Settings screen](settings.md) (`Ctrl+,`) writes
them as you change things, and `gitpoulpi config set` does too.

## Two files: `config.toml` and `tui.toml`

The settings live in two files of the same folder.

| File | Holds |
|---|---|
| `config.toml` | Everything common to every way of using GitPoulpi: repositories, accounts and integrations, git behaviour, AI, MCP, updates, installations, external tools, and the few `[ui]` keys listed under [`[ui]` in `config.toml`](config-toml.md#ui-in-configtoml). |
| `tui.toml` | The terminal UI's interface settings: most of `[ui]` (theme, layout, columns, diff and image display, language, mouse and terminal options, ...), the whole `[keybindings]` table and `merge.side_by_side_min_width`. They are listed under [`[ui]` in `tui.toml`](tui-toml.md#ui-in-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) and [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) has a third file, [`desktop.toml`](desktop-toml.md), in the same folder:
its own copy of the per-interface `[ui]` keys and `[keybindings]`, plus a few keys of
its own (window size, zoom, menu bar). It never reads or writes `tui.toml`. See
[Settings: one shared file, one file per interface](desktop.md#settings-one-shared-file-one-file-per-interface).

- **How `tui.toml` appears.** GitPoulpi creates it by itself, as a copy of the
  interface settings found in `config.toml`: when the terminal UI starts and
  `config.toml` exists, or at the first change of an interface setting.
  `config.toml` is never modified by that.
- **Once it exists, it is the only source** for the keys it owns. A key it does
  not mention takes its default, not the value an old `config.toml` may still
  carry for it. To reset such a key, remove it from `tui.toml`.
- **An older GitPoulpi** installed next to this one keeps reading its own full
  `config.toml`. A setting changed in the older version afterwards is not picked
  up by the newer one, and the other way round.
- **Which file a key is in.** `gitpoulpi config get <key>` prints the file in the
  JSON field `file` (with `--json`), `gitpoulpi config set <key> <value>` writes
  to it, and `gitpoulpi config path` prints `path` (`config.toml`) and `tui_file`
  (`tui.toml`). `gitpoulpi config get`, `set` and the `GITPOULPI_UI_*` variables
  keep the same key names (`ui.theme`) whichever file holds the key; a variable
  still wins over both files.
- **Installations.** The look of an installation other than the primary one
  stays in its `[installation.settings.<id>]` entry of `config.toml` (see
  [`[installation]`](config-toml.md#installation-one-entry-per-gitpoulpi-on-this-machine)).

The desktop interface has its own [`desktop.toml`](desktop-toml.md).

## Where it is, and how a value is chosen

| | |
|---|---|
| File | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), and `tui.toml` and `desktop.toml` next to it. `gitpoulpi config path` prints them. |
| Another folder | `GITPOULPI_CONFIG_DIR=<dir>` moves the whole config folder (the files, `sessions/`, the daemon port files): a portable install, a test, or an agent kept away from your own settings. |
| Precedence | built-in default, then `config.toml` (`tui.toml` for the keys it owns), then the `GITPOULPI_*` variable, then a command-line flag. Highest wins. A wrong value (a misspelled choice in the file, a bad variable) is an error, never silently ignored. |
| Variables | Uppercase the key and turn dots into underscores: `general.auto_prune` is `GITPOULPI_GENERAL_AUTO_PRUNE`. Only for keys GitPoulpi actually reads (not the ones marked *not used* on the [`config.toml`](config-toml.md) and [`tui.toml`](tui-toml.md) pages, nor lists such as `ui.log_columns_hidden`). |
| Flags | `--backend git2\|system` sets the main Git backend (`git_backend.main`) of a daemon that command starts, whatever the files say. |
| Tokens and keys | Never in this file. Hosting tokens and AI API keys go to your system credential helper (Git Credential Manager, libsecret / `pass`, Keychain); the file only holds a reference (`token_ref`). Without a helper, saving a token fails with a message and the token lasts for the session only. |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set` keeps the file sparse (only keys somebody set) and keeps keys it was
not asked about, but drops comments. It refuses lists and whole tables, except
`keybindings.*` (several chords separated by spaces; empty unbinds). Edit
`[[profiles]]`, `[[integrations]]` and `[[ai.profiles]]` in Settings or by hand.

## Per-repository settings: `.gitpoulpi/repo-state.toml`

Kept inside the repository; the folder ignores itself (a `.gitignore` of `*`), so
it never shows as a change. Written by the TUI and the CLI; you rarely edit it.

| Key | What it is | Set with |
|---|---|---|
| `[preferences] encoding` | Overrides `git.default_encoding` here | Settings > Git & encoding |
| `[preferences] lfs_enabled` | Overrides `git.lfs_enabled` here | Settings > Git & encoding |
| `[preferences.git_backend]` | `main` and `[preferences.git_backend.operations]`: this repository's own Git backend choices, the shape of [`[git_backend]`](config-toml.md#git_backend-which-implementation-does-the-git-work); they win over the global ones | Settings > Git & encoding (**Git backend**, the main one) |
| `[preferences] profile` | The `[[profiles]]` id that signs commits here; absent means `general.active_profile` | the toolbar's profile combobox, **Repository: Change Profile...** |
| `[preferences] autocrlf`, `eol` | *Not used yet* | Settings > Git & encoding |
| `[preferences] push_after_commit` | Push the branch to its upstream after each commit (off when absent) | Settings > Repo-specific settings > Commit |
| `[preferences] skip_hooks_by_default` | The commit form's Skip hooks starts checked (off when absent) | Settings > Repo-specific settings > Commit |
| `[preferences] squash_merge` | A local branch merge squashes: stages, no merge commit (off when absent) | Settings > Repo-specific settings > Merge options |
| `[preferences] template_apply`, `template_strip_comments` | Pre-fill an empty commit form with the template; remove `#` comment lines at commit time (both off when absent) | Settings > Repo-specific settings > Message template |
| `[preferences] conflict_detection` | Proactive conflict detection for this repository; absent follows `general.conflict_detection` | Settings > Repo-specific settings > Conflict prevention |
| `[preferences] conflict_base_branches` | The repository's own Base branches patterns, one per line (still used as **Own list**) | Settings > Repo-specific settings > Conflict prevention |
| `[preferences] conflict_base_source` | Where the Base branches come from: `default` (the global default list), `list` (`conflict_base_list`) or `own` (`conflict_base_branches`). Absent: own patterns when there are any, else the default | Settings > Repo-specific settings > Conflict prevention |
| `[preferences] conflict_base_list` | The `[conflict_prevention.lists.<name>]` this repository follows when the source is `list`; a deleted list falls back to the default | Settings > Repo-specific settings > Conflict prevention |
| `commit-template.txt` (a file beside `repo-state.toml`) | The commit template; git's `commit.template` points at it | Settings > Repo-specific settings > Message template |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: this repository's AI instructions | Settings > Repo-specific settings > AI |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` for one action here | Settings > Repo-specific settings > AI |
| `default_remote` | The remote one-click Push/Pull/Fetch use | remote menu, `gitpoulpi remote default <name>` |
| `hosting_integration` | The `[[integrations]]` profile pinned here | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | The provider project the PR / issue lists read, as `{ integration, project, filter }`. `filter` is optional: a provider-native extra clause (a Jira JQL fragment, an Azure WIQL condition, Trello list names) ANDed onto the list query; GitHub and GitLab ignore it. | sidebar sections, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Overrides `git.merge_fast_forward` here: `never`, `allowed` or `only` | Settings > Repo-specific settings > Merge options |
| `[preferences] default_push_targets` | The remotes a new branch also pushes to, copied into the branch when it first gets an upstream | Settings > Repo-specific settings > Git & encoding; see [Several remotes](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | This repository's own values for the keys of `[ai.review]` and `[ai.hosting_reply]`; absent keys inherit the global ones | Settings > Repo-specific settings > AI |
| `hosting_post_as`, `hosting_identity` | The name your messages to the host are posted under in this repository (overrides `general.hosting_post_as`), and the login GitPoulpi learns from the first message posted with a bot token when none is set | Settings > Repo-specific settings > SSH & credentials; see [Conversations](conversations.md#posting-as) |
| `assignment_blocked` | Nothing can be assigned from GitPoulpi in this repository's issues and pull requests | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | The labels that are the columns of the issue board on a host with no workflow, in board order | the board's **Columns** button |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | What you last read of each conversation (the rest is unread), whether system events show, and the comments this install posted (the ones a bot may edit or delete) | written by the conversation view |
| `reviews` | The in-app review's local state per request: pending comments, viewed files | written by the review view |
| `ref_visibility` | Hidden / soloed refs | Refs sidebar, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remotes hidden from the graph as a whole (every branch, the ones fetched later too) | the remote's ⊙ and menu, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Collapsed sidebar sections and branch and tag folders. `[folds]` also holds `status_folders` (collapsed folders of the Unstaged / Staged file trees) and `commit_folders` (collapsed folders of a commit's changed-files tree, the same for every commit), each capped at 500 paths, oldest dropped first | the sidebar, the file trees |
| `pending_auto_stash` | A stash GitPoulpi made and has not put back | written by the daemon; see [Auto-stash](log-and-history.md#auto-stash) |

## Other environment variables

| Variable | Effect |
|---|---|
| `GITPOULPI_CONFIG_DIR` | The config folder (see above). |
| `GITPOULPI_TOKEN_<ID>` | A hosting token for profile `<ID>`, over the stored one (CI, one-off use). |
| `GITPOULPI_GIT` | The `git` executable to run (default: `git` on `PATH`; on Windows the real `mingw64\bin\git.exe` behind Git for Windows' `cmd\git.exe` shim, which saves a process per call). |
| `GITPOULPI_LANG=fr` | The interface language, over `ui.language` (any `ui.language` value; `qps` is a pseudo-locale for translators). An unknown or empty value is ignored. |
| `GITPOULPI_TERMINAL_IMAGE=off` | No pictures at all, whatever the config says. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Picture resolution hints (cell size in pixels; oversampling, default 2, `1` saves CPU). |
| `GITPOULPI_NO_BROWSER=1` | Never launch a web browser (the URL is still shown). |
| `GITPOULPI_TIMING=1` | Write request timings to `gitpoulpi-timing.log` in the temp folder (performance reports). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Do not wait for Enter after the TUI exits on an error. |
