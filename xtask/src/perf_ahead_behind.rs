//! `cargo run --release -p xtask -- perf --ahead-behind`: what the ahead/behind
//! counts cost on a 50,000-commit repository with many branches and two
//! remotes (docs/developer/perf-budgets.md, "Ahead/behind").
//!
//! The fixture is `gitpoulpi_testkit::BigHistory` (about 600 branches), cloned
//! (`--shared`) with a second remote fetched beside `origin` and a local
//! branch tracking every `origin` branch: about 600 local branches and 1,200
//! remote-tracking ones.
//!
//! Rows, for each backend:
//!
//! - **conflict check**: `PredictConflicts` through an in-process daemon with
//!   HEAD on `main`, a new daemon each sample and the daemon's distances
//!   dropped (`Predictor::forget`). With the default Base branches (`**`), finding the base is one
//!   `ahead_behind` per candidate branch (300 at most): what kept a core busy
//!   for about a minute after opening a big repository.
//! - **every local branch against `main`** and **every local branch against
//!   its upstream**: the backend called directly, one call per branch.
//!
//! The rows run with the process-wide commit memos dropped before each sample
//! (cold, as after a daemon start), then once more without dropping them
//! (warm: what a second request costs), with and without a commit-graph file.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_core::domain::{Oid, OperationKind, RefKind, RepoId, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::Daemon;
use gitpoulpi_git2_backend::Git2Backend;
use gitpoulpi_ipc::{Client, Request};

pub const USAGE: &str = "\
Usage: cargo run --release -p xtask -- perf --ahead-behind [options]

  --fixture <dir>   where the 50k history lives (default target/perf/big-50k);
                    the clone with remotes goes beside it (<dir>-ab)
  --reps <n>        samples per row, default 3 (the median is shown)
  --backend <b>     git2 | system | both (default both)
  --no-budget       print, do not fail on a regression";

/// Budget of a cold conflict check on libgit2 with a commit-graph file, ms
/// (one base search over 300 candidates). Well above the 2026-12-18 runs on
/// a loaded machine (perf-budgets.md), far under the 60 s it was.
const BUDGET_CONFLICT_MS: f64 = 3000.0;

/// Budget of a cold conflict check on the system backend, with or without a
/// commit-graph file, ms: one `git rev-list --parents --all` and the counts
/// from the commit memo (perf-budgets.md), where a `rev-list` per candidate
/// took 4-47 s.
const BUDGET_CONFLICT_SYSTEM_MS: f64 = 3000.0;

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn ms(t0: Instant) -> f64 {
    t0.elapsed().as_secs_f64() * 1000.0
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

const MARKER: &str = "ahead-behind-clone v1\n";

/// The clone with two remotes and a local branch per `origin` branch.
fn build_clone(fixture: &Path, clone: &Path) -> Result<(), String> {
    if std::fs::read_to_string(clone.join(".git/ahead-behind")).is_ok_and(|m| m == MARKER) {
        return Ok(());
    }
    let _ = std::fs::remove_dir_all(clone);
    let parent = clone.parent().ok_or("no parent")?;
    git(
        parent,
        &[
            "clone",
            "-q",
            "--shared",
            &fixture.to_string_lossy(),
            &clone.to_string_lossy(),
        ],
    )?;
    git(
        clone,
        &["remote", "add", "mirror", &fixture.to_string_lossy()],
    )?;
    git(clone, &["fetch", "-q", "mirror"])?;
    let listed = git(
        clone,
        &[
            "for-each-ref",
            "--format=%(refname:strip=3) %(objectname)",
            "refs/remotes/origin",
        ],
    )?;
    let mut updates = String::new();
    let mut config = String::new();
    for line in listed.lines() {
        let Some((name, oid)) = line.split_once(' ') else {
            continue;
        };
        if name == "HEAD" || name == "main" {
            continue;
        }
        updates.push_str(&format!("create refs/heads/{name} {oid}\n"));
        config.push_str(&format!(
            "[branch \"{name}\"]\n\tremote = origin\n\tmerge = refs/heads/{name}\n"
        ));
    }
    let mut child = std::process::Command::new("git")
        .args(["update-ref", "--stdin"])
        .current_dir(clone)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    use std::io::Write as _;
    child
        .stdin
        .take()
        .ok_or("stdin")?
        .write_all(updates.as_bytes())
        .map_err(|e| e.to_string())?;
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("update-ref failed".into());
    }
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(clone.join(".git/config"))
        .map_err(|e| e.to_string())?;
    file.write_all(config.as_bytes())
        .map_err(|e| e.to_string())?;
    std::fs::write(clone.join(".git/ahead-behind"), MARKER).map_err(|e| e.to_string())?;
    Ok(())
}

