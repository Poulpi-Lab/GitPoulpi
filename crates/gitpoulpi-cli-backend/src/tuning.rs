//! Repository tuning: keeping git's commit-graph file current, and the
//! facts the Settings page needs about the file system monitor.
//!
//! **The commit-graph file.** `objects/info/commit-graph` lists every commit
//! reachable when it was written with its parents, commit date and
//! generation number. `git log --topo-order` and `git rev-list --count` then
//! walk without inflating commit objects, and the topological order streams
//! instead of walking the whole history first. libgit2 before 2.0 refused the
//! file git writes (its generation-data chunk); the git2 backend reads it
//! itself for the Log walk (`gitpoulpi-git2-backend` `reads/commit_graph.rs`, the
//! single file or a split chain). GitPoulpi writes the single file and checks
//! only that one.
//!
//! Whether the file is current is decided here without a process: every
//! branch tip (local and remote-tracking, plus a detached `HEAD`) must be in
//! its object-id table. A tag alone moving does not count (its commit is
//! usually reachable from a branch anyway). The write is
//! `git commit-graph write --reachable --changed-paths` at a low priority;
//! git keeps the changed-path filters it already computed, so a rewrite after
//! a few commits costs little. Where there is no file worth keeping, the
//! plain file is written first and the filters follow (see [`maintain`]).

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use gitpoulpi_core::domain::{CommitGraphOutcome, CommitGraphState, RepoRef, RepoTuning};
use gitpoulpi_core::{Error, Result};

/// `<common git dir>/objects/info`, where git keeps the commit-graph.
fn objects_info(root: &Path) -> Option<PathBuf> {
    let git_dir = gitpoulpi_core::paths::git_dir(root)?;
    Some(
        gitpoulpi_core::paths::common_dir(&git_dir)
            .join("objects")
            .join("info"),
    )
}

/// The single-file commit-graph of the repository at `root`.
pub fn graph_file(root: &Path) -> Option<PathBuf> {
    Some(objects_info(root)?.join("commit-graph"))
}

/// The state of the repository's commit-graph file. Reads files only.
pub fn graph_state(repo: &RepoRef) -> CommitGraphState {
    graph_facts(repo).0
}

/// [`graph_state`], and whether the file holds the changed-path filters (the `BIDX` and `BDAT` chunks;
/// `false` for a file that is missing or unreadable).
fn graph_facts(repo: &RepoRef) -> (CommitGraphState, bool) {
    let Some(tips) = branch_tips(&repo.root) else {
        return (CommitGraphState::Unknown, false);
    };
    // An unborn repository has nothing to list: nothing to write either.
    if tips.is_empty() {
        return (CommitGraphState::Fresh, true);
    }
    let Some(file) = graph_file(&repo.root) else {
        return (CommitGraphState::Unknown, false);
    };
    let mut graph = match std::fs::File::open(&file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (CommitGraphState::Missing, false)
        }
        Err(_) => return (CommitGraphState::Unknown, false),
    };
    let Some(index) = GraphIndex::read(&mut graph) else {
        return (CommitGraphState::Unknown, false);
    };
    for tip in &tips {
        match index.contains(&mut graph, tip) {
            Some(true) => {}
            Some(false) => return (CommitGraphState::Stale, index.changed_paths),
            None => return (CommitGraphState::Unknown, index.changed_paths),
        }
    }
    (CommitGraphState::Fresh, index.changed_paths)
}

/// The commit-graph files a `--changed-paths` write already ran over and left without the filters
/// (git writes none when it has nothing to filter, or is told not to by its own settings): asked again
/// only once the file is another one, never in a loop. Keyed by the repository's common directory.
static FILTERS_TRIED: std::sync::Mutex<Vec<(PathBuf, (std::time::SystemTime, u64))>> =
    std::sync::Mutex::new(Vec::new());

/// The modification time and length of the repository's commit-graph file.
fn graph_stamp(root: &Path) -> Option<(std::time::SystemTime, u64)> {
    let meta = std::fs::metadata(graph_file(root)?).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn filters_tried(root: &Path) -> bool {
    let Some(stamp) = graph_stamp(root) else {
        return false;
    };
    FILTERS_TRIED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|(r, s)| r == root && *s == stamp)
}

fn note_filters_tried(root: &Path) {
    let Some(stamp) = graph_stamp(root) else {
        return;
    };
    let mut tried = FILTERS_TRIED.lock().unwrap_or_else(|e| e.into_inner());
    tried.retain(|(r, _)| r != root);
    if tried.len() >= 64 {
        tried.remove(0);
    }
    tried.push((root.to_path_buf(), stamp));
}

