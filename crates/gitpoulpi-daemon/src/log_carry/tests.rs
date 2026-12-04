//! The targeted Log against a full walk.
//!
//! `derive` unit cases on hand-made graphs, then the oracle: random action
//! sequences on fixture repositories, run by `git` with a controlled clock
//! (equal and skewed dates included) and by the backend under test, and
//! after every step each Log shape (small and large limits, a hidden ref) is
//! read through the daemon's cached path and compared, byte for byte, with
//! the backend's own full walk. Both backends. The run must also take the
//! targeted answers (`Same`, `Prepended`) often, or it proves nothing.

use super::*;
use crate::cache::ReadCache;
use crate::dispatch::dispatch_cached;
use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_core::domain::{OperationKind, RefFilter};
use gitpoulpi_git2_backend::Git2Backend;
use gitpoulpi_ipc::Request;
use gitpoulpi_testkit::FixtureRepoBuilder;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn oid(n: u8) -> Oid {
    Oid([n; 20])
}

fn node(id: u8, parents: &[u8]) -> CommitNode {
    CommitNode {
        id: oid(id),
        parents: parents.iter().map(|p| oid(*p)).collect(),
        summary: String::new(),
        message: String::new(),
        author_name: String::new(),
        author_email: String::new(),
        timestamp: 0,
        refs: Vec::new(),
    }
}

fn fact(time: i64, parents: &[u8]) -> CommitFacts {
    CommitFacts {
        committer_time: time,
        parents: parents.iter().map(|p| oid(*p)).collect(),
    }
}

/// main: 1 <- 2 <- 3 (tip), feature: 2 <- 4 (tip). Held: 3, 4, 2, 1.
fn two_tips() -> Vec<CommitNode> {
    vec![node(3, &[2]), node(4, &[2]), node(2, &[1]), node(1, &[])]
}

#[test]
fn a_commit_on_the_only_tip_is_prepended_on_both_walks() {
    let graph = vec![node(2, &[1]), node(1, &[])];
    let facts: HashMap<Oid, CommitFacts> = [(oid(9), fact(5, &[2]))].into();
    for engine in [WalkOrder::Libgit2, WalkOrder::SystemGit] {
        let got = derive(
            &graph,
            100,
            &[oid(2)],
            &[oid(9)],
            engine,
            &mut facts_from(&facts),
        );
        assert_eq!(got, Some(Derived::Prepend(vec![oid(9)])));
    }
}

#[test]
fn a_chain_is_prepended_newest_first() {
    let graph = vec![node(2, &[1]), node(1, &[])];
    let facts: HashMap<Oid, CommitFacts> =
        [(oid(8), fact(5, &[2])), (oid(9), fact(6, &[8]))].into();
    let got = derive(
        &graph,
        100,
        &[oid(2)],
        &[oid(9)],
        WalkOrder::Libgit2,
        &mut facts_from(&facts),
    );
    assert_eq!(got, Some(Derived::Prepend(vec![oid(9), oid(8)])));
}

#[test]
fn a_commit_on_a_tip_that_was_not_first_is_a_full_read() {
    // feature (4) moves to 9: 4 was not the held graph's first commit.
    let facts: HashMap<Oid, CommitFacts> = [(oid(9), fact(50, &[4]))].into();
    let got = derive(
        &two_tips(),
        100,
        &[oid(4), oid(3)],
        &[oid(9), oid(3)],
        WalkOrder::SystemGit,
        &mut facts_from(&facts),
    );
    assert_eq!(got, None);
}

#[test]
fn two_tips_need_a_strictly_newer_commit() {
    // main (3) moves to 9; feature (4) stays.
    let starts_old = [oid(4), oid(3)];
    let starts_new = [oid(4), oid(9)];
    for (time, want) in [(20, true), (10, false)] {
        let facts: HashMap<Oid, CommitFacts> = [
            (oid(9), fact(time, &[3])),
            (oid(3), fact(15, &[2])),
            (oid(4), fact(10, &[2])),
        ]
        .into();
        for engine in [WalkOrder::Libgit2, WalkOrder::SystemGit] {
            let got = derive(
                &two_tips(),
                100,
                &starts_old,
                &starts_new,
                engine,
                &mut facts_from(&facts),
            );
            assert_eq!(
                got.is_some(),
                want,
                "{engine:?} with the new commit at {time}"
            );
        }
    }
}

