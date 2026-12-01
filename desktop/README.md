# GitPoulpi desktop

A native desktop frontend for GitPoulpi. It shows the same repository views as the terminal UI (refs
sidebar, commit log with graph, commit and working-tree details, diff) and talks to the same daemon, so
changes made from the terminal UI, the CLI or MCP show up here too.

What the desktop covers compared with the terminal UI is tracked in [parity/](parity/README.md); the
generated table is [docs/parity.md](docs/parity.md).

## Commands, keys and menus

Commands come from the shared registry in `gitpoulpi-app`, the same one the terminal UI uses: key
bindings (`[keybindings]` of `desktop.toml` overrides them), the command palette (Ctrl+P) with its
shortcuts, fuzzy matching and availability reasons, and the menu bar (File, Edit, View, Repository,
Branch, Git, Hosting, Tools, Help; F10 or Alt + the underlined letter). Everything runs through one
dispatcher (`src/commands/`): a command the desktop does not implement yet says so in the status line,
and its menu item and palette row are dimmed with the reason. The keybindings view lists every bound key
by context (`?`, or the Keybindings item of the Tools menu).

This frontend is under development on the `desktop` branch. It opens the repository through the same
per-session daemon the terminal UI and the CLI use (the shared `gitpoulpi-link` client), so a commit made
elsewhere shows up in the Log without any action. Every command runs through one dispatcher
(`src/commands/`) that resolves the shared registry's ids: a toolbar button, a menu item, a palette row and a
key (`Ctrl+G f`, `Ctrl+Z`, `o` in the Refs, `n` in a diff, ...) all end in the same place and give the same
"not available yet" answer for what the desktop does not do yet. The toolbar's Fetch, Pull, Push, Undo and
Redo run git operations; the other toolbar buttons answer "not available yet". `--session NAME` joins another session.

## Staging and committing

Select the WIP row of the Log and the right pane is laid out as the terminal UI's third pane. Its header
is the red discard button (it asks first), "N file changes on <branch>" and, with AI on, the sparkle that
explains them. Under it: Path / Tree (Tree is the default; `m`), Collapse all or Expand all in Tree mode,
View all files (`a`, the whole working tree with the changed files marked) and, in a repository with LFS
files, LFS only. Then two boxes, **Unstaged Files** and **Staged Files**, each with a fold arrow, its count
and its bulk button at the right of the header. A folder row (Tree) has its fold arrow and a trailing `/`;
a folded one counts the files behind it. Each list folds on its own, and what is folded is remembered per
repository, in the file the terminal UI keeps it in.

A click selects the row and opens the file's diff (a click on the diff already showing goes back to the Log;
the second click of a double click does nothing); Ctrl+click toggles and Shift+click takes a range. The
hover button stages or unstages a row (a folder row: the whole folder), a row can be dragged onto the other
box, and a click on a box's title folds it. Right click: a row has its menu, a row inside several selected
rows opens the selection's menu, and the box outside any row opens Create file, the bulk buttons' twins,
the repository folder and Expand all / Collapse all. The keyboard has all of it: Up / Down (they cross into
the other list; Shift extends), Left / Right pick the list, Enter folds the list (a conflicted row opens the
merge editor), Space gathers rows, Ctrl+A, Esc, Ctrl+Space, `d`, `z` and the `Ctrl+G s / u / a / x` chords.
Stage and unstage never ask; discard always asks first (how many files, how many untracked) and Undo takes it
back. Each action is one undo entry, a multi-selection included.

In a working-tree diff the cursor row (Up / Down, `j` / `k`, or a click) picks the hunk: `Space` stages or
unstages it, `x` discards it, `v` starts a line selection that `Enter` stages and `Shift+X` discards.
The hunk header has the same buttons. The diff follows the index after each action.