fn has_graph(clone: &Path) -> bool {
    clone.join(".git/objects/info/commit-graph").exists()
}

fn set_graph(clone: &Path, on: bool) -> Result<(), String> {
    if on && !has_graph(clone) {
        git(clone, &["commit-graph", "write", "--reachable"])?;
    } else if !on {
        let _ = std::fs::remove_file(clone.join(".git/objects/info/commit-graph"));
        let _ = std::fs::remove_dir_all(clone.join(".git/objects/info/commit-graphs"));
    }
    Ok(())
}

/// Drops what the backends keep between calls (the commit memos) and
/// the daemon's conflict-check distances (process-wide, like the memo).
fn forget() {
    gitpoulpi_git2_backend::forget_ahead_behind_memo();
    gitpoulpi_cli_backend::forget_ahead_behind_memo();
    gitpoulpi_daemon::conflict_prevention::global().forget();
}

async fn conflict_check(be: Arc<dyn GitBackend>, repo: &RepoRef) -> Result<f64, String> {
    let handle = Daemon::new(format!("perf-ab-{}", std::process::id()))
        .spawn(be)
        .await
        .map_err(|e| e.to_string())?;
    let mut client = Client::connect(&handle.endpoint())
        .await
        .map_err(|e| e.to_string())?;
    let request = Request {
        id: 1,
        session: "perf".into(),
        repo: Some(RepoId(repo.id.0.clone())),
        command: OperationKind::PredictConflicts,
        args: serde_json::json!({}),
    };
    let t0 = Instant::now();
    let resp = client.call(&request).await.map_err(|e| e.to_string())?;
    let took = ms(t0);
    resp.result
        .map_err(|e| format!("PredictConflicts: {e:?}"))?;
    drop(client);
    let _ = handle.shutdown().await;
    Ok(took)
}

fn pairs(be: &dyn GitBackend, repo: &RepoRef) -> Result<(Pairs, Pairs), String> {
    let refs = be.refs(repo).map_err(|e| e.to_string())?;
    let tip = |name: &str| {
        refs.iter().find_map(|r| match &r.kind {
            RefKind::LocalBranch { name: n } if n == name => Some(r.target),
            RefKind::RemoteBranch { remote, name: n } if format!("{remote}/{n}") == name => {
                Some(r.target)
            }
            _ => None,
        })
    };
    let main = tip("main").ok_or("no main")?;
    let mut vs_main = Vec::new();
    let mut vs_upstream = Vec::new();
    for r in &refs {
        if let RefKind::LocalBranch { .. } = r.kind {
            vs_main.push((r.target, main));
            if let Some(up) = r.upstream.as_deref().and_then(tip) {
                vs_upstream.push((r.target, up));
            }
        }
    }
    Ok((vs_main, vs_upstream))
}

/// `(tip, base)` pairs.
type Pairs = Vec<(Oid, Oid)>;

fn walk_all(be: &dyn GitBackend, repo: &RepoRef, list: &[(Oid, Oid)]) -> Result<f64, String> {
    let t0 = Instant::now();
    for (tip, base) in list {
        be.ahead_behind(repo, *tip, *base)
            .map_err(|e| e.to_string())?;
    }
    Ok(ms(t0))
}

type Rows = Vec<(String, f64, Option<f64>)>;

