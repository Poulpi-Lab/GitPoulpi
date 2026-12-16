//! `WorktreeRemove` with `delete_branch: true`: the worktree and its branch
//! in one request, under the branch delete's own safety rule (nothing is
//! removed when the branch would lose commits, unless `unmerged: "force"`),
//! and one undo entry, which brings the branch back (the folder stays gone).
//! Every test runs against both backends.

#![cfg(feature = "worktree")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gitpoulpi_core::domain::guided::Guidance;
use gitpoulpi_core::domain::{
    JournalState, OperationKind, RepoId, WorktreeCommit, WorktreeRemoveOptions, WorktreeRemoved,
};
use gitpoulpi_core::{GitBackend, TypedError};
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{Client, Request, ResponseError};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use serde_json::{json, Value};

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
    async fn on(backend: Arc<dyn GitBackend>, repo: FixtureRepo) -> Rig {
        std::env::set_var("GITPOULPI_GENERAL_JOURNAL_OUTSIDE", "false");
        let handle = Daemon::new("wt-branch-test").spawn(backend).await.unwrap();
        let client = Client::connect(&handle.endpoint()).await.unwrap();
        let id = repo.repo_ref().id;
        Rig {
            handle: Some(handle),
            client,
            repo,
            id,
            next: 1,
        }
    }

    async fn call(&mut self, command: OperationKind, args: Value) -> Result<Value, ResponseError> {
        self.next += 1;
        self.client
            .call(&Request {
                id: self.next,
                session: "wt-branch-test".into(),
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

    async fn undo_count(&mut self) -> usize {
        let state: JournalState =
            serde_json::from_value(self.ok(OperationKind::JournalState, json!({})).await).unwrap();
        state.undo_count
    }

    fn has_branch(&self, name: &str) -> bool {
        !self.repo.git(&["branch", "--list", name]).trim().is_empty()
    }

    /// A linked worktree beside the repository, on `branch`.
    fn add(&self, name: &str, branch: &str) -> PathBuf {
        let path = self.repo.root().parent().unwrap().join(name);
        self.repo
            .git(&["worktree", "add", &path.to_string_lossy(), branch]);
        path
    }

    async fn stop(mut self) {
        self.handle.take().unwrap().shutdown().await.unwrap();
    }
}

/// `main` with one commit; `done` at main (merged), `topic` one commit ahead
/// (unmerged), `other` at main.
fn fixture() -> FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base")
        .unwrap()
        .branch("done")
        .unwrap()
        .branch("other")
        .unwrap()
        .branch("topic")
        .unwrap()
        .checkout("topic")
        .unwrap()
        .commit_file("b.txt", "b\n", "topic work")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build()
}

fn removal(path: &Path, extra: Value) -> Value {
    let mut args = json!({ "path": path, "opts": WorktreeRemoveOptions::default() });
    for (k, v) in extra.as_object().unwrap() {
        args[k] = v.clone();
    }
    args
}

#[tokio::test]
async fn a_merged_branch_goes_with_its_worktree_and_one_undo_brings_it_back() {
    for (name, backend) in backends() {
        let mut rig = Rig::on(backend, fixture()).await;
        let wt = rig.add(&format!("wt-done-{name}"), "done");
        // The check says where the branch is merged.
        let check = rig
            .ok(
                OperationKind::BranchDelete,
                json!({ "name": "done", "check": true }),
            )
            .await;
        assert_eq!(check["commits"], 0, "{name}");
        assert_eq!(check["merged_into"], "main", "{name}");

        let before = rig.undo_count().await;
        let removed: WorktreeRemoved = serde_json::from_value(
            rig.ok(
                OperationKind::WorktreeRemove,
                removal(&wt, json!({ "delete_branch": true })),
            )
            .await,
        )
        .unwrap();
        assert_eq!(removed.deleted_branch.as_deref(), Some("done"), "{name}");
        assert_eq!(removed.branch_kept, None, "{name}");
        assert!(!wt.exists(), "{name}");
        assert!(!rig.has_branch("done"), "{name}");
        // One entry: the branch delete (the removal is not undoable).
        assert_eq!(rig.undo_count().await, before + 1, "{name}");
        rig.ok(OperationKind::Undo, json!({})).await;
        assert!(
            rig.has_branch("done"),
            "{name}: undo brings the branch back"
        );
        assert!(!wt.exists(), "{name}: the folder stays gone");
        rig.stop().await;
    }
}

#[tokio::test]
async fn an_unmerged_branch_refuses_before_anything_is_removed_unless_forced() {
    for (name, backend) in backends() {
        let mut rig = Rig::on(backend, fixture()).await;
        let wt = rig.add(&format!("wt-topic-{name}"), "topic");
        let e = rig
            .call(
                OperationKind::WorktreeRemove,
                removal(&wt, json!({ "delete_branch": true })),
            )
            .await
            .unwrap_err();
        match e.kind {
            Some(TypedError::Guided(Guidance::DeleteUnmerged {
                branch,
                commits,
                worktree,
                ..
            })) => {
                assert_eq!(branch, "topic", "{name}");
                assert_eq!(commits, 1, "{name}");
                assert!(worktree.is_some(), "{name}");
            }
            other => panic!(
                "{name}: expected DeleteUnmerged, got {other:?} ({})",
                e.message
            ),
        }
        assert!(wt.exists(), "{name}: nothing removed");
        assert!(rig.has_branch("topic"), "{name}");

        // The force path: the branch delete's own `--force`.
        let removed: WorktreeRemoved = serde_json::from_value(
            rig.ok(
                OperationKind::WorktreeRemove,
                removal(&wt, json!({ "delete_branch": true, "unmerged": "force" })),
            )
            .await,
        )
        .unwrap();
        assert_eq!(removed.deleted_branch.as_deref(), Some("topic"), "{name}");
        assert!(!wt.exists(), "{name}");
        assert!(!rig.has_branch("topic"), "{name}");
        rig.ok(OperationKind::Undo, json!({})).await;
        assert!(rig.has_branch("topic"), "{name}");
        rig.stop().await;
    }
}

#[tokio::test]
async fn a_detached_worktree_has_no_branch_to_delete_and_stays() {
    for (name, backend) in backends() {
        let mut rig = Rig::on(backend, fixture()).await;
        let path = rig
            .repo
            .root()
            .parent()
            .unwrap()
            .join(format!("wt-det-{name}"));
        rig.repo.git(&[
            "worktree",
            "add",
            "--detach",
            &path.to_string_lossy(),
            "main",
        ]);
        let e = rig
            .call(
                OperationKind::WorktreeRemove,
                removal(&path, json!({ "delete_branch": true })),
            )
            .await
            .unwrap_err();
        assert!(e.message.contains("detached"), "{name}: {}", e.message);
        assert!(path.exists(), "{name}");
        rig.stop().await;
    }
}

#[tokio::test]
async fn a_commit_made_by_the_removal_keeps_the_branch_and_says_why() {
    for (name, backend) in backends() {
        let mut rig = Rig::on(backend, fixture()).await;
        let wt = rig.add(&format!("wt-other-{name}"), "other");
        std::fs::write(wt.join("new.txt"), "new\n").unwrap();
        let opts = WorktreeRemoveOptions {
            commit: Some(WorktreeCommit {
                message: "save it".into(),
                branch: None,
            }),
            ..Default::default()
        };
        let removed: WorktreeRemoved = serde_json::from_value(
            rig.ok(
                OperationKind::WorktreeRemove,
                json!({ "path": wt, "opts": opts, "delete_branch": true }),
            )
            .await,
        )
        .unwrap();
        assert!(removed.commit.is_some(), "{name}");
        assert!(!wt.exists(), "{name}");
        assert_eq!(removed.deleted_branch, None, "{name}");
        assert!(removed.branch_kept.is_some(), "{name}");
        assert!(rig.has_branch("other"), "{name}: the new commit is kept");
        rig.stop().await;
    }
}
