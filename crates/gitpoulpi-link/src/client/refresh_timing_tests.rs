//! How long the Log takes to show what an action did, measured over the real
//! link and an in-process daemon on a 5,000-commit repository (the bench,
//! `#[ignore]`), and the ordering rules that keep it to one refresh (the
//! guards, which run in the normal suite).
//!
//! The bench, release build, alone (it reads `GITPOULPI_TIMING`, set once per
//! process):
//!
//! ```text
//! cargo test -p gitpoulpi-link --release refresh_after_action_bench -- --ignored --nocapture
//! ```

use super::link_guard::LinkGuard;
use super::*;
use std::process::Command;
use std::time::Instant;

/// Everything a link under test needs, with the ends a test reads.
pub(super) struct TestLink {
    pub(super) link: LinkGuard,
    pub(super) action_tx: tokio::sync::mpsc::UnboundedSender<(Option<Ticket>, Action)>,
    pub(super) outcome_rx: OutcomeReceiver,
    error_rx: std_mpsc::Receiver<String>,
    // Held so the loop's arms stay open.
    pub(super) _manual: tokio::sync::mpsc::UnboundedSender<()>,
    pub(super) activity: Arc<crate::activity::Activity>,
    _keep: Vec<Box<dyn std::any::Any + Send>>,
}

fn start_link(endpoint: gitpoulpi_ipc::Endpoint, session: &str, repo: RepoRef) -> TestLink {
    start_link_polling(endpoint, session, repo, AUTO_REFRESH_INTERVAL)
}

pub(super) fn start_link_polling(
    endpoint: gitpoulpi_ipc::Endpoint,
    session: &str,
    repo: RepoRef,
    poll: Duration,
) -> TestLink {
    start_link_with_deadline(endpoint, session, repo, poll, None)
}

/// [`start_link_polling`] with the deadline of the first load's provisional Log page set (`None`: the
/// link's own).
pub(super) fn start_link_with_deadline(
    endpoint: gitpoulpi_ipc::Endpoint,
    session: &str,
    repo: RepoRef,
    poll: Duration,
    provisional_after: Option<Duration>,
) -> TestLink {
    let (manual_refresh_tx, manual_refresh_rx) = tokio::sync::mpsc::unbounded_channel();
    let (action_tx, action_rx) = tokio::sync::mpsc::unbounded_channel();
    let (commit_files_tx, commit_files_task_rx) = tokio::sync::mpsc::unbounded_channel();
    let (working_diff_tx, working_diff_task_rx) =
        tokio::sync::mpsc::unbounded_channel::<FileDiffRequest>();
    let (file_insight_tx, file_insight_task_rx) =
        tokio::sync::mpsc::unbounded_channel::<FileInsightRequest>();
    let (merge_tx, merge_task_rx) = tokio::sync::mpsc::unbounded_channel::<MergeRequest>();
    let (log_page_tx, log_page_task_rx) =
        tokio::sync::mpsc::unbounded_channel::<gitpoulpi_app::graph::LogPageRequest>();
    let (outcome_tx, outcome_rx) = outcome_queue::channel();
    let (action_error_tx, error_rx) = std_mpsc::channel();
    let activity = Arc::new(crate::activity::Activity::default());
    let keep: Vec<Box<dyn std::any::Any + Send>> = vec![
        Box::new(commit_files_tx),
        Box::new(working_diff_tx),
        Box::new(file_insight_tx),
        Box::new(merge_tx),
        Box::new(log_page_tx),
    ];
    let looped = TEST_POLL_INTERVAL.scope(
        poll,
        link_loop_with_port(
            endpoint,
            session.to_string(),
            repo,
            LinkChannels {
                manual_refresh_rx,
                action_rx,
                commit_files_task_rx,
                working_diff_task_rx,
                file_insight_task_rx,
                merge_task_rx,
                outcome_tx,
                action_error_tx,
                action_message_tx: std_mpsc::channel().0,
                push_rejected_tx: std_mpsc::channel().0,
                autostash_tx: std_mpsc::channel().0,
                commit_files_out_tx: std_mpsc::channel().0,
                working_diff_out_tx: std_mpsc::channel().0,
                file_insight_out_tx: std_mpsc::channel().0,
                merge_out_tx: std_mpsc::channel().0,
                log_page_task_rx,
                log_page_out_tx: std_mpsc::channel().0,
                stats_worker: None,
                split_worker: None,
                log_depth: Arc::new(AtomicUsize::new(0)),
                log_filter: Default::default(),
                lfs_gate: Default::default(),
                activity: Arc::clone(&activity),
            },
            Default::default(),
        ),
    );
    let link = LinkGuard::spawn(async move {
        match provisional_after {
            Some(after) => {
                super::log_first::TEST_PROVISIONAL_AFTER
                    .scope(after, looped)
                    .await
            }
            None => looped.await,
        }
    });
    TestLink {
        link,
        action_tx,
        outcome_rx,
        error_rx,
        activity,
        _manual: manual_refresh_tx,
        _keep: keep,
    }
}

