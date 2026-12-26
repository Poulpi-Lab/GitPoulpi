//! The link runtime every link shares (`shared_rt`) and a parked link (`park`).

use super::link_guard::LinkGuard;
use super::*;
use std::time::Instant;

const WAIT: Duration = Duration::from_secs(60);

/// A link driven by a test, with the ends the test reads.
struct TestLink {
    link: LinkGuard,
    action_tx: tokio::sync::mpsc::UnboundedSender<(Option<Ticket>, Action)>,
    outcome_rx: OutcomeReceiver,
    activity: Arc<crate::activity::Activity>,
    _manual: tokio::sync::mpsc::UnboundedSender<()>,
    _keep: Vec<Box<dyn std::any::Any + Send>>,
}

/// A link that never polls: whatever it delivers came from a daemon event.
fn event_only_link(endpoint: gitpoulpi_ipc::Endpoint, session: &str, repo: RepoRef) -> TestLink {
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
    let activity = Arc::new(crate::activity::Activity::default());
    let keep: Vec<Box<dyn std::any::Any + Send>> = vec![
        Box::new(commit_files_tx),
        Box::new(working_diff_tx),
        Box::new(file_insight_tx),
        Box::new(merge_tx),
        Box::new(log_page_tx),
    ];
    // The first load is the exact page, however slow the machine: a provisional one adds an outcome of
    // its own (`log_first_tests` parks a link that shows one).
    let link = LinkGuard::spawn(super::log_first::TEST_PROVISIONAL_AFTER.scope(
        Duration::from_secs(3600),
        TEST_POLL_INTERVAL.scope(
            Duration::from_secs(3600),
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
                    action_error_tx: std_mpsc::channel().0,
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
        ),
    ));
    TestLink {
        link,
        action_tx,
        outcome_rx,
        activity,
        _manual: manual_refresh_tx,
        _keep: keep,
    }
}

async fn next_outcome(rx: &OutcomeReceiver, what: &str) -> RefreshOutcome {
    let started = Instant::now();
    loop {
        match rx.try_recv() {
            Ok(outcome) => return outcome,
            Err(std_mpsc::TryRecvError::Empty) if started.elapsed() < WAIT => {
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            Err(e) => panic!("no outcome for {what}: {e:?}"),
        }
    }
}

async fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// Takes outcomes until one satisfies `done`; every one taken is checked by `each`.
async fn outcome_until(
    rx: &OutcomeReceiver,
    what: &str,
    mut each: impl FnMut(&RefreshOutcome),
    done: impl Fn(&RefreshOutcome) -> bool,
) -> RefreshOutcome {
    loop {
        let outcome = next_outcome(rx, what).await;
        each(&outcome);
        if done(&outcome) {
            return outcome;
        }
    }
}

fn fixture() -> gitpoulpi_testkit::FixtureRepo {
    gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .commit("one")
        .unwrap()
        .commit("two")
        .unwrap()
        .build()
}

/// **A parked link keeps hearing the daemon and stops holding the Log.**
/// Link A never polls, so all it delivers comes from the daemon's events.
/// Parked, it drops its copy of the Log; another client's stage and commit
/// still reach it (the status, then HEAD and the refs moved: what a tab mark
/// is made of), read without the Log, which it never holds again while
/// parked. Resumed, it reads the Log at once, the new commit in it.
///
/// Falsified: without the parked check in `Refresher::kick` the commit's
/// refresh reads the Log (red at "the Log is left out"); without the
/// `forget_log` on park the copy stays (red at "the copy goes"); without the
/// refresh on resume nothing is read (times out at "the Log again").
#[tokio::test]
async fn a_parked_link_hears_every_change_without_the_log_and_resume_reads_it_again() {
    let fixture = fixture();
    let repo = fixture.repo_ref();
    let session = "link-park-events";
    let backend: Arc<dyn GitBackend> = Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new());
    let daemon = gitpoulpi_daemon::Daemon::new(session)
        .spawn(backend)
        .await
        .unwrap();
    let a = event_only_link(daemon.endpoint(), session, repo.clone());
    let b = event_only_link(daemon.endpoint(), session, repo.clone());

    let first = next_outcome(&a.outcome_rx, "A's first load").await;
    assert_eq!(first.log_result.as_ref().unwrap().nodes.len(), 2);
    let _ = next_outcome(&b.outcome_rx, "B's first load").await;
    // The first load's second half: past it, A reads nothing until an event.
    let _ = next_outcome(&a.outcome_rx, "A's first load, second half").await;
    let park = &a.activity.park;
    assert!(park.holds_log(), "an unparked link keeps the Log's copy");

    assert!(park.set(true));
    wait_for("the copy goes", || !park.holds_log()).await;

    // Another client stages a file, then commits it.
    std::fs::write(fixture.root().join("new.txt"), "new\n").unwrap();
    b.action_tx
        .send((None, Action::StageFile("new.txt".into())))
        .unwrap();
    let never_the_log = |o: &RefreshOutcome| {
        assert!(
            !o.scope.intersects(ChangeScope::LOG),
            "the Log is left out while parked: {:?}",
            o.scope
        );
    };
    outcome_until(&a.outcome_rx, "the staged file", never_the_log, |o| {
        o.summary.working_tree
    })
    .await;
    b.action_tx
        .send((
            None,
            Action::Commit {
                message: "three".into(),
                amend: false,
                no_verify: true,
                push: false,
            },
        ))
        .unwrap();
    let moved = outcome_until(&a.outcome_rx, "the commit", never_the_log, |o| {
        o.summary.head
    })
    .await;
    assert!(moved.summary.refs || moved.summary.head);
    assert!(!park.holds_log(), "no copy of the Log while parked");

    // Resumed: the Log is read again at once, with the commit.
    assert!(park.set(false));
    let back = outcome_until(
        &a.outcome_rx,
        "the Log again",
        |_| {},
        |o| o.scope.intersects(ChangeScope::LOG),
    )
    .await;
    assert_eq!(back.log_result.as_ref().unwrap().nodes.len(), 3);
    assert!(back.summary.log, "the Log moved while parked");
    assert!(park.holds_log(), "the copy is back");

    a.link.stop().await;
    b.link.stop().await;
    daemon.shutdown().await.unwrap();
}

