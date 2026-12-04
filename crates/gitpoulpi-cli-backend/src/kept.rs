//! A `git cat-file --batch-command` kept running per repository, for the
//! object reads the system backend would otherwise start a process for each
//! time (a file's content at a commit, peeling ref targets, a blob by id).
//!
//! Started on first use, reused, stopped after [`IDLE`] without a request,
//! by [`stop`] (before every mutation and transfer: a kept reader holds pack
//! files open, and on Windows a pack held open cannot be deleted by a
//! repack), by [`hold`] for as long as the guard lives, and by [`stop_all`]
//! (daemon shutdown). A process that fails is dropped and started again once;
//! a second failure falls back to the one-off process the caller would have
//! started anyway.
//!
//! Only **immutable** object names go through it: a full object id, or
//! `<id>:<path>`, `<id>^{}`, `<id>^{commit}`. A long-lived git reads the index
//! once and keeps it, so `:<path>` (the index) would go stale after a stage;
//! a ref name could too. Objects added later (a fetch) are found: git looks
//! for new packs when an object is missing.
//!
//! The process runs in the repository's common git directory, never in a
//! working tree: on Windows a process's current directory cannot be deleted,
//! and a linked worktree must stay removable.
//!
//! It is started like any other git command, so under a runner
//! (`crate::runner`, git in WSL) it runs there: the names it is asked about
//! are object ids and paths inside the repository, the same for both sides.
//! A process started for one runner (or for none) is replaced when a request
//! comes under another. `git check-attr --stdin` and
//! `git check-ignore --stdin` are not kept: both cache the `.gitattributes`
//! / `.gitignore` files they read, which an edit in the working tree makes
//! stale.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::exec::{GitChild, Pipe};
use std::time::{Duration, Instant};

/// How long a kept process waits for its next request before it is stopped.
pub const IDLE: Duration = Duration::from_secs(10);

/// The first git with `cat-file --batch-command` (2.36).
const BATCH_COMMAND: (u32, u32) = (2, 36);

/// What a recorded call of a kept process is called (`log.git_timings`).
pub const KEPT_KIND: &str = "system git, kept running";

/// [`KEPT_KIND`] for a kept process git in WSL runs.
pub const KEPT_WSL_KIND: &str = "wsl, kept running";

/// Which runner a process belongs to: `None` for this machine, else the
/// runner's identity (one per WSL distribution) and its kind.
type RunnerId = Option<(usize, &'static str)>;

fn current_runner() -> RunnerId {
    crate::runner::current().map(|r| (Arc::as_ptr(&r) as *const () as usize, r.kind()))
}

struct Proc {
    child: GitChild,
    stdin: Box<dyn Write + Send>,
    stdout: BufReader<Box<dyn Read + Send>>,
    last: Instant,
    runner: RunnerId,
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
struct Slot {
    proc: Option<Proc>,
    /// Holds in force ([`hold`]): no process while one is.
    holds: usize,
}

type Pool = Mutex<HashMap<PathBuf, Arc<Mutex<Slot>>>>;

static POOL: OnceLock<Pool> = OnceLock::new();

fn pool() -> &'static Pool {
    POOL.get_or_init(|| {
        start_reaper();
        Mutex::new(HashMap::new())
    })
}

static WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turns kept readers on for this process. The daemon does, at start: it is
/// the one owner that stops them again (mutations, shutdown). A backend used
/// on its own (the CLI's direct paths, the contract tests) keeps starting
/// one process per read.
pub fn enable() {
    WANTED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether kept readers are used: turned on ([`enable`]), a git new enough,
/// and not turned off with `GITPOULPI_KEPT_GIT=0`.
pub fn enabled() -> bool {
    static ABLE: OnceLock<bool> = OnceLock::new();
    WANTED.load(std::sync::atomic::Ordering::Relaxed)
        && *ABLE.get_or_init(|| {
            std::env::var("GITPOULPI_KEPT_GIT").map_or(true, |v| v != "0")
                && crate::process::git_at_least(BATCH_COMMAND.0, BATCH_COMMAND.1)
        })
}

/// The directory a repository's kept process is keyed by and runs in: the
/// common git dir (shared by its linked worktrees; objects are shared).
fn key_of(repo_root: &Path) -> Option<PathBuf> {
    let git_dir = gitpoulpi_core::paths::git_dir(repo_root)?;
    Some(gitpoulpi_core::paths::common_dir(&git_dir))
}

fn slot(key: &Path) -> Arc<Mutex<Slot>> {
    let mut map = pool().lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(map.entry(key.to_path_buf()).or_default())
}

/// Stops the kept process of `repo_root`, if there is one.
pub fn stop(repo_root: &Path) {
    let Some(key) = key_of(repo_root) else {
        return;
    };
    let found = pool()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .cloned();
    if let Some(slot) = found {
        slot.lock().unwrap_or_else(|e| e.into_inner()).proc = None;
    }
}

/// Stops every kept process (daemon shutdown).
pub fn stop_all() {
    let Some(pool) = POOL.get() else {
        return;
    };
    let slots: Vec<_> = pool
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .values()
        .cloned()
        .collect();
    for slot in slots {
        slot.lock().unwrap_or_else(|e| e.into_inner()).proc = None;
    }
}

/// While the guard lives, `repo_root` has no kept process: it is stopped
/// now, and requests meanwhile start one-off processes. Taken around every
/// mutation and transfer (they may repack, remove a worktree...).
pub struct Hold(Option<Arc<Mutex<Slot>>>);

pub fn hold(repo_root: &Path) -> Hold {
    let Some(key) = key_of(repo_root) else {
        return Hold(None);
    };
    let slot = slot(&key);
    {
        let mut s = slot.lock().unwrap_or_else(|e| e.into_inner());
        s.holds += 1;
        s.proc = None;
    }
    Hold(Some(slot))
}

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(slot) = &self.0 {
            let mut s = slot.lock().unwrap_or_else(|e| e.into_inner());
            s.holds = s.holds.saturating_sub(1);
        }
    }
}

