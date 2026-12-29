# Perf budgets

CI is disabled, so these are a local pre-merge check. Run both on a release build:

```
cargo run --release -p xtask -- perf --enforce          # daemon, both backends
cargo build --release -p gitpoulpi-tui
cargo run --release -p xtask -- perf --tui --enforce    # the real TUI in a pty, merge editor included
```

Plain `perf --tui` stays report-only (prints the ratios, exit 0); `--enforce` exits 1 on any `OVER`. `perf` has always failed on a regression (`--no-budget` turns that off; `--enforce` is the explicit spelling). The fixture (2,000 files, 5,000 commits) is built under `target/perf/fixture`; delete `target/perf` when done. Both tasks use isolated config dirs and never touch `~/.config/gitpoulpi`.

## Daemon budgets (`xtask perf`, `budget()` in `xtask/src/perf.rs`)

Spawn counts are exact. Time is `mult * floor + slack`, where `floor` is the median of `git --version` on the machine (0.9 ms here), so a slow or antivirus-laden Windows box scales the budget. Since P7 the slack is about 2x the median of three release runs, never under 10 ms (a loaded dev box must not flake a sub-millisecond op).

Baseline: median of 3 runs, release, 2026-10-02, Linux, load average about 5 (not quiet, 32 threads so mostly idle), floor 0.9 ms. Budget is the resulting limit at that floor (ms).

| operation | git2 base | git2 budget | system base | system budget |
|---|---|---|---|---|
| status (clean) | 3.7 | 10 | 4.3 | 14 |
| log 5000 | 43.5 | 80 | 41.1 | 89 |
| log 200 | 18.1 | 40 | 15.8 | 45 |
| log 5000, cold, `log.use_mailmap` off / on / on with a 300-entry `.mailmap` (S16; three asks with different limits so none is cached, median; 2026-10-22, release, load average 13) | 45-49 / 45-49 / 45-53 | 88 | 42-66 / 42-55 / 42-63 | 88 |
| refs | 0.7 | 10 | 5.1 | 14 |
| commit stats x60 (cold) | 26.7 | 55 | 16.5 | 40 |
| commit stats x60 (warm) | 0.1 | 10 | 0.2 | 10 |
| diff files / 1 file (big commit) | 3.0 / 1.0 | 10 | 5.8 / 3.2 | 15 |
| diff files / 1 file (200 dirty) | 2.6 / 1.1 | 10 | 3.5 / 2.3 | 14 |
| stage / unstage file | 6.9 / 4.8 | 15 | 9.8 / 5.6 | 22 |
| stage / unstage all | 7.9 / 5.9 | 18 | 6.8 / 7.6 | 23 |
| stage / unstage file (undo off) | 3.2 / 2.0 | 12 | 6.6 / 3.5 | 17 / 14 |
| stage / unstage all (undo off) | 5.3 / 3.3 | 12 | 4.6 / 4.9 | 15 |
| discard 1 file (undo off) | 3.1 | 13 | 7.6 | 17 |
| discard 50 files | 16.4 | 40 | 22.3 | 45 |
| branch create / delete (journal) | 1.7 / 1.6 | 10 | 2.9 / 5.4 | 14 / 15 |
| journal state | 0.4 | 10 | 1.8 | 14 |
| undo / redo (branch create) | 2.3 / 2.4 | 10 | 6.8 / 6.8 | 18 / 17 |
| undo (branch delete) | 1.3 | 10 | 7.8 | 19 |
| commit count (cold, 5,000 commits) | 3.9-22.7 | 39 (1 spawn) | 3.5-4.5 | 39 (1 spawn) |
| commit count (warm) | 0.4-0.7 | reported | 3-5 (not cached, see below) | reported |

Re-check 2026-11-11 (main 4b57a49ff, no regression found): a single run at load 22 gave 140 ms for the cold log and the (mailmap off) rows, a first-ask outlier on a saturated 20-core machine (two VMs running). Nine further runs at load 16-20 gave 57-60 ms on git2 and 57-90 ms on system (cold, all three mailmap variants), within the 91-97 ms load-scaled budget; `diff files (big commit)` 3.6-4.7 ms and `stage file (undo off)` 10 ms. The earlier 145-153 ms and the 14-21 ms git2 rows were load noise, so no budget changed. Judge a cold row on 3+ runs, never one.

### Outside-change snapshot (`outside_rows` in `xtask/src/perf.rs`, `tests/spawn_budget_outside.rs`)

The daemon diffs the repository's refs against the last snapshot it kept (`.git/gitpoulpi/refs-snapshot.json`) to record what a shell or an AI agent did (the outside-operations design). It reads refs, HEAD, the stash list (only when `refs/stash` exists) and the worktree list (only when linked worktrees exist), then the reflog of each changed branch for the reason. A fingerprint of the ref storage (HEAD, `packed-refs`, the directories of `refs/`, the stash reflog) skips the read when nothing moved; it is not trusted for 3 s after the newest file time it saw (coarse file system clocks), so a poll right after a change is always a real read. Only requests that can move a ref, HEAD or the stash, and the two journal reads, sync before and adopt after.

Baseline: release, 2026-10-14, Linux, load average 5-8, fixture as above (2,000 files, 5,000 commits), median of one run; ms.

| operation | git2 base | git2 budget | system base | system budget |
|---|---|---|---|---|
| outside snapshot read (nothing moved, fingerprint not yet trusted) | 1.6-2.2 | 10 | 4.1-5.1 (2 spawns) | 17 |
| outside change recorded (1 ref moved by plain git; read + reflog + pin + journal write) | 10.8-11.8 | 25 | 12.4-14.8 (2 spawns) | 30 |
| branch create (journal + outside; its own move adopted) | 18.6-22.3 | 30 | 21.3-28.6 (3 spawns) | 35 |

Spawns on the system backend (`tests/spawn_budget_outside.rs`, exact): a ref-moving mutation adds **2** (the snapshot read that adopts its own moves); a poll of a quiet repository adds **0**; libgit2 adds none. The journal rows of this table were measured with `journal_outside` off (the harness switches it on for the three rows above only), so they are the baselines they always were.

Journal rows at depth 100 (2026-10-14, release, Linux, load average 2-3, git2; the harness journal is about 1 MB because the staging and discard rows before it leave entries that list every file): before the fix branch create / delete 17.1 / 17.3 ms, undo / redo (branch create) 11.5 / 11.5, undo (branch delete) 9.4, journal state 1.2, outside change recorded 9.9, branch create (journal + outside) 18.1. Cause: every journal write re-serialised all entries with serde_json (7 ms per MB, two writes per operation: write-ahead and outcome), so an operation cost grew with the bytes held in the history, not with the operation. `journal_store::render` now keeps each entry's JSON next to the entry it came from and reuses it while the entry is unchanged (the write is `{version, next_id, undo, redo, retired, pin_ns}` stitched from cached pieces, byte for byte what `serde_json::to_vec` gives); an operation serialises the one or two entries it touched. After: 4.3 / 4.5, 5.0 / 4.8, 3.0, 1.3, 3.6-4.1, 4.7-5.3 (three runs). What is left is cloning the cached journal on each load (0.4 ms per MB). Guard: `journal_store::tests::a_save_serialises_only_the_entries_that_changed` (100 entries; a save that changes 1-2 of them serialises 1-2, deterministic, no clock). The 10 ms budget of the journal rows stays: it now holds with margin, and re-serialising the history would put them back near 17 ms. The harness fixture's `.git/gitpoulpi/journal.json` grows across runs; delete `target/perf/fixture/.git/gitpoulpi` (and any leftover `perf-undo` branch) before a run that needs a clean baseline. Measure with `--release`: a dev build is 4x slower on serde and reads 70 ms.

### Conflict prevention (`perf --search`, "conflict check" rows)

`PredictConflicts` (docs/architecture/session-and-state.md "Conflict prevention") runs in the daemon, never on the render thread, debounced 2 s and cached by `(head oid, base oid)`. Release, 2026-10-20, Linux, the search fixture (`perf --search --commits 50000`; a branch forked 100 commits back editing `f.txt`, which every later commit edits, against `main`), median of 3, ms:

| measurement | git2 | system | budget |
|---|---|---|---|
| the merge itself (`predict_merge_conflicts`) | 0.6-1.2 | 1.6-1.9 (1 spawn) | 150 (enforced) |
| request, cold (base resolution + merge), Base branches = `main` | 3.1 | 9.4 | reported |
| request, same HEAD and base (cached) | 0.8-1.7 | 5.7-8.2 | reported |
| request, default `**`, 101 branches, new HEAD | 113-128 | 151-172 | reported |
| request, default `**`, same tips (distance memo) | 1.1 | 5.7 | reported |

The merge costs milliseconds on 50,000 commits (it reads three trees, not the history). What costs is finding the base: one graph walk per candidate branch (`ahead_behind`: a walk of the commit memo on both backends, see "Ahead/behind" below), capped at 300 candidates (`MAX_BASE_CANDIDATES`), which is why a new HEAD with the default `**` over 101 branches takes 110-170 ms. That is paid once per HEAD change, off the render thread, and the daemon keeps the distances per `(tip, base)` so a repeat request (a fetch that moved one branch, Settings closed) re-walks only what moved. The deterministic guards are `tests/conflict_prevention.rs` (one merge per `(head, base)`, a debounced burst costs one merge).

Operations without a row (stashes, worktrees, remotes, lfs, conflicts, "diff full", the "log 5000 (poll, not modified)" row and the 200-dirty mutations) are reported, never budgeted. Note the poll row measures about 36 ms in this harness: it re-reads the whole log over one connection, not the cached 0.5 ms path of the TUI poll, so it is informational only.

Commit total for the status line (`count_commits`, the `commit count` rows): git2 delegates to system git, so both backends are one `git rev-list --count` spawn when cold and the daemon's `ReadCache` answers the repeat with no spawn while the refs stand still. "Warm" is reported, not budgeted: in this harness the refs are mutated between the git2 and system passes, inside the cache's 1 s racy window, so a warm read sometimes spawns; the deterministic guard is `cache::tests::the_commit_total_is_cached_until_a_ref_moves`. The 50,000-commit figure is measured by `perf --search` (below): see "commit total".

### Workspace search (`xtask perf --search`, `xtask/src/perf_search.rs`)

```
cargo run --release -p xtask -- perf --search      # 50,000 commits x 10 repositories, both backends
GITPOULPI_PERF_DIR=/tmp/gp-perf ...                # fixtures elsewhere (a few hundred MB; default target/perf)
```

A 50k-commit repository (one `git fast-import`, 3 s) cloned locally nine times (hard-linked objects), each searched through an in-process daemon over IPC. Budget, the maintainer's ask: a **warm query under 150 ms for 10 repositories of 50k commits, so under 15 ms per repository** (median over six query shapes: verbatim, a symbol, a prefixed one, a fuzzy one, a miss). Absolute milliseconds, not scaled by the spawn floor: a warm query spawns nothing. `--enforce` is the default here too; `--no-budget` only prints. Release builds only (a dev build is several times slower).

Baseline: release, 2026-10-14, Linux, load average 3-6, 50,000 commits each:

| measurement | git2 | system | budget |
|---|---|---|---|
| commit total, 50,000 commits (`count_commits`, no daemon cache; median of 3) | 11.6 ms | 9.5 ms | <= 60 ms |
| commit total, 50,000 commits, `log.commit_count = "libgit2"` (in-process revwalk, no spawn; median of 3, machine under load) | 259 ms | 234 ms | reported (the point is zero spawns: the setting is for machines where each spawn is slowed by antivirus scanning) |
| cold index build of one repository (median) | 293 ms | 245 ms | reported (off the request: the window gets the refs at once, `partial`) |
| warm query, one repository (median / slowest sample) | 4.4 / 11.8 ms | 4.1 / 13.5 ms | <= 15 ms |
| warm query over 10 repositories, one after another | 45.8 ms | 41.0 ms | <= 150 ms |
| incremental update after 1 new commit (waits for it) | 17 ms | 21 ms | reported |