#[test]
fn libgit2_proves_three_tips_at_most() {
    // Tips 3 (first), 4, 5 and 6; a commit on 3.
    let graph = vec![
        node(3, &[2]),
        node(4, &[2]),
        node(5, &[2]),
        node(6, &[2]),
        node(2, &[1]),
        node(1, &[]),
    ];
    let mut facts: HashMap<Oid, CommitFacts> = [(oid(9), fact(99, &[3]))].into();
    for id in [3, 4, 5, 6] {
        facts.insert(oid(id), fact(i64::from(id), &[2]));
    }
    facts.insert(oid(3), fact(50, &[2]));
    let old = [oid(3), oid(4), oid(5), oid(6)];
    let new = [oid(9), oid(4), oid(5), oid(6)];
    let lg = derive(
        &graph,
        100,
        &old,
        &new,
        WalkOrder::Libgit2,
        &mut facts_from(&facts),
    );
    assert_eq!(lg, None, "four tips are not proven on a heap");
    let sys = derive(
        &graph,
        100,
        &old,
        &new,
        WalkOrder::SystemGit,
        &mut facts_from(&facts),
    );
    assert_eq!(sys, Some(Derived::Prepend(vec![oid(9)])));
    // Three tips are.
    let graph3: Vec<CommitNode> = graph.iter().filter(|n| n.id != oid(6)).cloned().collect();
    let lg3 = derive(
        &graph3,
        100,
        &old[..3],
        &new[..3],
        WalkOrder::Libgit2,
        &mut facts_from(&facts),
    );
    assert_eq!(lg3, Some(Derived::Prepend(vec![oid(9)])));
}

#[test]
fn deleting_a_merged_branch_keeps_the_walk_and_an_unmerged_one_does_not() {
    let facts: HashMap<Oid, CommitFacts> = HashMap::new();
    // A branch at 2 (merged into both tips) goes away.
    let got = derive(
        &two_tips(),
        100,
        &[oid(2), oid(4), oid(3)],
        &[oid(4), oid(3)],
        WalkOrder::Libgit2,
        &mut facts_from(&facts),
    );
    assert_eq!(got, Some(Derived::Same));
    // feature (4) goes away: its commit leaves the walk.
    let got = derive(
        &two_tips(),
        100,
        &[oid(4), oid(3)],
        &[oid(3)],
        WalkOrder::SystemGit,
        &mut facts_from(&facts),
    );
    assert_eq!(got, None);
}

#[test]
fn tips_in_another_order_are_a_full_read() {
    let facts: HashMap<Oid, CommitFacts> = HashMap::new();
    let got = derive(
        &two_tips(),
        100,
        &[oid(4), oid(3)],
        &[oid(3), oid(4)],
        WalkOrder::Libgit2,
        &mut facts_from(&facts),
    );
    assert_eq!(got, None);
}

/// The bytes of an answer are the bytes of the full read (which goes through
/// a `Value`), or the client's etag would differ. Falsified by writing the
/// `CommitGraph` straight (struct field order).
#[test]
fn an_answer_is_written_as_the_full_read_writes_it() {
    let mut a = node(2, &[1]);
    a.summary = "s \"q\" \u{e9}".into();
    a.message = "m\n\nbody".into();
    a.author_name = "N".into();
    a.author_email = "e@x".into();
    a.timestamp = -5;
    let graph = CommitGraph {
        nodes: vec![a, node(1, &[])],
    };
    let via_value = serde_json::to_vec(&serde_json::to_value(&graph).unwrap()).unwrap();
    assert_eq!(&*to_json(&graph), via_value.as_slice());
}

// -- the oracle -------------------------------------------------------------

/// A small deterministic generator (xorshift64*), so a failing seed replays.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        (!items.is_empty()).then(|| &items[self.below(items.len())])
    }
}

/// `git` in `root` cut off from the user's config, with author and
/// committer dates at `clock`.
fn git(root: &Path, clock: i64, args: &[&str]) -> Option<String> {
    let date = format!("{clock} +0000");
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "")
        .env("GIT_CONFIG_SYSTEM", "")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .env("GIT_AUTHOR_NAME", "Oracle")
        .env("GIT_AUTHOR_EMAIL", "oracle@example.com")
        .env("GIT_COMMITTER_NAME", "Oracle")
        .env("GIT_COMMITTER_EMAIL", "oracle@example.com")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn lines(text: Option<String>) -> Vec<String> {
    text.unwrap_or_default()
        .lines()
        .map(str::to_string)
        .filter(|l| !l.is_empty())
        .collect()
}

