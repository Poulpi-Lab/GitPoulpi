//! The kept Log walk continued over a new commit, an amend, a new branch or a fast-forward
//! (`reads/walk_extend.rs`): the next page walks nothing and is the page a walk from scratch gives.
//! Random histories (ties everywhere, children older than their parents, merges, several roots) and
//! random operations check every answer against libgit2's own walk, with and without a commit-graph
//! file. A binary of its own: the walk counters are process-wide.

use std::path::Path;
use std::process::{Command, Stdio};

use gitpoulpi_core::domain::{LogOptions, Oid, RefFilter, RepoRef};
use gitpoulpi_core::GitBackend;
use gitpoulpi_git2_backend::{log_continued_walks, log_full_walks, Git2Backend};
use gitpoulpi_testkit::isolate_process_env;

/// The counters are process-wide: one test at a time.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn git_env(dir: &Path, args: &[&str], date: Option<i64>) -> String {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(dir);
    if let Some(date) = date {
        let date = format!("{date} +0000");
        cmd.env("GIT_COMMITTER_DATE", &date)
            .env("GIT_AUTHOR_DATE", &date);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn git(dir: &Path, args: &[&str]) -> String {
    git_env(dir, args, None)
}

/// libgit2's date + topological walk from scratch: every branch, tag and remote branch (each family in
/// name order, as the backend pushes them) and a detached HEAD, or HEAD alone.
fn fresh(root: &Path, all_refs: bool) -> Vec<Oid> {
    let repo = git2::Repository::open(root).unwrap();
    let mut walk = repo.revwalk().unwrap();
    if all_refs {
        for glob in ["refs/heads/*", "refs/tags/*", "refs/remotes/*"] {
            let mut names: Vec<String> = repo
                .references_glob(glob)
                .unwrap()
                .map(|r| r.unwrap().name().unwrap().to_string())
                .collect();
            names.sort();
            for name in names {
                let _ = walk.push_ref(&name);
            }
        }
        if repo.head_detached().unwrap_or(false) {
            walk.push_head().unwrap();
        }
    } else {
        walk.push_head().unwrap();
    }
    walk.set_sorting(git2::Sort::TIME | git2::Sort::TOPOLOGICAL)
        .unwrap();
    walk.map(|id| Oid::from_hex(&id.unwrap().to_string()).unwrap())
        .collect()
}

fn opts(all_refs: bool, skip: u32, limit: Option<u32>) -> LogOptions {
    LogOptions {
        limit,
        skip,
        start_ref: None,
        all_refs,
        paths: Vec::new(),
        use_mailmap: false,
        hidden: RefFilter::default(),
        provisional: false,
    }
}

fn page(root: &Path, o: &LogOptions) -> Vec<Oid> {
    Git2Backend::new()
        .log(&RepoRef::from_root(root), o)
        .unwrap()
        .nodes
        .into_iter()
        .map(|n| n.id)
        .collect()
}

/// The next page and the whole walk, both equal to a walk from scratch.
fn assert_fresh(root: &Path, all_refs: bool, what: &str) {
    let whole = fresh(root, all_refs);
    let skip = 7.min(whole.len());
    let next = page(root, &opts(all_refs, skip as u32, Some(25)));
    assert_eq!(
        next,
        whole[skip..(skip + 25).min(whole.len())].to_vec(),
        "{what}: the next page"
    );
    let all = page(root, &opts(all_refs, 0, None));
    if let Some(at) = all.iter().zip(&whole).position(|(a, b)| a != b) {
        panic!("{what}: order differs at row {at} of {}", whole.len());
    }
    assert_eq!(all.len(), whole.len(), "{what}: commit count");
}

/// A repository with a main line, two open branches and a remote branch, dates one minute apart.
fn base(root: &Path) -> i64 {
    git(root, &["init", "-q", "-b", "main", "."]);
    git(root, &["config", "user.name", "Dev"]);
    git(root, &["config", "user.email", "dev@example.com"]);
    let mut t = 1_600_000_000;
    for i in 0..40 {
        t += 60;
        git_env(
            root,
            &["commit", "-q", "--allow-empty", "-m", &format!("c{i}")],
            Some(t),
        );
        if i == 10 || i == 25 {
            git(root, &["branch", &format!("side{i}")]);
        }
    }
    for i in [10, 25] {
        git(root, &["checkout", "-q", &format!("side{i}")]);
        t += 60;
        git_env(
            root,
            &["commit", "-q", "--allow-empty", "-m", &format!("side {i}")],
            Some(t),
        );
    }
    git(root, &["checkout", "-q", "main"]);
    git(root, &["update-ref", "refs/remotes/origin/main", "main~3"]);
    t
}

/// The first page (keeps the walk), `op`, then the next pages: no full walk, a fresh walk's order.
fn continued(root: &Path, what: &str, op: impl FnOnce()) {
    for all_refs in [true, false] {
        page(root, &opts(all_refs, 0, Some(10)));
    }
    op();
    let (walks, before) = (log_full_walks(), log_continued_walks());
    for all_refs in [true, false] {
        assert_fresh(root, all_refs, what);
    }
    assert_eq!(log_full_walks(), walks, "{what}: walked the history again");
    assert!(
        log_continued_walks() > before,
        "{what}: the kept walk was not continued"
    );
}

#[test]
fn a_commit_an_amend_a_branch_and_a_fetch_continue_the_kept_walk() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    isolate_process_env();
    for with_file in [false, true] {
        let dir = gitpoulpi_testkit::process_tempdir().unwrap();
        let root = dir.path();
        let mut t = base(root);
        if with_file {
            git(root, &["commit-graph", "write", "--reachable"]);
        }
        let state = if with_file { "file" } else { "no file" };
        continued(root, &format!("{state}: commit"), || {
            t += 60;
            git_env(
                root,
                &["commit", "-q", "--allow-empty", "-m", "new"],
                Some(t),
            );
        });
        continued(root, &format!("{state}: amend"), || {
            t += 60;
            git_env(
                root,
                &["commit", "-q", "--amend", "--allow-empty", "-m", "amended"],
                Some(t),
            );
        });
        continued(root, &format!("{state}: branch on a held commit"), || {
            git(root, &["branch", "topic", "main~5"]);
        });
        continued(root, &format!("{state}: branch on HEAD"), || {
            git(root, &["branch", "here"]);
        });
        // A fetch that fast-forwards the remote branch over three commits made elsewhere.
        continued(root, &format!("{state}: fetch fast-forward"), || {
            let mut tip = git(root, &["rev-parse", "main"]);
            for i in 0..3 {
                t += 60;
                tip = git_env(
                    root,
                    &[
                        "commit-tree",
                        "-p",
                        &tip,
                        "-m",
                        &format!("upstream {i}"),
                        "main^{tree}",
                    ],
                    Some(t),
                );
            }
            git(root, &["update-ref", "refs/remotes/origin/main", &tip]);
        });
        continued(root, &format!("{state}: pull fast-forward"), || {
            git(root, &["merge", "-q", "--ff-only", "origin/main"]);
        });
        continued(root, &format!("{state}: commit on a side branch"), || {
            git(root, &["checkout", "-q", "side25"]);
            t += 60;
            git_env(
                root,
                &["commit", "-q", "--allow-empty", "-m", "on side"],
                Some(t),
            );
        });
    }
}

