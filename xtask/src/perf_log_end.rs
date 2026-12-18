//! `cargo run --release -p xtask -- perf --log-end`: what End in the Log
//! costs on a 50,000-commit repository (`gitpoulpi_testkit::BigHistory`),
//! split into its parts (docs/developer/perf-budgets.md, "End in the Log").
//!
//! End scrolls to the last held commit, which asks the next page of the walk
//! (`general.commits_per_lazy_page`, 1,000 after the first 5,000 by default;
//! a page of 5,000 is measured too). What the client then waits for:
//!
//! - **backend**: the libgit2 backend's read of the page, called directly
//!   (the walk kept by the first page, so a slice);
//! - **through the daemon**: the same page asked of an in-process daemon
//!   over `gitpoulpi-ipc`, up to the reply parsed into a JSON value (the
//!   daemon's read, its encoding, the socket and the client's parse), with
//!   the encoding and the parse timed apart on the same bytes;
//! - **decode**: that value into `CommitGraph` (`serde_json::from_value`,
//!   what `gitpoulpi-link` and the desktop's backend do);
//! - **layout**: the lane walk (`gitpoulpi_app::graph::layout`) with 5,000
//!   and 45,000 commits held, all of them laid out again (what the frontends
//!   did) and the page continued from the held walk (`LaneLayout::update`,
//!   what they do now). Budgeted: it is pure CPU on one thread.
//!
//! - **after the refs were packed**: a clone, its first page, `git pack-refs
//!   --all` (what `git maintenance run --auto` does after the fetch GitPoulpi
//!   runs when a repository opens), then the next page through the daemon:
//!   it must continue the kept walk (no full walk; budgeted), and the same
//!   page with the kept walk dropped shows what a miss costs, without and
//!   with a commit-graph file.
//!
//! - **after a commit**: a clone, its first page, a commit, the first page
//!   again (the daemon answers it from the Log it holds), then the next page
//!   through the daemon: the kept walk is continued over the commit
//!   (`reads/walk_extend.rs`), no full walk (budgeted, and at most
//!   [`BUDGET_AFTER_COMMIT_RATIO`] of the same page with the kept walk
//!   dropped), without and with a commit-graph file.
//!
//! Every page read is asked with a different limit, so neither the daemon's
//! read cache nor a repeat answers it.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gitpoulpi_app::graph::layout::{build_graph_grid_themed, LaneLayout, Relaid};
use gitpoulpi_app::graph::{GraphStash, WipAnchor};
use gitpoulpi_core::domain::{CommitGraph, LogOptions, OperationKind, Ref, RepoId};
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::Daemon;
use gitpoulpi_git2_backend::Git2Backend;
use gitpoulpi_ipc::{Client, Request};
use serde_json::{json, Value};

/// Budget of a continued page, ms: pure CPU on one thread, so it holds on a
/// loaded machine; well above the 2026-12-18 runs (perf-budgets.md) and well
/// under a full layout of the deep row, so laying everything out again fails.
const BUDGET_APPEND_MS: f64 = 10.0;

/// The page after a commit, continued from the kept walk, against the same
/// page walked from scratch without a commit-graph file in the same run: a
/// ratio, as the absolute values move with the host's load. Measured
/// 0.05-0.07 (perf-budgets.md); a full walk is 1.
const BUDGET_AFTER_COMMIT_RATIO: f64 = 0.25;

pub const USAGE: &str = "\
Usage: cargo run --release -p xtask -- perf --log-end [options]

  --fixture <dir>   where the 50k history lives (default target/perf/big-50k)
  --reps <n>        samples per row, default 5 (the median is shown)
  --no-budget       print, do not fail on a regression";