Where the time goes: one stat walk of the ref files for the fingerprint, then a scan of the lower-cased subjects (`fuzzy::score_lower`, an ASCII byte path for the in-order tier, no allocation per commit) and a partial selection of the best 50 instead of a sort. The commit index is built by a background thread that holds no repository lock, so a mutation is never queued behind it (`search.rs`); `commit_messages` on the system backend is three spawns (`for-each-ref`, `rev-parse HEAD`, `log --stdin`), four when it checks a known tip for a rewrite (`rev-list`).

The window's share (S2, `workspace_search/tests.rs`, `a_keystroke_over_ten_repositories_costs_the_window_a_few_milliseconds`): ten repositories answering forty hits each plus ten hosting caches of 300 items, merged, grouped and painted per keystroke: **3.8 ms in a release build, 12 ms in a dev build**; the test caps it at 60 ms (dev). The path from a keystroke to results is the 60 ms debounce, the daemon's warm query (41-46 ms over ten repositories, sequential in the CLI, concurrent in the window, one request per repository on the shared connection) and this slice, so the first results show well under the 150 ms budget. The hosting caches are read once, on a thread, when the popup opens; nothing on the render thread touches a disk or a socket.

## History readers on a 358,000-commit repository (CLI, 2026-12-27)

Measured through the `gitpoulpi` CLI on a clone of a 358,000-commit repository, with and without the commit-graph file (changed-path filters), Linux, machine under load (load average 20-50, other builds running: read the ratios, not the absolute milliseconds).

- **A one-shot CLI call starts its own daemon and drops it on exit** (`Session::connect(.., publish = false)`), so its read cache, the Log held for the targeted refresh and the search index start empty every time. "The second call was as slow as the first" was this, not a cache that fails: against a daemon that stays (`gitpoulpi daemon start -s <name>` first, then the same commands with `-s <name>`, or the MCP server, the TUI or the desktop window) the second call is a cache hit. Log `-n 200`: 9.4 s, then 1-3 ms (no commit-graph file, libgit2); search: 5.9 s (a 200,000-commit index, the default `search.commit_limit`), then 60-110 ms; the 15 ms per 50,000 commits above is that second figure. To measure a repeat from the CLI, keep a daemon.
- **Search, first query**: git's own `log --format=%H%x01%an%x01%ct%x01%B` over the same 200,000 commits takes 3.2-4.2 s (2.0-2.9 s with no commit-graph file, where git's walk is the whole cost); the rest of the first query (about 2 s) is the three spawns, the pipe, decoding and the two lower-casings of the arena. Not profiled further.
- **Blame**: libgit2's `blame_file` took 51-63 s with the file and 38-58 s without (12-30 s on a quiet machine) because libgit2 cannot read the commit-graph file; the delegated `git blame --line-porcelain` takes 0.24-0.30 s with the file and 0.8-1.1 s without (load average 35), and its JSON for the same file is byte-identical to libgit2's. `Git2Backend::blame` delegates to the system backend like `file_history` (guard: `gitpoulpi-git2-backend/tests/spawn_budget.rs::git2_blame_is_the_system_git_blame`).
- **File history** is one `git log --follow -M --diff-merges=first-parent --raw --numstat -z` process, the same arguments on both backends. Run alone with the same arguments it takes 3.1-4.1 s (with the file) and 3.3-4.5 s (without), the same as the same call without `--numstat`; we add nothing measurable on top of git. Git's floor is the walk with a rename-aware pathspec filter over a long history; there is no cheaper way to the same answer short of caching pages (a page is a pure function of the start commit, the path, the skip and the limit; only the desktop keeps them, in `gitpoulpi_link::file_history_cache`).
- **`lost-commits`** (deep, the default) takes about 8 s: `git cat-file --batch-all-objects --unordered --batch-check` reads the type of all 3.66 million objects (5-8 s), then `git log --stdin` with the 358,000 commits it found as extra starts (1.6-3 s). The reflog and undo-pin passes are 20-50 ms and `--no-deep` is the fast mode. A cheaper dangling search would be a redesign (for example a type-only pass over the pack indexes, or `git fsck --lost-found` style reachability), not a fix.

## Repository tuning (`xtask perf --tuning`, `xtask/src/perf_tuning.rs`)

```
cargo run --release -p xtask -- perf --tuning                  # 50,000 commits, 20,000 files
cargo run --release -p xtask -- perf --tuning --files 100000   # a larger working tree for the status rows
```

What git's commit-graph file (kept by the daemon, `git.commit_graph_maintenance`), the file system monitor and the untracked cache (Settings > Git & encoding, `core.fsmonitor` / `core.untrackedCache`) change. Fixture: one `git fast-import`, 50,000 commits on `main` (a merge of a one-commit side branch every 100th), a first commit of 20,000 (or 100,000) files in 200 folders, each later commit editing one, 100 branches. Each backend is called directly (no daemon, so no cache answers a repeat); the states with and without the file take turns sample by sample (the file renamed away and back), as do the three status states, so a load that drifts favours neither. Median of 9, release, 2026-12-04, git 2.56. Linux: load average 11-28 (other builds running). Windows: the local VM (8 cores, `D:` excluded from scanning), git 2.56.0.windows.3. Report only, no budget (machine-dependent). Log rows: all refs; the first page is `general.initial_commits_in_graph` (5,000). Commit count: system column is `count_commits` (`git rev-list --count`, also what the git2 backend runs), git2 column is the in-process libgit2 count (`log.commit_count = "libgit2"`).

| measurement, ms | Linux git2 | Linux system | Windows git2 | Windows system |
|---|---|---|---|---|
| log first page (5,000), no commit-graph | 254 | 197 | 368 | 295 |
| log first page (5,000), commit-graph | 256 | 32 | 371 | 108 |
| log 200, no commit-graph | 245 | 186 | 349 | 267 |
| log 200, commit-graph | 244 | 4.7 | 359 | 54 |
| commit count, no commit-graph | 236 | 170 | 340 | 268 |
| commit count, commit-graph | 240 | 20 | 343 | 64 |
| status 20,000 files: plain / untracked cache / cache + monitor | 83 / 62 / 72 | 19.0 / 19.7 / 16.3 | 58 / 58 / 59 | 64 / 66 / 78 |
| status 100,000 files: plain / untracked cache / cache + monitor | 228 / 301 / 238 | 72 / 64 / 55 | 292 / 292 / 285 | 109 / 134 / 185 |
| commit-graph write, first (`--changed-paths`), 20,000 / 100,000 files | 1,388 / 2,228 | | 2,038 / 3,263 (8,321 in one run) | |
| commit-graph write after one commit, 20,000 / 100,000 files | 241 / 270 | | 368 / 693 | |
| freshness check, nothing to write (in-process, no spawn) | 0.16 | | 0.7-1.6 | |

What it says:

