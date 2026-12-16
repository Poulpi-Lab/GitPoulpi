//! A tag deleted outside GitPoulpi (`git tag -d` in a terminal) leaves the
//! daemon's `Refs` answer at once, through the path every frontend's poll
//! takes: a conditional read carrying the etag of the answer it holds. The
//! read cache (`cache.rs`) must never answer "not modified" with the old
//! list, whether the tag was a loose ref file or a line of `packed-refs`.
//! And every other client is told: the journal read of the next poll finds
//! the outside change and the daemon broadcasts a `RepoChanged` with the
//! refs in its scope.

use std::sync::Arc;
use std::time::Duration;

use gitpoulpi_core::domain::{OperationKind, Ref};
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{etag, transport, ChangeScope, Client, Event, Request, ServerMessage};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};

/// Longer than the read cache's racy window, so an unchanged answer is
/// served from the cache (the case that could go stale).
const PAST_RACY_WINDOW: Duration = Duration::from_millis(1_200);

struct Poller {
    client: Client,
    session: String,
    repo: gitpoulpi_core::domain::RepoId,
    held: Option<(u64, Vec<String>)>,
    next_id: u64,
}

impl Poller {
    /// One poll of `Refs`, as `call_cached` does it: the held etag goes
    /// along, "not modified" keeps the held list.
    async fn tags(&mut self) -> Vec<String> {
        self.next_id += 1;
        let args = match &self.held {
            Some((tag, _)) => etag::with_if_none_match(serde_json::json!({}), *tag),
            None => serde_json::json!({}),
        };
        let resp = self
            .client
            .call(&Request {
                id: self.next_id,
                session: self.session.clone(),
                repo: Some(self.repo.clone()),
                command: OperationKind::Refs,
                args,
            })
            .await
            .unwrap();
        let value = resp.result.expect("Refs answered");
        if etag::is_not_modified(&value) {
            return self.held.as_ref().expect("an etag was sent").1.clone();
        }
        let tag = etag::of_value(&value);
        let refs: Vec<Ref> = serde_json::from_value(value).unwrap();
        let mut names: Vec<String> = refs
            .iter()
            .filter_map(|r| r.tag_name().map(str::to_string))
            .collect();
        names.sort();
        self.held = Some((tag, names.clone()));
        names
    }

    /// The journal read every frontend's poll sends beside the refresh: the
    /// one that looks for changes made outside GitPoulpi.
    async fn journal(&mut self) {
        self.next_id += 1;
        let resp = self
            .client
            .call(&Request {
                id: self.next_id,
                session: self.session.clone(),
                repo: Some(self.repo.clone()),
                command: OperationKind::JournalState,
                args: serde_json::json!({}),
            })
            .await
            .unwrap();
        assert!(resp.result.is_ok(), "{:?}", resp.result);
    }
}

/// Waits for a `RepoChanged` of `repo` whose scope has the refs in it.
async fn refs_changed(stream: &mut tokio::net::TcpStream, repo: &gitpoulpi_core::domain::RepoId) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let msg: ServerMessage = transport::read_message(stream)
                .await
                .unwrap()
                .expect("connection closed before the event");
            if let ServerMessage::Event(Event::RepoChanged { repo: r, scope }) = msg {
                if &r == repo && scope.contains(ChangeScope::REFS) {
                    return;
                }
            }
        }
    })
    .await
    .expect("no RepoChanged with the refs after the outside delete");
}

fn fixture() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .tag("packed-tag")
        .unwrap()
        .tag("kept")
        .unwrap()
        .build();
    repo.git(&["pack-refs", "--all"]);
    repo.git(&["tag", "loose-tag"]);
    repo
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

async fn check(backend: Arc<dyn GitBackend>, session: &str) {
    let repo = fixture();
    assert!(
        repo.root().join(".git/refs/tags/loose-tag").is_file(),
        "loose-tag is a loose ref"
    );
    assert!(
        std::fs::read_to_string(repo.root().join(".git/packed-refs"))
            .unwrap()
            .contains("refs/tags/packed-tag"),
        "packed-tag lives in packed-refs"
    );
    let handle = Daemon::new(session).spawn(backend).await.unwrap();
    let mut watcher = Client::connect(&handle.endpoint())
        .await
        .unwrap()
        .into_stream();
    let mut poller = Poller {
        client: Client::connect(&handle.endpoint()).await.unwrap(),
        session: session.into(),
        repo: repo.repo_ref().id.clone(),
        held: None,
        next_id: 0,
    };

    tokio::time::sleep(PAST_RACY_WINDOW).await;
    let all = names(&["kept", "loose-tag", "packed-tag"]);
    assert_eq!(poller.tags().await, all);
    assert_eq!(poller.tags().await, all, "served from the cache");

    poller.journal().await;
    repo.git(&["tag", "-d", "loose-tag"]);
    // Every other client hears of it from the next poll of any one of them.
    poller.journal().await;
    refs_changed(&mut watcher, &poller.repo).await;
    let without_loose = names(&["kept", "packed-tag"]);
    assert_eq!(poller.tags().await, without_loose, "right after the delete");
    tokio::time::sleep(PAST_RACY_WINDOW).await;
    assert_eq!(poller.tags().await, without_loose);
    assert_eq!(poller.tags().await, without_loose, "and cached");

    repo.git(&["tag", "-d", "packed-tag"]);
    poller.journal().await;
    refs_changed(&mut watcher, &poller.repo).await;
    assert_eq!(
        poller.tags().await,
        names(&["kept"]),
        "a packed-refs rewrite is seen too"
    );
    tokio::time::sleep(PAST_RACY_WINDOW).await;
    assert_eq!(poller.tags().await, names(&["kept"]));

    handle.shutdown().await.unwrap();
}

#[tokio::test]
async fn tags_deleted_with_plain_git_leave_refs_on_libgit2() {
    check(
        Arc::new(gitpoulpi_git2_backend::Git2Backend::new()),
        "outside-tag-delete-git2",
    )
    .await;
}

#[tokio::test]
async fn tags_deleted_with_plain_git_leave_refs_on_system_git() {
    check(
        Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
        "outside-tag-delete-system",
    )
    .await;
}
