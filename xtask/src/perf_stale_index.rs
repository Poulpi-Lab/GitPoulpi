//! `cargo run --release -p xtask -- perf --stale-index`: what a status costs
//! when every tracked file's stat data differs from the index (a checkout
//! copied with `cp -a`, a restored backup, a `touch`), and what the next
//! status costs (docs/developer/perf-budgets.md, "Stale stat cache").
//!
//! The fixture: `--files` files of `--size` bytes in one commit. For each
//! backend, `--runs` times: every tracked file gets a new modification time
//! (content untouched), then three statuses in a row, each timed, with the
//! bytes this process read (`rchar` of `/proc/self/io`, which counts the
//! `git` children the system backend waited for; Linux only) and the
//! entries still stat-dirty after it (`git diff-files`, which compares stat
//! data only): what the next status has to read again. Report only.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_core::domain::RepoRef;
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::Git2Backend;

pub const USAGE: &str = "\
Usage: cargo run --release -p xtask -- perf --stale-index [options]

  --files <n>      tracked files, default 2000
  --size <bytes>   bytes per file, default 32768
  --runs <n>       restamp + three statuses, per backend (median), default 3
  --rebuild        regenerate the fixture
Fixture under $GITPOULPI_PERF_DIR (default target/perf)/stale-index-<files>x<size>.";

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

fn build(dir: &Path, files: usize, size: usize) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    git(dir, &["init", "-q", "-b", "main", "--object-format=sha1"])?;
    for i in 0..files {
        let sub = dir.join(format!("d{:02}", i % 50));
        std::fs::create_dir_all(&sub).map_err(|e| e.to_string())?;
        // Distinct content per file, so no two blobs are the same object.
        let line = format!("file {i} line\n");
        let body: String = line.repeat(size / line.len() + 1)[..size].to_string();
        std::fs::write(sub.join(format!("f{i}.txt")), body).map_err(|e| e.to_string())?;
    }
    git(dir, &["add", "-A"])?;
    git(
        dir,
        &[
            "-c",
            "user.name=Perf",
            "-c",
            "user.email=perf@example.com",
            "commit",
            "-q",
            "-m",
            "files",
        ],
    )?;
    Ok(())
}

/// A modification time the index does not hold, different each round.
fn restamp(dir: &Path, round: u64) -> Result<(), String> {
    let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000 + round * 60);
    for path in git(dir, &["ls-files", "-z"])?
        .split('\0')
        .filter(|p| !p.is_empty())
    {
        std::fs::OpenOptions::new()
            .write(true)
            .open(dir.join(path))
            .and_then(|f| f.set_modified(when))
            .map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

fn stat_dirty(dir: &Path) -> Result<usize, String> {
    Ok(git(dir, &["diff-files", "--name-only", "-z"])?
        .split('\0')
        .filter(|p| !p.is_empty())
        .count())
}

/// Bytes read by this process and the children it waited for.
fn rchar() -> Option<u64> {
    let io = std::fs::read_to_string("/proc/self/io").ok()?;
    io.lines()
        .find_map(|l| l.strip_prefix("rchar: "))
        .and_then(|v| v.trim().parse().ok())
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
    let files = num("--files", 2_000)?;
    let size = num("--size", 32_768)?;
    let runs = num("--runs", 3)?.max(1);
    if cfg!(debug_assertions) {
        eprintln!("note: a debug build is several times slower; measure with --release");
    }
    let root = std::env::var_os("GITPOULPI_PERF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::perf::workspace_root().join("target/perf"));
    std::env::set_var("GITPOULPI_CONFIG_DIR", root.join("cfg"));
    let dir = root.join(format!("stale-index-{files}x{size}"));
    if args.iter().any(|a| a == "--rebuild") || !dir.join(".git").exists() {
        eprintln!(
            "building {files} files x {size} bytes in {} ...",
            dir.display()
        );
        build(&dir, files, size)?;
    }
    let repo = RepoRef::from_root(&dir);
    let backends: [(&str, Box<dyn GitBackend>); 2] = [
        ("git2", Box::new(Git2Backend::new())),
        ("system", Box::new(SystemGitBackend::new())),
    ];
    println!(
        "{files} files x {size} bytes ({:.0} MB), git {}, median of {runs}",
        (files * size) as f64 / 1e6,
        git(&dir, &["--version"])?.trim()
    );
    println!("| backend | status | ms | MB read | stat-dirty after |");
    println!("|---|---|---|---|---|");
    let median = |mut v: Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    let mut round = 0u64;
    for (name, be) in &backends {
        // [poll][run] -> (ms, MB, dirty)
        let mut samples = vec![Vec::new(); 3];
        for _ in 0..runs {
            round += 1;
            restamp(&dir, round)?;
            if stat_dirty(&dir)? != files {
                return Err("restamp left entries current".into());
            }
            for sample in samples.iter_mut() {
                let before = rchar();
                let t = Instant::now();
                be.status(&repo).map_err(|e| e.to_string())?;
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                let mb = match (before, rchar()) {
                    (Some(a), Some(b)) => (b - a) as f64 / 1e6,
                    _ => f64::NAN,
                };
                sample.push((ms, mb, stat_dirty(&dir)? as f64));
            }
        }
        for (i, sample) in samples.into_iter().enumerate() {
            println!(
                "| {name} | {} | {:.1} | {:.1} | {:.0} |",
                ["first (restamped)", "second", "third"][i],
                median(sample.iter().map(|s| s.0).collect()),
                median(sample.iter().map(|s| s.1).collect()),
                median(sample.iter().map(|s| s.2).collect()),
            );
        }
    }
    Ok(0)
}