- **The commit-graph is git's gain, and a large one**: the system backend's first log page is 3-6x faster, a 200-commit page 4-40x (`--topo-order` streams with generation numbers instead of walking the whole history first), the commit total 4-8x. Since the git2 backend counts with system git, its status bar total gains as well.
- **libgit2 1.9.7 did not gain** (the git2 columns above, measured before "The first Log page" below): its reader refuses any file holding a chunk it does not know, and git writes the generation-data chunk (`GDA2`) by default, so libgit2 walked without the file. The git2 backend now reads the file itself; see the next section.
- **The write is background work**: a first write of 1.4-8 s (the changed-path filters of every commit; low priority, a few seconds after the first request, never on a request's path), then a few hundred ms after new commits (git reuses the filters it has). The check that decides there is nothing to write costs well under 2 ms and no process.
- **The monitor and the untracked cache are no sure win, which is why they stay an explicit per-repository switch**: libgit2 reads neither (its column moves only with load), so they matter only where System git runs the status (the Status row of Settings > Git backend). On Linux they took the system status of the 100,000-file tree from 72 to 55 ms (-24%) and changed nothing at 20,000 files. On the Windows VM they made it slower in every run (109 to 185 ms at 100,000 files; three runs, the same direction each time): its disk is a virtual one excluded from scanning, where a plain status already costs little and the monitor's round trip shows. They are expected to pay off where reading the working tree is expensive (a physical disk, a scanned folder, several hundred thousand files); that was not measured here. The Settings hint appears from 10,000 tracked files (`LARGE_REPO_INDEX_ENTRIES`) and only says the switches "can" help; revisit the threshold with a measurement on such a machine.
- **Upkeep never runs in tests or in the other perf rows**: `isolate_process_env` and `xtask perf` / `perf --search` set `GITPOULPI_GIT_COMMIT_GRAPH_MAINTENANCE=false`, so the fixtures keep whatever the rows above were measured with (none: the perf fixture's history is fast-imported and has no commit-graph file, which is what the "no commit-graph" rows are).

## The first Log page (`xtask perf --first-page`, `xtask/src/perf_first_page.rs`)

```
cargo run --release -p xtask -- perf --first-page     # 50,000 commits, 2,000 files, the --tuning fixture
```

libgit2's date + topological walk (`TIME | TOPOLOGICAL`, what the git2 Log asks) parses every commit the tips reach before it gives the first one. libgit2 1.9 refuses git's commit-graph file (it errors on the `GDA2` chunk git writes by default since 2.36), so it inflated 50,000 commit objects before the first row: 0.5-1 s. `reads/commit_graph.rs` reads the file itself (the single file, else a split chain; only `OIDF`, `OIDL`, `CDAT`, `EDGE`) and `reads/graph_walk.rs` runs libgit2's walk over it, step for step (push order, `limit_list`, `sort_in_topological_order` with libgit2's unstable binary heap), so the order is libgit2's with or without the file. Commits newer than the file are parsed through libgit2, as git does. Shallow repositories, grafts, SHA-256, or a file that does not add up walk with libgit2 as before. The in-process commit count (`log.commit_count = "libgit2"`) uses the same walk.

Release, 2026-12-18, git 2.56, all refs, each git2 sample a first walk (the kept walks dropped). Machine under heavy load (load average 14-40, other builds and the VM sharing the host), so read the ranking and the ratios, not the absolute values. "first" is the first sample of a fresh process, then the median of 7. Windows: the local VM (8 cores), git 2.56.0.windows.3, the fixture on a drive the on-access file scanner inspects (`C:`), real-time scanning on; ms:

| first page (5,000), with the commit-graph file | Linux | Windows (two runs) |
|---|---|---|
| git2, libgit2's walk (before) | 345 / 505 | 502 / 579, 404 / 919 |
| git2, commit-graph reader (after) | 51 / 68 | 75 / 108, 55 / 137 |
| system git (`git log --topo-order`) | 36 / 77 | 214 / 163, 109 / 195 |
| `git --version` (one process start) | 1 / 1.7 | 56 / 56, 47 / 70 |

| other rows, medians | Linux | Windows (two runs) |
|---|---|---|
| first page, no file: git2 (libgit2's walk either way) / system git | 435-587 / 326 | 538-913 / 422-781 |
| whole history (50,500 nodes), file: git2 before / after / system git | 864 / 793 / 739 | 753-1005 / 705-861 / 928-1188 |

What it says:

- **With the file, the reader is the winner on both systems**: 7-8x faster than libgit2's walk, level with system git on Linux (no spawn costs there), ahead of it on Windows, where each process start costs 45-110 ms more with on-access scanning. No setting: `git_backend.operations.log = "system-git"` stays the way to send the Log to git.
- **Without the file**, system git is faster than libgit2 by about a third; that state is short-lived, since the daemon writes the file a few seconds after the first request (`git.commit_graph_maintenance`, on by default).
- **The whole history** is dominated by turning 50,000 commit objects into rows (message decoding), not by the walk; the Log never asks for it at once (pages of `general.initial_commits_in_graph`, then paging from the kept walk).

Enforced by the task (`--no-budget` prints only): the git2 first page with the file at most 0.4x libgit2's walk measured in the same run (measured 0.13 on Linux, 0.15-0.19 on Windows; a ratio because the absolute values moved 2-3x with the host's load and the ratio did not), and the reader's order equal to libgit2's over the whole fixture. Deterministic guard: `crates/gitpoulpi-git2-backend/tests/graph_walk_order.rs` (random histories full of equal dates and older-than-parent dates, octopus merges, several roots, tags of tags, trees and blobs, a symbolic remote HEAD, a detached HEAD, a stale file and a two-layer split chain: the same order as libgit2's walk for every walk shape the Log asks, the reader counted as answering; a truncated file falls back).

### The first open with no commit-graph file (`perf --first-page --provisional`)

```
cargo run --release -p xtask -- perf --first-page --provisional    # 400,000 commits, off by default (a large fixture)
```

A repository just cloned has no commit-graph file, and its exact first page (`--topo-order`, libgit2's date + topological sort) needs the whole history before its first row: 2.6 s for system git and 4.2 s for libgit2 on a 358,000-commit repository. So the Log is first asked for under a deadline. When the exact page has not answered after 200 ms with no commit-graph file, or after 1 s with one (a file that covers little of the history, an old file then a very large fetch, a file our reader cannot use; `GITPOULPI_LOG_PROVISIONAL_AFTER_MS` sets both for a measurement), the link asks for a provisional page too (`LogOptions::provisional`): a walk by commit date that streams, so it reads only the commits it gives (system git: `git log` without `--topo-order`; libgit2: its own queue over the tips, because libgit2's revwalk parses every reachable commit before the first one whatever the sort). `provisional_order` then puts every loaded parent after its loaded children. About 99 % of the rows match the exact page, the first difference is far down (row 415 of 5,000 on the Rust repository), and the exact page replaces it when it lands (selection and the commit on top of the view kept by id).

| generated repository, 400,000 commits, no file, first page (5,000) | first / median of 3 |
|---|---|
| git2, provisional | 37 / 36.9 ms |
| git2, exact | 2553 / 2517 ms |
| system git, provisional | 37 / 36.3 ms |
| system git, exact | 1629 / 1637 ms |

Enforced (`--no-budget` prints only): both provisional pages in at most 1 s, and no parent above its child in them.

Start to first refresh applied in the terminal UI, release, Linux, 358,422 commits, 181 refs, 65,738 files (the machine was loaded, load average 8-30; the file removed before every sample):

| | libgit2 | system git |
|---|---|---|
| before, no file | 4.30, 4.31, 4.64, 4.73 s | 2.75 s |
| after, no file | 394, 364, 357, 390 ms | 373, 372, 354, 382 ms |
| with the file (unchanged) | 354, 351, 353 ms | 0.47 s |

What stays true: the provisional page is never cached by the daemon (a request that asks for it bypasses the read cache and the kept walk), no later page is asked for while it is held (a page of the exact walk would mix two orders), shallow clones and grafts (parents rewritten) get the exact page, and the CLI, the MCP server and an older client never ask for it, so they always get the exact one. The commit-graph file is written in two steps by the daemon, in the background: the plain file first (about 3 s), the changed-path filters after (about 30 s), so the next open is fast sooner; a file left without filters is not written again.

## Idle cost of a window on a big repository (`cache/idle.rs`, `cache/idle/submodule_tests.rs`)

An open window polls every 2 s. On a repository with a submodule list the daemon read the status and the submodule list on every poll: the idle stamp (file times of the git directory and of every folder of the working tree) refused such a repository, and `Submodules` was not an idle read at all. On the Rust repository (65,738 files, 358,000 commits, 13 submodules, none checked out) that was 220-250 ms of status plus 90-110 ms of submodule list every 2 s with the libgit2 engine; with the system git engine one `git status` and one `git submodule status` process every 2 s (their CPU is in the children's time, which the first measurement left out).

Release, Linux, no key pressed, a private copy of the repository, load average 5-11 (other work running; old and new back to back), CPU of the process plus its children over 40 s after a 20 s settle, RSS at 20 / 40 / 60 s (the two small repositories: the process alone, children not counted, from a first run under load 5-11; no difference between before and after is claimed there):

| repository, engine | CPU before | CPU after | RSS before (MB) | RSS after (MB) |
|---|---|---|---|---|
| Rust (65,738 files), libgit2 | 23 % of a core | 7 % | 689 / 731 / 764 | 592 / 595 / 595 |
| Rust, system git | 16 % | 6 % | 261 / 261 / 261 | 267 / 267 / 267 |
| 21,500 commits, libgit2 | 3.0 % | 2.3 % | 144 / 146 / 156 | 131 / 131 / 131 |
| 21,500 commits, system git | 1.8 % | 2.1 % | 109 / 109 / 110 | 108 / 109 / 109 |
| 100 commits, libgit2 | 1.7 % | 1.6 % | 76 / 75 / 75 | 75 / 75 / 75 |
| 100 commits, system git | 1.6 % | 1.6 % | 69 / 69 / 69 | 68 / 68 / 68 |

What the 7 % left is: the walk that tells whether anything in the working tree changed (a `stat` of each of the 65,000 files, about 85 ms, once per poll: the status and the submodule list share it), the same cost `find` has on that tree. It grows with the number of files and cannot go lower without a file-system watcher. The small repositories do not have this cause: their daemon work is under 0.1 s per 30 s, what is left there is the terminal UI thread's wake-ups.

Memory: the growth was allocator retention, not a leak. Calling `malloc_trim(0)` in the running process (gdb) gave back 170-230 MB every time, and what stayed in use after the trim was flat (498-542 MB over 85 s) while the untrimmed size oscillated between 700 and 754 MB. Each libgit2 status allocates and frees its walk of 65,000 entries on a different thread; glibc's per-thread arenas keep the freed pages. With the status read once and then answered from memory the churn is gone and the size stays flat. The allocator is not touched.

The walk never delays a status someone waits for: the first read of a repository, the first one after a mutation and the one that finds an outside change run at once and store nothing, and the next poll takes the stamp (`a_status_someone_waits_for_does_not_walk_the_tree_first`). Before, two walks came first; on Windows, where a `stat` costs far more than on Linux, they were most of the time before the graph of a repository of this size. Windows, the Rust repository, libgit2, builds alternated: the status took 1.4 s with the walks first and 0.42-0.45 s without them, as before the stamp covered this repository. Idle there over 40 s: 28 % of a core before, 13 % after; private memory 235 MB before, 156 MB after.

Detection is unchanged: an edit, a new or deleted file, a commit, a branch switch, a stage by another program, and now the same inside a checked-out submodule, are read at the next poll (`an_outside_change_inside_a_submodule_is_read_at_the_next_poll` and the working-tree tests of `cache/idle/tests.rs`). The desktop shares the link and the daemon, so it gets the same: the same polls, the same answers from memory.

Guards (counted work, no clock): `an_idle_poll_of_a_repository_with_submodules_runs_no_backend_read` (hits and misses), `the_status_and_the_submodule_list_of_a_poll_share_one_walk` (walks of the tree), `checking_out_a_submodule_is_read_at_the_next_poll`. Each was falsified: returning `None` for a repository with a submodule list, leaving `Submodules` out of `is_idle_read`, not stamping the checked-out submodules, and stamping once per read each turned its test red.

## Memory after use (`gitpoulpi-daemon/src/memory.rs`)

glibc keeps the pages a big read frees: each thread that allocates gets its own arena, and a status or a log page of a large repository allocates and frees tens of megabytes on whichever thread runs it. The resident size stayed at the peak of the work. The daemon now asks glibc to return its free pages (`malloc_trim(0)`) one second after a read, a transfer or a mutation that took 40 ms or more (an answer from the read cache never asks: an idle poll of a big tree would trim every 2 s), and the terminal UI asks after leaving a tab's window. Requests made inside that second make one trim, on a thread of its own: never the render thread, never the thread that ran the read. Nothing else changes (no arena cap, no new allocator, no setting). On other platforms than Linux with glibc (Windows, macOS, musl) the code is compiled out and nothing changes; their allocators were not measured.

Release build, Linux, libgit2 engine, 60 F5 then 200 PageDown (21,500 commits; 12 s settle) or 10 F5 then 200 PageDown (Rust, 65,738 files, 358,000 commits; 20 s settle), process and children, load average 2-12, old and new back to back, 3 runs each:

| repository | before RSS (MB) | after RSS (MB) | CPU before | CPU after |
|---|---|---|---|---|
| 21,500 commits, after the F5 burst | 169 / 170 / 161 | 159 / 152 / 149 | 14.2-14.3 s | 14.4-15.3 s |
| 21,500 commits, after the page-downs | 208 / 212 / 204 | 160 / 160 / 161 | 14.6-14.8 s | 14.8-15.7 s |
| Rust, after the page-downs | 883 / 862 / 858 | 427 / 433 / 420 | 22.7 / 21.7 / 24.0 s | 25.2 / 23.0 / 22.0 s |

On Rust the CPU of the two builds overlaps (one build alone varies by 2 s); on 21,500 commits the new one used 0.2 to 1 s more over the whole run. One trim took 1 to 5 ms there and 10 to 40 ms on Rust. Compared with the other ways of reaching it, same repositories, same driver:

| way | 21,500 commits | Rust | CPU of the F5 burst |
|---|---|---|---|
| glibc as it was | 204-212 | 858-883 | 14.2-14.8 s |
| trim after a big read (this) | 160 | 420-433 | same |
| trim blind, every second | 146-165 | not measured | same |
| `MALLOC_ARENA_MAX=2` | 140-146 | not measured | about twice |
| jemalloc preloaded (`background_thread`, 1 s decay) | 163 | 343-354 | same |

What stays resident after the trim is live data plus the file-backed pages (the binary, the memory-mapped packs and commit-graph file of the repository, which the system can reclaim): on Rust about 220 MB of anonymous memory at 20 s, 360 after the page-downs. A jemalloc built into the program would take about 80 MB more off Rust than the trim, at the price of a C toolchain on every release target (it does not build for MSVC); not done.

Guards (counted trims, not megabytes): `memory::tests::requests_made_close_together_run_the_action_once`, `a_request_after_the_run_makes_another`, `the_request_returns_before_the_action_runs`, `only_a_long_work_is_worth_a_trim`, and `cache::idle::tests::a_poll_answered_from_memory_did_not_run`. The first was falsified: letting every request start its own wait turned it red.

## Stale stat cache (`xtask perf --stale-index`, `xtask/src/perf_stale_index.rs`)

A checkout copied with `cp -a` (or restored, or `touch`ed) keeps its content but not the stat data the index recorded (inode, ctime, sometimes mtime), so a status must read and hash every tracked file to learn that nothing changed. `git status` then writes the refreshed stat data back (when it can take `index.lock`), so only its first run pays. libgit2's status did not: every 2 s poll re-read the whole working tree (measured on a real copy: 70-90 MB/s and half a core, for as long as the window stayed open).

The git2 backend now refreshes too (`reads/stat_cache.rs`): when a plain status hashed more files than the same-size edits it reported (libgit2's `git_status_list_get_perfdata`, declared there since the `git2` crate does not wrap it), it takes `index.lock` itself, copies the index into the lock (its time kept, so racy entries are judged as on the real file), runs the status again with `update_index` against that copy and renames the copy over the index only when libgit2 rewrote it. Not libgit2's `update_index` on the real index: libgit2 locks only to write, so a `git add` by another process between its read and its write would be lost. A held lock or an unwritable `.git` skips the refresh (the status already computed is the answer). Guards: the contract checks in `contract/stat_cache.rs` (both backends: refreshed, entries unchanged, a same-size edit stays modified, locked, read-only, merge and rebase conflicts), `reads::stat_cache::tests` (the next status hashes nothing) and `gitpoulpi-daemon/tests/stat_cache_idle.rs` (one index write, later polls write nothing and broadcast nothing; a status is a read, and the daemon watches refs, not the index).

Release, 2026-12-06, Linux, load average 19-34, git 2.56.1, 2,000 files x 32 KiB (66 MB), median of 5; MB is `rchar` of the process (the system backend's `git` children included):

| status | git2 before | git2 after | system (unchanged) |
|---|---|---|---|
| first, every file restamped | 174 ms, 66 MB | 343-356 ms, 133 MB | 146-150 ms, 66 MB |
| second | 173 ms, 66 MB | 4.1 ms, 0.2 MB | 3-5 ms, 0 MB |
| third and every later poll | 170 ms, 66 MB | 4.0 ms, 0.2 MB | 4-5 ms, 0 MB |

The first status reads the tree twice (the plain pass that finds the stale entries, then the refresh under the lock); that is paid once per copy. Left as is: a refresh drops the index extensions libgit2 does not write (untracked cache, fsmonitor), which git rebuilds at its next status; and the trigger is a count, so stale entries no more numerous than the same-size edits of the working tree are not refreshed (the counter cannot tell a hashed stale file from a hashed edited one; an edit that changes the size is never read).

## The Radar scan (`radar::worker`, guards in `radar/worker/tests.rs`, `repo_probe` tests)

A Radar round is dominated by the calls it makes one after the other, so the budgets count calls and overlap; one wall clock guard has a wide margin. Measured with the hosting fake of `radar/worker/tests.rs` (`cargo test -p gitpoulpi-tui --lib radar_scan_timings -- --ignored --nocapture`: every list call waits a timer, a client costs a sleep standing for the credential-helper subprocess that reads the token), 16 GitHub repositories, four asked at a time, 2026-10-27, Linux, debug build, median of 1 (the numbers are timers, not CPU):

| scenario | before | after |
|---|---|---|
| 100 ms per call, 50 ms per token read: first fetched row / list complete | 707 ms / 2829 ms | 254 ms / 862 ms |
| 100 ms per call, free tokens: first / complete | 506 ms / 2026 ms | 203 ms / 811 ms |
| 4 repositories, 100 ms per call, 50 ms per token: first / complete | 707 ms / 708 ms | 252 ms / 253 ms |
| clients built (token reads) for 16 repositories | 64 | 1 |
| list calls in flight at once | 4 (one per repository) | 12 (three per repository) |

Where the time went (each is a trap if reverted):

- **Calls inside a repository were serial.** `fetch_snapshot` asked the pull requests, then the issues, and `fetch_extras` the mentioned requests, the checks and the mentioned issues: five round trips in a row on GitHub. The pull request and issue lists now go out together (`tokio::join!` in `fetch_snapshot`, over `pulls_part` / `issues_part`), then the three extras together: two round trips. The limit of four repositories stays (it is in the user docs), so at most 12 calls are in flight, 3 per repository.
- **A token was read per client**, and a repository builds up to four: a `git credential fill` subprocess each (64 for 16 repositories; a heavy helper such as Git Credential Manager costs hundreds of ms each). `RadarFactory` keeps tokens per profile for the length of a round (`TokenMemo`, cleared by `ClientFactory::new_round`, so a refresh after a reconnect reads the new token). A failed lookup is never kept.
- **`config.toml` was parsed twice per repository** by `FsPrepare` in the cache phase that precedes every network call; `PerRound` reads it once per round (`Prepare::begin_round`).
- **The ETag cache was cleared whole at 64 entries** (`conditional.rs`): the Radar asks about five lists per repository, so a scope of 13 or more repositories wiped its own validators on every round and every refresh paid full bodies. It now holds 512 and evicts the entry untouched the longest.
- **The WIP probe (`repo_probe::start`) ran one `git status` at a time**; it now runs four (`WORKERS`), in list order. 16 `git status` of this repository: 64-85 ms one at a time, 20 ms with four at once (warm disk; a cold disk or a large work tree widens the gap).

Not changed, noted: `ReqwestTransport` sets `pool_max_idle_per_host(0)` (a kept-alive connection belongs to the runtime that opened it, and each Radar thread has its own), so every call pays a TCP and TLS handshake. Sharing one runtime across the Radar threads would remove it; that is a bigger change than this slice. Rows already appear progressively (cached rows first, then each answer as it lands) and nothing here runs on the render thread.

Guards: `one_repositorys_lists_are_asked_together` (peak 3 for one repository, five calls), `a_round_reads_each_token_once_and_the_next_round_reads_it_again`, `a_token_that_failed_to_load_is_asked_for_again`, `what_is_read_once_per_round_is_read_once_until_the_next_round`, `a_sixteen_repository_scan_waits_two_round_trips_per_wave` (40 ms calls, 20 ms tokens: first row under 250 ms, list complete under 600 ms; the old shape needed about 1120 ms), `conditional::tests::a_full_cache_drops_its_oldest_entry_not_all_of_them`, `repo_probe::tests::the_probe_runs_several_repositories_at_once_and_never_more_than_asked`.

## History rewrite content engine (`xtask perf --rewrite`, `crates/gitpoulpi-git2-backend/tests/rewrite_content_perf.rs`)

Release build, Linux, SSD, warm cache. The fixture is `import_content_history`: a linear history whose every commit adds two text files holding a fake token (twice as many unique text blobs as commits) and rewrites a key file under `secrets/`, plus 20 branches and 20 tags. Targets are the plan's table (Windows, real-time antivirus scanning on); the test asserts the preview times, other sizes are interpolated from the 10k column.

| run (preview; apply in brackets) | 10k commits | target | 100k commits | target |
|---|---|---|---|---|
| remove `secrets/` (no blob read) | 0.78 s (0.06 s) | < 3 s | 13.8 s (0.64 s) | < 30 s |
| replace text, 20k / 200k unique blobs | 1.6 s (0.24 s) | < 20 s | 26.3 s (2.8 s) | < 4 min |

Spawns: preview + apply of a content run is 8 without a remote and at most 10 with one (the metadata run's budget plus one `status` and one `read-tree`), whatever the history size (`spawn_budget_rewrite.rs`). The time is trees and blobs read once through one `cat-file --batch` and written to the temp pack as they are made; the 100k remove run is superlinear against 10k because the root and `src/` trees grow with the history.

## Markdown layout (`md_render_bench`, `#[ignore]`, release: `cargo test -p gitpoulpi-tui --release md_render_bench -- --ignored`)

| operation | measured | budget |
|---|---|---|
| Layout of 500 comments of about 1 KB at 100 columns (best of 5; load average about 50) | 28 ms | under 40 ms |
| Cache hit (`DocCache`) | under 2 us | under 500 us |
| Paint 50 lines from a ready layout | 140 us | under 2 ms |

Trap: the width lookup (`cell_text::char_cells`) per char is the hot spot of a layout (65 ms with it, 28 ms with the ASCII fast path of `md_render::layout::cw`).

The conversation view (`conversation_ui`) lays its rows out through this same renderer, on a worker, so the rows above are its budget: a first window is at most 300 entries (the host's cap, not a perf choice), and a width change repaints the old layout until the new one arrives. What is deliberately **not** budgeted: the saved copy (a JSON of at most 2 MB, written after a read, 50 files kept: `conversation_ui/cache.rs`) and the AI repository context (`GitBackend::grep_tree` and the file reads run on the daemon off the render thread; their size is bounded by `ai.limits.hosting_reply_*`, not by time). If a conversation of several thousand comments ever feels slow, measure `md_render_bench` first.

## TUI budgets (`xtask perf --tui`, `xtask/src/perf_tui.rs`)

Measured over a 10 s idle window with the Log open, then a held Down x300 at 100 Hz, then 40 key-latency samples. Baseline: three runs, release, load average 2.4-5.

| check | baseline | budget |
|---|---|---|
| idle CPU (UI thread, else process) | 0.1-0.2 % (process 0.6-0.7 %) | <= 2 % |
| idle terminal bytes/s | 0 | 0 |
| idle terminal writes/s | 0 | 0 |
| held Down x300 wall time | 3.00-3.01 s (the keys alone take 3.0 s to send) | <= 3.3 s |
| held key CPU (UI thread, else process) | 20 % (process 41 %) | <= 45 % |
| key -> first byte p90 | 2.2-2.5 ms (4.5 ms seen on a loaded box) | <= 6 ms |
| start -> repository shown, clean / with a leftover port file | 0.3 s / 0.3 s (Linux, debug) | <= 1 s each |

**Startup rows** (`perf --tui`, also alone with `--startup-only`): spawn to the `tui-open first refresh applied` line of the timing log (`GITPOULPI_TIMING`, with `TMPDIR`/`TMP`/`TEMP` pointed at a private dir so the log is this run's), best of two starts, in a fresh config dir. Two rows: `start -> repository shown (clean)` and `(leftover)`, where the config dir holds a `.port` file naming a closed port and no recorded process, what an older build left on every exit. Budget <= 1 s each. Linux, debug build, 2000x5000 fixture, 2026-10-28: 0.28 s clean, 0.31 s leftover (the leftover case is instant to refuse on Linux; the row exists for Windows, where before the fix it was clean + 2.2 s: connect to the dead port, ~2 s to be refused). A leftover file with a dead recorded process is deleted without any connect (unit tests in `gitpoulpi-ipc` `discovery`).

**Idle is 0 bytes.** `quiet_backend::QuietBackend` (the TUI's ratatui backend) drops an empty frame diff and cursor commands that restate the known state, so a poll tick that changes nothing writes nothing (before: a 24-byte `ESC[39m ESC[49m ESC[59m ESC[0m ESC[?25l` about every 2 s). The Kitty synchronized-update bracket is held back until a frame writes something. "Settled" in the measurement means no byte for 6 s: a status message lives at least 3 s and its removal is one legitimate repaint, which would otherwise land in the window.

## Diff changed-word emphasis (`diff_view/intraline.rs`)

Computed while the diff rows are built (`DiffContent` caches them), never per frame, on the UI thread, so every step is bounded: a line over 1000 chars gets none; one removed/added pair fills at most a 250,000-cell LCS table (past it the whole differing middle is marked); one hunk fills at most 2,000,000 cells in all; a file with more than 20,000 changed lines gets no emphasis at all. Shared head and tail tokens are trimmed before the table, so the common one-word edit costs a few tokens. Measured by `diff_view::tests::intraline::a_large_hunk_is_emphasised_within_budget` (3,000 removed + 3,000 added lines of about 40 chars, the whole render, debug build): about 190 ms, so about 0.06 ms a pair.

## Desktop File History step (`tests/diff/history_step_perf_window.rs`, `util::step_timer`)

A step through the File History list (Up / Down, a click) reads the selected commit's file once and lays its rows out once, in the Diff mode and in the File mode; a held key (steps inside the 40 ms debounce) reads and lays out only the row it stops on. The guard counts (`DiffPane::builds`, `InsightPanel::reads`) instead of timing, so it holds on a loaded machine; a second layout of a 3,000-line diff per step, a read per row a held key passes, or a second read per File step each turn it red (all three checked by breaking the code).

To time a step on the machine that shows it, set `[log] level = "debug"`: every step writes `File History step - N ms (read R ms, layout L ms, paint P ms)` (or `File History (file) step`) to the application log when the frame that shows it is painted. The read part includes the debounce for a key press. Windows VM, release, 2026-12-10, real key presses, a 4,000-line file with 40 commits (2,667 lines changed per commit) and a 1,569-line file of this repository (4,458 commits), the build before the sideways-scroll and whitespace changes and the build with them, run back to back: Diff mode 100-200 ms a step on the big file and 70-110 ms on the real one, File mode 80-100 ms, the same for both builds, inline, Side by side and whole-file alike; a click 15-40 ms (the diff is cached). Most of a key step is the debounce and the read (50-70 ms).

What a step costs the operating system is guarded too (`tests/history_step_os_window.rs`, a binary of its own because the counters are process-wide): no `git` process (`total_spawn_count`), no repository opened again (`gitpoulpi_git2_backend::kept_open_count`), no file written in the temporary folder or under `.git`, and a File step back to a commit read before reads nothing (`gitpoulpi_link::file_view_reads`). Before, every step opened the repository again (libgit2 reads the config files, `HEAD` and the pack indexes on each open, which a folder with on-access file scanning makes slow): the reads of a commit's diff or file now share one kept repository (`repo::with_kept`; dropped before every mutation and transfer so a repack can delete packs on Windows, and after 10 s without use), and the File view keeps the last 8 commit files it read in the link. The step log line ends with `git spawns N, repository opens N, file reads N` for the step (counted in the process; a background refresh landing in the step counts too). The terminal UI goes through the same link and daemon reads, so it paid the same open per step and gets the same kept repository.

Windows VM, release, 2026-12-10, a clone of this repository in a folder with on-access file scanning, real key presses 2 s apart on a 758-line file, the build before and after run back to back, the process's I/O counters minus an idle window of the same length (the background refresh alone reads about 650 operations / 7.5 MB per 12.6 s): neither build starts a `git` process nor writes a file during the steps (a process-start and file watcher saw none; the File History's opening runs `git log` once). A Diff step to a commit not yet shown read about 54 operations / 620 KB before and 35 / 115 KB after; a File step about 24 operations before and 12-14 after, and none of its own when the file was read before (`file reads 0` in the step log). The step times did not move on that machine (Diff 65-95 ms, File 60-100 ms, most of it the 40 ms debounce and the paint): the counts are what a slower file system pays for.

## Desktop File History opening (`tests/diff/history_switch_window.rs`, `gitpoulpi_link::file_history_cache`)

A click on a commit's file opens its File History beside the file's diff (the commit column's `File` list). The diff shows on the next frame; the rows are read in the background, by a task the History owns, and an answer is taken only by the History of the generation that asked (a History closed or replaced drops its reads). A second click on the file goes back to the Log on the next frame, even while its rows are still read: the History stands for the file and commit it was opened on until the cursor row exists (`HistoryPanel::stands_for`). The Status lists drop a working diff read for an older click the same way (`RightPanel::open_generation`), and a second click on the file still read cancels it. The pages are kept in `gitpoulpi_link::file_history_cache`, keyed by (repository, file, starting commit, page), at most 96 pages and about 8 MB, the commit-files cache's pattern; the link's refresher drops a repository's pages when a refresh sees HEAD, the refs or the Log move (and when a link starts). The daemon keeps no File History answer (its `ReadCache` holds the Log, the refs and the idle reads only). The terminal UI's File History reads go through the same cache (`run_file_insight`).

The guards are window tests with the reads held on purpose (`daemon::file_history::gate`): a second click returns to the Log on the next frame while the read is held; A -> B -> C with A's and B's answers landing while C's is still read ends on C with C's rows; reopening A asks no page and has its rows on the first frame; a commit made elsewhere makes the next opening read again (each checked by breaking the code).

Time from the click to the first frame with the History's rows, `history_reopen_timing` (ignored; run it with `--ignored --nocapture`), a fixture of 3,000 commits (`rare.txt` changed twice, at both ends; `s0.txt` every fifth commit), Linux, debug test build, 2026-12-14, the build before and after run back to back, median of 5 reopens:

| | first open | reopen, before | reopen, after |
|---|---|---|---|
| `rare.txt` (2 rows, the walk crosses the whole history) | 170-180 ms, frame 2 | 166 ms, frame 2 | 48 ms, frame 1 |
| `s0.txt` (25 rows on the first page) | 145-180 ms, frame 2 | 170 ms, frame 2 | 69 ms, frame 1 |

What is left after the fix is the debug build's click and paint (the frame that draws the rows); before, every reopen waited for `git log --follow` again.

## Desktop loading and action latency (`tests/perf_bench_window.rs`, `tests/log_wake_window.rs`)

Bench (ignored, report only): `cargo test -p gitpoulpi-desktop --release --test perf_bench_window -- --ignored --nocapture`, on a `BigHistory` of 50,000 commits (about 600 branches and tags) in an in-process daemon on the libgit2 backend, the test platform's window (real layout and paint walk, no GPU submission). Each key is dispatched, the app run until parked, and a frame drawn; "UI CPU" is the test thread's CPU time (Linux), so a loaded machine shows in the wall time and not in it. `BENCH_SPLIT=1` prints each key's dispatch / parked / frame times; `BENCH_PROFILE=down|idle|palette` repeats one scenario for a profiler.

Linux, release with line tables, 2026-12-17, the build before and after, the quietest of several runs each (load average 11-15; a run at load 30+ doubles most rows), ms:

| scenario | before | after |
|---|---|---|
| window open -> first frame | 46-62 | 47-54 |
| window open -> first Log rows | 536-629 | 515-553 |
| a Log frame, nothing changed (UI CPU) | 5.4-5.9 | 5.4-5.5 |
| held Down x200, key + frame, median | 26.7-27.7 | 23.0-23.2 |
| PageDown x60, key + frame, median | 29.1 | 22.5-23.6 |
| End: the next page of 5,000 shown | 439-797 | 341-408 (the daemon's page read: 307-683 before, about 30 after) |
| PageUp x30 deep in the graph, median | 28.8 | 23.3-24.7 |
| select a commit: its files shown | 30.0 | 24.9-27.5 |
| open a commit file's diff | 17.1 | 16.2-16.5 |
| palette: open / type a letter | 27.9 / 17.7 | 28.1-29.0 / 16.5-16.7 |
| New branch dialog: open + frame | 19.0 | 15.7-16.0 |
| outside edit -> WIP row (the 2 s poll) | 850-1669 | 385-643 |
| stage all -> Staged list | 148-154 | 128-134 |
| commit -> new commit at the top of the Log | 922-934 | 571-845 |
| checkout -> the Refs show the new HEAD | 129-161 | 122-138 |
| open a repository in a new tab | 1024-1209 | 846-1092 |
| switch to a warm tab | 25-31 | 15-16 |
| switch to a tab outside the warm set (reloads its Log, resumes its link) | 151-175 | 107-116 |

What was fixed:

- **Every link wake copied the whole Log.** `tick_group_strip` (run on each wake of the daemon link) took `Workspace::snapshot` to find the current branch; the snapshot copies every commit the Log holds (`LogPanel::graph`) and reads the repository's settings files for the merge policy. During a held key the link wakes for every answer, so each key paid for a copy of 5,000-10,000 commits and a few file reads (the profile of a held Down: about 80 % of the key in that path). `Workspace::refs_snapshot` is the refs, stashes and remotes alone, and every caller that reads only those uses it (33 of them). Per key, the time spent running the app until parked fell by about a third (16 -> 10 ms, PageDown 43 -> 9 ms in `BENCH_SPLIT` runs). Guard: `tests/log_wake_window.rs` counts `LogPanel::graph_copies` across three outside edits (each a poll, a refresh and its wakes) and a held key: none (32 copies with the old call).
- **The next page re-walked the whole history** in the daemon (libgit2 backend): see "Big repository" below. The page's own read is now about 30 ms; what is left of the End row is the transfer of 5,000 commits and the graph layout of the 10,000 held (on a background thread).

Left as they are: a frame is 5-6 ms of CPU, mostly in the toolkit's layout, prepaint and paint (see "Desktop frames" below); the first Log rows and a new tab wait for the libgit2 walk (see "Big repository"); the WIP row waits for the 2 s poll (behaviour).

## Desktop frames (`tests/perf_bench_window.rs` "frames:" rows, `tests/log/frame_cost_window.rs`, `tests/diff/idle_frames_window.rs`)

The desktop runs on gpui-pre (gpui-kit without `gpui-fast`): every frame renders every view from the shell down (only the side panes are `.cached`, see below), and a hover style that changes (`hover`, `group_hover`, a tooltip, a press) refreshes the whole window, so a frame costs the same whichever pane the input touched. What the app controls is how many frames an input draws and what its own render code does in each.

Budgets (guards, counted, so they hold on a loaded machine):

- a still window draws no frame (`idle_frames_window.rs`; the 2 s outside-change poll aside);
- a wheel notch on the Log draws at most one frame, and the Log renders once in it; the pointer moving within a Log row draws none, and crossing rows at most one per row entered (`frame_cost_window.rs`; falsified by notifying on every pointer move: 20 frames for 20 moves).

The bench's "frames:" rows (`frames_of`) count the frames of a scripted input (Log wheel, the pointer over the rows, a window resize, a big diff's wheel, warm tab switches), the UI thread's CPU per frame and how many times the Log, the Refs and the right pane rendered (`util::render_count`). Linux, release with line tables, 2026-12-18, load average 25-30 (so the CPU columns are only comparable within a run), before / after:

| scenario | frames | UI CPU a frame, before | after |
|---|---|---|---|
| Log wheel x120 | 120 | 6.4 | 6.9 |
| pointer over 27 Log rows | 55 | 6.3 | 6.3 |
| window resize x40 | 80 (two per size: the column probes measure, then draw) | 6.3 | 6.2 |
| pointer within one row x20 | 2 | 7.1 | 6.4 |
| big diff wheel x120 (20,000-line file, a third changed) | 125 | 5.4 | 5.1 |

At that load the CPU columns move by more than the cuts below (a second run of the after build at load 39 gave 17 ms a frame): the profile share further down is the measure that shows them.

The same scenarios in the real program, in a private headless compositor (sway, 1600x1000, software renderer), on a 50,000-commit clone, the pointer driven by a virtual pointer (16 ms between notches, 8 ms between moves), frames counted on the Wayland surface's commits, the two builds run back to back three times: Log wheel 11.6-21.7 ms of UI CPU a frame before, 9.1-9.9 after; hover over the rows 14-27 before, 11.5-17 after (one frame per row entered, both). In `perf` (user-space cycles, LBR call stacks, UI thread only), the app's own code was 26 % of a Log wheel frame before and 20.5 % after; the rest is the toolkit: layout about 38 %, prepaint 22 %, paint 22 %, input 4 %, GPU submission 5 %.

What was cut (all per frame, none changes what is drawn):

- **The Refs pane's folder rows collected their refs twice a frame.** `row_hidden` and `row_soloed` built the list of names under each folder row on screen (`refs_under_folder`, a remote folder covers all its branches) to test hide and solo: 3.7 % of a wheel frame plus the two tests (0.8 %). `model::all_under_folder` tests the names in place (a workflow group still goes through `refs_under_folder`). The widest-row lookup counts label characters without building the labels.
- **The conflict badge copied every ref.** `badge_strip` took `RefsPanel::snapshot()` (all refs, stashes and remotes) to find HEAD on each Workspace render: 1.8 %. `RefsPanel::head_oid` reads it in place.
- **The title bar serialized the whole `ui` table.** `logo_color` built the whole `installation::Effective`, whose look keys go through `serde_json::to_value(UiConfig)`, for one colour: 0.6 %. `installation::desktop_logo_color` computes that colour alone (a test checks it equals `effective(...).desktop_logo_color` over every case).

Left as they are, measured:

- **The side panes come from their cache in the Log's frames** (`util::pane_cache`, `GITPOULPI_DESKTOP_PANE_CACHE=0` turns it off; the bench's "frames:" rows measure both). A Log wheel or a pointer over the Log rows no longer renders the Refs and the right pane (Refs 1 and right 1 of 120 frames instead of 120 each; UI CPU a wheel frame 3.8 to 4.6 ms instead of 5.9 to 6.7, what closing both panes gave; the real app in a headless compositor: 7.2 ms of process CPU a wheel notch instead of 9.5 to 10.5). A resize and a tab switch still render them (their bounds change), and so does a Log key for the right pane (it shows the new commit). gpui-pre does not dirty a cached view when an entity or a global it read changes, only when the view itself or a view drawn in it is notified, or the window refreshes: the gate draws a pane afresh when anything it reads from outside changed, while it has the keyboard, while the pointer is or was over it, and during a carry. A new outside read in a pane's render goes into `Outside` or notifies the pane; `tests/shell/pane_cache_window.rs` compares cached frames with fresh ones.
- **A big diff's wheel is mostly syntax highlighting** of the rows scrolled into (`highlight::parse_line`, about 17 % of the frame, bounded by the 8 ms budget in `panels/diff/syntax.rs`): work, not waste.
- **Per-row tooltip text** (`tips::for_commit`, about 0.6 %, the verbose date included) is built for every Log row drawn, not when a tooltip opens.
- **The daemon's ahead/behind walk** after opening a 50,000-commit repository kept a core busy for about a minute (`git_graph_ahead_behind`). Fixed, see "Ahead/behind" below.

## Ahead/behind (`xtask perf --ahead-behind`, `xtask/src/perf_ahead_behind.rs`)

```
cargo run --release -p xtask -- perf --ahead-behind [--backend git2|system|both]
```

**The minute of CPU after opening a big repository was the conflict check's base search.** Opening a repository asks `PredictConflicts` (the TUI's conflict badge, the desktop's banner strip); with the default Base branches (`**`) the daemon counts `ahead_behind(HEAD, candidate)` for up to 300 branches (`MAX_BASE_CANDIDATES`), once per new HEAD. libgit2's `graph_ahead_behind` parses every commit between the two tips and their merge base on each call (libgit2 1.9 cannot read today's commit-graph file), so on `BigHistory` with HEAD on `main` each count against an old feature branch is a walk of most of the history: 39 s for one request. The other callers (the workflow report, branch sync, the remote groups, guided moves) go through the same `ahead_behind`.

`reads/ahead_behind.rs` keeps, per repository and process, each commit's parents (from the commit-graph file when it holds the commit, else from the object) and its topological level, read once: objects never change, so nothing goes stale, and a commit made later is added when a count first meets it. A count walks that memo by decreasing level from both tips and stops once every queued commit is reached from both sides: the exact `rev-list --left-right --count`, what the system backend runs, independent of commit dates. A shallow repository, grafts, an id that is not a commit or a history past 2,000,000 commits go to libgit2's walk as before. The count runs on the kept repository (`repo::with_kept`): opening one per call cost more than the walk.

The system backend keeps the same memo (`gitpoulpi_core::commit_dag`, pure data, shared by both; `gitpoulpi-cli-backend/src/ahead_behind.rs`), read through the installed git: the first count reads the parents of every commit the refs reach in one `git rev-list --parents --all --stdin` (the two asked ids on stdin too, for a commit no ref names), and a count that meets a commit the memo lacks (a commit made since, a fetch) runs the same command with every kept head excluded (`^<id>` lines), so git prints only the new commits. A head pruned since is skipped (`--ignore-missing`); a read that fails anyway starts over with a full read, and a refused full read is not tried again for 30 s. Per-pair `rev-list --left-right --count` as before when git would rewrite parents and the memo would not: a shallow repository, `info/grafts`, replace refs (loose, or in `packed-refs`, looked at again only when that file changes; with reftable, one `for-each-ref` per read, so a replace ref made between two reads is not seen until the next read), also for an id that is not a commit and past 2,000,000 commits. A conflict check on opening is now 6 git processes in all (the refs, the merge, one read for every count) instead of about 306.

Fixture: `BigHistory` (50,000 commits) cloned `--shared`, a second remote fetched, a local branch tracking every `origin` branch: 601 local branches, about 1,200 remote-tracking ones. "Conflict check" is one `PredictConflicts` through an in-process daemon, HEAD on `main`, the daemon's distances dropped; "cold" also drops the commit memo (a daemon start). Release, 2026-12-18, Linux, load average 5-8, ms (medians of 3; the before column is one sample; the system column was measured before its memo, see below):

| row | git2 before | git2 after | system (before its memo) |
|---|---|---|---|
| conflict check, cold, no commit-graph file | 39,305 | 441 | 47,102 |
| conflict check, cold, commit-graph file | 39,305 (libgit2 cannot read it) | 202 (budget 3,000, enforced) | 4,215 |
| conflict check, commit memo kept | | 233-255 | |
| 601 branches against `main`, cold, no file / file | 75,053 / 94,686 | 318 / 421 | 69,715 / 10,894 |
| 601 branches against their upstream, cold, no file / file | 921 / 1,553 | 25 / 131 | 2,046 / 2,549 |

Guards: the contract check `check_ahead_behind_is_exact_on_skewed_merges` (a merge-heavy history with several roots and dates out of order, against `rev-list` as the oracle, without a commit-graph file, with one, and with commits made after it; stopping the walk one commit early turns it red) and `tests/ahead_behind_memo.rs` (every branch against `main` both ways is answered from the memo and reads each commit once, a new commit adds one, a shallow clone is left to libgit2) and, for the system backend, its own `tests/ahead_behind_memo.rs` (the counts over every branch are one `rev-list` and one git process, a new commit is one read printing only that commit, a branch made elsewhere two, a loose or packed replace ref and a shallow clone go per pair; excluding no head turns it red).

System backend, same fixture, release, 2026-12-18, Linux, load average 5-7, ms (medians of 3; "before" is one sample of the per-pair `rev-list`, rerun the same day, beside the table above):

| row | system before | system after |
|---|---|---|
| conflict check, cold, no commit-graph file | 38,313 (47,102 above) | 455 (budget 3,000, enforced) |
| conflict check, cold, commit-graph file | 5,246 (4,215 above) | 257 (budget 3,000, enforced) |
| conflict check, git processes in the whole request | 307 / 306 | 6 / 6 |
| conflict check, commit memo kept, no file / file | 37,711 / 4,744 | 177 / 176 |
| 601 branches against `main`, cold, no file / file | 69,715 / 10,894 (above) | 522 / 325 |
| 601 branches against their upstream, cold, no file / file | 2,046 / 2,549 (above) | 274 / 75 |

## Big repository: 50,000 commits (`gitpoulpi_testkit::BigHistory`, `xtask perf --fixture ... --commits 50000`)

The budgets above are for the 5,000-commit fixture. To see what a big repository costs, `xtask perf --no-budget --fixture target/perf/fixture-50k --commits 50000` (and the same with `--tui`) builds and measures a 50,000-commit fixture; `gitpoulpi_testkit::BigHistory` builds a similar one for tests (50,000 commits by default, a feature branch merged every 100 commits, an unmerged `open/bNNN` branch every 500, a tag every 1,000 main commits; one `git fast-import`, about 2 s, kept between runs by a marker in `.git`).

Linux, release, 2026-12-17, load average 11-45 (other builds running), ms:

| row | git2 | system |
|---|---|---|
| log 5000 (cold), mailmap off / on / 300 entries | 698-971 / 662-1112 / 863-1171 | 182-274 / 418 / 346 |
| log next page (4000 after 4000), before | a full cold walk (as above) | 266 (`git log --skip`) |
| log next page (4000 after 4000), after | 25 in the backend, 176 through the daemon at load 35 | 266 |
| commit count (cold) | 40-48 | 45 |
| TUI start -> repository shown, clean / leftover | 0.42-0.99 s / 0.50-1.62 s | |

**The libgit2 walk is slow on a big repository because libgit2 1.9 cannot read today's commit-graph file.** Its parser refuses a chunk it does not know (`git_commit_graph_file_parse`: "unrecognized chunk ID"), and recent git (2.56 here) writes a generation-data chunk (`GDA2`), so libgit2 parses every commit object instead. The date + topological sort makes it parse the whole history before the first commit (`limit_list`), even for a page of 200: 0.5-1 s on 50,000 commits, against 75-90 ms for `git log --date-order` with the commit-graph. Left as it is (a proposal): walking the commit-graph ourselves (with the system walk as an oracle for the order, ties included), a libgit2 that reads `GDA2`, or the system backend for repositories past some size.

**Fixed: the next page walked the whole history again.** libgit2 has no `--skip`, so page `n` re-ran the walk and dropped the first `n` pages: on 50,000 commits each scroll to the end of the Log (desktop and terminal UI alike) cost a full cold walk (307-683 ms per page in the desktop bench's daemon log, under load). `reads/walk_cache.rs` now keeps the whole order of the last walks (8, one per repository and walk kind; 20 bytes a commit): a page, or the same walk with another limit, is a slice of it, and only its commits are read. The key is what the order depends on: the walk options, the commits the walk starts from in the order it pushes them (`graph_walk::pushes`: branches, tags, remote branches, each family in name order, then a detached HEAD; the one start of a walk from a ref or from `HEAD`), `refs/replace/`, and the `shallow` / `info/grafts` files. GitPoulpi's own refs (`refs/gitpoulpi/...`: the remote-tag mirror a fetch rewrites, the undo journal) start nothing, so the first fetch after start does not throw the kept walk away. (It was keyed on the refs in libgit2's listing order until the End fix below, which `git pack-refs` reorders.) Guards: `tests/walk_cache.rs` (every page of three sizes, both walk kinds, equal to a fresh walk after a branch is made, deleted, moved, the refs packed, a commit on a detached HEAD, a tag deleted; dropping the refs from the key turns it red) and `tests/walk_cache_count.rs` (the next pages and another limit walk nothing, a bookkeeping ref walks nothing, a new commit continues the kept walk and one dated before its parent walks once; a kept walk never served turns it red). `xtask perf` clears the kept walks before each cold row (`forget_kept_log_walks`) so the cold rows stay cold, and reports the next page as its own row.

## End in the Log (`xtask perf --log-end`, `xtask/src/perf_log_end.rs`)

End scrolls to the last held commit, which asks the next page (`general.commits_per_lazy_page`, 1,000 by default, after the first 5,000). `cargo run --release -p xtask -- perf --log-end` measures each part on the 50,000-commit `BigHistory`, in an in-process daemon on the libgit2 backend: the backend's read of the page, the same page through the daemon up to the parsed reply (with the encoding and the parse of the same bytes timed apart), the decode into `CommitGraph`, and the lane layout with 5,000 and 45,000 commits held, laid out again and continued. Then the page after a clone's refs were packed (as the fetch on opening does), through the daemon, and the same page with the kept walk dropped. Budgets: a continued page of 1,000 under 10 ms (pure CPU, so it holds on a loaded machine; laying out 46,000 commits again does not), and no full walk for the page after the pack.

Linux, release, 2026-12-18, load average 9-16, median of 7, ms:

| row | page of 1,000 | page of 5,000 |
|---|---|---|
| backend read (kept walk, a slice) | 9.9 | 34.4 |
| through the daemon, reply parsed | 18.6 (296 KiB JSON) | 58.6 (1,367 KiB) |
| of which: encode / parse the bytes | 0.3 / 1.2 | 1.1 / 4.6 |
| decode the value into `CommitGraph` | 0.8 | 3.4 |

| layout | all again (before) | continued (after) |
|---|---|---|
| 5,000 held + 1,000 (`gitpoulpi_app::graph`) | 0.9 | 0.3 |
| 45,000 held + 1,000 (`gitpoulpi_app::graph`) | 8.2 | 1.0 |
| 5,000 held + 1,000, terminal UI `LogLayoutCache` (lines, pills, ghosts) | 3.9 | 1.0 |
| 45,000 held + 1,000, terminal UI `LogLayoutCache` | 28.4 | 5.7 |

Desktop End row (`perf_bench_window`, `BENCH_SPLIT=1`), the parts on the client after the page arrived: appending it 12.9 -> 0.4 (the held list was copied by `Arc::make_mut` while the shown list shared it), the layout on the worker 4.9 -> 1.5, applying it 8.6 -> 1.2. The row itself (about 450 ms then) was mostly the daemon's answer and the way the bench waited for it: see the next two paragraphs.

**Where End's time goes.** The client side was never the 300 ms: the transfer (encode, socket, parse, decode) is about 3 ms for a page of 1,000 and 10 ms for 5,000, and the JSON is compact (about 290 bytes a commit), so a smaller or delta answer would save little and change the protocol every client speaks; left as it is. What the client paid that grew with the history was laying out every held commit again on each page (O(held), 28 ms in the terminal UI with 45,000 held). `LaneLayout` (`gitpoulpi_app::graph::layout`) now keeps the lane walk after the last row and continues it over an appended page: the walk is prefix-stable (row `i` depends on the commits up to `i`), except when HEAD arrives in the new page (the WIP row goes on its lane at the top) or a stash whose base arrives in it is placed among the held rows; `LaneLayout::update` checks those, the held commits (a fingerprint of ids, parents and dates), the refs, the stashes and the palette, and lays everything out again otherwise. Guards: `graph/incremental_tests.rs` (400 random histories with merges, octopus merges, many branches, out-of-order dates and stashes, each page continued equal to a whole layout, in three WIP modes; dropping any of the checks turns it red), the terminal UI's `an_appended_page_continues_the_layout_and_draws_what_a_full_build_draws`, the desktop's `a_layout_relaid_over_an_appended_page_equals_a_whole_build`. The terminal UI continues only when the Log grew by a page (`log_replaced_gen` unchanged) and nothing is soloed; the desktop continues on its worker from the layout it holds, and lays out again if that layout was replaced meanwhile.

**The kept walk missed after the open-time fetch.** The kept walk was keyed on the refs in the order libgit2 lists them, which is the loose refs first, then the packed ones. Opening a repository runs a fetch, and git ends a fetch with `git maintenance run --auto`, which runs `git pack-refs --all --auto`: a fresh clone's loose branch (`refs/heads/main`) became packed and moved behind `refs/remotes/origin/HEAD` in the listing. No ref changed, but the key did, and the first page after it walked the whole history again (410 ms in the desktop bench when the commit-graph file was not written yet; when the pack ran before the first page, nothing missed, so the bench missed in some runs only). The push order changed with it whenever several branches of one family were loose and packed: libgit2 pushes each family in listing order, and the push order decides the order of commits with equal dates, so the Log's own order depended on how the refs were stored. Now both walks (libgit2's and the commit-graph reader's) push each family in name order (`graph_walk::push_family`, as system git does; `walk_inputs` and so the targeted Log take the same order), and the key is the list of commits pushed, not the refs: packing, renaming or adding a ref on a commit already pushed keeps the walk. Computing that list for every page costs what listing the refs cost before: each ref is read once by the listing and what an id peels to is kept process-wide (objects never change; about 5 ms of the page on the 50,000-commit fixture, whose 650 refs are loose files). Guards: `walk_cache_count.rs` `packing_the_refs_keeps_the_walk` (a `--shared` clone, branches with equal dates loose and packed, the next pages after `git pack-refs --all` walk nothing and equal a walk from scratch, which gives the first page it gave before the pack; red with the old key, and red with the families in listing order), and `perf --log-end`'s "full walks it ran (must be 0)" row.

**What End cost on top of the page.** Through the daemon a page of 1,000 cost about twice the backend's read: the daemon reads with `log.use_mailmap` (the `.mailmap` and the config read per page), stamps the refs for its read cache, and encodes the answer. The encoding was the waste: `Oid` wrote its hex with a `format!` per byte, so the 2,000 ids of a page cost 4.3 ms, ten times the rest of the JSON (now a table on the stack: 1.6 ms under the same load; it serves every id of every answer). The desktop's End sends that one page and one diff read (the last row becomes the selection); no stats, no avatar lookup reaches the daemon (avatars are drawn from what the window holds), and the refs decoration is part of the continued layout (1.5 ms). The rest of the old 180 ms was the bench: it pressed End again on every turn of its wait, and each turn is a key, a run until parked and a frame (40-90 ms on a loaded machine) plus another diff read and the next page's request, so the row counted whole turns. It now presses once and runs the window until the page is in, and says what the key and its frame cost.

Linux, release, 2026-12-18, load average 9-40 (other builds), ms; xtask rows median of 7, desktop rows each a run:

| End, page of 1,000 after 5,000 | before | after |
|---|---|---|
| `perf --log-end`: after the refs were packed, through the daemon | 307 (a full walk in 7 of 7 samples) | 24 (no full walk) |
| `perf --log-end`: the same page with the kept walk dropped, no commit-graph / commit-graph file | 296-306 / 28-32 | the same (a miss) |
| `perf --log-end`: backend read / through the daemon (kept walk, refs unchanged) | 9.6 / 20.1 | 8.8 / 16.5 |
| the daemon's encoding of the page (`log_carry::to_json`, instrumented) | 4.3 | 1.6 |
| desktop bench, End pressed every turn of the wait | 204, 295 (kept walk missed) | 72, 242 |
| desktop bench, End pressed once (key and its frame in brackets) | 62 (13), 87 (26), 60 (26) | 53 (30), 71 (15), 54 (13) |

The desktop rows are noisy (one sample each, load 10-40); the "before" single-press runs happen to be runs where the pack came before the first page, so they show the measuring fix, not the miss (which the `perf --log-end` rows show every time).

**The page after a commit walked the whole history again.** A commit moves HEAD, so the kept walk's key (its starts) changed. The daemon answers the first page after it from the Log it holds (`log_carry.rs`), so the cost came on the next page: End, or scrolling down, walked all 50,000 commits again (about 290 ms without a commit-graph file, 20-30 ms with one). `reads/walk_extend.rs` now continues the kept walk of the same kind to the new starts when that is proven to be a fresh walk's order: the new commits the starts reach (read through libgit2, as the walk reads commits newer than the file) go in front, the kept rows the starts no longer reach must be exactly its first rows, and each new commit, when its turn comes, must be strictly newer than every other commit that could be given then (the other new ones, and the first kept row left). The proof leans on what libgit2's walk is: a heap on the commit date that gives a commit once its children are out. The heap is not stable, so where two commits of one date wait in it together its layout chooses; the walk notes the last row where that happened (`WalkGraph::last_tie`), and a tie at or after the first kept row left is not proven. That covers a commit, a cherry-pick, an amend (its old commit was the first row), a fetch or a pull that fast-forwards, a branch or a tag made on a held commit. A reset under a newer tip, a rebase, a commit dated before its parent or level with a waiting tip, or more than 10,000 new commits walk in full as before. To have the dates and parents by row without the file too, the walk without a commit-graph file is now `graph_walk`'s own, every commit parsed through libgit2 (libgit2's walk parses the same objects: 285 ms against 275 ms); shallow repositories and grafts keep libgit2's walk and are never continued. Guards: `tests/walk_continue.rs` (a commit, an amend, two branches, a fetch and a pull that fast-forward, with and without the file: no full walk, a fresh walk's order; a tie, an older date and a reset under a newer tip walk again; 270 random operations on random histories, half of them full of equal dates, each answer equal to libgit2's walk from scratch; dropping any of the four conditions above turns it red), the contract check `check_log_pages_after_a_commit_amend_branch_and_fetch` (both backends give git's own order after each), `graph_walk_order.rs` (the walk without the file gives libgit2's order on a history full of ties).

Linux, release, 2026-12-18, load average 8-15, median of 7, `perf --log-end`, ms:

| page of 1,000 after a commit, through the daemon | before (full walk) | after (kept walk continued) |
|---|---|---|
| no commit-graph file | 288-300 | 14-22 (no full walk) |
| commit-graph file | 20-21 | 15-16 (no full walk) |

Budgets: no full walk, every sample continued, and the continued page at most 0.25x the same page walked without the file in the same run (measured 0.05-0.07; a ratio, because the absolute values move with the host's load).

## The Log's first frame on a big repository (terminal UI, `tui-stall draw`)

Measured on a repository of 358,000 commits with 181 refs (first Log page 5,000 rows), release build, Linux, libgit2 and system git engines, `GITPOULPI_TIMING=1`, old and new binaries run back to back (load average 4-9). The draw that took the first page held the input thread 113-156 ms, and again for every page and refresh that replaced the Log.

Where it went (instrumented, 5,000 rows, about 1.6 million cells because a row has two cells per lane ever opened, about 160 lanes here): the lane walk about 60-75 ms, resolving every row's colours about 23 ms, building every row's `Line` about 30 ms. The window shows a few dozen rows. The pills, ghost refs, solo filter and the draw itself were under 5 ms.

What changed: rows are resolved and turned into `Line`s the first time they are drawn (`graph::LazyRows`, one screen instead of 5,000 rows); the lane walk handles a row with no transition on it without per-cell map lookups and keeps its per-row maps as vectors indexed by lane (`ByLane`; 51 ms to 18-28 ms on the same 5,000 commits, cell for cell the same grid: a digest of every cell was equal before and after); a lane colour is a `u32` (a cell is 20 bytes instead of 32); and a Log read that brings the commits already held (another depth after a page or an F5) no longer bumps the layout's generation, so nothing is laid out again for the same rows.

| `tui-stall draw`, ms | before | after |
|---|---|---|
| first load, libgit2 / system git | 113-150 / 144-155 | 42-70 / 45-81 |
| a page or F5 read that brings the held rows | 124-170 each, up to 3 | none, or one 42-52 |

The remaining first-draw time is the lane walk itself (a row depends on the one above it) and first touch of its memory. Guards: `graph/cache_tests.rs` `only_the_rows_that_are_drawn_are_resolved` (resolved-row count, not time), `window/apply.rs` `a_read_of_the_held_commits_leaves_the_generations_and_so_the_layout`, and `graph/incremental_tests.rs` `the_shortcut_for_a_row_without_transitions_gives_the_cells_of_the_general_walk`. The desktop shares the lane walk and gets its speedup (not measured there).

## Merge conflict editor budgets (`perf --tui`, `xtask/src/perf_merge.rs`, slice SP)

`perf --tui` also opens the merge editor, in the real release TUI at 200x60, on two generated fixtures (`target/perf/merge-10000-50`, `target/perf/merge-100000-3`; built by `merge_fixture::build_big`, the same generator as `xtask merge-fixture --kind big --lines N --conflicts K`): a 10,000-line Rust file with about 50 conflicts and a 100,000-line one with 3. `--merge-only` runs just these, `--no-merge` skips them. Held keys run at 100 Hz (typing at 50 Hz); the figure is UI-thread CPU per key, so it is the frame cost, whatever the machine's key rate.

| check | before SP (10k / 100k) | after SP (10k / 100k) | budget (10k / 100k) |
|---|---|---|---|
| open: first byte (the "Opening" status) | 1 / 1 ms | 1-2 / 1 ms | <= 150 ms |
| open: editor on screen | 71 / 367 ms | 97-166 / 400-610 ms (view built on a worker; the daemon read and the IPC dominate; 1.2 s seen under load) | <= 600 / 2000 ms |
| idle bytes after settle and after the run | 0 / 0 | 0 / 0 | 0 |
| A/B held Down, UI ms per key | 10.4 / 10.5 | 0.8 / 1.4 | <= 4.5 (the Log's 45 % at 100 Hz) |
| A/B held PageDown | 10.8 / 10.7 | 1.0 / 1.9 | <= 4.5 |
| A/B scroll right (`L`) | 0.9 / 3.9 | 0.9 / 1.0 | <= 4.5 |
| Output held Down | 1.0 / 10.2 | 0.9 / 0.9 | <= 4.5 |
| Output held PageDown | 0.8 / 10.4 | 1.0 / 1.1 | <= 4.5 |
| Output typing (50 Hz) | 2.2 / 20.2 | 1.6 / 3.0 | <= 9 |
| Full file toggle, the first one | 1.5 / 1.5 (170 ms in a later run on the 100k file) | 2 / 2 (the side diffs are computed on the build worker) | <= 250 ms |
| pick / unpick, key to last byte | 12 / 31 ms | 3 / 4 ms | <= 250 ms |
| one typed char, key to last byte | 2.5 / 21 ms | 1-3 / 8 ms | <= 150 ms |

Baseline: release, 2026-10-03, Linux, load average 6-13 (other builds running), a range over a few runs (the figures are 10 ms CPU ticks / 150 keys, so read them to about 0.2 ms; a loaded box doubles them). What the pass changed, in the order of their cost:

- **Syntax highlighting was the frame cost.** syntect costs 0.13 to 0.2 ms a line on the Rust grammar, and the old code parsed every line from the top down to the furthest one shown, 20 ms of every frame while it caught up: a held key on a 100k file never stopped burning CPU. Now (`Highlight::advance_window`) a jump of more than 400 lines is crossed with a cold window starting 40 lines above the view (right unless a string or comment opened above it runs into it), kept while the view moves down from it; frames of a held key (`MergeView::input_busy`: two inputs within 150 ms) parse nothing, except the Output caret's line, and the colouring is filled in when the stream stops. An edit keeps the old colours below it (`stale`) until they are parsed again, and an edit inside the window re-parses from its 8-line checkpoint.
- **`origin_of_line` compared a whole gap with its original once per painted row** (2.4 MB a row on the 100k file): the gap check, the conflict statuses and the picked-lines' letters are cached on the Output's version and the model's generation (`Derived` in `model.rs`).
- **Typing rescanned the Output**: the `Doc` line index is patched by the edit instead of rebuilt, and the common prefix and suffix of the old and new text are found by block compares.
- **Opening a file with 3,000+ lines builds its model, alignment and view on a worker** (`merge_flow.rs`), with the grammars warmed and the Full file diffs and the widest line (the sideways scroll's clamp, which was a pass over the whole file per key) computed there; the UI shows the "Opening" status and the spinner meanwhile.

Already fine and left alone: the three panes' paint walks only build the visible rows (since S5), `side_changes` is computed once per document, and the alignment is computed once at open.

Rerunning on a different machine: the daemon budgets scale with the spawn floor, the TUI ones do not. On Windows, treat a first failure as a prompt to re-baseline here, not as proof of a regression.

## Refresh after an action (`client/refresh_timing_tests.rs`, `gitpoulpi-daemon/tests/refresh_after_action.rs`)

What happens between an action's end and the Log showing its result. The daemon answers the mutation, then broadcasts `RepoChanged` (`server.rs` `after_mutation`, a transfer's in `run_admitted`); the link's reader marks the action answered (`Activity::answered`) and turns the event into a refresh (`Refresher::want`, no debounce); the refresh sends its reads at once (`collect_refresh`: status, log, refs, stashes, worktrees, conflicts, remotes, ssh command, sparse, repo config, operation state, index lock, LFS, plus the journal), the outcome goes to the render loop, which applies it and draws (within 20 ms, `WAKE_SLICE`). After the repaint, a moved ref also asks for the status bar's commit total (`CountCommits`, one `git rev-list --count` unless `log.commit_count = "libgit2"`): off the repaint path, but it holds the read lock a following mutation waits for.

With `log.git_timings` on (Settings, "Show git timings in the Activity Log"), every request the link sends carries `gitpoulpi_ipc::trace::ARG` and the daemon answers with the backend's name, the time in process and each `git` process with its arguments and duration (`gitpoulpi_cli_backend::recording_spawns` per thread, `recording_spawns_async` per task for a transfer; a process's duration runs to the next one's start). The window writes each call to the application log, and groups them on the Git operations tab per action (`for_operation`) and for the refresh after an action (`refresh_trace`: answer to repaint, then each read). Off, nothing is sent or recorded beyond an atomic load per request.

Bench (report only): `cargo test -p gitpoulpi-link --release --lib refresh_after_action_bench -- --ignored --nocapture` (`BENCH_TRACE=1` prints the steps, `BENCH_ONLY=push`, `BENCH_ROUNDS`, `BENCH_COMMITS`). 5,000 commits, 20 branches, a bare origin, in-process daemon, real link; submit to the outcome that shows the result, minus the daemon's own run time. Release, 2026-12-04, Linux, load average 7-20, ms:

| action | git2 before | git2 after | system before | system after |
|---|---|---|---|---|
| delete local branch | 52-142 (1 refresh) | 55-156 (1) | 52-78 (1) | 52-54 (1) |
| delete remote branch | 56-59 (1) | 57-166 (1) | 101 (**2**) | 52-74 (1) |
| push | 112-115 (**2**) | 55-81 (1) | 111-173 (**2**) | 52-63 (1) |
| fast-forward | 53-55 (1) | 55-76 (1) | 144 (1) | 52-117 (1) |

The spread is load; what changed is the second refresh. The Log of 5,000 commits is 48-56 ms of every refresh (libgit2 or `git log`, the daemon cache is invalidated by the move); every other read is under 15 ms here.

What was fixed:

- **A network action's refresh ran twice about half the time.** The action's end bumped the refresh generation when the link loop got to it, which raced with the `RepoChanged` the daemon sends right after the answer: when the event won, its refresh (already reading the new state) was dropped as stale and run again, the 5,000-commit Log included. The generation of a non-blocking action now moves when the reader reads the answer, before the event, and its end does not move it again. The daemon's connection writer also takes answers before events (`biased`), so the answer always comes first. Guards: `a_network_action_costs_one_refresh` (fake daemon, twelve fetches, one Log each), `a_mutations_answer_comes_before_its_repo_changed`, `activity::tests::a_network_answer_moves_the_generation_once`.
- **The operation state was a `git rev-parse --absolute-git-dir` on every full refresh and every 2 s poll, on both backends** (`rebase_state`, reached through `operation_state`). The git dir is now found from `.git` without a process; git is asked only when that cannot be read or a rebase folder is there.
- **The system backend read the repository config with one process per key**, eight `git config --get-all` in a row on every refresh that can see a config change (each push, fetch, fast-forward, and the poll). `GitBackend::repo_configs` reads them all; the system backend answers from one `git config --local --list -z` (contract: `check_repo_configs_match_one_key_at_a_time`).

Guard for both: `a_full_refresh_starts_only_the_processes_it_must` (traced reads: none of a full refresh starts a process on libgit2; on the system backend the operation state starts none and the config one).

Left as they are, and why: the system backend's other refresh reads still start one process each (refs 4, then status, log, stashes, worktrees, conflicts, remotes, ssh command, journal: about 13 for a full refresh), in parallel, so the slowest one sets the time; folding them is a backend-by-backend job. A fetch that changed nothing still recomputes the Log once (the read cache is invalidated after every transfer, on purpose, see `after_mutation`). The Log is no longer re-read whole after every move: see "Targeted refresh" below. The commit total stays one `git rev-list --count` by default (`log.commit_count`; `libgit2` spawns nothing and is the setting for machines where starting a process is slow).

### Targeted refresh (`log_carry`, `STATUS_SCOPE`, kept `cat-file`)

Three changes on the same path, measured with the bench above (now with a commit scenario and the `git` processes each action started, `gitpoulpi_cli_backend::total_spawn_count`, in process, daemon and link together):

- **The targeted Log** (`gitpoulpi-daemon/src/log_carry.rs`, `session-and-state.md` "Targeted Log"): the Log read after a ref move is answered from the Log the daemon held when that is provably what a full walk answers. Unchanged (a merged branch deleted, a push, a fetch that moved remote branches onto commits already shown): the held bytes, `NotModified` to a client holding them. New commits on top of the held first commit: `commit_nodes` reads just those (one `git log --no-walk` on the system backend, a lookup on libgit2) and they are put in front. Anything else is a full walk. Guards: the oracle `log_carry/tests.rs` (random action sequences, tie-heavy dates, four Log shapes, both backends, every answer compared byte for byte with a full walk; `LOG_CARRY_SEEDS=24` for a long run), and one deterministic case per guard of the proof (each falsified by removing that guard).
- **No status read for a scope that cannot change it** (`STATUS_SCOPE` = index, working tree, conflicts): a branch delete, a tag, a remote or a config change refreshes without `git status`. Guard: `a_ref_only_change_reads_no_status`.
- **Kept `git cat-file --batch-command`** (`gitpoulpi_cli_backend::kept`): the system backend's object reads by id (the peel of every ref target in the branch and tag lists, a file at a commit, a blob) go to one process per repository. Guards: `kept::tests` (one process for many reads, stopped by `stop`, `hold` and `stop_all`, restarted when it died).

Release, 2026-12-04, Linux, load average 9-25 (other builds running; the spread is mostly that), 5,000 commits, ms from the daemon's answer to the outcome that shows the result, three rounds. "Before" is the same build with `GITPOULPI_LOG_CARRY=0 GITPOULPI_KEPT_GIT=0` (the status gating stays on in both):

| action | git2 before | git2 after | system before | system after | system processes before / after |
|---|---|---|---|---|---|
| delete local branch | 54-79 | 6-17 | 48-66 | 9-16 | 24 / 22 |
| delete remote branch | 57-65 | 7-13 | 51-60 | 11-14 | 11 / 10 |
| push | 58-61 | 8-13 | 61-96 | 11-15 | 16 / 15 |
| fast-forward | 58-64 | 55-82 (full: see below) | 51-62 | 35-74 | 21 / 20-21 |
| commit on the newest tip | 80-81 | 46-106 | 88-89 | 49-166 | 12 / 12 |
| commit under other branches | 81-120 | 78-120 (full) | 80-102 | 78-303 (full) | 11 / 11 |

Windows 11 VM (8 cores, Git for Windows 2.56, starting a process costs 40-60 ms there), same build and method, two rounds, ms (processes: system backend):

| action | git2 before | git2 after | system before | system after | system processes before / after |
|---|---|---|---|---|---|
| delete local branch | 265-337 | 115-123 | 734-986 | 543-583 | 24 / 10 |
| delete remote branch | 388-403 | 177-335 | 725-788 | 664-825 | 34 / 10-32 |
| push | 242-264 | 170-174 | 675-755 | 671-707 | 23-31 / 15-20 |
| fast-forward | 244-277 | 378-387 (full) | 717-843 | 649-816 | 31-33 / 30-32 |
| commit on the newest tip | 301-386 | 274-314 | 665-727 | 661-838 | 11-22 / 22-23 |
| commit under other branches | 335-377 | 393-489 (full) | 714-731 | 640-952 (full) | 23 / 11 |

The process counts move with the number of refreshes a run happened to start (a poll landing in the window adds one: 10-12 processes); the times on this machine are dominated by process starts, which the targeted Log does not remove for the system backend's other reads.

What is left, and why:

- **A commit is put on top, but the whole Log still crosses the wire.** Traced (`BENCH_TRACE=1`): the daemon's Log read is 19-22 ms (was 55-72 ms: the walk is gone; what remains is reading the refs, writing 1.5 MB of JSON), then about 25 ms go to sending it and parsing it in the link. A delta answer (the new nodes and the held answer's etag) would remove that; the client would also need another way to hash the Log (`read_hashes`), so it is left for later.
- **A commit under other branches** (`main` with `ahead` and `behind` growing from it) is not on top of the Log: git and libgit2 both show it after those branches' commits, so it is a full walk, by design.
- **A fast-forward on libgit2** is a full walk here: the moved branch is written as a loose ref after a `gc`, libgit2 lists loose refs before packed ones, so the tips reach its heap in another order, which is only proven harmless when no two tips share a date. System git lists refs by name: the same fast-forward is answered unchanged (21 ms Log read).
- **The kept `cat-file` saves one process per refresh** on the system backend (the peel in the branch list). The other reads of a refresh (`for-each-ref`, `status`, `ls-files -u`, `log`) have no stdin protocol that keeps their answer fresh, and `check-attr` / `check-ignore` cache the `.gitattributes` / `.gitignore` they read, so they are not kept.
- **Locks on Windows** (Git for Windows 2.56, a kept `cat-file --batch-command` started in the common git dir and holding a pack mapped by a read, 2026-12-04): editing, renaming and deleting a working tree file, a checkout, a commit, `git gc --prune=now` (the mapped pack was deleted and replaced; the kept process went on answering from the new one) and `git worktree remove` of a linked worktree all succeeded while it ran. GitPoulpi stops it before its own mutations anyway (`kept::hold`), so only an outside operation within 10 s of a read can meet it.

## Trap: keep-alive pins in a packed repository (system backend)

`update_refs` writes undo pins as loose ref files without a process, but only when it can tell the object exists without one. It used to check loose objects only, so in a repository whose objects are packed (a `gc`, a clone, the perf fixture's fast-import) an unstage's pin (the "after" tree is HEAD's own, packed) fell back to `git update-ref`: stage/unstage file 2 spawns instead of 1, stage all 3 instead of 2, unstage all 2 instead of 1. `journal_ops::in_a_pack` now looks the id up in the pack indexes (seek-based binary search, no process). Guard: `gitpoulpi-daemon/tests/spawn_budget.rs::staging_in_a_packed_repository_costs_one_spawn` (repacks the fixture first; falsified by disabling the lookup). The existing daemon spawn tests ran on loose-object fixtures and could not see it.

### Desktop, first open of a 358,000-commit repository (graph drawn, ms)

Measured on a headless compositor, commit-graph file removed before each sample, 5,000-row page.

| Backend | Before | After | With a file (before / after) |
|---|---|---|---|
| libgit2 | 4714, 4564, 4570 | 729, 674, 641, 647 | 652, 680 / 622, 676, 687 |
| system git | 2972, 2943, 2998 | 658, 616, 581, 568 | n/a / 621, 632, 691 |

The exact page lands about 5.7 s later and replaces the provisional one; the selected commit stays selected.
