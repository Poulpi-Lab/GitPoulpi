//! `cargo run --release -p xtask -- perf --tuning`: what git's commit-graph
//! file, the file system monitor and the untracked cache change on a large
//! repository (docs/developer/perf-budgets.md, "Repository tuning").
//!
//! The fixture (one `git fast-import`): `--commits` commits on `main` (a
//! merge of a one-commit side branch every 100th), a first commit of
//! `--files` files in 200 folders, each later commit editing one of them,
//! and 100 branches. Measured on each backend, by calling it directly (no
//! daemon, so no cache answers a repeat), median of `--runs`:
//!
//! - the Log's first page (`general.initial_commits_in_graph`, 5,000) and a
//!   200-commit page, all refs, and the commit total (`count_commits`),
//!   without a commit-graph file and with one;
//! - `status`, with `core.fsmonitor` / `core.untrackedCache` unset and then
//!   both `true` (warm: the monitor started and the cache filled first);
//! - the commit-graph write itself: the first, and the one after a commit.
//!
//! Report only (machine-dependent, no budget). Release builds only.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_core::domain::{LogOptions, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::Git2Backend;

pub const USAGE: &str = "\
Usage: cargo run --release -p xtask -- perf --tuning [options]

  --commits <n>    history, default 50000
  --files <n>      tracked files, default 20000
  --runs <n>       samples per measurement (median), default 5
  --rebuild        regenerate the fixture
Fixture under $GITPOULPI_PERF_DIR (default target/perf)/tuning-<commits>-<files>.";

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

fn file_of(n: usize, files: usize) -> String {
    let i = n % files;
    format!("d{:03}/f{i}.txt", i % 200)
}

pub(crate) fn build(dir: &Path, commits: usize, files: usize) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    git(dir, &["init", "-q", "-b", "main", "--object-format=sha1"])?;
    let mut s = String::with_capacity(commits * 200 + files * 60);
    let mut mark = 0usize;
    let mut main_tip = 0usize;
    for n in 1..=commits {
        let ts = 1_500_000_000 + n * 60;
        let mut commit = |s: &mut String, branch: &str, from: &[usize], msg: &str, edits: &str| {
            mark += 1;
            s.push_str(&format!(
                "commit refs/heads/{branch}\nmark :{mark}\ncommitter Perf <perf@example.com> {ts} +0000\ndata {}\n{msg}\n",
                msg.len()
            ));
            if let Some(first) = from.first() {
                s.push_str(&format!("from :{first}\n"));
            }
            for other in from.iter().skip(1) {
                s.push_str(&format!("merge :{other}\n"));
            }
            s.push_str(edits);
            mark
        };
        if n == 1 {
            let mut edits = String::new();
            for i in 0..files {
                let body = format!("file {i}\n");
                edits.push_str(&format!(
                    "M 100644 inline {}\ndata {}\n{body}",
                    file_of(i, files),
                    body.len()
                ));
            }
            main_tip = commit(&mut s, "main", &[], "initial tree", &edits);
            continue;
        }
        let body = format!("{n}\n");
        let edit = format!(
            "M 100644 inline {}\ndata {}\n{body}",
            file_of(n, files),
            body.len()
        );
        if n % 100 == 0 {
            let side = commit(&mut s, "side", &[main_tip], &format!("side {n}"), &edit);
            main_tip = commit(
                &mut s,
                "main",
                &[main_tip, side],
                &format!("merge side {n}"),
                "",
            );
        } else {
            main_tip = commit(&mut s, "main", &[main_tip], &format!("change {n}"), &edit);
        }
    }
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(s.as_bytes())
        .map_err(|e| e.to_string())?;
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("git fast-import failed".into());
    }
    git(dir, &["reset", "-q", "--hard", "main"])?;
    git(dir, &["branch", "-q", "-D", "side"])?;
    for i in 0..100 {
        git(
            dir,
            &["branch", &format!("topic/{i}"), &format!("main~{}", i * 7)],
        )?;
    }
    Ok(())
}