pub(super) async fn recv_within(rx: &OutcomeReceiver, limit: Duration) -> Option<RefreshOutcome> {
    let started = Instant::now();
    loop {
        match rx.try_recv() {
            Ok(outcome) => return Some(outcome),
            Err(std_mpsc::TryRecvError::Empty) if started.elapsed() < limit => {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            Err(_) => return None,
        }
    }
}

// ---------------------------------------------------------------------------
// The guard
// ---------------------------------------------------------------------------

/// A network action costs one refresh: the daemon answers, then sends its
/// `RepoChanged`, and the refresh that event starts is delivered. Before,
/// the action's end moved the generation when the link loop got round to
/// it, which raced with the event: about half the time the event's refresh
/// had already started, was dropped as stale when it finished, and ran
/// again (twice the reads, the Log of 5,000 commits twice). A fake daemon
/// answers `FetchAll` and pushes the event in the same write, and answers
/// `Log` after 30 ms so a rerun is a second request; twelve fetches, each
/// must cause exactly one `Log`. Falsified by moving the generation in
/// `Activity::end` again (and not in `Activity::answered`): it fails within
/// a few fetches.
#[tokio::test]
async fn a_network_action_costs_one_refresh() {
    let fixture = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .build();
    let repo = fixture.repo_ref();
    let repo_id = repo.id.clone();
    let logs = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    {
        let logs = Arc::clone(&logs);
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (mut read_half, write_half) = stream.into_split();
            let write_half = Arc::new(AsyncMutex::new(write_half));
            while let Ok(Some(request)) = read_message::<_, Request>(&mut read_half).await {
                let write_half = Arc::clone(&write_half);
                let logs = Arc::clone(&logs);
                let repo_id = repo_id.clone();
                tokio::spawn(async move {
                    if request.command == OperationKind::Log {
                        logs.fetch_add(1, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(30)).await;
                    }
                    let result = match request.command {
                        OperationKind::Hello | OperationKind::LfsStatus => {
                            Err(gitpoulpi_ipc::ResponseError {
                                message: "not in this fake".into(),
                                unsupported: true,
                                kind: None,
                                detail: None,
                                context: None,
                                auth_required: false,
                            })
                        }
                        OperationKind::Status => {
                            Ok(serde_json::to_value(WorkingTree::default()).unwrap())
                        }
                        OperationKind::Log => {
                            Ok(serde_json::to_value(CommitGraph::default()).unwrap())
                        }
                        OperationKind::FetchAll => Ok(serde_json::to_value(
                            gitpoulpi_core::domain::FetchOutcome::default(),
                        )
                        .unwrap()),
                        OperationKind::SshCommand
                        | OperationKind::RebaseState
                        | OperationKind::OperationState
                        | OperationKind::IndexLock => Ok(serde_json::Value::Null),
                        OperationKind::RepoConfig => Ok(serde_json::json!({})),
                        OperationKind::JournalState => Ok(serde_json::to_value(
                            gitpoulpi_core::domain::JournalState::default(),
                        )
                        .unwrap()),
                        _ => Ok(serde_json::json!([])),
                    };
                    let fetched = request.command == OperationKind::FetchAll;
                    let mut write = write_half.lock().await;
                    let reply = ServerMessage::Response(Response {
                        request_id: request.id,
                        result,
                        warnings: Vec::new(),
                        trace: None,
                    });
                    write_message(&mut *write, &reply).await.unwrap();
                    // What the daemon's writer does: the answer, then the
                    // event, back to back.
                    if fetched {
                        let event = ServerMessage::Event(Event::RepoChanged {
                            repo: repo_id,
                            scope: ChangeScope::REFS | ChangeScope::LOG,
                        });
                        write_message(&mut *write, &event).await.unwrap();
                    }
                });
            }
        });
    }
    let t = start_link_polling(
        gitpoulpi_ipc::Endpoint::new(port, None),
        "one-refresh-test",
        repo,
        Duration::from_secs(3600),
    );
    assert!(recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .is_some());
    assert!(recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .is_some());
    for n in 0..12 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        while t.outcome_rx.try_recv().is_ok() {}
        let before = logs.load(Ordering::SeqCst);
        t.action_tx.send((None, Action::FetchAll)).unwrap();
        let outcome = recv_within(&t.outcome_rx, Duration::from_secs(30))
            .await
            .expect("the refresh after the fetch");
        assert!(outcome.scope.intersects(ChangeScope::LOG));
        // A dropped refresh's rerun would be under way by now.
        tokio::time::sleep(Duration::from_millis(150)).await;
        let sent = logs.load(Ordering::SeqCst) - before;
        assert_eq!(sent, 1, "fetch {n}: {sent} Log reads for one fetch");
        if let Ok(e) = t.error_rx.try_recv() {
            panic!("fetch {n}: {e}");
        }
    }
    t.link.stop().await;
}