The commit form under the lists is a rule, "Amend previous commit" (with "Compose commits with AI" at its
right end when AI is on), "Skip hooks", then a box with the summary row (`#` for an issue reference, the
sparkle that drafts the message when AI is on, and the characters left of 72, amber from 10 left and red past
the limit), the description, and the full-width commit button, which says why it cannot commit yet.
`Ctrl+Enter` in a field, `Ctrl+G Enter` and the button commit; the form clears only after the commit
succeeded, and a refusal (a hook, nothing staged) keeps the text and shows the daemon's message.
A stage that would add files that look like secrets asks first (Stage anyway or Cancel).

## Commits in the Log

Right-click a commit, or press the menu key (Shift+F10, `.`) on the selected row, for the commit menu: the
terminal UI's rows in its order (cherry-pick, revert, reset to here with Soft / Mixed / Hard, edit and amend,
create branch or tag here, check out, patches, copy). A row the desktop does not run yet stays listed with
its reason. Up / Down move, Enter or Right opens a submenu, Left or Esc goes back, the close control and a click
away close it. Every row is a registry command, so the keys (`Ctrl+G y` cherry-pick, `Ctrl+G v` revert,
`Ctrl+G R` mixed reset) and the palette do the same.

Ctrl+click or Space toggles a row, Shift+click or Shift+Up / Down takes a range, Esc clears. Two or more rows
turn the right pane into a comparison (cards, Swap with `x`, next row with `n`, the changed files); cherry-pick
on several commits applies them oldest first as one undo entry. Revert and `reset --hard` ask first; every
operation is one undo entry. The right pane's commit details show the author, the date, every parent (a click
jumps to it), the refs, the change counts and the whole message as selectable text, with copy chips; the changed
files open their diff on a click or Enter.

A merge, cherry-pick or revert stopped on conflicts shows a banner above the panes and its state in the status
line: Resolve conflicts (the merge editor is not available yet), Continue (takes you to the commit form), Skip and
Abort, which ask first.

## Rewriting history

All of it works on the Log's selected commit, from the commit menu, the palette, the keys or the `Ctrl+G`
chords; every rewrite is one undo entry, a commit already on the upstream says that a force push follows, and
nothing is destructive by default.

- **Edit commit message** (`e`) and **Amend** (`Shift+E`, `Shift+A` for the author) open one popup: summary
  with its counter, description, and for Amend the author name, email and date (only what changed is sent).
  `Ctrl+Enter` or `Ctrl+S` applies; a commit that is already pushed shows an amber warning and the button turns
  into "Rewrite anyway"; `Alt+H` (Modify History Deeper) leaves for the workbench from this commit. A commit that
  is not on the checked-out branch asks instead of refusing: check out a branch that holds it, rewrite the
  history, or make a branch.
- **Interactively rebase from the selected commit** opens the plan newest first: each row has a drag handle, an
  action list (Pick, Reword, Squash, Fixup, Drop, Edit), up and down buttons and `split...`. Keys: `p r s f d e`
  set the row's action, Space opens the list, Enter rewords (so does a double click), `Alt+Up` / `Alt+Down` move
  the row (the keyboard twin of a drag), `a` previews autosquash, `Ctrl+R` resets, `Ctrl+S` starts. Squash and
  Fixup fold into the older row below; the oldest row refuses them. A rebase that stops (an Edit row, a
  conflict) shows the banner; **Rebase: Continue**, Skip and Abort are in the palette and the banner.
