//! Wall times of a few everyday operations, git program vs git in WSL, on a
//! repository of about 5,000 commits. Not a check: `#[ignore]`d, run by hand
//! on a Windows machine with WSL:
//!
//! ```text
//! set GITPOULPI_TEST_WSL=default
//! set GITPOULPI_WSL_BENCH_DIR=D:\tmp\wsl-bench
//! cargo test -p gitpoulpi-cli-backend --release --test wsl_timings -- --ignored --nocapture
//! ```
//!
//! Off Windows it compares the local git with the in-process helper (the
//! cost of the channel alone).

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gitpoulpi_cli_backend::runner::GitRunner;
use gitpoulpi_cli_backend::wsl::WslRunner;
use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_core::domain::{LogOptions, RepoRef};
use gitpoulpi_core::GitBackend;

const COMMITS: usize = 5000;
const ROUNDS: usize = 5;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

/// A repository of `COMMITS` commits on `main` (100 files, one changed per
/// commit), built with one `git fast-import`.
fn build(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "core.autocrlf", "false"]);
    let mut stream = String::new();
    for i in 0..COMMITS {
        let body = format!("line {i}\n");
        let message = format!("commit {i}\n");
        stream.push_str(&format!(
            "commit refs/heads/main\ncommitter Bench <bench@example.com> {} +0000\ndata {}\n{message}",
            1_700_000_000 + i,
            message.len()
        ));
        stream.push_str(&format!(
            "M 100644 inline f{:02}.txt\ndata {}\n{body}\n",
            i % 100,
            body.len()
        ));
    }
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    git(dir, &["reset", "-q", "--hard", "main"]);
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

fn time(backend: &dyn GitBackend, repo: &RepoRef) -> [(String, Duration); 4] {
    let head = backend.resolve(repo, "HEAD").unwrap();
    let back = backend.resolve(repo, "HEAD~50").unwrap();
    let mut status = Vec::new();
    let mut log = Vec::new();
    let mut delete = Vec::new();
    let mut ff = Vec::new();
    for _ in 0..ROUNDS {
        let t = Instant::now();
        backend.status(repo).unwrap();
        status.push(t.elapsed());
        let t = Instant::now();
        backend
            .log(
                repo,
                &LogOptions {
                    limit: Some(5000),
                    all_refs: true,
                    ..Default::default()
                },
            )
            .unwrap();
        log.push(t.elapsed());
        backend.branch_create(repo, "bench-gone", head).unwrap();
        let t = Instant::now();
        backend.branch_delete(repo, "bench-gone").unwrap();
        delete.push(t.elapsed());
        backend.branch_create(repo, "bench-ff", back).unwrap();
        let t = Instant::now();
        backend.fast_forward(repo, "bench-ff", head).unwrap();
        ff.push(t.elapsed());
        backend.branch_delete(repo, "bench-ff").unwrap();
    }
    [
        ("status".into(), median(status)),
        ("log refresh (5000)".into(), median(log)),
        ("branch delete".into(), median(delete)),
        ("fast-forward".into(), median(ff)),
    ]
}

#[test]
#[ignore = "timings, run by hand"]
fn git_program_vs_git_in_wsl() {
    let dir = std::env::var_os("GITPOULPI_WSL_BENCH_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("gitpoulpi-wsl-bench"));
    if !dir.join(".git").exists() {
        build(&dir);
    }
    assert!(dir.join(".git/refs/heads/main").exists() || dir.join(".git/packed-refs").exists());
    let repo = RepoRef::from_root(&dunce(&dir));
    #[cfg(unix)]
    let runner = WslRunner::in_process();
    #[cfg(not(unix))]
    let runner = {
        let distro = std::env::var("GITPOULPI_TEST_WSL").unwrap_or_default();
        WslRunner::new(if distro == "default" { "" } else { &distro })
    };
    runner.ready().expect("git in WSL is usable");
    let wsl = SystemGitBackend::with_runner(Arc::new(runner));
    let local = SystemGitBackend::new();
    // One warm-up each (the WSL side starts wsl.exe and refreshes the index).
    let _ = time(&local, &repo);
    let _ = time(&wsl, &repo);
    let a = time(&local, &repo);
    let b = time(&wsl, &repo);
    let _ = local.status(&repo);
    println!(
        "{:<22} {:>14} {:>14}",
        "operation (median)", "git program", "git in WSL"
    );
    for ((name, l), (_, w)) in a.iter().zip(b.iter()) {
        println!("{name:<22} {:>11.1} ms {:>11.1} ms", ms(*l), ms(*w));
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn dunce(p: &Path) -> std::path::PathBuf {
    std::fs::canonicalize(p)
        .map(|c| {
            let s = c.to_string_lossy().into_owned();
            std::path::PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
        })
        .unwrap_or_else(|_| p.to_path_buf())
}