/// A change that cannot touch the working tree or the index (a branch
/// delete: `RepoChanged` with the refs and the log) refreshes without a
/// status read; one that can (a stage) still reads it. A fake daemon counts
/// the `Status` requests and answers every mutation with the scope the real
/// one gives. Falsified by sending the status read whatever the scope
/// (`collect_refresh`): the branch delete's refresh reads it.
#[tokio::test]
async fn a_ref_only_change_reads_no_status() {
    let fixture = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .build();
    let repo = fixture.repo_ref();
    let repo_id = repo.id.clone();
    let statuses = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    {
        let statuses = Arc::clone(&statuses);
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (mut read_half, write_half) = stream.into_split();
            let write_half = Arc::new(AsyncMutex::new(write_half));
            while let Ok(Some(request)) = read_message::<_, Request>(&mut read_half).await {
                let write_half = Arc::clone(&write_half);
                let statuses = Arc::clone(&statuses);
                let repo_id = repo_id.clone();
                tokio::spawn(async move {
                    let scope = match request.command {
                        OperationKind::BranchDelete => {
                            Some(OperationKind::BranchDelete.traits().scope)
                        }
                        OperationKind::StageAll => Some(OperationKind::StageAll.traits().scope),
                        _ => None,
                    };
                    let result = match request.command {
                        OperationKind::Hello | OperationKind::LfsStatus => {
                            Err(gitpoulpi_ipc::ResponseError {
                                message: "not in this fake".into(),
                                unsupported: true,
                                kind: None,
                                detail: None,
                                context: None,
                                auth_required: false,
                            })
                        }
                        OperationKind::Status => {
                            statuses.fetch_add(1, Ordering::SeqCst);
                            Ok(serde_json::to_value(WorkingTree::default()).unwrap())
                        }
                        OperationKind::Log => {
                            Ok(serde_json::to_value(CommitGraph::default()).unwrap())
                        }
                        OperationKind::BranchDelete | OperationKind::StageAll => {
                            Ok(serde_json::Value::Null)
                        }
                        OperationKind::SshCommand
                        | OperationKind::RebaseState
                        | OperationKind::OperationState
                        | OperationKind::IndexLock => Ok(serde_json::Value::Null),
                        OperationKind::RepoConfig => Ok(serde_json::json!({})),
                        OperationKind::JournalState => Ok(serde_json::to_value(
                            gitpoulpi_core::domain::JournalState::default(),
                        )
                        .unwrap()),
                        _ => Ok(serde_json::json!([])),
                    };
                    let mut write = write_half.lock().await;
                    let reply = ServerMessage::Response(Response {
                        request_id: request.id,
                        result,
                        warnings: Vec::new(),
                        trace: None,
                    });
                    write_message(&mut *write, &reply).await.unwrap();
                    if let Some(scope) = scope {
                        let event = ServerMessage::Event(Event::RepoChanged {
                            repo: repo_id,
                            scope,
                        });
                        write_message(&mut *write, &event).await.unwrap();
                    }
                });
            }
        });
    }
    let t = start_link_polling(
        gitpoulpi_ipc::Endpoint::new(port, None),
        "status-scope-test",
        repo,
        Duration::from_secs(3600),
    );
    // The first load's two outcomes.
    for _ in 0..2 {
        assert!(recv_within(&t.outcome_rx, Duration::from_secs(30))
            .await
            .is_some());
    }
    let after = |action: Action| {
        let statuses = Arc::clone(&statuses);
        let t = &t;
        async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            while t.outcome_rx.try_recv().is_ok() {}
            let before = statuses.load(Ordering::SeqCst);
            t.action_tx.send((None, action)).unwrap();
            let outcome = recv_within(&t.outcome_rx, Duration::from_secs(30))
                .await
                .expect("the refresh after the action");
            tokio::time::sleep(Duration::from_millis(100)).await;
            (outcome.scope, statuses.load(Ordering::SeqCst) - before)
        }
    };
    let (scope, reads) = after(Action::BranchDelete("old".into())).await;
    assert!(!scope.intersects(STATUS_SCOPE), "{scope:?}");
    assert_eq!(reads, 0, "a branch delete read the status");
    let (_, reads) = after(Action::StageAll).await;
    assert_eq!(reads, 1, "a stage must read the status");
    t.link.stop().await;
}