/// One random step. Returns what it did, for the failure message.
fn step(
    rng: &mut Rng,
    root: &Path,
    clock: &mut i64,
    ties: bool,
    backend: &dyn GitBackend,
) -> String {
    // Mostly forward, sometimes the same second, now and then back (skew).
    // A tie-heavy sequence keeps most commits in one second: equal dates
    // are where the two walks' orders depend on more than the graph.
    let same = if ties { 7 } else { 2 };
    *clock += match rng.below(10) {
        k if k < same => 0,
        k if k == same => -30,
        _ => 1 + rng.below(50) as i64,
    };
    let t = *clock;
    let commits = lines(git(root, t, &["rev-list", "--all", "-n", "40"]));
    let branches = lines(git(
        root,
        t,
        &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
    ));
    let current = git(root, t, &["symbolic-ref", "-q", "--short", "HEAD"]);
    let others: Vec<String> = branches
        .iter()
        .filter(|b| Some(*b) != current.as_ref())
        .cloned()
        .collect();
    let n = rng.next() % 1000;
    let any_commit = rng.pick(&commits).cloned().unwrap_or_else(|| "HEAD".into());
    match rng.below(16) {
        0..=3 => {
            git(
                root,
                t,
                &["commit", "--allow-empty", "-q", "-m", &format!("c{n}")],
            );
            format!("commit c{n} at {t}")
        }
        4 => {
            for i in 0..=rng.below(3) {
                git(
                    root,
                    t + i as i64,
                    &[
                        "commit",
                        "--allow-empty",
                        "-q",
                        "-m",
                        &format!("chain{n}-{i}"),
                    ],
                );
            }
            format!("chain at {t}")
        }
        5 => {
            // The backend's own commit: real time, whatever the clock.
            std::fs::write(root.join(format!("f{n}.txt")), format!("{n}")).unwrap();
            let _ = backend.stage(
                &gitpoulpi_core::domain::RepoRef::from_root(root),
                &gitpoulpi_core::domain::StageTarget::All,
            );
            let _ = backend.commit(
                &gitpoulpi_core::domain::RepoRef::from_root(root),
                &format!("backend {n}"),
                &Default::default(),
            );
            "backend commit".into()
        }
        6 => {
            if rng.below(2) == 0 {
                git(root, t, &["branch", &format!("b{n}"), &any_commit]);
                format!("branch b{n} at {any_commit}")
            } else {
                // A new branch checked out: the next commits make a new tip.
                git(
                    root,
                    t,
                    &["checkout", "-q", "-b", &format!("b{n}"), &any_commit],
                );
                format!("checkout new b{n} at {any_commit}")
            }
        }
        7 => match rng.pick(&others) {
            Some(b) => {
                git(root, t, &["branch", "-D", b]);
                format!("delete {b}")
            }
            None => "no branch to delete".into(),
        },
        8 => match rng.pick(&branches) {
            Some(b) if rng.below(4) > 0 => {
                git(root, t, &["checkout", "-q", b]);
                format!("checkout {b}")
            }
            _ => {
                git(root, t, &["checkout", "-q", "--detach", &any_commit]);
                format!("detach at {any_commit}")
            }
        },
        9 => {
            if rng.below(2) == 0 {
                git(root, t, &["tag", &format!("t{n}"), &any_commit]);
                format!("tag t{n}")
            } else {
                git(
                    root,
                    t,
                    &["tag", "-a", "-m", "x", &format!("a{n}"), &any_commit],
                );
                format!("annotated tag a{n}")
            }
        }
        10 => {
            let tags = lines(git(root, t, &["tag"]));
            match rng.pick(&tags) {
                Some(tag) => {
                    git(root, t, &["tag", "-d", tag]);
                    format!("delete tag {tag}")
                }
                None => "no tag".into(),
            }
        }
        11 => match rng.pick(&others) {
            Some(b) => {
                git(root, t, &["branch", "-f", b, &any_commit]);
                format!("move {b} to {any_commit}")
            }
            None => "no branch to move".into(),
        },
        12 => match rng.pick(&others) {
            Some(b) => {
                git(root, t, &["merge", "-q", "--no-ff", "--no-edit", b]);
                format!("merge {b}")
            }
            None => "no branch to merge".into(),
        },
        13 => {
            git(
                root,
                t,
                &[
                    "commit",
                    "--amend",
                    "--allow-empty",
                    "-q",
                    "-m",
                    &format!("amend{n}"),
                ],
            );
            "amend".into()
        }
        14 => {
            git(root, t, &["pack-refs", "--all"]);
            "pack refs".into()
        }
        _ => {
            git(
                root,
                t,
                &[
                    "update-ref",
                    &format!("refs/remotes/origin/r{}", n % 3),
                    &any_commit,
                ],
            );
            format!("remote ref r{} at {any_commit}", n % 3)
        }
    }
}