#[test]
fn what_is_not_proven_walks_again() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    isolate_process_env();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let root = dir.path();
    let t = base(root);
    let walked = |what: &str, op: &dyn Fn()| {
        page(root, &opts(true, 0, Some(10)));
        op();
        let walks = log_full_walks();
        assert_fresh(root, true, what);
        assert_eq!(log_full_walks(), walks + 1, "{what}: must walk again");
    };
    // The commit shares the date of a waiting tip (`side25`): the heap's layout decides.
    walked("a tie with a waiting tip", &|| {
        let side = git(root, &["log", "-1", "--format=%ct", "side25"]);
        git_env(
            root,
            &["commit", "-q", "--allow-empty", "-m", "tie"],
            Some(side.parse().unwrap()),
        );
    });
    // Dated before its parent.
    walked("a commit older than its parent", &|| {
        git_env(
            root,
            &["commit", "-q", "--allow-empty", "-m", "old"],
            Some(1_500_000_000),
        );
    });
    // A reset whose dropped commits are not the first rows (an older side branch keeps rows above).
    walked("a reset under a newer tip", &|| {
        git(root, &["checkout", "-q", "side25"]);
        git_env(
            root,
            &["commit", "-q", "--allow-empty", "-m", "newest"],
            Some(t + 10_000),
        );
        git(root, &["checkout", "-q", "main"]);
        page(root, &opts(true, 0, Some(10)));
        git(root, &["reset", "-q", "--hard", "HEAD~4"]);
    });
}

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

