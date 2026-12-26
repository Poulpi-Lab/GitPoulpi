//! The race of the first load's Log, over the real link and a fake daemon that holds the exact page
//! back until the test lets it go (no sleeps stand in for the walk): the provisional page is the first
//! outcome, the polls and a mutation in between read no second walk, the exact page lands as an outcome
//! of its own, and a failed exact page ends exact too.

use super::refresh_timing_tests::{recv_within, start_link_with_deadline, TestLink};
use super::*;
use std::sync::atomic::AtomicBool;

fn node(n: u8, summary: &str) -> gitpoulpi_core::domain::CommitNode {
    gitpoulpi_core::domain::CommitNode {
        id: gitpoulpi_core::domain::Oid([n; 20]),
        parents: Vec::new(),
        summary: summary.into(),
        message: summary.into(),
        author_name: "T".into(),
        author_email: "t@example.com".into(),
        timestamp: 1_700_000_000 + i64::from(n),
        refs: Vec::new(),
    }
}

/// What the fake daemon counts and holds.
#[derive(Default)]
struct Fake {
    /// Log requests for the exact page, and for the provisional one.
    exact_logs: AtomicUsize,
    quick_logs: AtomicUsize,
    /// The exact page waits for this to be set; set at the start for a daemon that is fast.
    released: tokio::sync::watch::Sender<bool>,
    /// The first exact request answers with an error (a link failure while the page was pending).
    fail_first_exact: AtomicBool,
}

impl Fake {
    fn new(released: bool) -> Arc<Fake> {
        Arc::new(Fake {
            released: tokio::sync::watch::channel(released).0,
            ..Fake::default()
        })
    }
}