fn drop_graph(dir: &Path) {
    let info = dir.join(".git/objects/info");
    let _ = std::fs::remove_file(info.join("commit-graph"));
    let _ = std::fs::remove_dir_all(info.join("commit-graphs"));
}

pub fn run(args: &[String]) -> Result<i32, String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    let num = |flag: &str, default: usize| -> Result<usize, String> {
        value(flag)
            .map(|v| v.parse().map_err(|_| format!("bad {flag} {v}")))
            .transpose()
            .map(|v| v.unwrap_or(default))
    };
    let commits = num("--commits", 50_000)?;
    let files = num("--files", 20_000)?;
    let runs = num("--runs", 5)?.max(1);
    if cfg!(debug_assertions) {
        eprintln!("note: a debug build is several times slower; measure with --release");
    }
    let root = std::env::var_os("GITPOULPI_PERF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::perf::workspace_root().join("target/perf"));
    std::env::set_var("GITPOULPI_CONFIG_DIR", root.join("cfg"));
    let dir = root.join(format!("tuning-{commits}-{files}"));
    if args.iter().any(|a| a == "--rebuild") || !dir.join(".git").exists() {
        eprintln!(
            "building {commits} commits x {files} files in {} ...",
            dir.display()
        );
        let t0 = Instant::now();
        build(&dir, commits, files)?;
        eprintln!("built in {:.1} s", t0.elapsed().as_secs_f64());
    }
    let repo = RepoRef::from_root(&dir);
    let fsmonitor = git(&dir, &["version", "--build-options"])?.contains("fsmonitor--daemon");
    println!(
        "{} commits, {} files, git {}, median of {runs}, ms",
        commits,
        files,
        git(&dir, &["--version"])?.trim()
    );
    println!("| measurement | git2 | system |");
    println!("|---|---|---|");
    let backends: [(&str, Box<dyn GitBackend>); 2] = [
        ("git2", Box::new(Git2Backend::new())),
        ("system", Box::new(SystemGitBackend::new())),
    ];
    let row = |label: &str, v: [f64; 2]| println!("| {label} | {:.1} | {:.1} |", v[0], v[1]);

    // The write first, then the reads with and without the file, the two
    // states taking turns sample by sample (the file renamed away and back),
    // so a machine whose load drifts does not favour either.
    drop_graph(&dir);
    let t = Instant::now();
    let outcome = backends[1]
        .1
        .maintain_commit_graph(&repo)
        .map_err(|e| e.to_string())?;
    let first_write = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("first write: {outcome:?}");
    let graph = dir.join(".git/objects/info/commit-graph");
    let parked = dir.join(".git/objects/info/commit-graph.parked");
    let first = gitpoulpi_config::DEFAULT_INITIAL_COMMITS_IN_GRAPH;
    let log = |limit| LogOptions {
        limit: Some(limit),
        all_refs: true,
        ..Default::default()
    };
    // samples[with][backend][op]
    let mut samples = vec![vec![vec![Vec::new(); 3]; 2]; 2];
    for round in 0..=runs {
        for with in [false, true] {
            if with {
                std::fs::rename(&parked, &graph).map_err(|e| e.to_string())?;
            } else {
                std::fs::rename(&graph, &parked).map_err(|e| e.to_string())?;
            }
            for (b, (_, be)) in backends.iter().enumerate() {
                let time = |f: &mut dyn FnMut()| {
                    let t = Instant::now();
                    f();
                    t.elapsed().as_secs_f64() * 1000.0
                };
                let ms = [
                    time(&mut || {
                        be.log(&repo, &log(first)).unwrap();
                    }),
                    time(&mut || {
                        be.log(&repo, &log(200)).unwrap();
                    }),
                    // The git2 backend counts with system git too; its column
                    // is the in-process libgit2 count (`log.commit_count =
                    // "libgit2"`) instead.
                    time(&mut || {
                        if be.name() == "git2" {
                            gitpoulpi_git2_backend::count_commits_in_process(&repo, &log(0))
                                .unwrap();
                        } else {
                            be.count_commits(&repo, &log(0)).unwrap();
                        }
                    }),
                ];
                // Round 0 warms the disk cache and is not kept.
                if round > 0 {
                    for (op, v) in ms.into_iter().enumerate() {
                        samples[usize::from(with)][b][op].push(v);
                    }
                }
            }
        }
    }
    let median = |v: &Vec<f64>| {
        let mut v = v.clone();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    for (op, name) in [
        format!("log first page ({first})"),
        "log 200".to_string(),
        "commit count (git2: in-process libgit2)".to_string(),
    ]
    .iter()
    .enumerate()
    {
        for with in [0usize, 1] {
            let label = format!(
                "{name}, {}",
                if with == 1 {
                    "commit-graph"
                } else {
                    "no commit-graph"
                }
            );
            row(
                &label,
                [median(&samples[with][0][op]), median(&samples[with][1][op])],
            );
        }
    }

    // Status in three states taking turns round by round: plain, the
    // untracked cache alone, the cache and the monitor. After each switch one
    // unmeasured `git status` starts the monitor / refills the cache.
    let states: &[(&str, bool, bool)] = &[
        ("status, plain", false, false),
        ("status, core.untrackedCache", true, false),
        ("status, core.untrackedCache + core.fsmonitor", true, true),
    ];
    let states = if fsmonitor { states } else { &states[..2] };
    let mut st = vec![vec![Vec::new(); 2]; states.len()];
    for round in 0..=runs {
        for (i, (_, cache, monitor)) in states.iter().enumerate() {
            let set = |key: &str, on: bool| {
                if on {
                    git(&dir, &["config", key, "true"]).map(|_| ())
                } else {
                    let _ = git(&dir, &["config", "--unset", key]);
                    Ok(())
                }
            };
            set("core.untrackedCache", *cache)?;
            set("core.fsmonitor", *monitor)?;
            git(&dir, &["status", "--porcelain"])?;
            for (b, (_, be)) in backends.iter().enumerate() {
                let t = Instant::now();
                be.status(&repo).unwrap();
                if round > 0 {
                    st[i][b].push(t.elapsed().as_secs_f64() * 1000.0);
                }
            }
        }
    }
    for (i, (label, _, _)) in states.iter().enumerate() {
        let median = |v: &Vec<f64>| {
            let mut v = v.clone();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[v.len() / 2]
        };
        row(label, [median(&st[i][0]), median(&st[i][1])]);
    }
    if fsmonitor {
        let _ = git(&dir, &["fsmonitor--daemon", "stop"]);
    }
    let _ = git(&dir, &["config", "--unset", "core.fsmonitor"]);
    let _ = git(&dir, &["config", "--unset", "core.untrackedCache"]);

    // The write: first (above) and after one more commit.
    git(
        &dir,
        &[
            "-c",
            "user.name=p",
            "-c",
            "user.email=p@e",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "one more",
        ],
    )?;
    let t = Instant::now();
    let again = backends[1]
        .1
        .maintain_commit_graph(&repo)
        .map_err(|e| e.to_string())?;
    eprintln!("after one commit: {again:?}");
    let rewrite = t.elapsed().as_secs_f64() * 1000.0;
    git(&dir, &["reset", "-q", "--hard", "HEAD~1"])?;
    println!("| commit-graph write, first (--changed-paths) | {first_write:.0} | (same) |");
    println!("| commit-graph write, after one commit | {rewrite:.0} | (same) |");
    eprintln!(
        "state before the check: {:?}",
        gitpoulpi_cli_backend::tuning::graph_state(&repo)
    );
    let t = Instant::now();
    let fresh = backends[1]
        .1
        .maintain_commit_graph(&repo)
        .map_err(|e| e.to_string())?;
    println!(
        "| freshness check, nothing to write ({fresh:?}) | {:.2} | (same) |",
        t.elapsed().as_secs_f64() * 1000.0
    );
    Ok(0)
}
