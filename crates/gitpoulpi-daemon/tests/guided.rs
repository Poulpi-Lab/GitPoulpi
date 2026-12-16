//! Refusals with proposed actions (`Error::Guided`) through the daemon, and
//! the proposed actions themselves: each is an ordinary request with its own
//! undo entry. Every test runs against both backends.

use std::sync::Arc;

use gitpoulpi_core::domain::guided::Guidance;
use gitpoulpi_core::domain::{Oid, OperationKind, RepoId, StageTarget};
use gitpoulpi_core::{GitBackend, TypedError};
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{Client, Request, ResponseError};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use serde_json::{json, Value};

/// `GITPOULPI_TEST_GIT_RUNNING` is process-global: the lock tests take this.
static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
        let handle = Daemon::new("guided-test").spawn(backend).await.unwrap();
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
                session: "guided-test".into(),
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

    async fn guided(&mut self, command: OperationKind, args: Value) -> Guidance {
        let e = self.call(command, args).await.unwrap_err();
        match e.kind {
            Some(TypedError::Guided(g)) => {
                assert_eq!(e.message, g.message(), "the message is the case's");
                g
            }
            other => panic!("expected a guided refusal, got {other:?} ({})", e.message),
        }
    }

    fn git(&self, args: &[&str]) -> String {
        self.repo.git(args).trim().to_string()
    }

    fn oid(&self, rev: &str) -> Oid {
        Oid::from_hex(&self.git(&["rev-parse", rev])).unwrap()
    }

    async fn stop(mut self) {
        self.handle.take().unwrap().shutdown().await.unwrap();
    }
}

/// `main` with one commit, `topic` one commit ahead of it (unmerged).
fn topic_ahead() -> FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base")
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

#[tokio::test]
async fn deleting_an_unmerged_branch_names_the_commits_it_loses() {
    for (name, backend) in backends() {
        let mut rig = Rig::on(backend, topic_ahead()).await;
        // The check deletes nothing and counts.
        let check = rig
            .ok(
                OperationKind::BranchDelete,
                json!({ "name": "topic", "check": true }),
            )
            .await;
        assert_eq!(check["commits"], 1, "{name}");
        assert!(
            !rig.git(&["branch", "--list", "topic"]).is_empty(),
            "{name}"
        );
        // A guarded delete is refused with the count.
        let g = rig
            .guided(
                OperationKind::BranchDelete,
                json!({ "name": "topic", "unmerged": "refuse" }),
            )
            .await;
        assert_eq!(
            g,
            Guidance::DeleteUnmerged {
                branch: "topic".into(),
                commits: 1,
                upstream: None,
                worktree: None
            },
            "{name}"
        );
        // The plain delete (what the confirmation sends) still deletes, and
        // undo brings the branch back.
        rig.ok(OperationKind::BranchDelete, json!({ "name": "topic" }))
            .await;
        assert!(rig.git(&["branch", "--list", "topic"]).is_empty(), "{name}");
        rig.ok(OperationKind::Undo, json!({})).await;
        assert!(
            !rig.git(&["branch", "--list", "topic"]).is_empty(),
            "{name}"
        );
        // Merged into HEAD: nothing to lose, the guarded delete goes through.
        rig.repo.git(&["merge", "--ff-only", "topic"]);
        let check = rig
            .ok(
                OperationKind::BranchDelete,
                json!({ "name": "topic", "check": true }),
            )
            .await;
        assert_eq!(check["commits"], 0, "{name}");
        rig.ok(
            OperationKind::BranchDelete,
            json!({ "name": "topic", "unmerged": "refuse" }),
        )
        .await;
        rig.stop().await;
    }
}

#[tokio::test]
async fn the_checked_out_branch_is_deleted_after_checking_out_the_default() {
    for (name, backend) in backends() {
        let mut rig = Rig::on(backend, topic_ahead()).await;
        rig.repo.git(&["checkout", "topic"]);
        let g = rig
            .guided(OperationKind::BranchDelete, json!({ "name": "topic" }))
            .await;
        assert_eq!(
            g,
            Guidance::DeleteCheckedOut {
                branch: "topic".into(),
                switch_to: Some("main".into())
            },
            "{name}"
        );
        // The proposed action: check out main, then delete (two entries).
        rig.ok(
            OperationKind::Checkout,
            json!({ "target": { "Branch": "main" } }),
        )
        .await;
        rig.ok(OperationKind::BranchDelete, json!({ "name": "topic" }))
            .await;
        rig.ok(OperationKind::Undo, json!({})).await;
        assert!(
            !rig.git(&["branch", "--list", "topic"]).is_empty(),
            "{name}"
        );
        rig.stop().await;
    }
}

