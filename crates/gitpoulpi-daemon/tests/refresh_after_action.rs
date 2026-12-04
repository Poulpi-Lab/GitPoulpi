//! What the refresh after an action costs and in what order the daemon tells
//! a client about the action (the refresh-latency work,
//! `docs/developer/perf-budgets.md` "Refresh after an action"):
//!
//! - a mutation's answer is written before the `RepoChanged` it causes, so
//!   the client knows the refresh that event starts reads the new state;
//! - a traced read (`gitpoulpi_ipc::trace`) says how it was answered;
//! - the reads of a full refresh start no `git` process on the libgit2
//!   backend, and the system backend reads the repository config once.

use std::sync::Arc;

use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::transport::{read_message, write_message};
use gitpoulpi_ipc::{Client, Event, Request, Response, ServerMessage};
use gitpoulpi_testkit::FixtureRepoBuilder;

const SESSION: &str = "refresh-after-action";

fn request(id: u64, repo: &gitpoulpi_core::domain::RepoId, command: OperationKind) -> Request {
    Request {
        id,
        session: SESSION.into(),
        repo: Some(repo.clone()),
        command,
        args: serde_json::json!({}),
    }
}

async fn traced(
    client: &mut Client,
    id: u64,
    repo: &gitpoulpi_core::domain::RepoId,
    command: OperationKind,
) -> Response {
    let mut req = request(id, repo, command);
    if command == OperationKind::Log {
        let opts = gitpoulpi_core::domain::LogOptions {
            all_refs: true,
            limit: Some(200),
            ..Default::default()
        };
        req.args = serde_json::json!({ "opts": opts });
    }
    req.args = gitpoulpi_ipc::trace::with_trace(req.args);
    let resp = client.call(&req).await.unwrap();
    assert!(resp.result.is_ok(), "{command:?}: {:?}", resp.result);
    resp
}

/// The reads a full refresh sends (`collect_refresh` with every scope, and
/// the journal read beside it).
const REFRESH_READS: &[OperationKind] = &[
    OperationKind::Status,
    OperationKind::Log,
    OperationKind::Refs,
    OperationKind::Stashes,
    OperationKind::ConflictEntries,
    OperationKind::Remotes,
    OperationKind::SshCommand,
    OperationKind::RepoConfig,
    OperationKind::OperationState,
    OperationKind::IndexLock,
    OperationKind::JournalState,
];

fn fixture() -> gitpoulpi_testkit::FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "first")
        .unwrap()
        .commit_file("b.txt", "two\n", "second")
        .unwrap()
        .build()
}

/// A mutation's answer reaches the client before the `RepoChanged` it
/// causes, every time. The two travel on separate queues to the connection's
/// writer; picked at random, the event came first about half the time, and
/// the link threw away the refresh that event started (it could have read
/// the state from before the answer) and read everything again. Twenty
/// branch creations: falsified with the writer's `biased;` removed.
#[tokio::test]
async fn a_mutations_answer_comes_before_its_repo_changed() {
    let repo = fixture();
    let repo_ref = repo.repo_ref();
    let backend: Arc<dyn GitBackend> = Arc::new(gitpoulpi_git2_backend::Git2Backend::new());
    let handle = Daemon::new(SESSION).spawn(backend).await.unwrap();
    let head = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(repo.root())
        .output()
        .unwrap();
    let head = gitpoulpi_core::domain::Oid::from_hex(String::from_utf8_lossy(&head.stdout).trim())
        .unwrap();
    let mut stream = Client::connect(&handle.endpoint())
        .await
        .unwrap()
        .into_stream();
    for n in 0..20u64 {
        let id = 100 + n;
        let mut req = request(id, &repo_ref.id, OperationKind::BranchCreate);
        req.args = serde_json::json!({ "name": format!("b{n}"), "at": head });
        write_message(&mut stream, &req).await.unwrap();
        let mut answered = false;
        loop {
            let msg = tokio::time::timeout(
                std::time::Duration::from_secs(30),
                read_message::<_, ServerMessage>(&mut stream),
            )
            .await
            .expect("the daemon answers")
            .unwrap()
            .expect("connection open");
            match msg {
                ServerMessage::Response(resp) if resp.request_id == id => {
                    assert!(resp.result.is_ok(), "{:?}", resp.result);
                    answered = true;
                }
                ServerMessage::Event(Event::RepoChanged { .. }) => {
                    assert!(
                        answered,
                        "branch b{n}: RepoChanged arrived before the answer"
                    );
                    break;
                }
                _ => {}
            }
        }
    }
    handle.shutdown().await.unwrap();
}