/// Whether a kept process is running for `repo_root` (tests, Windows check).
pub fn running(repo_root: &Path) -> bool {
    let Some(key) = key_of(repo_root) else {
        return false;
    };
    pool()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .is_some_and(|s| s.lock().unwrap_or_else(|e| e.into_inner()).proc.is_some())
}

/// One object as `info` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub id: String,
    pub kind: String,
    pub size: u64,
}

/// One answer of a kept process: `None` for a missing (or ambiguous) object.
#[derive(Debug)]
pub enum Answer {
    Info(Option<Info>),
    Contents(Option<(Info, Vec<u8>)>),
}

/// Asks `info` about each name, in one kept process. `None` when no kept
/// process can answer (the caller starts its own); `Some(None)` per name
/// git does not have.
pub fn info(repo_root: &Path, names: &[String]) -> Option<Vec<Option<Info>>> {
    let answers = ask(repo_root, names, false)?;
    Some(
        answers
            .into_iter()
            .map(|a| match a {
                Answer::Info(i) => i,
                Answer::Contents(c) => c.map(|(i, _)| i),
            })
            .collect(),
    )
}

/// The contents of one object (`None` per object git does not have).
pub fn contents(repo_root: &Path, name: &str) -> Option<Option<(Info, Vec<u8>)>> {
    let mut answers = ask(repo_root, &[name.to_string()], true)?;
    match answers.pop()? {
        Answer::Contents(c) => Some(c),
        Answer::Info(_) => None,
    }
}

fn immutable(name: &str) -> bool {
    let id_len = name.bytes().take_while(u8::is_ascii_hexdigit).count();
    if id_len != 40 && id_len != 64 {
        return false;
    }
    let rest = &name[id_len..];
    rest.is_empty()
        || rest == "^{}"
        || rest == "^{commit}"
        || rest == "^{tree}"
        || (rest.starts_with(':') && !rest.contains('\n'))
}

fn ask(repo_root: &Path, names: &[String], with_contents: bool) -> Option<Vec<Answer>> {
    if !enabled() || names.iter().any(|n| !immutable(n)) {
        return None;
    }
    let key = key_of(repo_root)?;
    let slot = slot(&key);
    let mut s = slot.lock().unwrap_or_else(|e| e.into_inner());
    if s.holds > 0 {
        return None;
    }
    let runner = current_runner();
    if s.proc.as_ref().is_some_and(|p| p.runner != runner) {
        s.proc = None;
    }
    for attempt in 0..2 {
        if s.proc.is_none() {
            s.proc = Some(start(&key, runner)?);
        }
        let began = Instant::now();
        let proc = s.proc.as_mut()?;
        match exchange(proc, names, with_contents) {
            Ok(answers) => {
                proc.last = Instant::now();
                record(names, with_contents, began.elapsed(), runner);
                return Some(answers);
            }
            Err(_) => {
                // Broken pipe, a dead process, a garbled answer: start a
                // fresh one once, then let the caller start its own.
                s.proc = None;
                if attempt == 1 {
                    return None;
                }
            }
        }
    }
    None
}