// ---------------------------------------------------------------------------
// The bench
// ---------------------------------------------------------------------------

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A linear `main` of `commits` commits (one file edited each), 20 `topic-N`
/// branches along it, pushed to a bare `origin`, plus: `ahead` one commit
/// ahead of its upstream (to push), `behind` one commit behind its upstream
/// (to fast-forward).
fn build_big_fixture(root: &Path, commits: usize) -> (PathBuf, PathBuf) {
    let work = root.join("work");
    let bare = root.join("origin.git");
    std::fs::create_dir_all(&work).unwrap();
    git(&work, &["init", "-q", "-b", "main"]);
    git(&work, &["config", "user.name", "Bench"]);
    git(&work, &["config", "user.email", "bench@example.invalid"]);
    let mut stream = String::new();
    for i in 1..=commits {
        let msg = format!("commit {i}");
        let body = format!("line {i}\n");
        stream.push_str(&format!(
            "commit refs/heads/main\nmark :{i}\ncommitter Bench <bench@example.invalid> {} +0000\ndata {}\n{msg}\n",
            1_600_000_000 + i * 60,
            msg.len() + 1
        ));
        if i > 1 {
            stream.push_str(&format!("from :{}\n", i - 1));
        }
        stream.push_str(&format!(
            "M 100644 inline f{}.txt\ndata {}\n{body}\n",
            i % 50,
            body.len()
        ));
        if i % (commits / 20).max(1) == 0 {
            stream.push_str(&format!("reset refs/heads/topic-{}\nfrom :{i}\n\n", i));
        }
    }
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(&work)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write as _;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    git(&work, &["reset", "-q", "--hard", "main"]);
    git(root, &["init", "-q", "--bare", "origin.git"]);
    git(&work, &["remote", "add", "origin", bare.to_str().unwrap()]);
    git(&work, &["push", "-q", "origin", "--all"]);
    git(&work, &["fetch", "-q", "origin"]);
    git(
        &work,
        &["branch", "-q", "--set-upstream-to=origin/main", "main"],
    );
    // `ahead`: one commit more than origin/ahead.
    git(&work, &["branch", "-q", "ahead", "main"]);
    git(&work, &["push", "-q", "-u", "origin", "ahead"]);
    git(&work, &["checkout", "-q", "ahead"]);
    std::fs::write(work.join("ahead.txt"), "ahead\n").unwrap();
    git(&work, &["add", "ahead.txt"]);
    git(&work, &["commit", "-q", "-m", "ahead"]);
    // `behind`: origin/behind is one commit further.
    git(&work, &["branch", "-q", "behind", "main"]);
    git(&work, &["checkout", "-q", "behind"]);
    std::fs::write(work.join("behind.txt"), "behind\n").unwrap();
    git(&work, &["add", "behind.txt"]);
    git(&work, &["commit", "-q", "-m", "behind"]);
    git(&work, &["push", "-q", "-u", "origin", "behind"]);
    git(&work, &["reset", "-q", "--hard", "HEAD~1"]);
    git(&work, &["checkout", "-q", "main"]);
    git(&work, &["gc", "-q"]);
    (work, bare)
}

