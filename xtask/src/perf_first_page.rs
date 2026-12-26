//! `cargo run --release -p xtask -- perf --first-page`: the Log's first page on a large repository,
//! libgit2's own walk against the walk answered from git's commit-graph file and against system git
//! (docs/developer/perf-budgets.md, "The first Log page").
//!
//! The fixture is `perf --tuning`'s (50,000 commits, a merge every 100th, 100 branches) with 2,000
//! files. Each backend is called directly (no daemon); before every git2 sample the kept walks are
//! dropped, so each one is a first walk. Rows, all refs: the first page
//! (`general.initial_commits_in_graph`) and the whole history, without a commit-graph file and with
//! one, plus `git rev-list` (ids only) and `git --version` (the cost of starting a process here).
//! "first" is the first sample of a fresh process (the disk cache and any on-access file scanner
//! are warm by then, the process start is not); the median is over the rest.
//!
//! Enforced (`--no-budget` prints only): with the file, the git2 first page at most
//! [`BUDGET_RATIO`] of libgit2's own walk measured in the same run (a ratio, so a loaded machine
//! slows both sides alike), and equal to it commit for commit.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_core::domain::{LogOptions, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::Git2Backend;

pub const USAGE: &str = "\
Usage: cargo run --release -p xtask -- perf --first-page [options]

  --commits <n>    history, default 50000
  --files <n>      tracked files, default 2000
  --runs <n>       samples per measurement (median), default 7
  --rebuild        regenerate the fixture
  --no-budget      print only
  --provisional    instead: the first open of a repository with no commit-graph file, provisional
                   page against exact page, both backends, 1 s budget; commits default 400000,
                   files 500, runs 3 (off by default: a large fixture)
Fixture under $GITPOULPI_PERF_DIR (default target/perf)/tuning-<commits>-<files>.";

/// The git2 first page with the commit-graph file over libgit2's own walk, both medians of the same
/// run. Measured 2026-12-18: 0.13 on Linux, 0.15-0.19 on the Windows VM (the absolute values moved
/// 2-3x with the host's load, the ratio did not).
const BUDGET_RATIO: f64 = 0.4;

fn ms(f: impl FnOnce()) -> f64 {
    let t = Instant::now();
    f();
    t.elapsed().as_secs_f64() * 1000.0
}