fn start(key: &Path, runner: RunnerId) -> Option<Proc> {
    let mut child = crate::process::git(key, &["cat-file", "--batch-command"])
        .stdin(Pipe::Piped)
        .stdout(Pipe::Piped)
        .stderr(Pipe::Null)
        .spawn()
        .ok()?;
    let stdin = child.stdin.take()?;
    let stdout = BufReader::new(child.stdout.take()?);
    Some(Proc {
        child,
        stdin,
        stdout,
        last: Instant::now(),
        runner,
    })
}

fn exchange(
    proc: &mut Proc,
    names: &[String],
    with_contents: bool,
) -> std::io::Result<Vec<Answer>> {
    let verb = if with_contents { "contents" } else { "info" };
    let mut script = String::new();
    for name in names {
        script.push_str(verb);
        script.push(' ');
        script.push_str(name);
        script.push('\n');
    }
    proc.stdin.write_all(script.as_bytes())?;
    proc.stdin.flush()?;
    let bad = |what: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, what.to_string());
    let mut out = Vec::with_capacity(names.len());
    for _ in names {
        let mut header = String::new();
        if proc.stdout.read_line(&mut header)? == 0 {
            return Err(bad("the kept git ended"));
        }
        let header = header.trim_end_matches('\n');
        let words: Vec<&str> = header.split(' ').collect();
        let info = match words.as_slice() {
            [id, kind, size] if size.parse::<u64>().is_ok() => Some(Info {
                id: (*id).to_string(),
                kind: (*kind).to_string(),
                size: size.parse().unwrap_or(0),
            }),
            [.., "missing"] | [.., "ambiguous"] => None,
            _ => return Err(bad("an answer the kept git should not give")),
        };
        if !with_contents {
            out.push(Answer::Info(info));
            continue;
        }
        match info {
            Some(info) => {
                let mut body = vec![0u8; info.size as usize];
                proc.stdout.read_exact(&mut body)?;
                let mut newline = [0u8; 1];
                proc.stdout.read_exact(&mut newline)?;
                out.push(Answer::Contents(Some((info, body))));
            }
            None => out.push(Answer::Contents(None)),
        }
    }
    Ok(out)
}

/// Puts a kept-process call in the recording `log.git_timings` reads.
fn record(names: &[String], with_contents: bool, took: Duration, runner: RunnerId) {
    let verb = if with_contents { "contents" } else { "info" };
    let line = match names {
        [one] => format!("cat-file --batch-command: {verb} {one}"),
        many => format!("cat-file --batch-command: {verb} x{}", many.len()),
    };
    let kind = match runner {
        Some((_, "wsl")) => KEPT_WSL_KIND,
        _ => KEPT_KIND,
    };
    crate::process::record_kept(line, took, kind);
}