fn has_ref(outcome: &RefreshOutcome, pred: impl Fn(&Ref) -> bool) -> Option<bool> {
    outcome
        .refs_result
        .as_ref()
        .ok()
        .map(|refs| refs.iter().any(pred))
}

fn local(name: &str) -> impl Fn(&Ref) -> bool + '_ {
    move |r| matches!(&r.kind, gitpoulpi_core::domain::RefKind::LocalBranch { name: n } if n == name)
}

fn remote(name: &str) -> impl Fn(&Ref) -> bool + '_ {
    move |r| matches!(&r.kind, gitpoulpi_core::domain::RefKind::RemoteBranch { name: n, .. } if n == name)
}

/// The lines the timing log gained since `mark` bytes.
fn timing_since(mark: u64) -> Vec<String> {
    let text = std::fs::read(gitpoulpi_ipc::timing::log_path()).unwrap_or_default();
    let start = (mark as usize).min(text.len());
    String::from_utf8_lossy(&text[start..])
        .lines()
        .map(str::to_string)
        .collect()
}

fn timing_len() -> u64 {
    std::fs::metadata(gitpoulpi_ipc::timing::log_path())
        .map(|m| m.len())
        .unwrap_or(0)
}

struct Scenario {
    name: &'static str,
    /// Run just before the action is sent (a commit stages a file first).
    prepare: Option<Box<dyn Fn()>>,
    action: Action,
    /// Whether a delivered outcome shows the action's result.
    done: Box<dyn Fn(&RefreshOutcome) -> bool>,
}