/// See `GitBackend::maintain_commit_graph`.
///
/// The file is written in two steps where there is none worth keeping. Its changed-path filters (a
/// diff of every commit, what makes `git log -- <path>` fast) cost ten times what the plain file costs
/// on a large history (a clone of 358,000 commits: 3 s against 30 s), and the plain file is all the
/// Log needs to stream its first page. So a missing file, or one that is behind the branches and has
/// no filters yet, is written plain first and published at once; the filters follow in the same pass
/// as a second write, which replaces the file when it is done. A program closed between the two
/// leaves a current file without filters, which the next pass finds and completes (a file that holds
/// the filters and is behind the branches is rewritten in one step: git reuses the filters it has).
/// Neither step is repeated for a file that is current: [`filters_tried`] keeps a file git left
/// without filters from being written again for ever.
pub fn maintain(repo: &RepoRef) -> Result<CommitGraphOutcome> {
    let (state, filtered) = graph_facts(repo);
    let filters_due = state == CommitGraphState::Fresh && !filtered && !filters_tried(&repo.root);
    if state == CommitGraphState::Fresh && !filters_due {
        return Ok(CommitGraphOutcome::Fresh);
    }
    let info = objects_info(&repo.root)
        .ok_or_else(|| Error::Backend(format!("{} is not a repository", repo.root.display())))?;
    let locked = |p: &Path| p.exists();
    if locked(&info.join("commit-graph.lock"))
        || locked(&info.join("commit-graphs").join("commit-graph-chain.lock"))
    {
        return Ok(CommitGraphOutcome::Busy);
    }
    let plain_first =
        matches!(state, CommitGraphState::Missing | CommitGraphState::Stale) && !filtered;
    if plain_first {
        if let Some(refused) = write_graph(repo, false)? {
            return Ok(refused);
        }
    }
    if let Some(refused) = write_graph(repo, true)? {
        // The plain file stands, whatever stopped the second step.
        return Ok(if plain_first {
            CommitGraphOutcome::Written
        } else {
            refused
        });
    }
    note_filters_tried(&repo.root);
    Ok(CommitGraphOutcome::Written)
}

/// One `git commit-graph write --reachable` (with `--changed-paths` for `filters`) at a low priority.
/// `Some(outcome)` when git declined to write (the setting is off, another writer holds the lock).
fn write_graph(repo: &RepoRef, filters: bool) -> Result<Option<CommitGraphOutcome>> {
    let mut args = vec!["commit-graph", "write", "--reachable"];
    if filters {
        args.push("--changed-paths");
    }
    let mut cmd = crate::process::git(&repo.root, &args);
    // Under a runner (git in WSL) it runs at the distribution's priority.
    if let crate::exec::GitCommand::Local(local) = &mut cmd {
        low_priority(local);
    }
    let output = cmd
        .output()
        .map_err(|e| Error::Backend(format!("could not start git commit-graph write: {e}")))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    // git warns (exit 0) and writes nothing when `core.commitGraph` is off;
    // the key's name is not translated, the rest of the message may be.
    if stderr.contains("core.commitGraph") {
        return Ok(Some(CommitGraphOutcome::Disabled));
    }
    if !output.status.success() {
        // Another writer took the lock between the check and the write.
        if stderr.contains(".lock") {
            return Ok(Some(CommitGraphOutcome::Busy));
        }
        return Err(Error::Backend(format!(
            "git commit-graph write failed: {}",
            stderr.trim()
        )));
    }
    Ok(None)
}

