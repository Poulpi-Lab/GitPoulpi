//! The Log walk answered from git's commit-graph file (`reads/graph_walk.rs`) gives libgit2's own
//! order, commit for commit, on histories built to stress it: many equal commit dates (libgit2's heap
//! is not stable, so ties are where a copy would drift), dates older than their parents, octopus
//! merges, several roots, tags of tags, trees and blobs, a symbolic remote HEAD, a detached HEAD, and
//! commits newer than the file. A binary of its own: the switch and the counters are process-wide.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use gitpoulpi_core::domain::{LogOptions, Oid, RefFilter, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::{
    commit_graph_walks, forget_kept_log_walks, set_commit_graph_walk, Git2Backend,
};
use gitpoulpi_testkit::isolate_process_env;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The switch is process-wide: one test at a time.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

/// `commits` commits over a few branches, written with `git fast-import`. Dates come from a handful
/// of values per stretch of history, so ties are everywhere and a child is often older than its
/// parent. `first` numbers the commits (a second call adds to the same repository).
fn import(dir: &Path, rng: &mut Rng, first: usize, commits: usize) {
    let branches = ["main", "b1", "b2", "b3", "b4", "b5"];
    let mut tips: Vec<Option<String>> = branches
        .iter()
        .map(|b| {
            let out = Command::new("git")
                .args(["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")])
                .current_dir(dir)
                .output()
                .unwrap();
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        })
        .collect();
    let mut all: Vec<String> = tips.iter().flatten().cloned().collect();
    let mut stream = String::new();
    for i in first..first + commits {
        let k = rng.below(branches.len());
        let date = 1_600_000_000 + (i / 40) * 1000 + rng.below(4) * 1000;
        let mut parents: Vec<String> = Vec::new();
        let root = rng.below(60) == 0;
        let branch = if root {
            format!("root{i}")
        } else {
            branches[k].to_string()
        };
        if !root {
            if let Some(tip) = &tips[k] {
                parents.push(tip.clone());
            }
            if !all.is_empty() && rng.below(4) == 0 {
                parents.push(all[rng.below(all.len())].clone());
            }
            if !all.is_empty() && rng.below(15) == 0 {
                parents.push(all[rng.below(all.len())].clone());
                parents.push(all[rng.below(all.len())].clone());
            }
        }
        parents.dedup();
        stream.push_str(&format!(
            "commit refs/heads/{branch}\nmark :{}\nauthor A <a@example.com> {date} +0000\ncommitter C <c@example.com> {date} +0000\ndata <<EOM\ncommit {i}\nEOM\n",
            i + 1
        ));
        if let Some((first_parent, merges)) = parents.split_first() {
            stream.push_str(&format!("from {first_parent}\n"));
            for m in merges {
                if m != first_parent {
                    stream.push_str(&format!("merge {m}\n"));
                }
            }
        }
        stream.push('\n');
        let id = format!(":{}", i + 1);
        if !root {
            tips[k] = Some(id.clone());
        }
        all.push(id);
    }
    stream.push_str("done\n");
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet", "--done"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success(), "fast-import");
}

fn ids(backend: &Git2Backend, root: &Path, opts: &LogOptions) -> Vec<Oid> {
    forget_kept_log_walks();
    backend
        .log(&RepoRef::from_root(root), opts)
        .unwrap()
        .nodes
        .into_iter()
        .map(|n| n.id)
        .collect()
}

fn walks_to_compare() -> Vec<(&'static str, LogOptions)> {
    let all = LogOptions {
        all_refs: true,
        ..Default::default()
    };
    vec![
        ("all refs", all.clone()),
        (
            "all refs, b2 and origin hidden",
            LogOptions {
                hidden: RefFilter {
                    names: vec!["b2".into()],
                    remotes: vec!["origin".into()],
                    keep: Vec::new(),
                },
                ..all.clone()
            },
        ),
        ("HEAD", LogOptions::default()),
        (
            "from b3",
            LogOptions {
                start_ref: Some("b3".into()),
                ..Default::default()
            },
        ),
        (
            "from refs/heads/b4",
            LogOptions {
                start_ref: Some("refs/heads/b4".into()),
                ..Default::default()
            },
        ),
    ]
}