- **Split commit** opens the editor in the centre: the new commits on the left (message, move, delete), the
  files and hunks of the original on the right with one button per new commit. `1`..`9` give the row to that
  commit, `0` takes it back, `n` makes a new one, `v` opens a hunk's lines, `Alt+Up` / `Alt+Down` move the
  commit, `Shift+R` starts over, `Ctrl+S` splits. The button says why it is disabled (the daemon's own check).
- **The history rewrite workbench** (`Shift+H`, **Rewrite: ...** in the palette, features `history-rewrite` and
  `rewrite-scripts`): a recipe of rules over the current branch, every local branch and tag, or the selected
  commits. Add a rule (`a`), switch it on or off (Space), move (`Alt+Up` / `Alt+Down`), duplicate (`Ctrl+D`),
  delete (`d`) and restore (`Ctrl+Z`); the detail pane edits the rule under the cursor. `F5` previews (nothing
  changes), `Ctrl+Enter` applies the previewed plan; an edit makes the preview out of date; pushed refs ask
  first. Save the recipe to the repository (`Alt+S`) or for yourself (`Alt+M`), Load it (`Alt+L`), rename it
  (`F2`). Not in the desktop yet: the Secrets, Identities and Size tabs, the push and purge screens, the script
  editor's check and test, the host's branch-protection how-to and the AI dialogs.

## Reviewing a request

Enter on a request of the PULL REQUESTS section, its menu's Review row, `Hosting: Review Request...` and the Radar's Review
action open the request in the centre of the window (the Radar tab shows it in place of its list). The Overview page has the
description, branches, checks and the conversation; the Files page has the changed files (the box ticks a file as viewed),
the file's diff and, under it, the code threads of the host (Reply, Resolve or Reopen, fold), your pending comments (Edit,
Delete) and the suggestions an earlier draft left (Accept, Edit, Dismiss). `c` comments on the cursor line or the selected
lines (`v` then Shift+Up / Down in the diff): the comment is **pending**, kept in the same draft file the terminal UI
uses, until `f` (Finish review) sends them with the verdict. Replies, Resolve and conversation comments (`Shift+C`) are
posted at once. `]` / `[` change file, Tab / Shift+Tab change note, `o` opens the page, `b` checks the branch out, Esc or
the cross closes. Nothing a review does is journaled: the host owns the result. The code is read through the host's API,
so no clone is needed; the Commits page, Gerrit's patch sets, the metadata pickers and a new AI run are not here yet.

## Branches, tags and stashes

The toolbar's Branch, Tag, Stash and Pop buttons, the `Ctrl+G` chords (`b`, `t`, `Shift+T`, `m`, `o`, `d`, `r`, `Shift+U`)
and the palette create branches and tags (small forms that check the name as the terminal UI does), check out, merge,
rebase onto, rename, fast-forward, set or remove an upstream, delete (always after a question, never with a default
destructive answer), push or annotate a tag, and stash, pop, apply or drop. The Refs rows and the Log's ref pills have the
terminal UI's context menu (right click, or the menu key / `Shift+F10`: in the Refs on the selected row, in the Log on
the pill you clicked, else the commit menu); a double click checks out; a
branch dropped on another offers merge, rebase and fast-forward. Rows of that menu the desktop cannot run yet are dimmed
with the reason. A checkout, merge, rebase or pull blocked by local changes asks to stash them and continue. A rebase or
merge that stops on conflicts shows the operation banner (Resolve conflicts is not available yet; Continue, Skip and Abort work).
The auto-stash question is the same for a ref's checkout, a commit's checkout or cherry-pick, a merge, a rebase and a pull.

## Undo history, Activity Log and background jobs

`Alt+Z`, the arrow beside the toolbar's Undo, the Edit entries and the palette open the **undo history**: every
entry of the journal, newest first, with what it did, when, and its state (undone, blocked and why, made outside
GitPoulpi, restorable). *Undo up to here* and *Redo up to here* list the entries first and ask; a step the daemon
finds risky asks again (*Undo anyway*); *Restore only this* shows its plan first; a blocked entry offers the branch
back where it was (`Alt+Shift+Z`) or can be forgotten, both after a question. The **Reflog** and **Lost work** views
(keys `1` / `2` / `3`, `Tab`) list past positions of HEAD or a branch and commits no ref reaches; each row can be kept
under a new branch or tag, cherry-picked, applied to the working tree or saved as a stash, and a reflog position can be
restored. Every action is one undo entry. The panels' letters are the terminal UI's (`u`, `y`, `x`, `r`, `o`, `b`, `t`,
`w`, `s`, `c`, `m`, `l`).