/// A parked link's poll still reads what can change outside GitPoulpi (a
/// commit made in a shell moves HEAD), without the Log. Over the real
/// `start_at` link and its 2 s poll.
#[test]
fn a_parked_link_polls_without_the_log_and_sees_a_commit_made_in_a_shell() {
    let fixture = fixture();
    let config = tempfile::tempdir().unwrap();
    let port_file = config.path().join("sessions").join("parked-poll.port");
    let link = start_at(
        "parked-poll".into(),
        fixture.repo_ref(),
        Some(port_file),
        super::test_host::host(),
    );
    let first = link.outcome_rx.recv_timeout(WAIT).unwrap();
    assert!(first.log_result.is_ok());
    assert!(!link.is_parked());
    link.park();
    assert!(link.is_parked());
    let started = Instant::now();
    while link.holds_log_copy() {
        assert!(started.elapsed() < WAIT, "the copy goes");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::write(fixture.root().join("shell.txt"), "x\n").unwrap();
    fixture.git(&["add", "shell.txt"]);
    fixture.git(&["commit", "-q", "-m", "from a shell"]);
    loop {
        let outcome = link.outcome_rx.recv_timeout(WAIT).expect("the poll");
        assert!(!outcome.scope.intersects(ChangeScope::LOG), "parked poll");
        if outcome.summary.head {
            break;
        }
    }
    assert!(!link.holds_log_copy());
    link.resume();
    loop {
        let outcome = link.outcome_rx.recv_timeout(WAIT).expect("the resume");
        if outcome.scope.intersects(ChangeScope::LOG) {
            assert_eq!(outcome.log_result.unwrap().nodes.len(), 3);
            break;
        }
    }
    assert!(link.holds_log_copy());
}

/// **Every link of the process runs on one runtime.** Six links at once (six
/// tabs) each get their first refresh, and the process built one link
/// runtime for all of them (it built one per link before, with a worker per
/// core each).
#[test]
fn every_link_runs_on_the_one_shared_runtime() {
    let fixture = fixture();
    let config = tempfile::tempdir().unwrap();
    let port_file = config.path().join("sessions").join("shared.port");
    let links: Vec<_> = (0..6)
        .map(|_| {
            start_at(
                "shared".into(),
                fixture.repo_ref(),
                Some(port_file.clone()),
                super::test_host::host(),
            )
        })
        .collect();
    for (i, link) in links.iter().enumerate() {
        let outcome = link
            .outcome_rx
            .recv_timeout(WAIT)
            .unwrap_or_else(|e| panic!("link {i}: {e}; {:?}", link.failure_rx.try_recv()));
        assert!(outcome.log_result.is_ok(), "link {i}");
    }
    assert_eq!(
        super::shared_rt::RUNTIMES_BUILT.load(Ordering::SeqCst),
        1,
        "one runtime for every link"
    );
}

/// A daemon that answers every request with an empty value, except a fetch,
/// which it never answers (a fetch that takes for ever).
async fn fake_daemon_with_a_hanging_fetch() -> gitpoulpi_ipc::Endpoint {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let (mut read_half, mut write_half) = stream.into_split();
                while let Ok(Some(request)) = read_message::<_, Request>(&mut read_half).await {
                    let result = match request.command {
                        OperationKind::FetchAll => continue,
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
                    let reply = ServerMessage::Response(Response {
                        request_id: request.id,
                        result,
                        warnings: Vec::new(),
                        trace: None,
                    });
                    if write_message(&mut write_half, &reply).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    gitpoulpi_ipc::Endpoint::new(port, None)
}

/// **A link that ends takes its tasks with it**, a fetch still waiting on the
/// daemon included. Its own runtime used to be dropped with it; on the shared
/// one its tasks are aborted when its loop ends, so nothing of a closed window
/// keeps its connection open (a fetch waits up to 15 minutes for its answer).
/// Falsified by leaving out `abort_all` at the link's end: the fetch's task
/// stays.
#[tokio::test]
async fn a_link_that_ends_ends_its_tasks_a_fetch_in_flight_included() {
    let endpoint = fake_daemon_with_a_hanging_fetch().await;
    let fixture = fixture();
    let (manual_refresh_tx, manual_refresh_rx) = tokio::sync::mpsc::unbounded_channel();
    let (action_tx, action_rx) = tokio::sync::mpsc::unbounded_channel();
    let (commit_files_tx, commit_files_task_rx) = tokio::sync::mpsc::unbounded_channel();
    let (working_diff_tx, working_diff_task_rx) = tokio::sync::mpsc::unbounded_channel();
    let (file_insight_tx, file_insight_task_rx) = tokio::sync::mpsc::unbounded_channel();
    let (merge_tx, merge_task_rx) = tokio::sync::mpsc::unbounded_channel();
    let (log_page_tx, log_page_task_rx) = tokio::sync::mpsc::unbounded_channel();
    let (outcome_tx, outcome_rx) = outcome_queue::channel();
    let (failure_tx, _failure_rx) = std_mpsc::channel();
    let activity = Arc::new(crate::activity::Activity::default());
    let link_id = tickets::new_link_id();
    let context = LinkContext::new(
        LinkId::new(link_id),
        fixture.root().to_path_buf(),
        super::test_host::host(),
    );
    let tasks = launch(
        context,
        link_id,
        failure_tx,
        link_loop_with_port(
            endpoint,
            "ends".into(),
            fixture.repo_ref(),
            LinkChannels {
                manual_refresh_rx,
                action_rx,
                commit_files_task_rx,
                working_diff_task_rx,
                file_insight_task_rx,
                merge_task_rx,
                outcome_tx,
                action_error_tx: std_mpsc::channel().0,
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
    let _ = next_outcome(&outcome_rx, "the first load").await;
    action_tx.send((None, Action::FetchAll)).unwrap();
    wait_for("the fetch to be sent", || activity.generation() > 0).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        tasks.live() >= 2,
        "the loop and the fetch run: {}",
        tasks.live()
    );

    // The window goes: every end of its handle is dropped.
    drop((
        manual_refresh_tx,
        action_tx,
        commit_files_tx,
        working_diff_tx,
    ));
    drop((file_insight_tx, merge_tx, log_page_tx));
    wait_for("every task of the link to end", || tasks.live() == 0).await;
}

/// The same over `start_at`: the handle dropped, the link's tasks (the
/// socket reader, the workers) all end.
#[test]
fn dropping_a_link_ends_all_of_its_tasks() {
    let fixture = fixture();
    let config = tempfile::tempdir().unwrap();
    let port_file = config.path().join("sessions").join("ends.port");
    let link = start_at(
        "ends".into(),
        fixture.repo_ref(),
        Some(port_file),
        super::test_host::host(),
    );
    assert!(link.outcome_rx.recv_timeout(WAIT).is_ok());
    let tasks = Arc::clone(&link.tasks);
    assert!(
        tasks.live() >= 3,
        "the loop, the reader and the workers run: {}",
        tasks.live()
    );
    drop(link);
    let started = Instant::now();
    while tasks.live() > 0 {
        assert!(
            started.elapsed() < WAIT,
            "{} task(s) of a dropped link still run",
            tasks.live()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A hook raised from a link's task names that link, on the shared runtime
/// where one worker serves every link: the context rides on the task.
/// Falsified by spawning the commit-files worker with a plain `tokio::spawn`:
/// its answer wakes no link (a detached wake), and the wait times out.
#[test]
fn a_hook_from_a_links_task_names_its_link() {
    use std::sync::Mutex;

    #[derive(Default)]
    struct Seen(Mutex<Vec<(LinkId, std::path::PathBuf)>>);
    struct Recording(Arc<Seen>);
    impl LinkHost for Recording {
        fn wake(&self, link: &LinkContext) {
            // A hook raised off every link (another test's) reaches the host installed last: not
            // this link's.
            if !link.is_detached() {
                self.0
                     .0
                    .lock()
                    .unwrap()
                    .push((link.id(), link.root().to_path_buf()));
            }
        }
        fn before_exit(&self, _: &LinkContext) {}
        fn raise_window(&self, _: &LinkContext) -> Result<String, String> {
            Err(String::new())
        }
        fn ask_sensitive_stage(
            &self,
            _: &LinkContext,
            _: std::path::PathBuf,
            _: Action,
            _: Vec<gitpoulpi_core::privacy::Sensitive>,
            _: Option<Ticket>,
        ) {
        }
        fn on_connected(&self, _: &LinkContext, _: Requester) {}
        fn jobs(&self, _: &LinkContext, _: JobEvent) {}
        fn push_group(&self, _: &LinkContext, _: PushGroupEvent<'_>) {}
        fn report(&self, _: &LinkContext, _: Report<'_>) {}
        fn timing(&self, _: &LinkContext, _: TimingKind, _: &Path, _: String, _: u64) {}
        fn expect_background_fetch(&self, _: &LinkContext) {}
        fn background_fetch_pending(&self, _: &LinkContext) -> bool {
            false
        }
        fn job_label(&self, id: u64) -> String {
            format!("#{id}")
        }
        fn not_cancellable(&self, _: gitpoulpi_core::NotCancellableReason) -> &'static str {
            ""
        }
        fn initial_log_filter(&self, _: &Path) -> gitpoulpi_core::domain::RefFilter {
            Default::default()
        }
        fn undo_key(&self, _: UndoKey) -> String {
            "Ctrl+Z".to_string()
        }
        fn daemon_job_live(&self) -> bool {
            false
        }
        fn is_own_hosting_change(&self, _: &gitpoulpi_ipc::HostingChangeArgs) -> bool {
            false
        }
    }

    let (one, two) = (fixture(), fixture());
    let config = tempfile::tempdir().unwrap();
    let port_file = config.path().join("sessions").join("hooks.port");
    let seen = [Arc::new(Seen::default()), Arc::new(Seen::default())];
    let links: Vec<_> = [&one, &two]
        .iter()
        .zip(&seen)
        .map(|(f, s)| {
            start_at(
                "hooks".into(),
                f.repo_ref(),
                Some(port_file.clone()),
                Arc::new(Recording(Arc::clone(s))),
            )
        })
        .collect();
    for (link, seen) in links.iter().zip(&seen) {
        let first = link.outcome_rx.recv_timeout(WAIT).unwrap();
        let head = first.log_result.unwrap().nodes[0].id;
        // The first load's second half wakes the host too: past it, the link is quiet until its
        // first poll (2 s), so the next wake is the worker's.
        assert!(link.outcome_rx.recv_timeout(WAIT).is_ok());
        std::thread::sleep(Duration::from_millis(200));
        // The commit-files worker is a task the link spawned: its answer wakes the link's own host.
        let before = seen.0.lock().unwrap().len();
        link.request_commit_files(head, false);
        let answer = link.commit_files_rx.recv_timeout(WAIT).unwrap();
        assert_eq!(answer.commit, head);
        let started = Instant::now();
        while seen.0.lock().unwrap().len() <= before {
            // Within a second: the next wake after that would be the first poll's.
            assert!(
                started.elapsed() < Duration::from_secs(1),
                "the worker's answer woke the link's host"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    for (link, seen) in links.iter().zip(&seen) {
        for (id, root) in seen.0.lock().unwrap().iter() {
            assert_eq!(*id, link.id(), "a wake named another link");
            assert_eq!(root, link.context().root());
        }
    }
}
