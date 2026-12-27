# Open time: measuring and what was fixed

Owner complaints: opening a repository is slow, and opening a worktree in a
new tab (double-click a Worktrees row -> `tabs::open_worktree_in_tab` ->
`SwitcherAction::Open`) is very slow.

## How a repo / worktree tab opens

`SwitcherAction::Open` only records the tab and sets `switch_to`; the outer
loop (`lib.rs::run_windows`) ends the window and starts `run_in_repo` for the
new `RepoRef`. **The daemon is reused**: one embedded daemon per *session*
serves every repository (worktrees included, each keyed by its own root), so
a worktree tab costs one TCP reconnect, not a daemon spawn. The window paints
a "Loading repository..." skeleton immediately (`still_loading`), then the
link's first `RefreshOutcome` fills it in. The hosting worker is its own
thread; the avatar service likewise.

So the perceived wait is: link connect + `Hello` + **the first refresh**
(status, log, refs, stashes, worktrees, conflicts, remotes, rebase_state).
That refresh also runs every 2 s, and on every `RepoChanged` event.

### The first open of a huge repository without a commit-graph file

The first refresh's Log read is the one that can take seconds: right after a clone there is no commit-graph file, and the exact order needs the whole history. `gitpoulpi-link`'s `client/log_first.rs` races it against a deadline (200 ms without a commit-graph file, 1 s with one: a file that covers little of the history leaves the walk slow all the same, and a normal open with a file, about 250-300 ms on a 358,000-commit repository, never pays for the second walk) and, only on that first load, shows a provisional page (a walk by date) until the exact one lands; refreshes in between skip the Log so no second walk starts. See "The first open with no commit-graph file" in [perf-budgets.md](perf-budgets.md).

The terminal UI and the desktop both take the page from the link's first outcome. The desktop's Log (`panels/log/load.rs`) holds the provisional flag from the moment it takes the first load (`LazyLog::set_provisional`, no later page is asked for), and ends it when an outcome that read the exact page arrives (`RefreshOutcome::read_exact_log`, kept in `Drained::log_exact` for a tab that is not on screen), by the ordinary reload, which the daemon answers from the exact walk it has just finished. A link that stops meanwhile ends it the same way (`read_unloaded_panels`). The commit at the top of the view stays on top, the selection stays on its commit.

## Measuring

```text
# per-query and end-to-end numbers, this checkout by default
cargo test -p gitpoulpi-tui --lib --release open_time_bench -- --ignored --nocapture
# other repository
$env:GITPOULPI_BENCH_REPO = 'C:\path\to\repo'
# trace a real window (file, never the terminal)
$env:GITPOULPI_TIMING = 1; gitpoulpi-tui ; Get-Content $env:TEMP\gitpoulpi-timing.log
```