/// A traced request reports the backend, how long it ran, its processes
/// and whether it was computed or served from the read cache; an untraced
/// one carries nothing (the wire is unchanged with `log.git_timings` off).
#[tokio::test]
async fn a_traced_read_says_how_it_was_answered() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "first")
        .unwrap()
        .with_origin()
        .unwrap()
        .build();
    let repo_ref = repo.repo_ref();
    let backend: Arc<dyn GitBackend> = Arc::new(gitpoulpi_git2_backend::Git2Backend::new());
    let handle = Daemon::new(SESSION).spawn(backend).await.unwrap();
    let mut client = Client::connect(&handle.endpoint()).await.unwrap();
    let id = &repo_ref.id;

    let plain = client
        .call(&request(1, id, OperationKind::Status))
        .await
        .unwrap();
    assert!(plain.trace.is_none(), "not asked, not sent");

    let first = traced(&mut client, 2, id, OperationKind::Log).await;
    let first = first.trace.expect("asked, sent");
    assert!(!first.cached, "the first Log is computed");
    assert!(first.calls.is_empty(), "libgit2 walks the log: {first:?}");
    assert_eq!(first.backend, "git2", "the backend that answered is named");
    // The cache does not trust the refs' file times for about a second
    // after they were written (a fresh fixture), so it may compute again
    // meanwhile; once trusted, the repeat comes from the cache.
    let mut cached = false;
    for n in 0..60 {
        let again = traced(&mut client, 100 + n, id, OperationKind::Log).await;
        if again.trace.expect("asked, sent").cached {
            cached = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(cached, "a repeat Log is answered from the cache");

    // A transfer runs its processes on tokio's threads: they are recorded
    // too, with their arguments and the kind of git that ran them.
    let mut fetch = request(5, id, OperationKind::Fetch);
    fetch.args = gitpoulpi_ipc::trace::with_trace(serde_json::json!({
        "remote": "origin",
        "opts": gitpoulpi_core::domain::FetchOptions::default(),
    }));
    let fetched = client.call(&fetch).await.unwrap();
    assert!(fetched.result.is_ok(), "{:?}", fetched.result);
    let fetched = fetched.trace.expect("asked, sent");
    assert!(
        fetched
            .calls
            .iter()
            .any(|c| c.kind == "system git" && c.args.contains("fetch")),
        "{fetched:?}"
    );

    // The key never reaches the operation (an unknown argument would make
    // some of them fail): the traced Status answers like the plain one.
    let status = traced(&mut client, 4, id, OperationKind::Status).await;
    assert_eq!(status.result.unwrap(), plain.result.unwrap());
    handle.shutdown().await.unwrap();
}

/// The reads of a full refresh, as the daemon reports them: on the libgit2
/// backend none starts a process (the operation state was a `git rev-parse`
/// on every refresh and every 2 s poll), and the system backend reads the
/// repository config with one process (it was one per key, eight in a row).
/// Falsified by restoring the `rev-parse` in `rebase_state` and the per-key
/// loop in the daemon's `RepoConfig`.
#[tokio::test]
async fn a_full_refresh_starts_only_the_processes_it_must() {
    let repo = fixture();
    let repo_ref = repo.repo_ref();
    let id = &repo_ref.id;

    let git2: Arc<dyn GitBackend> = Arc::new(gitpoulpi_git2_backend::Git2Backend::new());
    let handle = Daemon::new(SESSION).spawn(git2).await.unwrap();
    let mut client = Client::connect(&handle.endpoint()).await.unwrap();
    for (n, command) in REFRESH_READS.iter().enumerate() {
        let resp = traced(&mut client, 10 + n as u64, id, *command).await;
        let trace = resp.trace.expect("asked, sent");
        assert!(
            trace.calls.is_empty(),
            "libgit2 backend: {command:?} started {:?}",
            trace.calls
        );
    }
    handle.shutdown().await.unwrap();

    let system: Arc<dyn GitBackend> = Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new());
    let handle = Daemon::new(SESSION).spawn(system).await.unwrap();
    let mut client = Client::connect(&handle.endpoint()).await.unwrap();
    let state = traced(&mut client, 30, id, OperationKind::OperationState).await;
    assert!(
        state.trace.expect("asked, sent").calls.is_empty(),
        "no operation in progress is read from the git dir"
    );
    let config = traced(&mut client, 31, id, OperationKind::RepoConfig).await;
    let config = config.trace.expect("asked, sent");
    let args: Vec<&str> = config.calls.iter().map(|c| c.args.as_str()).collect();
    assert_eq!(
        args,
        ["config --local --list -z"],
        "every key from one read"
    );
    assert_eq!(config.backend, "system");
    assert_eq!(config.calls[0].kind, "system git");
    handle.shutdown().await.unwrap();
}