fn start_reaper() {
    let _ = std::thread::Builder::new()
        .name("gitpoulpi-kept-git".into())
        .spawn(|| loop {
            std::thread::sleep(Duration::from_secs(1));
            let slots: Vec<_> = pool()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .values()
                .cloned()
                .collect();
            for slot in slots {
                // Never wait on a slot in use: it is not idle.
                if let Ok(mut s) = slot.try_lock() {
                    if s.proc.as_ref().is_some_and(|p| p.last.elapsed() >= IDLE) {
                        s.proc = None;
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    use gitpoulpi_core::domain::{BlobSource, Oid, RepoRef};
    use gitpoulpi_testkit::FixtureRepoBuilder;

    /// The pool is process-wide and `stop_all` stops every slot: the tests
    /// that start kept processes run one at a time.
    fn serial() -> std::sync::MutexGuard<'static, ()> {
        static SERIAL: Mutex<()> = Mutex::new(());
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn fixture() -> (gitpoulpi_testkit::FixtureRepo, RepoRef, Oid) {
        let fixture = FixtureRepoBuilder::new()
            .unwrap()
            .commit_file("a.txt", "alpha\n", "first")
            .unwrap()
            .build();
        let repo = fixture.repo_ref();
        let head = Oid::from_hex(fixture.git(&["rev-parse", "HEAD"]).trim()).unwrap();
        (fixture, repo, head)
    }

    /// Kept readers answer what the one-off processes answer, start one
    /// process for many requests, and are gone after `stop` and under
    /// `hold`. Falsified: with `enabled()` forced off, the spawn count of the
    /// second read is 2 (the one-off `cat-file -s` and `cat-file blob`).
    #[test]
    fn one_kept_process_answers_many_reads_and_stops_on_demand() {
        let _serial = serial();
        if !crate::process::git_at_least(BATCH_COMMAND.0, BATCH_COMMAND.1) {
            return; // an old git: the one-off path, covered everywhere else
        }
        let (fixture, repo, head) = fixture();
        let path = std::path::Path::new("a.txt");
        let source = BlobSource::Commit(head);
        // One-off first (never enabled in this process yet: the daemon
        // enables it), then kept: the same answer.
        let one_off = crate::content::read_blob(&repo, path, &source).unwrap();
        enable();
        let kept_first = crate::content::read_blob(&repo, path, &source).unwrap();
        assert_eq!(format!("{one_off:?}"), format!("{kept_first:?}"));
        assert!(running(&repo.root));
        let before = crate::process::total_spawn_count();
        for _ in 0..5 {
            crate::content::read_blob(&repo, path, &source).unwrap();
        }
        let peeled = crate::refs::peel_commits(&repo.root, &[head]).unwrap();
        assert_eq!(peeled.get(&head), Some(&head));
        // Other tests of this binary may spawn meanwhile; this thread's
        // reads must not have: well under the 12 a one-off path costs.
        let spawned = crate::process::total_spawn_count() - before;
        assert!(spawned < 6, "the kept reader started {spawned} processes");
        // A missing path at a commit is an error either way.
        assert!(crate::content::read_blob(&repo, std::path::Path::new("nope"), &source).is_err());
        // Stopped on demand, and none while a hold lives.
        stop(&repo.root);
        assert!(!running(&repo.root));
        {
            let _hold = hold(&repo.root);
            crate::content::read_blob(&repo, path, &source).unwrap();
            assert!(!running(&repo.root), "a hold keeps it stopped");
        }
        crate::content::read_blob(&repo, path, &source).unwrap();
        assert!(running(&repo.root), "started again after the hold");
        stop_all();
        assert!(!running(&repo.root));
        drop(fixture);
    }

    /// A kept process that died is replaced on the next request.
    #[test]
    fn a_dead_kept_process_is_started_again() {
        let _serial = serial();
        if !crate::process::git_at_least(BATCH_COMMAND.0, BATCH_COMMAND.1) {
            return;
        }
        let (_fixture, repo, head) = fixture();
        enable();
        let name = head.to_hex();
        assert!(info(&repo.root, std::slice::from_ref(&name)).is_some());
        // Kill it behind the pool's back.
        let key = key_of(&repo.root).unwrap();
        {
            let slot = slot(&key);
            let mut s = slot.lock().unwrap();
            let proc = s.proc.as_mut().unwrap();
            proc.child.kill().unwrap();
            let _ = proc.child.wait();
        }
        let again = info(&repo.root, &[name]).expect("a fresh process answered");
        assert_eq!(again[0].as_ref().unwrap().kind, "commit");
        stop(&repo.root);
    }

    /// Under a runner (git in WSL; here its helper served in process) the
    /// kept reader is started through it, answers the same, and replaces
    /// the one started without it. Falsified: with `current_runner()`
    /// returning `None`, the local process answers and no call is `wsl`.
    #[cfg(unix)]
    #[test]
    fn a_kept_reader_runs_through_the_current_runner() {
        let _serial = serial();
        if !crate::process::git_at_least(BATCH_COMMAND.0, BATCH_COMMAND.1) {
            return;
        }
        let (_fixture, repo, head) = fixture();
        let path = std::path::Path::new("a.txt");
        let source = BlobSource::Commit(head);
        enable();
        let local = crate::content::read_blob(&repo, path, &source).unwrap();
        let runner: Arc<dyn crate::runner::GitRunner> =
            Arc::new(crate::wsl::WslRunner::in_process());
        let _scope = crate::runner::enter(Some(runner));
        let (through, calls) = crate::process::recording_spawns(|| {
            crate::content::read_blob(&repo, path, &source).unwrap()
        });
        assert_eq!(format!("{local:?}"), format!("{through:?}"));
        assert!(
            calls.iter().any(|c| c.kind == KEPT_WSL_KIND),
            "the kept reader under the runner: {calls:?}"
        );
        assert!(running(&repo.root));
        stop(&repo.root);
    }

    #[test]
    fn only_immutable_names_are_kept() {
        let id = "0123456789abcdef0123456789abcdef01234567";
        assert!(immutable(id));
        assert!(immutable(&format!("{id}:src/main.rs")));
        assert!(immutable(&format!("{id}^{{}}")));
        assert!(immutable(&format!("{id}^{{commit}}")));
        assert!(!immutable(":src/main.rs"), "the index goes stale");
        assert!(!immutable("HEAD:src/main.rs"));
        assert!(!immutable("refs/heads/main"));
        assert!(!immutable(&id[..12]));
    }
}