fn median(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn git_quiet(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git");
    assert!(out.status.success(), "git {args:?}");
}

/// One row's samples: the first, then the rest.
#[derive(Default)]
struct Row(Vec<f64>);

impl Row {
    fn cell(&self) -> String {
        match self.0.split_first() {
            Some((first, rest)) if !rest.is_empty() => {
                format!("{first:.0} / {:.1}", median(rest))
            }
            Some((first, _)) => format!("{first:.1}"),
            None => "-".into(),
        }
    }
    fn median(&self) -> f64 {
        median(self.0.get(1..).filter(|r| !r.is_empty()).unwrap_or(&self.0))
    }
}

pub fn run(args: &[String]) -> Result<i32, String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    if args.iter().any(|a| a == "--provisional") {
        return run_provisional(args);
    }
    let num = |flag: &str, default: usize| -> Result<usize, String> {
        match args.iter().position(|a| a == flag) {
            Some(i) => args
                .get(i + 1)
                .and_then(|v| v.parse().ok())
                .ok_or(format!("bad {flag}")),
            None => Ok(default),
        }
    };
    let commits = num("--commits", 50_000)?;
    let files = num("--files", 2_000)?;
    let runs = num("--runs", 7)?.max(1);
    let enforce = !args.iter().any(|a| a == "--no-budget");
    if cfg!(debug_assertions) {
        eprintln!("note: a debug build is several times slower; measure with --release");
    }
    let root = std::env::var_os("GITPOULPI_PERF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::perf::workspace_root().join("target/perf"));
    std::env::set_var("GITPOULPI_CONFIG_DIR", root.join("cfg"));
    std::env::set_var("GITPOULPI_GIT_COMMIT_GRAPH_MAINTENANCE", "false");
    let dir = root.join(format!("tuning-{commits}-{files}"));
    if args.iter().any(|a| a == "--rebuild") || !dir.join(".git").exists() {
        eprintln!(
            "building {commits} commits x {files} files in {} ...",
            dir.display()
        );
        crate::perf_tuning::build(&dir, commits, files)?;
    }
    let repo = RepoRef::from_root(&dir);
    let info = dir.join(".git/objects/info");
    let graph = info.join("commit-graph");
    let parked = info.join("commit-graph.parked");
    let _ = std::fs::remove_dir_all(info.join("commit-graphs"));
    if !graph.exists() && !parked.exists() {
        git_quiet(
            &dir,
            &["commit-graph", "write", "--reachable", "--changed-paths"],
        );
    }
    if parked.exists() {
        std::fs::rename(&parked, &graph).map_err(|e| e.to_string())?;
    }
    let first = gitpoulpi_config::DEFAULT_INITIAL_COMMITS_IN_GRAPH;
    let log = |limit: Option<u32>| LogOptions {
        limit,
        all_refs: true,
        ..Default::default()
    };
    let git2 = Git2Backend::new();
    let system = SystemGitBackend::new();

    // The reader's answer is libgit2's, commit for commit.
    gitpoulpi_git2_backend::forget_kept_log_walks();
    gitpoulpi_git2_backend::set_commit_graph_walk(false);
    let expected = git2.log(&repo, &log(None)).map_err(|e| e.to_string())?;
    gitpoulpi_git2_backend::set_commit_graph_walk(true);
    gitpoulpi_git2_backend::forget_kept_log_walks();
    let walks = gitpoulpi_git2_backend::commit_graph_walks();
    let got = git2.log(&repo, &log(None)).map_err(|e| e.to_string())?;
    let same = gitpoulpi_git2_backend::commit_graph_walks() == walks + 1
        && got
            .nodes
            .iter()
            .map(|n| n.id)
            .eq(expected.nodes.iter().map(|n| n.id));

    // rows[with file][row]
    const ROWS: usize = 8;
    let mut rows: Vec<Vec<Row>> = (0..2)
        .map(|_| (0..ROWS).map(|_| Row::default()).collect())
        .collect();
    for _ in 0..=runs {
        for with in [false, true] {
            if with {
                std::fs::rename(&parked, &graph).map_err(|e| e.to_string())?;
            } else {
                std::fs::rename(&graph, &parked).map_err(|e| e.to_string())?;
            }
            let r = &mut rows[usize::from(with)];
            let git2_log = |reader: bool, limit: Option<u32>| {
                gitpoulpi_git2_backend::set_commit_graph_walk(reader);
                gitpoulpi_git2_backend::forget_kept_log_walks();
                let t = ms(|| {
                    git2.log(&repo, &log(limit)).unwrap();
                });
                gitpoulpi_git2_backend::set_commit_graph_walk(true);
                t
            };
            r[0].0.push(git2_log(false, Some(first)));
            r[1].0.push(git2_log(true, Some(first)));
            r[2].0.push(ms(|| {
                system.log(&repo, &log(Some(first))).unwrap();
            }));
            r[3].0.push(git2_log(false, None));
            r[4].0.push(git2_log(true, None));
            r[5].0.push(ms(|| {
                system.log(&repo, &log(None)).unwrap();
            }));
            r[6].0.push(ms(|| {
                git_quiet(
                    &dir,
                    &[
                        "rev-list",
                        "--topo-order",
                        "--branches",
                        "--tags",
                        "--remotes",
                    ],
                )
            }));
            r[7].0.push(ms(|| git_quiet(&dir, &["--version"])));
        }
    }
    println!(
        "{commits} commits, {files} files, git {}, {} {}, ms: first / median of {runs}",
        String::from_utf8_lossy(
            &Command::new("git")
                .arg("--version")
                .output()
                .unwrap()
                .stdout
        )
        .trim()
        .trim_start_matches("git version "),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    println!("| measurement, all refs | no commit-graph | commit-graph |");
    println!("|---|---|---|");
    let labels = [
        format!("git2, first page ({first}), libgit2's walk"),
        format!("git2, first page ({first}), commit-graph reader"),
        format!("system git, first page ({first})"),
        "git2, whole history, libgit2's walk".to_string(),
        "git2, whole history, commit-graph reader".to_string(),
        "system git, whole history".to_string(),
        "`git rev-list --topo-order` (ids only)".to_string(),
        "`git --version` (one process start)".to_string(),
    ];
    for (i, label) in labels.iter().enumerate() {
        println!(
            "| {label} | {} | {} |",
            rows[0][i].cell(),
            rows[1][i].cell()
        );
    }
    let graph_page = rows[1][1].median();
    let libgit2_page = rows[1][0].median();
    let ratio = graph_page / libgit2_page;
    println!(
        "same order as libgit2's walk ({} commits): {}",
        expected.nodes.len(),
        if same { "yes" } else { "NO" }
    );
    let over = ratio > BUDGET_RATIO;
    println!(
        "budget: git2 first page with the file {graph_page:.1} ms / libgit2's walk {libgit2_page:.1} ms = {ratio:.2} <= {BUDGET_RATIO}: {}",
        if over { "OVER" } else { "ok" }
    );
    Ok(if enforce && (over || !same) { 1 } else { 0 })
}

/// Budget for the provisional first page of a repository with no commit-graph file: what the window
/// waits for on a first open after a clone, per backend.
const PROVISIONAL_BUDGET_MS: f64 = 1000.0;

/// `perf --first-page --provisional`: the first open of a very large repository with no commit-graph
/// file. Both backends give the provisional page (a walk by date) and the exact one for comparison;
/// the provisional page must come in under [`PROVISIONAL_BUDGET_MS`] and have no parent above its
/// child. Off by default: the fixture is `--commits` (default 400,000) commits, a few hundred MiB
/// and a minute or two to generate.
fn run_provisional(args: &[String]) -> Result<i32, String> {
    let num = |flag: &str, default: usize| -> Result<usize, String> {
        match args.iter().position(|a| a == flag) {
            Some(i) => args
                .get(i + 1)
                .and_then(|v| v.parse().ok())
                .ok_or(format!("bad {flag}")),
            None => Ok(default),
        }
    };
    let commits = num("--commits", 400_000)?;
    let files = num("--files", 500)?;
    let runs = num("--runs", 3)?.max(1);
    let enforce = !args.iter().any(|a| a == "--no-budget");
    let root = std::env::var_os("GITPOULPI_PERF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::perf::workspace_root().join("target/perf"));
    std::env::set_var("GITPOULPI_CONFIG_DIR", root.join("cfg"));
    std::env::set_var("GITPOULPI_GIT_COMMIT_GRAPH_MAINTENANCE", "false");
    let dir = root.join(format!("first-open-{commits}-{files}"));
    if args.iter().any(|a| a == "--rebuild") || !dir.join(".git").exists() {
        eprintln!(
            "building {commits} commits x {files} files in {} ...",
            dir.display()
        );
        crate::perf_tuning::build(&dir, commits, files)?;
    }
    let repo = RepoRef::from_root(&dir);
    let info = dir.join(".git/objects/info");
    let first = gitpoulpi_config::DEFAULT_INITIAL_COMMITS_IN_GRAPH;
    let log = |provisional: bool| LogOptions {
        limit: Some(first),
        all_refs: true,
        provisional,
        ..Default::default()
    };
    let git2 = Git2Backend::new();
    let system = SystemGitBackend::new();
    // A repository just cloned: no commit-graph file.
    let reset = || {
        let _ = std::fs::remove_file(info.join("commit-graph"));
        let _ = std::fs::remove_dir_all(info.join("commit-graphs"));
        gitpoulpi_git2_backend::forget_kept_log_walks();
    };
    let mut rows: Vec<Row> = (0..4).map(|_| Row::default()).collect();
    let mut ordered = true;
    for _ in 0..=runs {
        reset();
        let page = git2.log(&repo, &log(true)).map_err(|e| e.to_string())?;
        reset();
        rows[0].0.push(ms(|| {
            git2.log(&repo, &log(true)).unwrap();
        }));
        reset();
        rows[1].0.push(ms(|| {
            git2.log(&repo, &log(false)).unwrap();
        }));
        reset();
        rows[2].0.push(ms(|| {
            system.log(&repo, &log(true)).unwrap();
        }));
        reset();
        rows[3].0.push(ms(|| {
            system.log(&repo, &log(false)).unwrap();
        }));
        let at: std::collections::HashMap<_, _> = page
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id, i))
            .collect();
        ordered &= page
            .nodes
            .iter()
            .enumerate()
            .all(|(i, n)| n.parents.iter().all(|p| at.get(p).is_none_or(|&j| j > i)));
    }
    println!(
        "{commits} commits, {files} files, no commit-graph file, ms: first / median of {runs}"
    );
    println!("| first page ({first}), all refs | ms |");
    println!("|---|---|");
    for (label, row) in [
        "git2, provisional",
        "git2, exact",
        "system git, provisional",
        "system git, exact",
    ]
    .iter()
    .zip(&rows)
    {
        println!("| {label} | {} |", row.cell());
    }
    println!(
        "no parent above its child in the provisional page: {}",
        if ordered { "yes" } else { "NO" }
    );
    let worst = rows[0].median().max(rows[2].median());
    let over = worst > PROVISIONAL_BUDGET_MS;
    println!(
        "budget: provisional first page {worst:.0} ms <= {PROVISIONAL_BUDGET_MS:.0} ms: {}",
        if over { "OVER" } else { "ok" }
    );
    Ok(if enforce && (over || !ordered) { 1 } else { 0 })
}