The status line's **Activity** button (`Ctrl+N Shift+A`, `Shift+G` for every repository) opens the Activity Log: the
**Git operations** tab lists what the link reported (operations with their duration, failures with the daemon's
words and the operation's arguments), the **Application** tab the lines of the same log files the terminal UI reads.
Levels are shown or hidden with `1`..`5` (`a` all, `n` none), `c` copies the entry, `o` shows the log folder, `x`
clears the application log after a question, `[` / `]` jump between failures, `Left` / `Right` scroll long lines.

The status line's jobs indicator (`Jobs: n`, a click, or `Ctrl+N Shift+J`) opens the **jobs** panel: running, queued and
finished jobs with a Cancel where one can be had and the reason where not (`c` / `Del`). A grouped push shows one row per
remote with its status (`Git: Show Grouped Push`, Retry for the failed ones), and a push the remote refused because it
moved on asks *Pull first*, *Force push (with lease)* (always confirmed, naming the branch and the remote) or Cancel.

In the Log, `]` and `[` move a **pill cursor** over the refs of the selected commit (the Ref column shows the one the
cursor is on, outlined); the menu key (`Shift+F10`, `.`) then opens that ref's menu, as a right click on the pill does,
and `Esc` drops the cursor. The shared keymap leaves both keys free.

## Pull requests, issues and conversations

Below the ref sections the Refs sidebar has **PULL REQUESTS** and **ISSUES**, the terminal UI's rows (provider and
repository choosers, search, state filter, the four request groups, counts, the age of a saved copy) from the shared
`gitpoulpi-link` hosting worker; a section appears once a provider can be chosen. Up / Down move, Enter opens the item's
conversation (or the row's chooser), Left / Right fold, `o` opens the page, `n` creates (a request or an issue, by the
list the cursor is in), `v` picks the filter, `e` opens a request's edit page, the menu key or a right click opens the
row menu (open conversation, open in browser, edit on the host, copy URL / number, check out the source branch or fetch
a fork's head, view its commits, a branch named after an issue). Checking out is the ref command, so it is one undo
entry. F5 and `Integrations: Refresh Pull Requests and Issues` ask the host again.

The conversation opens in the centre in place of the Log: the description, the timeline (comments, reviews, code
threads, events) with Load older, the identity a post is made as, and a composer for a new comment, a reply, a quote
or an edit; deleting your own comment asks first. Posts go to the host at once and are not journaled. Keys: Up / Down,
`r` reply, `Shift+Q` quote, `c` new comment, `m` load older, `e` / `d` edit / delete, `v` events, `y` copy the link,
`o` browser, F5, `Esc` closes; every one is in the palette (`Conversation: ...`). The review of a request's files
and threads is not in the desktop yet; a request opens on its conversation.

More of the conversation: an entry written by someone else after your last visit carries a dot (the visit is
remembered per repository when you leave) and `n` jumps to the next one; `l` lists the entry's links (an address
is shown before it opens), `g` opens its Mermaid diagram (the script, with Copy), `Shift+G` says the code of a
thread is in the review; the comment box has Write / Preview / Split (`Alt+P`, `Alt+L`, or the buttons), `Ctrl+Enter`
sends, and the **Edit...** button lists the metadata the provider takes.

**Assignees, reviewers, labels and milestone** of a request or an issue are chosen in one picker (a filter, a
checkbox list, a radio list for the milestone; Space toggles while the filter is empty, Enter applies) from the row
menus of the sections, the Radar row menu, the conversation's Edit... button, a board card, and the palette
(`Hosting: Edit Assignees...` and the others, which first ask which request or issue). Reviewers are for
requests only, Redmine has no labels, and a repository that blocks assignment says so; an edit goes to the host at
once and is not journaled, so Undo has nothing to take back.