/// A daemon answering the reads of a first load. `StageAll` is a mutation answered with the event the
/// real daemon sends.
async fn serve(fake: Arc<Fake>, repo_id: gitpoulpi_core::domain::RepoId) -> u16 {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (mut read_half, write_half) = stream.into_split();
        let write_half = Arc::new(AsyncMutex::new(write_half));
        while let Ok(Some(request)) = read_message::<_, Request>(&mut read_half).await {
            let (write_half, fake, repo_id) =
                (Arc::clone(&write_half), Arc::clone(&fake), repo_id.clone());
            tokio::spawn(async move {
                let mut scope = None;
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
                        let quick = request
                            .args
                            .get("opts")
                            .and_then(|o| o.get("provisional"))
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false);
                        if quick {
                            fake.quick_logs.fetch_add(1, Ordering::SeqCst);
                            Ok(serde_json::to_value(CommitGraph {
                                nodes: vec![node(1, "provisional one"), node(2, "provisional two")],
                            })
                            .unwrap())
                        } else {
                            let nth = fake.exact_logs.fetch_add(1, Ordering::SeqCst);
                            let mut released = fake.released.subscribe();
                            let _ = released.wait_for(|r| *r).await;
                            if nth == 0 && fake.fail_first_exact.load(Ordering::SeqCst) {
                                Err(gitpoulpi_ipc::ResponseError {
                                    message: "the walk failed".into(),
                                    unsupported: false,
                                    kind: None,
                                    detail: None,
                                    context: None,
                                    auth_required: false,
                                })
                            } else {
                                Ok(serde_json::to_value(CommitGraph {
                                    nodes: vec![node(3, "exact one"), node(1, "provisional one")],
                                })
                                .unwrap())
                            }
                        }
                    }
                    OperationKind::StageAll => {
                        scope = Some(OperationKind::StageAll.traits().scope);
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
    port
}

async fn open(
    fake: &Arc<Fake>,
    session: &str,
    deadline: Duration,
) -> (TestLink, gitpoulpi_testkit::FixtureRepo) {
    let fixture = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .build();
    let repo = fixture.repo_ref();
    let port = serve(Arc::clone(fake), repo.id.clone()).await;
    let link = start_link_with_deadline(
        gitpoulpi_ipc::Endpoint::new(port, None),
        session,
        repo,
        Duration::from_secs(3600),
        Some(deadline),
    );
    (link, fixture)
}

fn summaries(outcome: &RefreshOutcome) -> Vec<String> {
    outcome
        .log_result
        .as_ref()
        .map(|g| g.nodes.iter().map(|n| n.summary.clone()).collect())
        .unwrap_or_default()
}

/// The provisional page is the first outcome; nothing reads the Log while the exact page is held, whether
/// a poll (`manual refresh`) or a mutation asks; the exact page lands as an outcome of its own, with the
/// Log's scope. Falsified by taking the `park::without_log` strip out of `collect_refresh` (a second
/// exact request starts and the held answer blocks the refresh that asked for it).
#[tokio::test]
async fn the_provisional_page_comes_first_and_the_exact_one_lands_as_its_own_outcome() {
    let fake = Fake::new(false);
    let (t, _fixture) = open(&fake, "log-first-race", Duration::from_millis(40)).await;
    let first = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the first outcome");
    assert!(
        first.log_provisional,
        "the first page is the provisional one"
    );
    assert_eq!(summaries(&first), ["provisional one", "provisional two"]);

    // A poll and a mutation while the exact page is held: refreshes, but no Log read.
    t._manual.send(()).unwrap();
    t.action_tx.send((None, Action::StageAll)).unwrap();
    let mut seen = 0;
    while let Some(outcome) = recv_within(&t.outcome_rx, Duration::from_millis(500)).await {
        assert!(
            !outcome.scope.intersects(ChangeScope::LOG) || outcome.read_hashes.log.is_none(),
            "a refresh read the Log while the exact page was pending"
        );
        seen += 1;
    }
    assert!(seen >= 1, "the poll or the mutation refreshed");
    assert_eq!(
        fake.exact_logs.load(Ordering::SeqCst),
        1,
        "one walk of the history, not one per refresh"
    );
    assert_eq!(fake.quick_logs.load(Ordering::SeqCst), 1);

    // The exact page lands.
    fake.released.send(true).unwrap();
    let exact = loop {
        let outcome = recv_within(&t.outcome_rx, Duration::from_secs(30))
            .await
            .expect("the outcome of the exact page");
        if outcome.read_exact_log() {
            break outcome;
        }
    };
    assert!(exact.scope.intersects(ChangeScope::LOG));
    assert_eq!(summaries(&exact), ["exact one", "provisional one"]);
    // The read that follows the landing asks again, with the etag of the answer it holds (the real
    // daemon says "not modified"): one request, not a walk per refresh.
    assert!(fake.exact_logs.load(Ordering::SeqCst) <= 2);
    t.link.stop().await;
}

/// The exact page fails while the provisional one is on screen (a lost link, a failed walk): the page is
/// read again and the window ends on the exact one, not on the provisional one for good.
#[tokio::test]
async fn a_failed_exact_page_is_read_again_and_ends_exact() {
    let fake = Fake::new(false);
    fake.fail_first_exact.store(true, Ordering::SeqCst);
    let (t, _fixture) = open(&fake, "log-first-failure", Duration::from_millis(40)).await;
    let first = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the first outcome");
    assert!(first.log_provisional);
    fake.released.send(true).unwrap();
    let exact = loop {
        let outcome = recv_within(&t.outcome_rx, Duration::from_secs(30))
            .await
            .expect("an outcome that ends exact");
        if outcome.read_exact_log() {
            break outcome;
        }
    };
    assert_eq!(summaries(&exact), ["exact one", "provisional one"]);
    assert_eq!(
        fake.exact_logs.load(Ordering::SeqCst),
        2,
        "the failed walk was asked again"
    );
    t.link.stop().await;
}

/// An exact page that answers before the deadline is the first outcome and the quick one is never asked
/// for: what keeps a small repository, and a normal open with a commit-graph file, from a flicker and
/// from the second walk. Falsified by asking for the quick page without waiting for the deadline.
#[tokio::test]
async fn a_fast_exact_page_never_asks_for_the_provisional_one() {
    let fake = Fake::new(true);
    let (t, _fixture) = open(&fake, "log-first-fast", Duration::from_secs(60)).await;
    let first = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the first outcome");
    assert!(!first.log_provisional);
    assert_eq!(summaries(&first), ["exact one", "provisional one"]);
    assert_eq!(fake.quick_logs.load(Ordering::SeqCst), 0);
    t.link.stop().await;
}

/// A link parked while its exact page is still walked (a tab left at once): the page that lands is not
/// kept nor delivered, and resuming ends on the exact one. Falsified by taking the parked check out of
/// the loop's landing arm (the copy of the Log stays for as long as the link is parked).
#[tokio::test]
async fn a_link_parked_before_the_exact_page_lands_keeps_no_copy_and_resumes_exact() {
    let fake = Fake::new(false);
    let (t, _fixture) = open(&fake, "log-first-parked", Duration::from_millis(40)).await;
    let first = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the first outcome");
    assert!(first.log_provisional);
    let park = &t.activity.park;
    // The first load's second half goes by first: a refresh that ends while parked drops the copy too,
    // and would hide a landing that does not.
    while recv_within(&t.outcome_rx, Duration::from_millis(500))
        .await
        .is_some()
    {}
    assert!(park.set(true));
    fake.released.send(true).unwrap();
    while let Some(outcome) = recv_within(&t.outcome_rx, Duration::from_millis(500)).await {
        assert!(!outcome.read_exact_log(), "no Log is read while parked");
    }
    assert!(!park.holds_log(), "no copy of the Log while parked");

    assert!(park.set(false));
    let exact = loop {
        let outcome = recv_within(&t.outcome_rx, Duration::from_secs(30))
            .await
            .expect("the outcome of the exact page");
        if outcome.read_exact_log() {
            break outcome;
        }
    };
    assert_eq!(summaries(&exact), ["exact one", "provisional one"]);
    t.link.stop().await;
}