fn read_log(cache: &ReadCache, backend: &dyn GitBackend, root: &Path, opts: &LogOptions) -> Value {
    let request = Request {
        id: 1,
        session: "log-carry-oracle".into(),
        repo: Some(gitpoulpi_core::domain::RepoRef::from_root(root).id),
        command: OperationKind::Log,
        args: serde_json::json!({ "opts": opts }),
    };
    dispatch_cached(cache, backend, &request)
        .response
        .result
        .expect("the Log read succeeded")
}

use serde_json::Value;

fn oracle(backend: &dyn GitBackend, seeds: std::ops::Range<u64>, steps: usize) -> (u64, u64, u64) {
    let mut totals = (0, 0, 0);
    for seed in seeds {
        let fixture = FixtureRepoBuilder::new()
            .unwrap()
            .commit("base")
            .unwrap()
            .commit("second")
            .unwrap()
            .build();
        let root = fixture.root().to_path_buf();
        let repo = gitpoulpi_core::domain::RepoRef::from_root(&root);
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (seed + 1).wrapping_mul(0x1000_0001));
        let mut clock = 1_600_000_000;
        // Never stores: every read goes to the targeted Log.
        let cache = ReadCache::with_racy_window(Duration::from_secs(1 << 40));
        let mut history = Vec::new();
        for i in 0..steps {
            history.push(step(&mut rng, &root, &mut clock, seed % 2 == 1, backend));
            let hidden_branch = lines(git(
                &root,
                0,
                &["for-each-ref", "--format=%(refname)", "refs/heads"],
            ))
            .into_iter()
            .last();
            let mut shapes = vec![
                LogOptions {
                    limit: Some(4),
                    all_refs: true,
                    ..Default::default()
                },
                LogOptions {
                    limit: Some(15),
                    all_refs: true,
                    ..Default::default()
                },
                LogOptions {
                    limit: Some(5000),
                    all_refs: true,
                    ..Default::default()
                },
            ];
            if let Some(name) = hidden_branch {
                shapes.push(LogOptions {
                    limit: Some(5000),
                    all_refs: true,
                    hidden: RefFilter {
                        names: vec![name.trim_start_matches("refs/heads/").to_string()],
                        ..Default::default()
                    },
                    ..Default::default()
                });
            }
            for opts in &shapes {
                let got = read_log(&cache, backend, &root, opts);
                let mut full_opts = opts.clone();
                full_opts.use_mailmap = crate::mailmap::enabled();
                let full = serde_json::to_value(backend.log(&repo, &full_opts).unwrap()).unwrap();
                assert!(
                    got == full,
                    "{} seed {seed} step {i}, limit {:?}, hidden {:?}: the targeted Log differs from a full walk\nsteps: {history:#?}\ntargeted: {:?}\nfull:     {:?}",
                    backend.name(),
                    opts.limit,
                    opts.hidden,
                    summaries(&got),
                    summaries(&full),
                );
            }
        }
        let (s, p, f) = cache.log_carry.counts();
        totals = (totals.0 + s, totals.1 + p, totals.2 + f);
    }
    totals
}