**Local issues** (a notes folder) add Close / Reopen issue and Open in Obsidian to the row menu and the palette,
and `Local Issues: Create Obsidian Base`; **Push for Review** (and the `+` of a Gerrit-linked PULL REQUESTS section)
lists the branches a change can target and pushes `HEAD` to its review ref; the ISSUES section's query row (Jira,
Azure, YouTrack, Trello lists) opens a field and saves the text for the repository; `Alt+R` in the commit message
(and `Commit: Insert Issue Reference...`) chooses an issue, the branch's own first, and types it as a word of its
own; `Integrations: Open Commit Reference` opens the `#12` / `!4` of the selected commit's message on the host.

## The Kanban board

`Issues: Open Board` (palette) opens the board of the issue source in the centre: columns by
status, list or label (Open and Closed for a host without a workflow), one card per issue with its assignees, labels
and milestone. Click selects, a double click or Enter opens the card's conversation (Back returns to the board),
a right click or `.` opens the card menu (`e` only the metadata rows), and a card can be dragged onto a column.
Keyboard: Left / Right columns, Up / Down cards, `Shift+Left` / `Shift+Right` move the card, `m` "Move card to...",
`n` a New issue form starting in the column, `/` the text filter, `a` / `l` / `M` the filters by assignee, label and
milestone, `x` clears them, `c` sets the labels that are the columns of a host board, `r` reads again, Esc closes;
every one is a `Board:` palette row. A move shows at once, carries the host's answer in the status line and snaps back
with the reason when the host refuses; it is the host's write, so it is not an undo entry.

## File history, blame and pictures

A file's menu (right-click in the working changes or a commit's files), the diff's bar and the palette
(`Diff: File History`, `Diff: Blame`, `Diff: File View`) open three views on the open diff's file, else the
selected one. They replace the centre like the merge view does, have a close control and `Esc`, and every
command is a registry id with its terminal key.

- **File History** (`history.*`): the commits that touched the file (renames followed) on the left, on the
  right the selected commit's diff in the window's own diff pane, or the file or the blame as of that commit
  (`d` / `o` / `b`, `Alt+1/2/3` from either half). `Shift+Up/Down` extends a range, `c` compares with the
  working tree, `Enter` selects the commit in the Log, `y` / `Shift+Y` copy the SHA / summary, `Shift+R`
  restores that version after asking (one undo entry), `Tab` and `Alt+Left/Right/0` move the keyboard and
  the splitter. The pages, the selection, the diff cache and the debounce are `gitpoulpi_link::history_model`.
- **Blame and File View** (`file_insight.*`): the file with line numbers and syntax colours; Blame adds the
  annotation column per revision (author colour, age, summary), the age heat strip and a detail card of the
  hunk (`i`). `n` / `p` move between hunks, `Shift+N` / `Shift+P` to the same commit's, `g` goes to a line,
  `d` shows the commit's diff of the file, `b` blames the parent, `Shift+H` opens the history, `>` / `<`
  resize the column. The runs are `gitpoulpi_link::blame_runs`, the diff wish `blame_pending`.
- **Pictures**: the diff of an image (a commit's, the working changes' two halves, a new file) and the File
  View of one open the image view: before and after side by side or one at a time (`m`, `Tab`), `+` / `-` /
  `0` / `1`, the wheel, `Ctrl`+wheel and drag, the divider (`Alt+Left/Right/0`), `o` opens the default
  program, `Shift+O` lists the image editors. Needs the `image-view` feature and `ui.image_view`.

## Resolving conflicts