#[tokio::test]
async fn an_existing_tag_is_moved_instead_and_undo_puts_it_back() {
    for (name, backend) in backends() {
        let repo = FixtureRepoBuilder::new()
            .unwrap()
            .commit_file("a.txt", "1\n", "first")
            .unwrap()
            .tag("v1")
            .unwrap()
            .commit_file("a.txt", "2\n", "second")
            .unwrap()
            .build();
        let mut rig = Rig::on(backend, repo).await;
        let old = rig.oid("v1^{commit}");
        let head = rig.oid("HEAD");
        let g = rig
            .guided(
                OperationKind::TagCreate,
                json!({ "name": "v1", "at": head, "annotated_message": null }),
            )
            .await;
        assert_eq!(
            g,
            Guidance::TagExists {
                name: "v1".into(),
                target: head
            },
            "{name}"
        );
        assert_eq!(rig.oid("v1^{commit}"), old, "{name}: nothing moved");
        // The proposed action: move it (forced), journaled.
        rig.ok(
            OperationKind::TagMove,
            json!({ "name": "v1", "target": head, "force": true }),
        )
        .await;
        assert_eq!(rig.oid("v1^{commit}"), head, "{name}");
        rig.ok(OperationKind::Undo, json!({})).await;
        assert_eq!(rig.oid("v1^{commit}"), old, "{name}");
        rig.stop().await;
    }
}

/// `main` and `other` both change `a.txt`, and a merge of `other` stopped on
/// the conflict.
fn merge_stopped() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "base\n", "base")
        .unwrap()
        .branch("other")
        .unwrap()
        .checkout("other")
        .unwrap()
        .commit_file("a.txt", "theirs\n", "theirs")
        .unwrap()
        .checkout("main")
        .unwrap()
        .commit_file("a.txt", "ours\n", "ours")
        .unwrap()
        .branch("side")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    let _ = repo.try_git(&["merge", "other"]);
    repo
}

#[tokio::test]
async fn a_checkout_during_a_merge_aborts_it_first() {
    for (name, backend) in backends() {
        let mut rig = Rig::on(backend, merge_stopped()).await;
        let g = rig
            .guided(
                OperationKind::Checkout,
                json!({ "target": { "Branch": "side" } }),
            )
            .await;
        assert_eq!(
            g,
            Guidance::OperationInProgress {
                in_progress: "merge".into(),
                operation: "checkout".into()
            },
            "{name}"
        );
        assert_eq!(rig.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        // The proposed action: abort, then check out.
        rig.ok(OperationKind::OperationAbort, json!({})).await;
        rig.ok(
            OperationKind::Checkout,
            json!({ "target": { "Branch": "side" } }),
        )
        .await;
        assert_eq!(rig.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "side");
        rig.stop().await;
    }
}

#[tokio::test]
async fn a_branch_checked_out_in_another_worktree_points_there() {
    for (name, backend) in backends() {
        let (builder, path) = FixtureRepoBuilder::new()
            .unwrap()
            .commit("base")
            .unwrap()
            .worktree("wt-feature", "feature")
            .unwrap();
        let mut rig = Rig::on(backend, builder.build()).await;
        let g = rig
            .guided(
                OperationKind::Checkout,
                json!({ "target": { "Branch": "feature" } }),
            )
            .await;
        let Guidance::WorktreeElsewhere { branch, path: got } = g else {
            panic!("{name}: {g:?}")
        };
        assert_eq!(branch, "feature");
        assert_eq!(
            std::fs::canonicalize(got).unwrap(),
            std::fs::canonicalize(&path).unwrap(),
            "{name}"
        );
        rig.stop().await;
    }
}

#[tokio::test]
async fn a_taken_local_name_can_track_the_remote_branch_instead() {
    for (name, backend) in backends() {
        let repo = FixtureRepoBuilder::new()
            .unwrap()
            .commit("base")
            .unwrap()
            .with_origin()
            .unwrap()
            .branch("feature")
            .unwrap()
            .push("feature")
            .unwrap()
            .build();
        let mut rig = Rig::on(backend, repo).await;
        rig.repo.git(&["fetch", "origin"]);
        let g = rig
            .guided(
                OperationKind::BranchCreateTracking,
                json!({ "local_name": "feature", "upstream": "origin/feature" }),
            )
            .await;
        assert_eq!(
            g,
            Guidance::LocalNameTaken {
                remote_branch: "origin/feature".into(),
                local: "feature".into()
            },
            "{name}"
        );
        // The proposed action: make the existing branch track it.
        rig.ok(
            OperationKind::BranchSetUpstream,
            json!({ "branch": "feature", "upstream": "origin/feature" }),
        )
        .await;
        assert_eq!(rig.git(&["config", "branch.feature.remote"]), "origin");
        rig.ok(OperationKind::Undo, json!({})).await;
        assert!(rig
            .repo
            .try_git(&["config", "branch.feature.remote"])
            .is_none());
        // Once it tracks it, the same request is not refused by this check.
        rig.ok(
            OperationKind::BranchSetUpstream,
            json!({ "branch": "feature", "upstream": "origin/feature" }),
        )
        .await;
        let e = rig
            .call(
                OperationKind::BranchCreateTracking,
                json!({ "local_name": "feature", "upstream": "origin/feature" }),
            )
            .await;
        assert!(
            !matches!(&e, Err(e) if matches!(e.kind, Some(TypedError::Guided(_)))),
            "{name}: {e:?}"
        );
        rig.stop().await;
    }
}

#[tokio::test]
async fn a_pull_needs_a_branch_and_a_remote() {
    for (name, backend) in backends() {
        let repo = FixtureRepoBuilder::new()
            .unwrap()
            .commit("one")
            .unwrap()
            .commit("two")
            .unwrap()
            .build();
        let mut rig = Rig::on(backend, repo).await;
        let g = rig.guided(OperationKind::Pull, json!({})).await;
        assert_eq!(
            g,
            Guidance::NoRemote {
                operation: "pull".into()
            },
            "{name}"
        );
        rig.stop().await;

        let repo = FixtureRepoBuilder::new()
            .unwrap()
            .commit("one")
            .unwrap()
            .with_origin()
            .unwrap()
            .push("main")
            .unwrap()
            .build();
        repo.git(&["checkout", "--detach", "HEAD"]);
        let mut rig = Rig::on(gitpoulpi_testkit_backend(name), repo).await;
        let g = rig.guided(OperationKind::Pull, json!({})).await;
        assert_eq!(
            g,
            Guidance::DetachedHead {
                operation: "pull".into()
            },
            "{name}"
        );
        // The proposed action: a branch here, checked out (journaled).
        let head = rig.oid("HEAD");
        rig.ok(
            OperationKind::BranchCreate,
            json!({ "name": "rescue", "at": head, "checkout": true }),
        )
        .await;
        assert_eq!(rig.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "rescue");
        rig.stop().await;
    }
}

fn gitpoulpi_testkit_backend(name: &str) -> Arc<dyn GitBackend> {
    backends()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, b)| b)
        .unwrap()
}