/// The first page and the default lazy page (`general.initial_commits_in_graph`,
/// `general.commits_per_lazy_page`).
const FIRST: u32 = 5000;
const PAGE: u32 = 1000;
/// Held commits for the deep layout rows: End pressed many times.
const DEEP: u32 = 45_000;
const LANES: usize = 8;

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn ms(t0: Instant) -> f64 {
    t0.elapsed().as_secs_f64() * 1000.0
}

pub fn run(args: &[String]) -> Result<i32, String> {
    let mut fixture = crate::perf::workspace_root().join("target/perf/big-50k");
    let mut reps = 5usize;
    let mut budgets = true;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(0);
            }
            "--fixture" => fixture = PathBuf::from(it.next().ok_or("--fixture needs a value")?),
            "--reps" => {
                reps = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|&n| n > 0)
                    .ok_or("bad --reps")?
            }
            "--no-budget" => budgets = false,
            other => return Err(format!("unknown option '{other}'\n\n{USAGE}")),
        }
    }
    let out_dir = crate::perf::workspace_root().join("target/perf");
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    std::env::set_var("GITPOULPI_CONFIG_DIR", out_dir.join("cfg"));
    std::env::set_var("GITPOULPI_GIT_COMMIT_GRAPH_MAINTENANCE", "false");
    let history = gitpoulpi_testkit::BigHistory::default();
    if !history.ready_in(&fixture) {
        eprintln!("building the 50k history in {} ...", fixture.display());
    }
    history.build_in(&fixture).map_err(|e| e.to_string())?;

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let rows = rt.block_on(measure(&fixture, reps))?;

    println!("{:<60} {:>9}", "End in the Log, 50k commits (median)", "ms");
    let mut over = Vec::new();
    for (name, value, budget) in &rows {
        // Counts and ratios carry no unit; a ratio needs its decimals.
        let ratio = name.contains("(ratio)");
        let unit = if ratio || name.contains("(must be") {
            ""
        } else {
            " ms"
        };
        let note = match budget {
            Some(b) => {
                if value > b {
                    over.push(format!("{name}: {value:.3}{unit} > {b}{unit}"));
                }
                format!("  <= {b}{unit}")
            }
            None => String::new(),
        };
        if ratio {
            println!("{name:<60} {value:>9.3}{note}");
        } else {
            println!("{name:<60} {value:>9.1}{note}");
        }
    }
    if over.is_empty() {
        println!("perf --log-end: ok");
        Ok(0)
    } else if !budgets {
        println!("perf --log-end: {} over (ignored, --no-budget)", over.len());
        Ok(0)
    } else {
        eprintln!("\nperf --log-end budgets exceeded:");
        for o in &over {
            eprintln!("  {o}");
        }
        Ok(1)
    }
}

struct Ipc<'a> {
    client: &'a mut Client,
    repo: RepoId,
    next_id: u64,
}

impl Ipc<'_> {
    async fn call(&mut self, command: OperationKind, args: Value) -> Result<Value, String> {
        self.next_id += 1;
        let request = Request {
            id: self.next_id,
            session: "perf".into(),
            repo: Some(self.repo.clone()),
            command,
            args,
        };
        let resp = self
            .client
            .call(&request)
            .await
            .map_err(|e| e.to_string())?;
        resp.result.map_err(|e| format!("{command:?}: {e:?}"))
    }
}

type Rows = Vec<(String, f64, Option<f64>)>;