A merge, cherry-pick or revert that stops on conflicts shows its banner; **Resolve conflicts** (or Enter, a double
click, `Shift+E` in a diff, the menu's Open Merge Editor and the palette's `Conflicts: Open Merge Editor` on a
conflicted file) opens the merge view in the centre. It is the terminal UI's editor on the same shared model:
the aligned **A** (current), **Base** (toggle) and **B** (incoming) panes with the conflicts opened into blocks,
and the **Output** below, which you can type in. A conflict's header has the chunk boxes (a whole side on or off),
Take A, Take B, A then B, B then A, Take nothing, the order swap and Edit in Output; a conflict line's gutter picks
or drops that one line (`Space` on the keyboard line, `Enter` for the chunk). `F7` / `Shift+F7` (or `n` / `Shift+N`)
move between conflicts, `Alt+PageDown` / `Alt+PageUp` between conflicted files, `F6` between panes, `Alt+1`..`4`
focus a pane; Take all A / B, Reset, Base and Full file are in the header. One undo stack covers picks and typing
(`Ctrl+Z` / `Ctrl+Y`).

`Ctrl+S` saves and marks the file resolved (it asks first when a conflict has nothing picked or a marker is left in
the Output), `Alt+S` saves and leaves the file conflicted; closing with unsaved work asks Save / Discard / Cancel.
A conflict that is not text (binary, LFS pointer, too large, deleted on one side, rename leftover, symlink, mode,
submodule) is a **card** with its choices (Keep A, Take B, Take base, Keep the file, Accept the deletion, Open in
merge tool). A strip says when the file was edited, resolved or changed outside. The file menu of a conflicted
file also has Resolve using Ours / Theirs / Base (the whole file at once). When the last file is resolved the
banner offers Continue / Commit merge. The AI suggestion and the external merge tool's own temporary-file flow
are not in the desktop view yet (the tool runs as `git mergetool`).

## Text editor and syntax colours

The built-in editor is `Edit file` of the file menu, `e` in a working-tree diff, and **Open in editor** when
`general.external_editor` is `builtin`. It is the shared document model (`Doc`) under a monospace text surface:
mouse selection (drag, double click for a word, Shift+click), `Ctrl+A / C / X / V`, `Ctrl+Z` / `Ctrl+Y`, Find
(`Ctrl+F`, `F3`), Go to line, the tab and line-ending preferences of `[editor]`, and the status bar's Encoding, Line
breaks and Indentation menus (also in the palette as `Editor: ...`). Typing, dead keys and input-method composition
arrive through the platform's text input protocol. Saving writes atomically and asks before overwriting a file that
changed on disk; closing with unsaved changes asks Save / Discard / Cancel.

Code is coloured with the file's grammar in the editor, the merge view and the diffs (the working tree, a commit, a
stash), under the added / removed tints and the changed-word emphasis, with the syntect theme the applied GitPoulpi
theme names; a colour that would be unreadable on its row is moved toward the text colour, in light and dark themes.
Colours are computed only for the rows in view. Text in a diff is selectable with the mouse (the code only, not
the gutter or the marker) and copied with `y` / `Ctrl+C` (the selection, else the line or the `v` range under the
cursor); `Copy Hunk` is in the palette.
## The Radar

`Alt+R` (or `Radar: Open`, or the **Radar** tab right after the Home) shows one list of what waits for you across
several repositories: the requests that ask for your review, the ones you wrote, issues assigned to you or created by you,
and the repositories with work in progress, each group folded and counted. It is the terminal UI's Radar over the same
shared model and worker (`gitpoulpi_link::radar`), so the groups, the check and conflict marks, the pins and snoozes
(`radar.toml`) and the account-wide rows are identical. The tab only exists while the build has the `radar` feature and
`general.radar_enabled` is on; its cross, a middle click and `Radar: Close tab` close it, and it stays closed for the
session until it is opened again.