fn scenarios(work: &Path) -> Vec<Scenario> {
    let ahead_tip = git(work, &["rev-parse", "ahead"]);
    let ahead_tip = ahead_tip.trim().to_string();
    let behind_target = git(work, &["rev-parse", "origin/behind"]);
    let behind_target = Oid::from_hex(behind_target.trim()).unwrap();
    let pushed = move |o: &RefreshOutcome| {
        o.refs_result.as_ref().is_ok_and(|refs| {
            refs.iter()
                .any(|r| remote("ahead")(r) && r.target.to_string() == ahead_tip)
        })
    };
    let ff = move |o: &RefreshOutcome| {
        o.refs_result.as_ref().is_ok_and(|refs| {
            refs.iter()
                .any(|r| local("behind")(r) && r.target == behind_target)
        })
    };
    vec![
        Scenario {
            // On `main`, which `ahead` and `behind` grow from: the new commit
            // is not on top of the Log, so it is a full read (proof fails).
            name: "commit under other branches",
            prepare: Some(Box::new({
                let work = work.to_path_buf();
                move || {
                    std::fs::write(work.join("bench-commit.txt"), "bench\n").unwrap();
                    git(&work, &["add", "bench-commit.txt"]);
                }
            })),
            action: Action::Commit {
                message: "bench commit".into(),
                amend: false,
                no_verify: true,
                push: false,
            },
            done: Box::new(|o| {
                o.log_result
                    .as_ref()
                    .is_ok_and(|g| g.nodes.first().is_some_and(|n| n.summary == "bench commit"))
            }),
        },
        Scenario {
            name: "delete local branch",
            prepare: None,
            action: Action::BranchDelete("topic-250".into()),
            done: Box::new(|o| has_ref(o, local("topic-250")) == Some(false)),
        },
        Scenario {
            name: "delete remote branch (network)",
            prepare: None,
            action: Action::BranchDeleteRemote {
                remote: "origin".into(),
                name: "topic-500".into(),
                and_local: None,
            },
            done: Box::new(|o| has_ref(o, remote("topic-500")) == Some(false)),
        },
        Scenario {
            name: "push (network)",
            prepare: None,
            action: Action::Push {
                remote: "origin".into(),
                opts: PushOptions {
                    branch: Some("ahead".into()),
                    ..Default::default()
                },
            },
            done: Box::new(pushed),
        },
        Scenario {
            name: "fast-forward",
            prepare: None,
            action: Action::FastForward {
                branch: "behind".into(),
                target: behind_target,
                target_label: "origin/behind".into(),
                checkout: false,
                commits: 1,
            },
            done: Box::new(ff),
        },
        Scenario {
            // On a branch whose tip is the newest commit: the usual case,
            // the new commit is put on top of the held Log.
            name: "commit on the newest tip",
            prepare: Some(Box::new({
                let work = work.to_path_buf();
                move || {
                    git(&work, &["checkout", "-q", "-b", "fresh", "main"]);
                    git(
                        &work,
                        &["commit", "-q", "--allow-empty", "-m", "fresh base"],
                    );
                    std::thread::sleep(Duration::from_millis(1100));
                    std::fs::write(work.join("fresh.txt"), "fresh\n").unwrap();
                    git(&work, &["add", "fresh.txt"]);
                }
            })),
            action: Action::Commit {
                message: "fresh commit".into(),
                amend: false,
                no_verify: true,
                push: false,
            },
            done: Box::new(|o| {
                o.log_result
                    .as_ref()
                    .is_ok_and(|g| g.nodes.first().is_some_and(|n| n.summary == "fresh commit"))
            }),
        },
    ]
}