/// `commits` commits over a few branches (`git fast-import`). `ties`: dates from a handful of values
/// per stretch of history (ties everywhere, children often older than their parents); else each date
/// its own, a child still sometimes older than its parent.
fn import(dir: &Path, rng: &mut Rng, commits: usize, ties: bool) {
    use std::io::Write as _;
    let branches = ["main", "b1", "b2", "b3"];
    let mut tips: Vec<Option<String>> = vec![None; branches.len()];
    let mut all: Vec<String> = Vec::new();
    let mut stream = String::new();
    for i in 0..commits {
        let k = rng.below(branches.len());
        let date = if ties {
            1_600_000_000 + (i / 20) * 1000 + rng.below(3) * 1000
        } else {
            1_600_000_000 + i * 60 - rng.below(3) * 200
        };
        let mut parents: Vec<String> = Vec::new();
        let root = i > 0 && rng.below(50) == 0;
        let branch = if root {
            format!("root{i}")
        } else {
            branches[k].to_string()
        };
        if !root {
            if let Some(tip) = &tips[k] {
                parents.push(tip.clone());
            }
            if !all.is_empty() && rng.below(5) == 0 {
                parents.push(all[rng.below(all.len())].clone());
            }
        }
        parents.dedup();
        stream.push_str(&format!(
            "commit refs/heads/{branch}\nmark :{}\nauthor A <a@example.com> {date} +0000\ncommitter C <c@example.com> {date} +0000\ndata <<EOM\ncommit {i}\nEOM\n",
            i + 1
        ));
        if let Some((first, merges)) = parents.split_first() {
            stream.push_str(&format!("from {first}\n"));
            for m in merges.iter().filter(|m| *m != first) {
                stream.push_str(&format!("merge {m}\n"));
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

/// Random operations on random histories, each answer compared with a walk from scratch. The dates of
/// new commits are mostly newer than everything, sometimes equal to a tip's or older than the parent,
/// so both what is continued and what walks again are met.
#[test]
fn random_operations_give_a_fresh_walks_order() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    isolate_process_env();
    let (mut continued, mut walked) = (0u64, 0u64);
    for seed in [3u64, 8, 11, 20, 29, 58] {
        let dir = gitpoulpi_testkit::process_tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-q", "-b", "main", "."]);
        let mut rng = Rng(seed);
        // Ties everywhere for some seeds, none for the others.
        import(
            root,
            &mut rng,
            150 + 50 * (seed as usize % 3),
            seed % 2 == 1,
        );
        git(root, &["checkout", "-q", "-f", "main"]);
        git(root, &["update-ref", "refs/remotes/origin/main", "main~2"]);
        let mut now: i64 = 1_700_000_000;
        for step in 0..45 {
            if rng.below(8) == 0 {
                git(root, &["commit-graph", "write", "--reachable"]);
            }
            let all_refs = rng.below(4) != 0;
            page(root, &opts(all_refs, 0, Some(10)));
            let commits: Vec<String> = git(root, &["rev-list", "--all", "--max-count=200"])
                .lines()
                .map(str::to_string)
                .collect();
            let any = |rng: &mut Rng| commits[rng.below(commits.len())].clone();
            let date = |rng: &mut Rng, now: &mut i64| -> i64 {
                match rng.below(6) {
                    0 => 1_600_000_000 + rng.below(10) as i64 * 1000,
                    _ => {
                        *now += 1 + rng.below(2) as i64 * 59;
                        *now
                    }
                }
            };
            let op = rng.below(9);
            let what = format!("seed {seed}, step {step}, op {op}");
            match op {
                // A commit on HEAD (a branch, or detached).
                0 | 1 => {
                    let d = date(&mut rng, &mut now);
                    let id = git_env(
                        root,
                        &["commit-tree", "-p", "HEAD", "-m", "c", "HEAD^{tree}"],
                        Some(d),
                    );
                    git(root, &["update-ref", "HEAD", &id]);
                }
                // An amend: HEAD's parents, a new date.
                2 => {
                    let parents = git(root, &["rev-list", "--parents", "-n", "1", "HEAD"]);
                    let mut args: Vec<String> = vec!["commit-tree".into()];
                    for p in parents.split_whitespace().skip(1) {
                        args.push("-p".into());
                        args.push(p.into());
                    }
                    args.extend(["-m".into(), "amended".into(), "HEAD^{tree}".into()]);
                    let args: Vec<&str> = args.iter().map(String::as_str).collect();
                    let d = date(&mut rng, &mut now);
                    let id = git_env(root, &args, Some(d));
                    git(root, &["update-ref", "HEAD", &id]);
                }
                // A branch or a tag on a held commit.
                3 => {
                    let at = any(&mut rng);
                    let name = format!("refs/heads/n{step}");
                    let tag = format!("refs/tags/t{step}");
                    let r = if rng.below(2) == 0 { name } else { tag };
                    git(root, &["update-ref", &r, &at]);
                }
                // A fetch: a remote branch moved over new commits (sometimes a merge).
                4 => {
                    let mut tip = git(root, &["rev-parse", "refs/remotes/origin/main"]);
                    for _ in 0..1 + rng.below(3) {
                        let d = date(&mut rng, &mut now);
                        let other = any(&mut rng);
                        let mut args = vec!["commit-tree", "-p", &tip];
                        if rng.below(4) == 0 {
                            args.extend(["-p", &other]);
                        }
                        args.extend(["-m", "up", "HEAD^{tree}"]);
                        tip = git_env(root, &args, Some(d));
                    }
                    git(root, &["update-ref", "refs/remotes/origin/main", &tip]);
                }
                // A reset to an ancestor, or a branch moved anywhere.
                5 => {
                    let parent = Command::new("git")
                        .args(["rev-parse", "--verify", "-q", "HEAD~1"])
                        .current_dir(root)
                        .output()
                        .unwrap();
                    let parent = String::from_utf8_lossy(&parent.stdout).trim().to_string();
                    let at = if rng.below(2) == 0 && !parent.is_empty() {
                        parent
                    } else {
                        any(&mut rng)
                    };
                    git(root, &["update-ref", "HEAD", &at]);
                }
                // A branch deleted.
                6 => {
                    let branches = git(
                        root,
                        &["for-each-ref", "--format=%(refname)", "refs/heads/"],
                    );
                    let head = Command::new("git")
                        .args(["symbolic-ref", "-q", "HEAD"])
                        .current_dir(root)
                        .output()
                        .unwrap();
                    let head = String::from_utf8_lossy(&head.stdout).trim().to_string();
                    let others: Vec<&str> = branches.lines().filter(|b| *b != head).collect();
                    if !others.is_empty() {
                        git(root, &["update-ref", "-d", others[rng.below(others.len())]]);
                    }
                }
                // A switch to another branch, or a detached HEAD.
                7 => {
                    if rng.below(3) == 0 {
                        let at = any(&mut rng);
                        git(root, &["update-ref", "--no-deref", "HEAD", &at]);
                    } else {
                        let branches = git(
                            root,
                            &["for-each-ref", "--format=%(refname)", "refs/heads/"],
                        );
                        let all: Vec<&str> = branches.lines().collect();
                        git(root, &["symbolic-ref", "HEAD", all[rng.below(all.len())]]);
                    }
                }
                // A new root.
                _ => {
                    let d = date(&mut rng, &mut now);
                    let id = git_env(root, &["commit-tree", "-m", "root", "HEAD^{tree}"], Some(d));
                    git(root, &["update-ref", &format!("refs/heads/r{step}"), &id]);
                }
            }
            let (w, c) = (log_full_walks(), log_continued_walks());
            assert_fresh(root, all_refs, &what);
            continued += log_continued_walks() - c;
            walked += log_full_walks() - w;
        }
    }
    eprintln!("continued {continued}, walked again {walked}");
    // Both paths were met (a guard on the test itself).
    assert!(continued >= 40, "continued only {continued} times");
    assert!(walked >= 20, "walked again only {walked} times");
}
