//! Tags a remote deleted, through the daemon: a fetch records them
//! (`FetchOutcome::deleted_on_remote`, `TagSync::deleted_on` in `Refs`),
//! "Delete locally" is ONE `TagDelete` request with several `names` and one
//! undo entry (undo puts every tag back, an annotated one as the same
//! object, and the question with it), and "Keep" forgets the record without
//! an undo entry. The remote is a local bare repository. Both backends.

use std::sync::Arc;

use gitpoulpi_core::domain::{FetchOutcome, JournalState, OperationKind, Ref, RepoId};
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{Client, Request, ResponseError};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use serde_json::{json, Value};

const SESSION: &str = "tags-deleted-on-remote-test";

fn backends() -> Vec<(&'static str, Arc<dyn GitBackend>)> {
    vec![
        (
            "system",
            Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
        ),
        ("git2", Arc::new(gitpoulpi_git2_backend::Git2Backend::new())),
    ]
}

struct Rig {
    handle: Option<gitpoulpi_daemon::DaemonHandle>,
    client: Client,
    repo: FixtureRepo,
    id: RepoId,
    next: u64,
}

impl Rig {
    /// `a` (annotated), `b` and `c` are on origin and known to the tag
    /// mirror; then origin deletes `a` and `b`.
    async fn new(backend: Arc<dyn GitBackend>) -> Rig {
        std::env::set_var("GITPOULPI_GENERAL_JOURNAL_OUTSIDE", "false");
        let repo = FixtureRepoBuilder::new()
            .unwrap()
            .commit("initial")
            .unwrap()
            .with_origin()
            .unwrap()
            .push("main")
            .unwrap()
            .build();
        repo.git(&["tag", "-a", "a", "-m", "notes"]);
        repo.git(&["tag", "b"]);
        repo.git(&["tag", "c"]);
        let handle = Daemon::new(SESSION).spawn(backend).await.unwrap();
        let client = Client::connect(&handle.endpoint()).await.unwrap();
        let id = repo.repo_ref().id;
        let mut rig = Rig {
            handle: Some(handle),
            client,
            repo,
            id,
            next: 1,
        };
        rig.ok(
            OperationKind::TagPush,
            json!({ "remote": "origin", "selection": { "Named": ["a", "b", "c"] } }),
        )
        .await;
        rig.repo.git_in_remote(&["tag", "-d", "a"]);
        rig.repo.git_in_remote(&["tag", "-d", "b"]);
        rig
    }

    async fn call(&mut self, command: OperationKind, args: Value) -> Result<Value, ResponseError> {
        self.next += 1;
        self.client
            .call(&Request {
                id: self.next,
                session: SESSION.into(),
                repo: Some(self.id.clone()),
                command,
                args,
            })
            .await
            .unwrap()
            .result
    }

    async fn ok(&mut self, command: OperationKind, args: Value) -> Value {
        self.call(command, args)
            .await
            .unwrap_or_else(|e| panic!("{command:?} failed: {}", e.message))
    }

    async fn fetch(&mut self) -> FetchOutcome {
        serde_json::from_value(
            self.ok(
                OperationKind::Fetch,
                json!({ "remote": "origin", "opts": {} }),
            )
            .await,
        )
        .unwrap()
    }

    /// The tags `Refs` says a remote deleted, sorted.
    async fn deleted(&mut self) -> Vec<String> {
        let refs: Vec<Ref> =
            serde_json::from_value(self.ok(OperationKind::Refs, json!({})).await).unwrap();
        let mut names: Vec<String> = refs
            .iter()
            .filter(|r| r.is_deleted_on_remote_tag())
            .filter_map(|r| r.tag_name().map(str::to_string))
            .collect();
        names.sort();
        names
    }

    async fn journal(&mut self) -> JournalState {
        serde_json::from_value(self.ok(OperationKind::JournalState, json!({})).await).unwrap()
    }

    fn has(&self, tag: &str) -> Option<String> {
        self.repo
            .try_git(&["rev-parse", "--verify", "-q", &format!("refs/tags/{tag}")])
    }

    async fn stop(mut self) {
        self.handle.take().unwrap().shutdown().await.unwrap();
    }
}

fn s(list: &[&str]) -> Vec<String> {
    list.iter().map(|x| x.to_string()).collect()
}

#[tokio::test]
async fn deleting_the_tags_a_remote_deleted_is_one_undo_entry() {
    for (name, backend) in backends() {
        let mut rig = Rig::new(backend).await;
        let annotated = rig.has("a").unwrap();
        let out = rig.fetch().await;
        let mut found: Vec<String> = out
            .deleted_on_remote
            .iter()
            .map(|g| g.tag.clone())
            .collect();
        found.sort();
        assert_eq!(found, s(&["a", "b"]), "{name}");
        assert!(out.deleted_on_remote.iter().all(|g| g.remote == "origin"));
        assert_eq!(rig.deleted().await, s(&["a", "b"]), "{name}");

        let count = rig.journal().await.undo_count;
        rig.ok(OperationKind::TagDelete, json!({ "names": ["a", "b"] }))
            .await;
        assert!(rig.has("a").is_none() && rig.has("b").is_none(), "{name}");
        assert!(rig.has("c").is_some(), "{name}");
        let state = rig.journal().await;
        assert_eq!(state.undo_count, count + 1, "{name}: one entry");
        let top = state.undo.expect("an entry");
        assert_eq!(top.kind, OperationKind::TagDelete, "{name}");
        assert_eq!(top.label, "Delete tags a, b", "{name}");
        assert!(rig.deleted().await.is_empty(), "{name}");

        rig.ok(OperationKind::Undo, json!({ "confirmed": true }))
            .await;
        assert_eq!(rig.has("a"), Some(annotated.clone()), "{name}: same object");
        assert!(rig.has("b").is_some(), "{name}");
        assert_eq!(
            rig.deleted().await,
            s(&["a", "b"]),
            "{name}: the question is back with the tags"
        );

        rig.ok(OperationKind::Redo, json!({ "confirmed": true }))
            .await;
        assert!(rig.has("a").is_none() && rig.has("b").is_none(), "{name}");
        rig.stop().await;
    }
}

#[tokio::test]
async fn keep_forgets_the_record_without_an_undo_entry() {
    for (name, backend) in backends() {
        let mut rig = Rig::new(backend).await;
        rig.fetch().await;
        let count = rig.journal().await.undo_count;
        rig.ok(
            OperationKind::TagKeepDeletedOnRemote,
            json!({ "names": ["a"] }),
        )
        .await;
        assert_eq!(rig.deleted().await, s(&["b"]), "{name}");
        assert!(rig.has("a").is_some(), "{name}: the tag stays");
        assert_eq!(
            rig.journal().await.undo_count,
            count,
            "{name}: not journaled"
        );
        let again = rig.fetch().await;
        assert!(again.deleted_on_remote.is_empty(), "{name}");
        assert_eq!(rig.deleted().await, s(&["b"]), "{name}: never asked again");

        // A single-name delete still works as before.
        rig.ok(OperationKind::TagDelete, json!({ "name": "b" }))
            .await;
        assert_eq!(
            rig.journal().await.undo.expect("an entry").label,
            "Delete tag b",
            "{name}"
        );
        rig.stop().await;
    }
}