async fn bench_one(backend: Arc<dyn GitBackend>, label: &str, commits: usize) {
    let root = tempfile::tempdir().unwrap();
    let (work, _bare) = build_big_fixture(root.path(), commits);
    let repo = RepoRef::from_root(&work);
    let session = format!("refresh-bench-{label}");
    let daemon = gitpoulpi_daemon::Daemon::new(&session);
    let handle = daemon.spawn(backend).await.unwrap();
    let t = start_link(handle.endpoint(), &session, repo);
    let first = recv_within(&t.outcome_rx, Duration::from_secs(60)).await;
    assert!(first.is_some(), "first load");
    let _ = recv_within(&t.outcome_rx, Duration::from_secs(60)).await;
    // Settle: the first load's follow-ups and one poll.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    while t.outcome_rx.try_recv().is_ok() {}

    let only = std::env::var("BENCH_ONLY").unwrap_or_default();
    for scenario in scenarios(&work) {
        if !scenario.name.contains(only.as_str()) {
            continue;
        }
        if let Some(prepare) = &scenario.prepare {
            prepare();
            // The poll that sees the staged file, out of the window.
            tokio::time::sleep(Duration::from_millis(2500)).await;
            while t.outcome_rx.try_recv().is_ok() {}
        }
        // Right after a poll, so the 2 s poll does not land in the window.
        let mark = timing_len();
        let spawns_before = gitpoulpi_cli_backend::total_spawn_count();
        let sent = Instant::now();
        t.action_tx.send((None, scenario.action.clone())).unwrap();
        let mut delivered = 0;
        let mut shown = None;
        let deadline = Duration::from_secs(20);
        while sent.elapsed() < deadline {
            let Some(outcome) = recv_within(&t.outcome_rx, deadline).await else {
                break;
            };
            delivered += 1;
            if (scenario.done)(&outcome) {
                shown = Some(sent.elapsed());
                if let Some(trace) = &outcome.trace {
                    for step in &trace.steps {
                        println!(
                            "    step {:?} {} ms {:?}",
                            step.command,
                            step.ms,
                            step.parts()
                        );
                    }
                }
                break;
            }
        }
        if let Ok(e) = t.error_rx.try_recv() {
            panic!("{}: {e}", scenario.name);
        }
        // Anything else the action caused (a second refresh) shows up here.
        tokio::time::sleep(Duration::from_millis(400)).await;
        let spawned = gitpoulpi_cli_backend::total_spawn_count() - spawns_before;
        let lines = timing_since(mark);
        let refreshes = lines
            .iter()
            .filter(|l| l.contains(" all eight queries "))
            .count();
        let mutation = lines
            .iter()
            .find(|l| (l.contains("exclusive:") || l.contains("transfer:")) && !l.contains(" Log "))
            .cloned()
            .unwrap_or_default();
        let ran_ms = mutation
            .rsplit("ran ")
            .next()
            .and_then(|s| s.trim_end_matches("ms").parse::<f64>().ok())
            .unwrap_or(0.0);
        let shown_ms = shown.map(|d| d.as_secs_f64() * 1000.0);
        println!(
            "{label:7} {:32} submit->shown {:>8} | daemon op {:>7.1} ms | completion->shown {:>8} | refreshes run {} | outcomes {} | git processes {}",
            scenario.name,
            shown_ms.map_or("never".into(), |ms| format!("{ms:.1} ms")),
            ran_ms,
            shown_ms.map_or("-".into(), |ms| format!("{:.1} ms", ms - ran_ms)),
            refreshes,
            delivered + std::iter::from_fn(|| t.outcome_rx.try_recv().ok()).count(),
            spawned,
        );
        for line in lines
            .iter()
            .filter(|l| std::env::var_os("BENCH_VERBOSE").is_some() || l.contains(" all eight "))
        {
            println!("    {line}");
        }
        tokio::time::sleep(Duration::from_millis(2100)).await;
        while t.outcome_rx.try_recv().is_ok() {}
    }
    t.link.stop().await;
    handle.shutdown().await.unwrap();
}