#[tokio::test]
async fn a_stale_index_lock_is_offered_for_removal_only_when_no_git_runs() {
    let _env = ENV_LOCK.lock().await;
    for (name, backend) in backends() {
        let repo = FixtureRepoBuilder::new()
            .unwrap()
            .commit_file("a.txt", "1\n", "base")
            .unwrap()
            .build();
        let mut rig = Rig::on(backend, repo).await;
        let lock = rig.repo.root().join(".git").join("index.lock");
        std::fs::write(&lock, "").unwrap();
        std::fs::write(rig.repo.root().join("a.txt"), "2\n").unwrap();
        let stage = json!({ "target": StageTarget::File("a.txt".into()) });

        // A git process runs on the repository: git's error stands, and the
        // lock is not removed.
        std::env::set_var("GITPOULPI_TEST_GIT_RUNNING", "1");
        let e = rig
            .call(OperationKind::StageFile, stage.clone())
            .await
            .unwrap_err();
        assert!(
            !matches!(e.kind, Some(TypedError::Guided(_))),
            "{name}: {e:?}"
        );
        let refused = rig
            .call(OperationKind::IndexLockRemove, json!({ "if_idle": true }))
            .await;
        assert!(refused.is_err(), "{name}");
        assert!(lock.exists(), "{name}");

        // None runs: the failure is the guided case, and the proposed action
        // removes the lock even though it is seconds old.
        std::env::set_var("GITPOULPI_TEST_GIT_RUNNING", "0");
        let g = rig.guided(OperationKind::StageFile, stage.clone()).await;
        assert_eq!(g, Guidance::StaleIndexLock, "{name}");
        rig.ok(OperationKind::IndexLockRemove, json!({ "if_idle": true }))
            .await;
        assert!(!lock.exists(), "{name}");
        rig.ok(OperationKind::StageFile, stage).await;
        std::env::remove_var("GITPOULPI_TEST_GIT_RUNNING");
        rig.stop().await;
    }
}

#[tokio::test]
async fn stash_then_reset_is_two_undo_entries() {
    for (name, backend) in backends() {
        let repo = FixtureRepoBuilder::new()
            .unwrap()
            .commit_file("a.txt", "1\n", "one")
            .unwrap()
            .commit_file("a.txt", "2\n", "two")
            .unwrap()
            .build();
        let mut rig = Rig::on(backend, repo).await;
        let two = rig.oid("HEAD");
        let one = rig.oid("HEAD~1");
        std::fs::write(rig.repo.root().join("a.txt"), "local\n").unwrap();
        // "Stash the changes, then reset": the two requests the link sends.
        rig.ok(
            OperationKind::StashPush,
            json!({ "message": "before reset" }),
        )
        .await;
        rig.ok(
            OperationKind::Reset,
            json!({ "target": one, "mode": "Hard" }),
        )
        .await;
        assert_eq!(rig.oid("HEAD"), one, "{name}");
        assert!(
            rig.git(&["stash", "list"]).contains("before reset"),
            "{name}"
        );
        // The first undo takes the reset back, the stash stays.
        rig.ok(OperationKind::Undo, json!({})).await;
        assert_eq!(rig.oid("HEAD"), two, "{name}");
        assert!(
            rig.git(&["stash", "list"]).contains("before reset"),
            "{name}"
        );
        rig.stop().await;
    }
}