`GITPOULPI_TIMING` (existing switch, `gitpoulpi-ipc::timing`) now also logs
`tui-open` lines: window opening, daemon link started, setup done, first frame
drawn, first refresh applied (each `+ms` since the window began opening), and
one `refresh ... all eight queries in` line per refresh, and a `tui-stall`
line for every frame-loop phase (`tick`, `draw`, `input`, `apply_outcomes`)
that held the input thread 40 ms or more. (`input` at ~40 ms while something
animates is the drain's frame-paced poll, not a stall.)

`open_time_bench.rs` also holds a loose regression guard,
`first_outcome_on_a_small_fixture_is_prompt` (10 s ceiling, runs in the normal
suite).

## Hot spots found (this repo, Windows, libgit2 backend)

| step | cost (unloaded machine) | why |
|---|---|---|
| `do_refresh` = 8 requests awaited **one after another** | sum of all = ~740 ms | client awaited each reply before sending the next, although the daemon serves reads concurrently |
| `conflicts` | 100-300 ms | `git diff --diff-filter=U` process spawn, on every refresh, even with no conflict |
| `rebase_state` | 60-160 ms | `git rev-parse --absolute-git-dir` spawn to find a directory libgit2 already knows |
| `worktrees` | 30-300 ms, grows with worktree count | one `Repository::open` per worktree, in sequence (this repo has many agent worktrees) |
| `status` | 150-430 ms | libgit2 status walk (untracked recursion) - unchanged |
| `log` (5000, all refs) | 130-400 ms, about the same for 200 | TIME+TOPOLOGICAL revwalk visits the whole history whatever the limit - unchanged |
| hosting first request | off-thread already | but started immediately, competing with the first refresh |

Not a cost: repo discovery (`.git` checks, a few file reads), daemon
spawn for a worktree tab (reused), settings resolution, image/avatar caches
(lazy), `HostingUi::new` (thread + small file reads).

## Fixes

1. `daemon_link::do_refresh`: the eight requests go out together
   (`tokio::join!`); wall time is the slowest query, not the sum.
2. `Git2Backend::conflicts` / `rebase_state`: answered natively when the index
   has no unmerged entries / no `rebase-merge`/`rebase-apply` dir (the exact
   test the system backend makes first); anything else still goes to `git`.
3. `reads::worktrees`: the per-worktree branch lookups run on scoped threads.
4. Hosting network requests wait 1.5 s after a window opens (`HOSTING_OPEN_DELAY`),
   so the first screen is not competing with them.
5. `tui-open` tracing (above).

## 2026-10-06: the Windows open "freeze"

Maintainer report: the repository shows quickly, then the first fetch and the
issues/MR refresh block the interface. Traced with `tui-stall` on Windows:
neither the fetch nor the hosting refresh runs on the input thread (both
were already off it). Two real causes:

1. **9-12 s before the first frame, on the input thread**: the "Open in"
   detection (`tab_dir::detected`) asked `on_path` about ~40 programs, each
   probing every `PATH` directory x every `PATHEXT` extension -- tens of
   thousands of file checks, slow under real-time antivirus scanning. Now `repo_menu::path_lookup`
   lists each `PATH` directory once and answers from a set. First frame:
   ~0.2 s.
2. **Any mutation during a fetch froze every pane for the whole fetch**: a
   fetch/push held the daemon's per-repo lock *shared*; a stage (or checkout,
   commit, ...) then waited as a writer, and because the lock is fair every
   read after it -- refreshes, commit files, diffs, from every client --
   queued behind that writer. Open-time fetches take 5-20 s here. Transfers
   now hold no repo lock, only a per-repo transfer lock that orders them
   among themselves and with the exclusive network operations (`server.rs`
   `TransferLocks`; `tests/shared_transfers.rs`).

## Numbers

Same process, interleaved, median of 5 (`refresh_shape_ab` in the bench), the
old shape being serial queries with `git`-spawning conflicts/rebase_state:

| | before | after |
|---|---|---|
| one full refresh (this repo, ~500 commits, several agent worktrees) | 742 ms | 168 ms |

End to end, link start to first `RefreshOutcome` (unloaded machine):

| | before | after |
|---|---|---|
| first open, daemon spawned | 1.5 s | 0.38 s |
| second open, daemon warm | 0.88 s | 0.58 s (noisy; 0.3-0.6 s across runs) |
| worktree tab, same daemon | not measured | 0.38 s / 0.31 s |

The "before" end-to-end figures were taken on an idle machine, the "after"
ones with the machine only lightly loaded; the in-process A/B row is the
trustworthy comparison. Under load (other builds running) everything scales
5-10x, which is likely part of the maintainer's experience too.

## Not done / ideas

- Repositories with very long history: the revwalk visits all of it before the
  first page is returned. With git's commit-graph file (kept by the daemon) the
  git2 walk now reads parents and dates from it instead of inflating every
  commit ("The first Log page" in `perf-budgets.md`: 0.5 s to about 70 ms over
  50,000 commits); without the file it is still the whole libgit2 walk.
- `status` could skip untracked recursion on first paint and fill it in
  afterwards; not attempted (behavior change in the WIP row).
- The window is rebuilt on each tab switch (`run_windows`); keeping the last
  `RefreshOutcome` per tab for an instant stale-while-revalidate paint is the
  next lever if 0.3 s is still too long.

## The desktop: from the program's start to the graph

The desktop opens a repository in several steps that the terminal UI does not have: the toolkit creates the
window (platform surface and renderer), the window builds its panes, the link reads the repository, and each
pane takes its data. Measured on a repository of 358,422 commits (181 refs, 65,738 files, with git's
commit-graph file), 1.9.0.

### How to measure