fn git(dir: &std::path::Path, args: &[&str]) -> Result<(), String> {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// End in a repository whose refs were packed after the first page (see the module docs): a fresh
/// clone per sample, so each one starts with the clone's loose branch.
async fn after_packing(
    be: &Arc<dyn GitBackend>,
    ipc: &mut Ipc<'_>,
    fixture: &std::path::Path,
    reps: usize,
) -> Result<Rows, String> {
    let scratch = gitpoulpi_testkit::process_tempdir().map_err(|e| e.to_string())?;
    let page_args = |skip: u32, limit: u32| json!({ "opts": LogOptions { limit: Some(limit), skip, all_refs: true, ..LogOptions::default() } });
    let fixture_repo = ipc.repo.clone();
    let (mut hit, mut miss, mut rewalks) = (vec![], vec![], 0u64);
    let mut clone = std::path::PathBuf::new();
    for k in 0..reps as u32 {
        clone = scratch.path().join(format!("clone-{k}"));
        let out = std::process::Command::new("git")
            .args(["clone", "-q", "--shared"])
            .arg(fixture)
            .arg(&clone)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("clone: {}", String::from_utf8_lossy(&out.stderr)));
        }
        ipc.repo = RepoId(
            be.discover(&clone)
                .map_err(|e| e.to_string())?
                .repo
                .id
                .0
                .clone(),
        );
        ipc.call(OperationKind::Log, page_args(0, FIRST)).await?;
        git(&clone, &["pack-refs", "--all"])?;
        let walks = gitpoulpi_git2_backend::log_full_walks();
        let t0 = Instant::now();
        ipc.call(OperationKind::Log, page_args(FIRST, PAGE)).await?;
        hit.push(ms(t0));
        rewalks += gitpoulpi_git2_backend::log_full_walks() - walks;
        gitpoulpi_git2_backend::forget_kept_log_walks();
        let t0 = Instant::now();
        ipc.call(OperationKind::Log, page_args(FIRST, PAGE + 1))
            .await?;
        miss.push(ms(t0));
    }
    // The last clone with a commit-graph file: a miss walks over it (`reads/graph_walk.rs`).
    git(&clone, &["commit-graph", "write", "--reachable"])?;
    let mut miss_file = vec![];
    for k in 0..reps as u32 {
        gitpoulpi_git2_backend::forget_kept_log_walks();
        let t0 = Instant::now();
        ipc.call(OperationKind::Log, page_args(FIRST, PAGE + 2 + k))
            .await?;
        miss_file.push(ms(t0));
    }
    ipc.repo = fixture_repo;
    Ok(vec![
        (
            format!("page of {PAGE} after the refs were packed: kept walk"),
            median(&mut hit),
            None,
        ),
        (
            "  full walks it ran (must be 0)".into(),
            rewalks as f64,
            Some(0.0),
        ),
        (
            "  the same page, kept walk dropped: no commit-graph".into(),
            median(&mut miss),
            None,
        ),
        (
            "  the same page, kept walk dropped: commit-graph file".into(),
            median(&mut miss_file),
            None,
        ),
    ])
}