/// Every walk of [`walks_to_compare`] gives the same ids with the reader and without it, and the
/// reader answered each one.
fn assert_same_order(root: &Path, state: &str) {
    let backend = Git2Backend::new();
    for (name, opts) in walks_to_compare() {
        set_commit_graph_walk(false);
        let before = commit_graph_walks();
        let libgit2 = ids(&backend, root, &opts);
        assert_eq!(commit_graph_walks(), before, "{state}, {name}: reader off");
        set_commit_graph_walk(true);
        let graph = ids(&backend, root, &opts);
        assert_eq!(
            commit_graph_walks(),
            before + 1,
            "{state}, {name}: the commit-graph file did not answer"
        );
        assert!(!libgit2.is_empty(), "{state}, {name}: empty walk");
        assert_eq!(graph.len(), libgit2.len(), "{state}, {name}: commit count");
        if let Some(at) = graph.iter().zip(&libgit2).position(|(a, b)| a != b) {
            panic!(
                "{state}, {name}: order differs at row {at} of {}",
                graph.len()
            );
        }
        // The in-process count (`log.commit_count = "libgit2"`) counts the same set.
        let count =
            gitpoulpi_git2_backend::count_commits_in_process(&RepoRef::from_root(root), &opts)
                .unwrap();
        assert_eq!(count, graph.len() as u64, "{state}, {name}: count");
        // A page is a slice of the same order.
        let page = ids(
            &backend,
            root,
            &LogOptions {
                skip: 7,
                limit: Some(25),
                ..opts.clone()
            },
        );
        assert_eq!(
            page,
            graph[7..32.min(graph.len())].to_vec(),
            "{state}, {name}: page"
        );
    }
}

#[test]
fn the_commit_graph_walk_gives_libgit2s_order() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    isolate_process_env();
    for seed in [1u64, 7, 42] {
        let dir = gitpoulpi_testkit::process_tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-q", "-b", "main", "."]);
        let mut rng = Rng(seed);
        import(root, &mut rng, 0, 400);
        git(root, &["checkout", "-q", "main"]);
        // Refs of every kind the walk meets.
        let some = git(root, &["rev-parse", "b1~3"]);
        git(root, &["tag", "light", &some]);
        git(root, &["tag", "-a", "-m", "annotated", "annotated", "b2~5"]);
        git(
            root,
            &["tag", "-a", "-m", "of a tag", "tag-of-tag", "annotated"],
        );
        git(root, &["tag", "tree", "main^{tree}"]);
        let blob = {
            let mut child = Command::new("git")
                .args(["hash-object", "-w", "--stdin"])
                .current_dir(root)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(b"blob\n").unwrap();
            String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
        };
        git(root, &["tag", "blob", blob.trim()]);
        git(root, &["update-ref", "refs/remotes/origin/main", "main~2"]);
        git(root, &["update-ref", "refs/remotes/origin/b5", "b5"]);
        git(
            root,
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/main",
            ],
        );

        // The single file, current.
        git(root, &["commit-graph", "write", "--reachable"]);
        assert_same_order(root, &format!("seed {seed}, single file"));

        // Commits newer than the file, and a detached HEAD that no ref reaches.
        import(root, &mut rng, 400, 60);
        let detached = git(
            root,
            &[
                "commit-tree",
                "-p",
                "b1",
                "-p",
                "b3~2",
                "-m",
                "detached",
                "main^{tree}",
            ],
        );
        git(root, &["update-ref", "--no-deref", "HEAD", &detached]);
        assert_same_order(root, &format!("seed {seed}, stale single file"));

        // A split chain of two layers, then commits newer than it.
        std::fs::remove_file(root.join(".git/objects/info/commit-graph")).unwrap();
        git(root, &["commit-graph", "write", "--reachable", "--split"]);
        import(root, &mut rng, 460, 40);
        git(
            root,
            &["commit-graph", "write", "--reachable", "--split=no-merge"],
        );
        let chain = std::fs::read_to_string(
            root.join(".git/objects/info/commit-graphs/commit-graph-chain"),
        )
        .unwrap();
        assert_eq!(chain.lines().count(), 2, "two layers");
        import(root, &mut rng, 500, 20);
        assert_same_order(root, &format!("seed {seed}, split chain"));
    }
}

/// Without a file (or with one that does not add up) the reader is not used: the walk parses every
/// commit through libgit2 (`graph_walk::walk` without a file, which the kept walk continues from), in
/// libgit2's order.
#[test]
fn no_file_or_a_broken_one_walks_with_libgit2() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    isolate_process_env();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "."]);
    import(root, &mut Rng(3), 0, 400);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["update-ref", "refs/remotes/origin/main", "main~2"]);
    let backend = Git2Backend::new();
    // Every walk shape, on a history full of equal dates, without a file.
    for (name, opts) in walks_to_compare() {
        set_commit_graph_walk(false);
        let libgit2 = ids(&backend, root, &opts);
        set_commit_graph_walk(true);
        let before = commit_graph_walks();
        assert_eq!(ids(&backend, root, &opts), libgit2, "no file, {name}");
        assert_eq!(
            commit_graph_walks(),
            before,
            "no file, {name}: no file read"
        );
    }
    let all = LogOptions {
        all_refs: true,
        ..Default::default()
    };
    set_commit_graph_walk(false);
    let expected = ids(&backend, root, &all);
    set_commit_graph_walk(true);
    let before = commit_graph_walks();

    // A truncated file: unreadable, so it is not used; never a wrong or a failed Log.
    git(root, &["commit-graph", "write", "--reachable"]);
    let file = root.join(".git/objects/info/commit-graph");
    let bytes = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    std::fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
    assert_eq!(ids(&backend, root, &all), expected, "truncated file");
    assert_eq!(commit_graph_walks(), before, "truncated file: not read");
}