`GITPOULPI_TIMING=1` makes the desktop write `desktop-open` lines to the timing log (`gitpoulpi-timing.log` in
the temp folder, `open_trace.rs`), each once, in ms since `main` began: `process start`, `window opening`,
`window constructor running` (the toolkit created the window), `session daemon ready`, `daemon link started`,
`first frame drawn`, `window created`, `first refresh applied`, `refs loaded into the panel`, `log loaded into
the panel`, `graph drawn` (the first graph row painted), plus a `log load landed` line per Log load that says
how it was read. The daemon's own `Log ... read: ran` and the link's `all eight queries in` lines are in the
same file. Run it in a private headless compositor (`scripts/docs-screenshots/lib.sh`: `sway_up`), with a
temporary config, home and XDG folders and a private session, `TMPDIR` pointed at a folder of the run, never
on the real screen or session. Write the commit-graph file first (`git commit-graph write --reachable`) and
run `git status` once so the index is fresh: a stale `index.lock` or a stale index makes the status read take
3.5 s and hides everything else. Take several samples and note the load average: a build running next to it
doubles the window's own time.

### What was found

Timeline of 1.9.0 (ms, one sample; the others differ by 50-100 ms):

| step | ms |
|---|---|
| window opening requested | 35 |
| toolkit creates the window and renderer, then runs the window constructor | 300 |
| link started (it only started inside the constructor) | 310 |
| first window frame ("Loading repository") | 340 |
| link's first refresh complete (status 350 ms, Log 260 ms, in parallel) | 640 |
| Refs pane loaded | 800-890 |
| Log loaded into the panel | 1050-1150 |
| graph painted | 1100-1250 |

Causes, by what they cost:

1. **The panels read everything again (about 400 ms).** The Log and the Refs pane each sent their own queries
   when they were built. The link serves those requests only after its first load is done, so they ran
   after the first refresh (640 ms) and repeated what it had just read: the status of the working tree
   (350-400 ms for 65,000 files, the slowest part), the Log's 5,000 commits and the refs. The graph waited
   for the second status read. Since the link's first refresh carries the commits, refs, stashes, status,
   remotes and the reflog's merge names (the terminal UI draws from it), the Log and the Refs pane now take
   their first load from it (`LogPanel::load_first`, `RefsPanel::load_first`); the panels read for themselves
   only when it cannot stand in (a part failed, the walk hides refs, another depth). The worktrees and
   submodules follow in the link's second outcome: the first outcome does not read the submodule list of a
   repository that has a `.gitmodules` (with the system git engine that is a `git submodule status`, 1.0-1.2 s on a
   358,000-commit repository with 13 submodules), and its part carries no hash, so "not read yet" is not "none".
2. **The link started after the window (about 300 ms).** The link was started inside the window's constructor,
   so the first read began once the toolkit had built the window. It now starts before the window is built
   (`daemon::prestart`, handed to the tab that opens the same repository), so the two overlap. The window's
   notification pump starts from the beginning when the link already woke it.
3. **The Refs pane showed "LOCAL (0) (none)".** Something asked it to build its rows before its first read
   landed, and an empty list built sections with zero counts. It now builds none until the refs are known
   and shows a loading line.

What remains, and whose it is: about 300 ms is the toolkit creating the window and its renderer on
software Vulkan in the headless compositor (our code does not run in it: `window opening` to `window
constructor running`); the link's first refresh is about 350 ms of status read (libgit2 on 65,000 files:
the backend's, not touched here); the layout of 5,000 commits is 50-100 ms on a background thread; the
first paint of the rows is 50-80 ms of rendering.

### Before and after

Interleaved samples on a loaded machine (load average 17-25, other builds), "base" the 1.9.0 code with the
trace lines only, ms to the graph painted: 1225, 1198, 1132, 1254 against 644, 693, 595, 1198 (the last one a
load spike: the window itself took 600 ms to appear). Earlier, with the machine quieter (load average about 3.5), 1.9.0 took 1108, 1406 and 1105 ms; the panels' own reads alone (before the window overlap, load average 4-15) gave 824, 1063, 944, 876 and 846, 821, 887.

Guards: `tests/open_first_load_window.rs` (a held status read: the Refs pane keeps its loading look and builds
no section even when asked to; then the graph and the Refs counts are the real ones, and the Log's loads are
counted: one, from the first refresh, none read by the panel, which also catches the same data being laid out
again and again).

## Regression guard

`cargo run -p xtask -- perf` (see `scripts/perf/README.md`) measures every operation's time and `git` spawn count against budgets and fails on a regression. The spawn-count tests (`tests/spawn_budget.rs` in `gitpoulpi-git2-backend` and `gitpoulpi-daemon`) run in the normal suite.