/// Below normal priority: the write is background upkeep and must not slow
/// what the user is doing. git's own children inherit it.
fn low_priority(cmd: &mut std::process::Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `nice` is async-signal-safe; it only lowers this child.
        unsafe {
            cmd.pre_exec(|| {
                libc::nice(10);
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW);
    }
}

/// See `GitBackend::repo_tuning`.
pub fn tuning(repo: &RepoRef) -> Result<RepoTuning> {
    Ok(RepoTuning {
        fsmonitor_builtin: builtin_fsmonitor(&repo.root),
        index_entries: index_entries(&repo.root),
        commit_graph: graph_state(repo),
    })
}

/// Whether the git GitPoulpi runs has the built-in file system monitor
/// (`feature: fsmonitor--daemon` in `git version --build-options`: git 2.36
/// or later on Windows and macOS, and Linux builds that include it). Asked
/// once per process and kind of git (the git program, or git in WSL under
/// its runner).
pub fn builtin_fsmonitor(cwd: &Path) -> bool {
    static SUPPORTED: OnceLock<std::sync::Mutex<std::collections::HashMap<&'static str, bool>>> =
        OnceLock::new();
    let kind = crate::runner::current().map_or("", |r| r.kind());
    let cache = SUPPORTED.get_or_init(Default::default);
    if let Some(known) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(kind) {
        return *known;
    }
    let supported = crate::process::git(cwd, &["version", "--build-options"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .is_some_and(|o| has_fsmonitor_feature(&String::from_utf8_lossy(&o.stdout)));
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(kind, supported);
    supported
}

fn has_fsmonitor_feature(build_options: &str) -> bool {
    build_options
        .lines()
        .any(|l| l.trim() == "feature: fsmonitor--daemon")
}

/// Stops git's file system monitor daemon of the checkout at `worktree`, if
/// one runs, before the folder is deleted. git 2.56 on Windows no longer
/// holds the folder (removal works without this), but the daemon stays
/// behind, watching a folder that is gone; older versions held it.
/// Best effort: a daemon that is not running (exit 128) or a git without the
/// monitor is not an error.
pub(crate) fn stop_fsmonitor(worktree: &Path) {
    if !worktree.is_dir() || !builtin_fsmonitor(worktree) {
        return;
    }
    let _ = crate::process::git(worktree, &["fsmonitor--daemon", "stop"]).output();
}

/// How many entries the index of the checkout at `root` holds, from its
/// 12-byte header (`DIRC`, version, count). `None` without an index.
pub fn index_entries(root: &Path) -> Option<u64> {
    if std::env::var_os("GIT_INDEX_FILE").is_some() {
        return None;
    }
    let mut head = [0u8; 12];
    std::fs::File::open(gitpoulpi_core::paths::git_dir(root)?.join("index"))
        .ok()?
        .read_exact(&mut head)
        .ok()?;
    if &head[..4] != b"DIRC" {
        return None;
    }
    Some(u64::from(u32::from_be_bytes([
        head[8], head[9], head[10], head[11],
    ])))
}

// -- Branch tips, read from the ref files --------------------------------------

/// The object ids (raw bytes) of every local and remote-tracking branch,
/// plus `HEAD` when it is detached. `None` when the refs cannot be read
/// here (reftable, no git directory).
fn branch_tips(root: &Path) -> Option<Vec<Vec<u8>>> {
    if gitpoulpi_core::paths::uses_reftable(root) {
        return None;
    }
    let git_dir = gitpoulpi_core::paths::git_dir(root)?;
    let common = gitpoulpi_core::paths::common_dir(&git_dir);
    // By name: a loose ref overrides the packed one of the same name, whose
    // value may be an old commit nothing reaches any more (never in the
    // graph, so counting it would keep the file "stale" for ever).
    let mut by_name: std::collections::BTreeMap<String, Vec<u8>> = Default::default();
    if let Ok(packed) = std::fs::read_to_string(common.join("packed-refs")) {
        for line in packed.lines() {
            if line.starts_with('#') || line.starts_with('^') {
                continue;
            }
            if let Some((hex, name)) = line.split_once(' ') {
                if is_branch(name) {
                    if let Some(oid) = unhex(hex) {
                        by_name.insert(name.to_string(), oid);
                    }
                }
            }
        }
    }
    for dir in ["heads", "remotes"] {
        walk_loose(&common, &format!("refs/{dir}"), &mut by_name);
    }
    let mut tips: Vec<Vec<u8>> = by_name.into_values().collect();
    if let Ok(head) = std::fs::read_to_string(git_dir.join("HEAD")) {
        tips.extend(unhex(head.trim()));
    }
    tips.sort();
    tips.dedup();
    Some(tips)
}

fn is_branch(name: &str) -> bool {
    (name.starts_with("refs/heads/") || name.starts_with("refs/remotes/"))
        && !name.ends_with("/HEAD")
}

/// The loose refs under `<common git dir>/<rel>`, by full name.
fn walk_loose(common: &Path, rel: &str, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
    let Ok(entries) = std::fs::read_dir(common.join(rel)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = format!("{rel}/{}", entry.file_name().to_string_lossy());
        let path = entry.path();
        if path.is_dir() {
            walk_loose(common, &name, out);
        } else if is_branch(&name) {
            // A symbolic ref (`ref: refs/remotes/origin/main`) names a branch
            // that is listed on its own.
            if let Some(oid) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|t| unhex(t.trim()))
            {
                out.insert(name, oid);
            }
        }
    }
}

/// A 40- (SHA-1) or 64-character (SHA-256) hex object id as bytes.
fn unhex(hex: &str) -> Option<Vec<u8>> {
    if !(hex.len() == 40 || hex.len() == 64) || !hex.is_ascii() {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

// -- The commit-graph's object-id table -------------------------------------------

/// What [`GraphIndex::contains`] needs of a commit-graph file
/// (<https://git-scm.com/docs/gitformat-commit-graph>): the fanout table and
/// where the sorted object ids start. Only the fanout bucket of the wanted
/// id's first byte is read per lookup, never the whole table.
struct GraphIndex {
    hash_len: usize,
    fanout: [u32; 256],
    oid_lookup: u64,
    /// The file holds the changed-path filters (`BIDX` and `BDAT`).
    changed_paths: bool,
}

const SIGNATURE: &[u8; 4] = b"CGPH";
const CHUNK_OID_FANOUT: u32 = 0x4f49_4446; // "OIDF"
const CHUNK_OID_LOOKUP: u32 = 0x4f49_444c; // "OIDL"
const CHUNK_BLOOM_INDEXES: u32 = 0x4249_4458; // "BIDX"
const CHUNK_BLOOM_DATA: u32 = 0x4244_4154; // "BDAT"

impl GraphIndex {
    fn read(file: &mut std::fs::File) -> Option<Self> {
        let mut head = [0u8; 8];
        file.read_exact(&mut head).ok()?;
        if &head[..4] != SIGNATURE || head[4] != 1 {
            return None;
        }
        let hash_len = match head[5] {
            1 => 20,
            2 => 32,
            _ => return None,
        };
        let chunks = usize::from(head[6]);
        let mut table = vec![0u8; (chunks + 1) * 12];
        file.read_exact(&mut table).ok()?;
        let mut fanout_at = None;
        let mut lookup_at = None;
        let (mut bloom_indexes, mut bloom_data) = (false, false);
        for entry in table.as_chunks::<12>().0.iter().take(chunks) {
            let id = u32::from_be_bytes(entry[..4].try_into().ok()?);
            let offset = u64::from_be_bytes(entry[4..].try_into().ok()?);
            match id {
                CHUNK_OID_FANOUT => fanout_at = Some(offset),
                CHUNK_OID_LOOKUP => lookup_at = Some(offset),
                CHUNK_BLOOM_INDEXES => bloom_indexes = true,
                CHUNK_BLOOM_DATA => bloom_data = true,
                _ => {}
            }
        }
        file.seek(SeekFrom::Start(fanout_at?)).ok()?;
        let mut raw = [0u8; 1024];
        file.read_exact(&mut raw).ok()?;
        let mut fanout = [0u32; 256];
        for (i, slot) in fanout.iter_mut().enumerate() {
            *slot = u32::from_be_bytes(raw[i * 4..i * 4 + 4].try_into().ok()?);
        }
        Some(Self {
            hash_len,
            fanout,
            oid_lookup: lookup_at?,
            changed_paths: bloom_indexes && bloom_data,
        })
    }

    /// Whether `oid` is in the table; `None` when it cannot be read (or the
    /// id is of the other hash).
    fn contains(&self, file: &mut std::fs::File, oid: &[u8]) -> Option<bool> {
        if oid.len() != self.hash_len {
            return None;
        }
        let first = usize::from(oid[0]);
        let lo = if first == 0 {
            0
        } else {
            self.fanout[first - 1]
        } as usize;
        let hi = self.fanout[first] as usize;
        if hi < lo {
            return None;
        }
        if hi == lo {
            return Some(false);
        }
        let mut bucket = vec![0u8; (hi - lo) * self.hash_len];
        file.seek(SeekFrom::Start(
            self.oid_lookup + (lo * self.hash_len) as u64,
        ))
        .ok()?;
        file.read_exact(&mut bucket).ok()?;
        Some(
            bucket
                .chunks_exact(self.hash_len)
                .collect::<Vec<_>>()
                .binary_search(&oid)
                .is_ok(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fsmonitor_feature_line_is_recognised() {
        let with =
            "git version 2.56.0\ncpu: x86_64\nfeature: fsmonitor--daemon\ngettext: enabled\n";
        assert!(has_fsmonitor_feature(with));
        assert!(!has_fsmonitor_feature("git version 2.30.0\ncpu: x86_64\n"));
    }

    use crate::process::recording_spawns;
    use gitpoulpi_testkit::TestRepoBuilder;

    /// The `commit-graph write` commands a call made, as their arguments.
    fn writes(calls: &[crate::process::RecordedSpawn]) -> Vec<String> {
        calls
            .iter()
            .map(|c| c.args.clone())
            .filter(|a| a.starts_with("commit-graph write"))
            .collect()
    }

    fn has_filters(repo: &gitpoulpi_testkit::FixtureRepo) -> bool {
        let mut file = std::fs::File::open(repo.root().join(".git/objects/info/commit-graph"))
            .expect("a commit-graph file");
        GraphIndex::read(&mut file).expect("readable").changed_paths
    }

    /// A missing file is written plain first and then with the filters, in this order, in one pass.
    #[test]
    fn a_missing_file_is_written_plain_then_with_its_filters() {
        let repo = TestRepoBuilder::new().commit("c1").commit("c2").build();
        let (outcome, calls) = recording_spawns(|| maintain(&repo.repo_ref()).unwrap());
        assert_eq!(outcome, CommitGraphOutcome::Written);
        assert_eq!(
            writes(&calls),
            [
                "commit-graph write --reachable",
                "commit-graph write --reachable --changed-paths"
            ]
        );
        assert!(has_filters(&repo));
        // Current and complete: nothing more, not even a process.
        let (outcome, calls) = recording_spawns(|| maintain(&repo.repo_ref()).unwrap());
        assert_eq!(outcome, CommitGraphOutcome::Fresh);
        assert!(writes(&calls).is_empty());
    }

    /// What a program closed between the two steps leaves: a current file with no filters. It is current
    /// for the Log (nothing to write for the tips) and the next pass completes it, once.
    #[test]
    fn a_current_file_without_filters_gets_them_in_one_write() {
        let repo = TestRepoBuilder::new().commit("c1").commit("c2").build();
        repo.git(&["commit-graph", "write", "--reachable"]);
        let r = repo.repo_ref();
        assert_eq!(graph_state(&r), CommitGraphState::Fresh, "usable as it is");
        assert!(!has_filters(&repo));
        let (outcome, calls) = recording_spawns(|| maintain(&r).unwrap());
        assert_eq!(outcome, CommitGraphOutcome::Written);
        assert_eq!(
            writes(&calls),
            ["commit-graph write --reachable --changed-paths"]
        );
        assert!(has_filters(&repo));
        assert_eq!(maintain(&r).unwrap(), CommitGraphOutcome::Fresh);
    }

    /// A file that holds the filters and is behind the branches is rewritten in one step (git reuses the
    /// filters it has): the plain-first step is for a file that has none.
    #[test]
    fn a_stale_file_with_filters_is_rewritten_in_one_step() {
        let repo = TestRepoBuilder::new().commit("c1").commit("c2").build();
        let r = repo.repo_ref();
        maintain(&r).unwrap();
        repo.git(&["commit", "-q", "--allow-empty", "-m", "c3"]);
        assert_eq!(graph_state(&r), CommitGraphState::Stale);
        let (outcome, calls) = recording_spawns(|| maintain(&r).unwrap());
        assert_eq!(outcome, CommitGraphOutcome::Written);
        assert_eq!(
            writes(&calls),
            ["commit-graph write --reachable --changed-paths"]
        );
        assert_eq!(graph_state(&r), CommitGraphState::Fresh);
        assert!(has_filters(&repo));
    }

    /// A file a `--changed-paths` write left without filters is not written for ever: asked again only
    /// once it is another file. Falsified by dropping the `filters_tried` test in `maintain`.
    #[test]
    fn a_file_left_without_filters_is_not_written_again() {
        let repo = TestRepoBuilder::new().commit("c1").commit("c2").build();
        repo.git(&["commit-graph", "write", "--reachable"]);
        let r = repo.repo_ref();
        note_filters_tried(&r.root);
        let (outcome, calls) = recording_spawns(|| maintain(&r).unwrap());
        assert_eq!(outcome, CommitGraphOutcome::Fresh);
        assert!(writes(&calls).is_empty());
        // A different file (a later write) is asked again.
        std::thread::sleep(std::time::Duration::from_millis(20));
        repo.git(&["commit", "-q", "--allow-empty", "-m", "c3"]);
        repo.git(&["commit-graph", "write", "--reachable"]);
        assert_eq!(maintain(&r).unwrap(), CommitGraphOutcome::Written);
    }

    #[test]
    fn only_branches_count_as_tips() {
        assert!(is_branch("refs/heads/main"));
        assert!(is_branch("refs/remotes/origin/main"));
        assert!(!is_branch("refs/remotes/origin/HEAD"));
        assert!(!is_branch("refs/tags/v1"));
        assert!(!is_branch("refs/gitpoulpi/remote-tags/x"));
        assert_eq!(unhex("ref: refs/heads/main"), None);
        assert_eq!(unhex(&"ab".repeat(20)).map(|v| v.len()), Some(20));
    }
}