fn summaries(log: &Value) -> Vec<String> {
    log["nodes"]
        .as_array()
        .map(|nodes| {
            nodes
                .iter()
                .map(|n| n["summary"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// How many sequences each backend replays: `LOG_CARRY_SEEDS` overrides
/// (a long local run), the default keeps the test under a few seconds.
fn seeds() -> std::ops::Range<u64> {
    let n = std::env::var("LOG_CARRY_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    0..n
}

#[test]
fn the_targeted_log_equals_a_full_walk_on_libgit2() {
    let (same, prepended, full) = oracle(&Git2Backend::new(), seeds(), 30);
    eprintln!("libgit2: {same} same, {prepended} prepended, {full} full");
    assert!(
        same > 20 && prepended > 5,
        "too few targeted answers to prove anything: {same} same, {prepended} prepended, {full} full"
    );
}

#[test]
fn the_targeted_log_equals_a_full_walk_on_system_git() {
    let (same, prepended, full) = oracle(&SystemGitBackend::new(), seeds(), 30);
    eprintln!("system git: {same} same, {prepended} prepended, {full} full");
    assert!(
        same > 20 && prepended > 5,
        "too few targeted answers to prove anything: {same} same, {prepended} prepended, {full} full"
    );
}

// -- the cases random sequences rarely reach ---------------------------------

/// Replays `steps` (each a `git` command line at a clock) on a fresh
/// fixture, reading the Log through the targeted path after each, and
/// compares the last read with a full walk. Returns how the last read was
/// answered.
fn replay(backend: &dyn GitBackend, steps: &[(i64, &[&str])]) -> Answer {
    let fixture = FixtureRepoBuilder::new()
        .unwrap()
        .commit("base")
        .unwrap()
        .build();
    let root = fixture.root().to_path_buf();
    let repo = gitpoulpi_core::domain::RepoRef::from_root(&root);
    let cache = ReadCache::with_racy_window(Duration::from_secs(1 << 40));
    let opts = LogOptions {
        limit: Some(5000),
        all_refs: true,
        ..Default::default()
    };
    for (clock, args) in steps {
        assert!(
            git(&root, *clock, args).is_some(),
            "git {args:?} failed in the fixture"
        );
        let got = read_log(&cache, backend, &root, &opts);
        let mut full_opts = opts.clone();
        full_opts.use_mailmap = crate::mailmap::enabled();
        let full = serde_json::to_value(backend.log(&repo, &full_opts).unwrap()).unwrap();
        assert!(
            got == full,
            "{} after git {args:?}: the targeted Log differs from a full walk\ntargeted: {:?}\nfull:     {:?}",
            backend.name(),
            summaries(&got),
            summaries(&full),
        );
    }
    take_last().expect("a Log read was answered")
}

/// Three other tips of one date and a commit on the newest: libgit2's heap
/// takes the three in another order once the new commit and its parent went
/// through it (the stack of `git log` does not care). Falsified by lifting
/// the three-tip limit: the libgit2 case goes red.
#[test]
fn four_tips_of_one_date_are_not_prepended_on_a_heap() {
    let t = 1_600_000_000;
    let steps: Vec<(i64, &[&str])> = vec![
        (t, &["checkout", "-q", "-b", "o0", "main"]),
        (t + 5, &["commit", "--allow-empty", "-q", "-m", "o0"]),
        (t, &["checkout", "-q", "-b", "o1", "main"]),
        (t + 5, &["commit", "--allow-empty", "-q", "-m", "o1"]),
        (t, &["checkout", "-q", "-b", "o2", "main"]),
        (t + 5, &["commit", "--allow-empty", "-q", "-m", "o2"]),
        (t, &["checkout", "-q", "main"]),
        (t + 10, &["commit", "--allow-empty", "-q", "-m", "p"]),
        (t + 20, &["commit", "--allow-empty", "-q", "-m", "c"]),
    ];
    assert_eq!(replay(&Git2Backend::new(), &steps), Answer::Full);
    // The stack takes the chain and goes on as before: proven.
    assert_eq!(
        replay(&SystemGitBackend::new(), &steps),
        Answer::Prepended(1)
    );
}

/// Packing the refs moves them from loose files to `packed-refs` without
/// moving any: the held starts are recorded in the order libgit2's iterator
/// gives (which follows the storage in some versions), so two tips of one
/// date must still come out as a full walk orders them.
#[test]
fn packing_refs_reorders_tips_of_one_date_for_libgit2() {
    let t = 1_600_000_000;
    let steps: Vec<(i64, &[&str])> = vec![
        (t, &["checkout", "-q", "-b", "a", "main"]),
        (t + 5, &["commit", "--allow-empty", "-q", "-m", "a"]),
        (t, &["checkout", "-q", "-b", "b", "main"]),
        (t + 5, &["commit", "--allow-empty", "-q", "-m", "b"]),
        (t, &["pack-refs", "--all"]),
        // `b` written again, loose: listed before the packed `a`.
        (t, &["update-ref", "refs/heads/b", "HEAD"]),
        (t, &["pack-refs", "--all"]),
    ];
    replay(&Git2Backend::new(), &steps);
    replay(&SystemGitBackend::new(), &steps);
}

/// A tip keeps its commit but its first ref goes: it moves behind another
/// tip of the same date in `git log`'s start order. Falsified by dropping
/// the tip-order check of the `Same` case.
#[test]
fn a_tip_moving_behind_another_of_one_date_is_a_full_read() {
    let t = 1_600_000_000;
    let steps: Vec<(i64, &[&str])> = vec![
        (t, &["checkout", "-q", "-b", "aa", "main"]),
        (t + 5, &["commit", "--allow-empty", "-q", "-m", "t"]),
        (t, &["tag", "zz"]),
        (t, &["checkout", "-q", "-b", "uu", "main"]),
        (t + 5, &["commit", "--allow-empty", "-q", "-m", "u"]),
        (t, &["checkout", "-q", "main"]),
        (t, &["branch", "-D", "aa"]),
    ];
    replay(&SystemGitBackend::new(), &steps);
    replay(&Git2Backend::new(), &steps);
}