async fn measure(clone: &Path, reps: usize, which: &str) -> Result<Rows, String> {
    let mut rows: Rows = Vec::new();
    let git2: Arc<dyn GitBackend> = Arc::new(Git2Backend::new());
    let system: Arc<dyn GitBackend> = Arc::new(SystemGitBackend::new());
    let repo = git2
        .discover(clone)
        .map_err(|e| format!("not a repository: {e}"))?
        .repo;
    let (vs_main, vs_upstream) = pairs(git2.as_ref(), &repo)?;
    rows.push((
        "local branches (pairs against main)".into(),
        vs_main.len() as f64,
        None,
    ));
    for graph in [false, true] {
        set_graph(clone, graph)?;
        let file = if graph {
            "commit-graph"
        } else {
            "no commit-graph"
        };
        for (label, be) in [("git2", &git2), ("system", &system)] {
            if which != "both" && which != label {
                continue;
            }
            let mut cold = Vec::new();
            let mut spawns = 0;
            for _ in 0..reps {
                forget();
                let before = gitpoulpi_cli_backend::total_spawn_count();
                cold.push(conflict_check(be.clone(), &repo).await?);
                spawns = gitpoulpi_cli_backend::total_spawn_count() - before;
            }
            // The system backend with and without the file: it reads the history in one
            // `rev-list --parents`, which git's file only speeds up.
            let budget = match label {
                "git2" => graph.then_some(BUDGET_CONFLICT_MS),
                _ => Some(BUDGET_CONFLICT_SYSTEM_MS),
            };
            rows.push((
                format!("{label}, {file}: conflict check, HEAD main, cold"),
                median(&mut cold),
                budget,
            ));
            // Every git process of the last cold sample (the whole request, not only the
            // counts): the number that costs on Windows, where a spawn is 50-70 ms.
            rows.push((
                format!("{label}, {file}: conflict check, git processes (count)"),
                spawns as f64,
                None,
            ));
            gitpoulpi_daemon::conflict_prevention::global().forget();
            let warm = conflict_check(be.clone(), &repo).await?;
            rows.push((
                format!("{label}, {file}: conflict check, commit memo kept"),
                warm,
                None,
            ));
            for (what, list) in [("main", &vs_main), ("upstream", &vs_upstream)] {
                let mut cold = Vec::new();
                for _ in 0..reps {
                    forget();
                    cold.push(walk_all(be.as_ref(), &repo, list)?);
                }
                rows.push((
                    format!("{label}, {file}: every local branch vs {what}, cold"),
                    median(&mut cold),
                    None,
                ));
            }
        }
    }
    Ok(rows)
}

pub fn run(args: &[String]) -> Result<i32, String> {
    let mut fixture = crate::perf::workspace_root().join("target/perf/big-50k");
    let mut reps = 3usize;
    let mut budgets = true;
    let mut which = "both".to_string();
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
            "--backend" => {
                which = it
                    .next()
                    .filter(|v| ["git2", "system", "both"].contains(&v.as_str()))
                    .ok_or("--backend takes git2, system or both")?
                    .clone()
            }
            "--no-budget" => budgets = false,
            other => return Err(format!("unknown option '{other}'\n\n{USAGE}")),
        }
    }
    if cfg!(debug_assertions) {
        eprintln!("note: a debug build is several times slower; measure with --release");
    }
    let out_dir = crate::perf::workspace_root().join("target/perf");
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    std::env::set_var("GITPOULPI_CONFIG_DIR", out_dir.join("cfg-ahead-behind"));
    std::env::set_var("GITPOULPI_GIT_COMMIT_GRAPH_MAINTENANCE", "false");
    std::env::set_var("GITPOULPI_GENERAL_JOURNAL_OUTSIDE", "false");
    let history = gitpoulpi_testkit::BigHistory::default();
    if !history.ready_in(&fixture) {
        eprintln!("building the 50k history in {} ...", fixture.display());
    }
    history.build_in(&fixture).map_err(|e| e.to_string())?;
    let mut clone = fixture.clone().into_os_string();
    clone.push("-ab");
    let clone = PathBuf::from(clone);
    build_clone(&fixture, &clone)?;

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let rows = rt.block_on(measure(&clone, reps, &which))?;

    println!("{:<64} {:>9}", "Ahead/behind, 50k commits (median)", "ms");
    let mut over = Vec::new();
    for (name, value, budget) in &rows {
        let note = match budget {
            Some(b) => {
                if value > b {
                    over.push(format!("{name}: {value:.1} ms > {b:.0} ms"));
                }
                format!("  <= {b:.0} ms")
            }
            None => String::new(),
        };
        println!("{name:<64} {value:>9.1}{note}");
    }
    if over.is_empty() {
        println!("perf --ahead-behind: ok");
        Ok(0)
    } else if !budgets {
        println!(
            "perf --ahead-behind: {} over (ignored, --no-budget)",
            over.len()
        );
        Ok(0)
    } else {
        eprintln!("\nperf --ahead-behind budgets exceeded:");
        for o in &over {
            eprintln!("  {o}");
        }
        Ok(1)
    }
}