/// Submit to "the outcome shows it", per action and backend. Report only.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "bench: release build, run alone with --nocapture"]
async fn refresh_after_action_bench() {
    let tmp = tempfile::tempdir().unwrap();
    // The timing log of this process only (read once per process).
    std::env::set_var("TMPDIR", tmp.path());
    std::env::set_var("TMP", tmp.path());
    std::env::set_var("TEMP", tmp.path());
    std::env::set_var(gitpoulpi_ipc::timing::ENV, "1");
    // The breakdown of the refresh that shows each result.
    set_git_timings(std::env::var_os("BENCH_TRACE").is_some());
    let commits = std::env::var("BENCH_COMMITS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5000);
    let rounds = std::env::var("BENCH_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2);
    for round in 0..rounds {
        println!("-- round {round}, {commits} commits");
        bench_one(
            Arc::new(gitpoulpi_git2_backend::Git2Backend::new()),
            "git2",
            commits,
        )
        .await;
        bench_one(
            Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
            "system",
            commits,
        )
        .await;
    }
}

/// An idle repository, polled while the frontend never looks (a window left
/// open overnight, woken by nothing): the refreshes that read nothing new
/// must not pile up, each holding the whole Log. A fake daemon answers every
/// poll the same, with a Log of 200 commits, and counts the polls; the link
/// polls every 10 ms, and once the first load is taken nothing is taken for
/// 60 polls. What waits then is one refresh, the newest, which still holds
/// the Log and says it read the refs. Falsified by queueing a quiet refresh
/// behind the others (`OutcomeSender::send_quiet` sending on the channel):
/// about 60 wait.
#[tokio::test]
async fn an_idle_poll_does_not_pile_up_while_the_frontend_does_not_look() {
    let fixture = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .build();
    let repo = fixture.repo_ref();
    let nodes = (0..200u8)
        .map(|n| gitpoulpi_core::domain::CommitNode {
            id: Oid([n; 20]),
            parents: Vec::new(),
            summary: format!("commit {n}"),
            message: format!("commit {n}"),
            author_name: "A".into(),
            author_email: "a@example.com".into(),
            timestamp: i64::from(n),
            refs: Vec::new(),
        })
        .collect();
    let graph = serde_json::to_value(CommitGraph { nodes }).unwrap();
    let logs = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    {
        let logs = Arc::clone(&logs);
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (mut read_half, write_half) = stream.into_split();
            let write_half = Arc::new(AsyncMutex::new(write_half));
            while let Ok(Some(request)) = read_message::<_, Request>(&mut read_half).await {
                let write_half = Arc::clone(&write_half);
                let logs = Arc::clone(&logs);
                let graph = graph.clone();
                tokio::spawn(async move {
                    let result = match request.command {
                        OperationKind::Hello | OperationKind::LfsStatus => {
                            Err(gitpoulpi_ipc::ResponseError {
                                message: "not in this fake".into(),
                                unsupported: true,
                                kind: None,
                                detail: None,
                                context: None,
                                auth_required: false,
                            })
                        }
                        OperationKind::Status => {
                            Ok(serde_json::to_value(WorkingTree::default()).unwrap())
                        }
                        OperationKind::Log => {
                            logs.fetch_add(1, Ordering::SeqCst);
                            Ok(graph)
                        }
                        OperationKind::SshCommand
                        | OperationKind::RebaseState
                        | OperationKind::OperationState
                        | OperationKind::IndexLock => Ok(serde_json::Value::Null),
                        OperationKind::RepoConfig => Ok(serde_json::json!({})),
                        OperationKind::JournalState => Ok(serde_json::to_value(
                            gitpoulpi_core::domain::JournalState::default(),
                        )
                        .unwrap()),
                        _ => Ok(serde_json::json!([])),
                    };
                    let mut write = write_half.lock().await;
                    let reply = ServerMessage::Response(Response {
                        request_id: request.id,
                        result,
                        warnings: Vec::new(),
                        trace: None,
                    });
                    write_message(&mut *write, &reply).await.unwrap();
                });
            }
        });
    }
    let t = start_link_polling(
        gitpoulpi_ipc::Endpoint::new(port, None),
        "idle-poll-test",
        repo,
        Duration::from_millis(10),
    );
    let polls_reach = |n: usize| {
        let logs = Arc::clone(&logs);
        async move {
            let started = Instant::now();
            while logs.load(Ordering::SeqCst) < n {
                assert!(
                    started.elapsed() < Duration::from_secs(60),
                    "the link polls ({} Log reads)",
                    logs.load(Ordering::SeqCst)
                );
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            logs.load(Ordering::SeqCst)
        }
    };
    // The first load and the polls right after it are news; taken once.
    let seen = polls_reach(10).await;
    let first: Vec<RefreshOutcome> = t.outcome_rx.try_iter().collect();
    assert!(!first.is_empty(), "the first load");
    // From now on every poll reads the same: nothing is taken for 60 polls.
    let polls = polls_reach(seen + 60).await - seen;
    let waiting: Vec<RefreshOutcome> = t.outcome_rx.try_iter().collect();
    assert_eq!(
        waiting.len(),
        1,
        "{} refreshes wait after {polls} idle polls",
        waiting.len()
    );
    let last = waiting.last().expect("the newest refresh is still there");
    assert_eq!(
        last.log_result.as_ref().map(|g| g.nodes.len()).ok(),
        Some(200)
    );
    assert!(last.scope.intersects(ChangeScope::REFS | ChangeScope::LOG));
    // Everything was taken, and the next poll is there again.
    assert!(t.outcome_rx.try_recv().is_err());
    assert!(recv_within(&t.outcome_rx, Duration::from_secs(10))
        .await
        .is_some());
    t.link.stop().await;
}