/// End after a commit (see the module docs): a fresh clone per sample, its first page held by the
/// daemon, a commit, the first page again, then the next page.
async fn after_commit(
    be: &Arc<dyn GitBackend>,
    ipc: &mut Ipc<'_>,
    fixture: &std::path::Path,
    reps: usize,
) -> Result<Rows, String> {
    let scratch = gitpoulpi_testkit::process_tempdir().map_err(|e| e.to_string())?;
    let page_args = |skip: u32, limit: u32| json!({ "opts": LogOptions { limit: Some(limit), skip, all_refs: true, ..LogOptions::default() } });
    let fixture_repo = ipc.repo.clone();
    let commit = |dir: &std::path::Path, k: u32| {
        git(
            dir,
            &[
                "-c",
                "user.name=Perf",
                "-c",
                "user.email=perf@example.com",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                &format!("after {k}"),
            ],
        )
    };
    let mut rows = Rows::new();
    let mut miss_no_file = 0.0;
    for with_file in [false, true] {
        let (mut hit, mut miss, mut walks) = (vec![], vec![], 0u64);
        let continued = gitpoulpi_git2_backend::log_continued_walks();
        for k in 0..reps as u32 {
            let clone = scratch.path().join(format!("commit-{with_file}-{k}"));
            let out = std::process::Command::new("git")
                .args(["clone", "-q", "--shared"])
                .arg(fixture)
                .arg(&clone)
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(format!("clone: {}", String::from_utf8_lossy(&out.stderr)));
            }
            if with_file {
                git(&clone, &["commit-graph", "write", "--reachable"])?;
            }
            ipc.repo = RepoId(
                be.discover(&clone)
                    .map_err(|e| e.to_string())?
                    .repo
                    .id
                    .0
                    .clone(),
            );
            ipc.call(OperationKind::Log, page_args(0, FIRST)).await?;
            commit(&clone, k)?;
            ipc.call(OperationKind::Log, page_args(0, FIRST)).await?;
            let before = gitpoulpi_git2_backend::log_full_walks();
            let t0 = Instant::now();
            ipc.call(OperationKind::Log, page_args(FIRST, PAGE)).await?;
            hit.push(ms(t0));
            walks += gitpoulpi_git2_backend::log_full_walks() - before;
            // The same page with the kept walk dropped: what it cost before.
            gitpoulpi_git2_backend::forget_kept_log_walks();
            let t0 = Instant::now();
            ipc.call(OperationKind::Log, page_args(FIRST, PAGE + 1))
                .await?;
            miss.push(ms(t0));
        }
        let continued = gitpoulpi_git2_backend::log_continued_walks() - continued;
        let state = if with_file {
            "commit-graph file"
        } else {
            "no commit-graph"
        };
        let (hit, miss) = (median(&mut hit), median(&mut miss));
        if !with_file {
            miss_no_file = miss;
        }
        rows.push((
            format!("page of {PAGE} after a commit, {state}: kept walk"),
            hit,
            None,
        ));
        rows.push((
            "  full walks it ran (must be 0)".into(),
            walks as f64,
            Some(0.0),
        ));
        rows.push((
            "  samples whose kept walk was not continued (must be 0)".into(),
            (reps as u64).abs_diff(continued) as f64,
            Some(0.0),
        ));
        rows.push((
            format!("  the same page, kept walk dropped ({state})"),
            miss,
            None,
        ));
        rows.push((
            "  kept walk / no commit-graph walk (ratio)".into(),
            hit / miss_no_file,
            Some(BUDGET_AFTER_COMMIT_RATIO),
        ));
    }
    ipc.repo = fixture_repo;
    Ok(rows)
}