The header has **Back** (`Esc`), **Refresh** (`r`, `F5`), the **Scope**, **View**, **Show** and **Profile** lists (`w`,
`v`, `f`, `P`: each opens a searchable list, the current choice marked), the filter (`/`, `Ctrl+F`), and, once an
account-wide list is asked, the **Not cloned** and **Drafts** checkboxes (`a`, `d`). Up / Down, PageUp / PageDown, Home
and End move, `Space` folds the group, `Enter` or a double click opens the repository (a request that is not cloned
opens its page). `o` opens the page on the host, `p` pins, `z` snoozes (a list of durations), `u` unsnoozes, and `m`, `x`,
`y` merge, close and mark a request as ready on the host: Merge and Close ask first (the method for a merge) and say that
the host cannot be undone from here, Mark as ready asks nothing. The row menu (right click, `⋮`, `.`, `Shift+F10`) lists
every action with its reason when it cannot run; the buttons at the end of a row are the same actions, with their key in
the tooltip. Every key is also a palette command (`Radar: ...`).

Not in the desktop yet, and listed grayed with that reason: sizing the list's columns, checking out, creating a worktree,
showing the item in the repository, starting work on an issue and the metadata pickers (they need the repository's own
tab to run something once it opens), and the clone of a row's repository. **Conversation** (`i`) opens the item's
conversation view in the Radar tab itself, in place of the list, cloned or not (`Esc` goes back; the `Conversation:`
palette commands act on it). **Review** opens the page in the browser and says the in-app review view is to do.

## Layout

`desktop/` is its own cargo workspace with its own `Cargo.lock`; the root workspace excludes it. The
crate is `crates/gitpoulpi-desktop` (binary `gitpoulpi-desktop`) and depends on the shared crates by path, among them `gitpoulpi-app` (commit-graph lanes, stash rows, row model).

## Build and run

From this folder:

```sh
cargo build
cargo run -- [REPO] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

`REPO` is a repository or a folder inside one; it defaults to the current directory.

The interface settings are `desktop.toml` in the GitPoulpi config directory, the shared schema
`gitpoulpi_config::DesktopConfig`: theme, language, graph colours, window size and position, pane
widths, Log column widths (shared and per repository), every per-interface `[ui]` key the desktop reads
(`diff_layout`, `diff_show_whitespace`, `diff_word_wrap`, the date patterns, `sidebar_sections_hidden`,
...) and `[keybindings]`. What both interfaces share stays in `config.toml`. `gitpoulpi config set
desktop.ui.<key> <value>` writes it and `GITPOULPI_DESKTOP_UI_<KEY>` overrides it for a run. The window
follows an edit made while it runs (a text editor, the CLI, another frontend), within a second. The
recent repositories are the list the terminal UI and the CLI share. `GITPOULPI_CONFIG_DIR` points the
program at another directory.

## Checks

```sh
scripts/check-desktop.sh   # from the repository root: fmt, clippy -D warnings, tests
```

The first build compiles the UI toolkit and takes several minutes.

The integration tests live in `crates/gitpoulpi-desktop/tests/` and are grouped into a few binaries, because
every test binary links the whole toolkit (hundreds of MB, most of the link time): `ai`, `dialogs`, `diff`,
`hosting`, `log`, `settings` and `shell`, each a `tests/<group>/main.rs` that declares its files as modules
(`autotests = false` plus a `[[test]]` entry per binary in `Cargo.toml`; a new test file goes into a group
and gets a `mod` line there). Two files keep their own binary because they change process-wide state:
`crash_hook` (the panic hook) and `workspaces_window` (the config directory). The shared helper folders
(`*_common/`) sit beside the groups and are included by `#[path]`; a helper that another one uses
(`crate::refs_ops_common`) must be declared in the group's `main.rs` too.

Run one test on its own:

```sh
cargo test -p gitpoulpi-desktop --test log -- --exact <module>::<test_name> --test-threads=1
```

`check-desktop.sh` reruns only the tests that failed, each alone, and counts them green when that passes.

## Fonts

The UI and monospace fonts are compiled into the binary. Their licences are in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
