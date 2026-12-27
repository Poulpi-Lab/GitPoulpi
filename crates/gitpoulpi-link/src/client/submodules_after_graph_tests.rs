//! The first load's submodule list comes after the graph: over the real link and a fake daemon that holds
//! the `Submodules` answer back until the test lets it go, the first outcome (with its Log) arrives
//! without it, the list lands in the second outcome, and it is asked for exactly once over the two.

use super::refresh_timing_tests::{recv_within, start_link_with_deadline, TestLink};
use super::*;
use gitpoulpi_core::domain::{Submodule, SubmoduleState};

#[derive(Default)]
struct Fake {
    submodule_requests: AtomicUsize,
    released: tokio::sync::watch::Sender<bool>,
    fail: bool,
}

fn submodule() -> Submodule {
    Submodule {
        name: "vendor/lib".into(),
        path: "vendor/lib".into(),
        url: "https://example.com/lib.git".into(),
        branch: None,
        state: SubmoduleState::Uninitialized,
        expected: None,
        head: None,
    }
}

async fn serve(fake: Arc<Fake>) -> u16 {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (mut read_half, write_half) = stream.into_split();
        let write_half = Arc::new(AsyncMutex::new(write_half));
        while let Ok(Some(request)) = read_message::<_, Request>(&mut read_half).await {
            let (write_half, fake) = (Arc::clone(&write_half), Arc::clone(&fake));
            tokio::spawn(async move {
                let error = |message: &str, unsupported: bool| gitpoulpi_ipc::ResponseError {
                    message: message.into(),
                    unsupported,
                    kind: None,
                    detail: None,
                    context: None,
                    auth_required: false,
                };
                let result = match request.command {
                    OperationKind::Hello | OperationKind::LfsStatus => {
                        Err(error("not in this fake", true))
                    }
                    OperationKind::Status => {
                        Ok(serde_json::to_value(WorkingTree::default()).unwrap())
                    }
                    OperationKind::Log => Ok(serde_json::to_value(CommitGraph::default()).unwrap()),
                    OperationKind::Submodules => {
                        fake.submodule_requests.fetch_add(1, Ordering::SeqCst);
                        let mut released = fake.released.subscribe();
                        let _ = released.wait_for(|r| *r).await;
                        if fake.fail {
                            Err(error("the list failed", false))
                        } else {
                            Ok(serde_json::to_value(vec![submodule()]).unwrap())
                        }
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
                let mut write = write_half.lock().await;
                write_message(&mut *write, &reply).await.unwrap();
            });
        }
    });
    port
}

/// Opens a link on a fixture repository that has a `.gitmodules` (or not).
async fn open(
    fake: &Arc<Fake>,
    session: &str,
    gitmodules: bool,
) -> (TestLink, gitpoulpi_testkit::FixtureRepo) {
    let fixture = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .build();
    let repo = fixture.repo_ref();
    if gitmodules {
        std::fs::write(
            repo.root.join(".gitmodules"),
            "[submodule \"vendor/lib\"]\n\tpath = vendor/lib\n\turl = https://example.com/lib.git\n",
        )
        .unwrap();
    }
    let port = serve(Arc::clone(fake)).await;
    let link = start_link_with_deadline(
        gitpoulpi_ipc::Endpoint::new(port, None),
        session,
        repo,
        Duration::from_secs(3600),
        None,
    );
    (link, fixture)
}

fn fake(released: bool, fail: bool) -> Arc<Fake> {
    Arc::new(Fake {
        released: tokio::sync::watch::channel(released).0,
        fail,
        ..Fake::default()
    })
}

/// The Submodules answer is held back and the first outcome, with its Log, still arrives, with no list
/// and no part hash for it; the list lands in the second outcome. Falsified by reading the list in the
/// first half again (the first outcome then never comes while the answer is held).
#[tokio::test]
async fn the_first_outcome_does_not_wait_for_the_submodule_list() {
    let fake = fake(false, false);
    let (t, _fixture) = open(&fake, "submodules-after-graph", true).await;
    let first = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the first outcome arrives while the list is held");
    assert_eq!(first.scope, FIRST_LOAD_NOW);
    assert!(first.log_result.is_ok(), "the first outcome has its Log");
    assert!(
        first.submodules_result.is_err() && first.parts.submodules.is_none(),
        "the list is not read yet, which is not an empty list"
    );
    assert!(!first.summary.submodules);

    fake.released.send_replace(true);
    let later = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the second outcome");
    assert_eq!(later.scope, FIRST_LOAD_LATER);
    assert_eq!(later.submodules_result.as_ref().unwrap(), &[submodule()]);
    assert!(later.summary.submodules, "the list is new to the frontends");
}

/// The list is asked for once over the two halves. Falsified by dropping the `defer_lfs` condition in
/// `collect_refresh` (the first half asks as well: two requests).
#[tokio::test]
async fn the_submodule_list_is_asked_for_once_over_the_two_halves() {
    let fake = fake(true, false);
    let (t, _fixture) = open(&fake, "submodules-once", true).await;
    let first = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the first outcome");
    assert_eq!(first.scope, FIRST_LOAD_NOW);
    let later = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the second outcome");
    assert_eq!(later.scope, FIRST_LOAD_LATER);
    assert_eq!(fake.submodule_requests.load(Ordering::SeqCst), 1);
}

/// A failed list in the second half is an error result with no part hash, as a failed read is today.
#[tokio::test]
async fn a_failed_list_in_the_second_half_is_an_error_result() {
    let fake = fake(true, true);
    let (t, _fixture) = open(&fake, "submodules-failed", true).await;
    let _first = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the first outcome");
    let later = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the second outcome");
    assert!(later.submodules_result.is_err());
}

/// No `.gitmodules`: nothing is asked and the first outcome already says "none" (a stat, no process), so
/// the second half reports no change. Falsified by deferring regardless of `.gitmodules` (the first
/// outcome then has no part hash and the second flags the list as changed).
#[tokio::test]
async fn a_repository_without_gitmodules_is_known_to_have_none_at_once() {
    let fake = fake(true, false);
    let (t, _fixture) = open(&fake, "submodules-none", false).await;
    let first = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the first outcome");
    assert_eq!(first.submodules_result.as_ref().unwrap().len(), 0);
    assert!(first.parts.submodules.is_some());
    let later = recv_within(&t.outcome_rx, Duration::from_secs(30))
        .await
        .expect("the second outcome");
    assert!(!later.summary.submodules);
    assert_eq!(fake.submodule_requests.load(Ordering::SeqCst), 0);
}