async fn measure(dir: &std::path::Path, reps: usize) -> Result<Rows, String> {
    let be: Arc<dyn GitBackend> = Arc::new(Git2Backend::new());
    let repo = be
        .discover(dir)
        .map_err(|e| format!("not a repository: {e}"))?
        .repo;
    let handle = Daemon::new("perf-log-end".to_string())
        .spawn(be.clone())
        .await
        .map_err(|e| e.to_string())?;
    let mut client = Client::connect(&handle.endpoint())
        .await
        .map_err(|e| e.to_string())?;
    let mut ipc_call = Ipc {
        client: &mut client,
        repo: RepoId(repo.id.0.clone()),
        next_id: 0,
    };
    let opts = |skip: u32, limit: u32| LogOptions {
        limit: Some(limit),
        skip,
        all_refs: true,
        ..LogOptions::default()
    };
    let page_args = |skip: u32, limit: u32| json!({ "opts": opts(skip, limit) });

    // The first page through the daemon: it keeps the walk's order, so every
    // next page below is a slice of it, as in the app.
    ipc_call
        .call(OperationKind::Log, page_args(0, FIRST))
        .await?;
    let refs: Vec<Ref> =
        serde_json::from_value(ipc_call.call(OperationKind::Refs, json!({})).await?)
            .map_err(|e| e.to_string())?;
    let mut rows: Rows = Vec::new();

    for page in [PAGE, FIRST] {
        let (mut backend, mut ipc, mut decode, mut bytes) = (vec![], vec![], vec![], 0usize);
        let (mut encode, mut parse, mut direct) = (vec![], vec![], vec![]);
        for k in 0..reps as u32 {
            // Another limit each time: no cache answers it.
            let limit = page + 1 + k;
            let t0 = Instant::now();
            be.log(&repo, &opts(FIRST, limit))
                .map_err(|e| e.to_string())?;
            backend.push(ms(t0));
            let t0 = Instant::now();
            let value = ipc_call
                .call(OperationKind::Log, page_args(FIRST, limit + 100))
                .await?;
            ipc.push(ms(t0));
            let t0 = Instant::now();
            let wire = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
            encode.push(ms(t0));
            bytes = wire.len();
            let t0 = Instant::now();
            let parsed: Value = serde_json::from_slice(&wire).map_err(|e| e.to_string())?;
            parse.push(ms(t0));
            std::hint::black_box(parsed);
            let t0 = Instant::now();
            let typed: CommitGraph = serde_json::from_slice(&wire).map_err(|e| e.to_string())?;
            direct.push(ms(t0));
            std::hint::black_box(typed);
            let t0 = Instant::now();
            let graph: CommitGraph = serde_json::from_value(value).map_err(|e| e.to_string())?;
            decode.push(ms(t0));
            std::hint::black_box(graph);
        }
        let kib = bytes as f64 / 1024.0;
        rows.push((
            format!("page of {page} after {FIRST}: backend read"),
            median(&mut backend),
            None,
        ));
        rows.push((
            format!("  through the daemon, reply parsed ({kib:.0} KiB JSON)"),
            median(&mut ipc),
            None,
        ));
        rows.push((
            "  of which: encode the reply (value to bytes)".into(),
            median(&mut encode),
            None,
        ));
        rows.push((
            "  of which: parse the bytes into a value".into(),
            median(&mut parse),
            None,
        ));
        rows.push((
            "  decode the value into CommitGraph".into(),
            median(&mut decode),
            None,
        ));
        rows.push((
            "  (bytes straight into CommitGraph, for comparison)".into(),
            median(&mut direct),
            None,
        ));
    }

    rows.extend(after_packing(&be, &mut ipc_call, dir, reps).await?);
    rows.extend(after_commit(&be, &mut ipc_call, dir, reps).await?);

    // The layout, near the top and deep in the history: what a page costs
    // laid out again with everything held, and continued.
    let deepest = DEEP + PAGE;
    let all = be
        .log(&repo, &opts(0, deepest))
        .map_err(|e| e.to_string())?
        .nodes;
    if all.len() < deepest as usize {
        return Err(format!("the fixture holds {} commits", all.len()));
    }
    let head = refs.iter().find(|r| r.is_head).map(|r| r.target);
    let wip = Some(WipAnchor { head });
    let stashes: Vec<GraphStash> = Vec::new();
    for held in [FIRST, DEEP] {
        let (held, after) = (held as usize, (held + PAGE) as usize);
        let (mut full, mut append) = (vec![], vec![]);
        for _ in 0..reps {
            let t0 = Instant::now();
            let grid = build_graph_grid_themed(&all[..after], &refs, wip, &stashes, LANES);
            full.push(ms(t0));
            std::hint::black_box(grid);
            let (mut walk, mut grid) = LaneLayout::build(&all[..held], &refs, wip, &stashes, LANES);
            let t0 = Instant::now();
            match walk.update(&all[..after], &refs, wip, &stashes, LANES) {
                Relaid::Continued(tail) => grid.append(tail),
                Relaid::Rebuilt(_) => {
                    return Err("the appended page was laid out from the top".into())
                }
            }
            append.push(ms(t0));
            std::hint::black_box(grid);
        }
        rows.push((
            format!("layout with {held} held: all {after} again"),
            median(&mut full),
            None,
        ));
        rows.push((
            format!("layout with {held} held: the page of {PAGE} continued"),
            median(&mut append),
            Some(BUDGET_APPEND_MS),
        ));
    }
    Ok(rows)
}
