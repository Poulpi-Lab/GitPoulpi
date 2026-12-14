//! The operations added to the auto-stash flow: a branch created (or
//! fetched, or made to track) and checked out, cherry-pick, revert,
//! interactive rebase, stash pop/apply, and the untracked-only blocker. Each
//! in `ask` (the typed answer, nothing changed) and `always` (stash, run,
//! pop), with its undo story: the journal entries and what undo restores.

use super::*;
use gitpoulpi_core::warnings::OpWarning;

impl Rig {
    /// The whole response: result and warnings.
    async fn call_full(&mut self, command: OperationKind, args: Value) -> gitpoulpi_ipc::Response {
        self.next += 1;
        self.client
            .call(&Request {
                id: self.next,
                session: "autostash".into(),
                repo: Some(self.id.clone()),
                command,
                args,
            })
            .await
            .unwrap()
    }

    async fn ok(&mut self, name: &str, command: OperationKind, args: Value) -> Value {
        self.call(command, args)
            .await
            .unwrap_or_else(|e| panic!("{name}: {command:?}: {}", e.message))
    }

    /// The undo journal's entry kinds, newest first.
    async fn journal_kinds(&mut self) -> Vec<String> {
        let listing = self
            .call(OperationKind::JournalList, json!({}))
            .await
            .unwrap();
        listing["undo"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|e| {
                        e["summary"]["kind"]
                            .as_str()
                            .unwrap_or_default()
                            .to_string()
                    })
                    .collect::<Vec<String>>()
            })
            .unwrap_or_default()
            .into_iter()
            .rev()
            .collect()
    }

    async fn undo(&mut self, name: &str) {
        self.ok(name, OperationKind::Undo, json!({})).await;
    }

    fn rev(&self, rev: &str) -> String {
        self.repo.git(&["rev-parse", rev]).trim().to_string()
    }

    fn has_branch(&self, branch: &str) -> bool {
        !self
            .repo
            .git(&["branch", "--list", branch])
            .trim()
            .is_empty()
    }

    fn pending(&self) -> String {
        std::fs::read_to_string(self.repo.state_dir().join("repo-state.toml")).unwrap_or_default()
    }
}

/// The answer an `ask` gets: the typed refusal naming `operation`.
fn assert_asks(name: &str, e: &ResponseError, operation: &str) {
    assert!(
        matches!(&e.kind, Some(TypedError::NeedsAutoStash { operation: o }) if o == operation),
        "{name}: {e:?}"
    );
}

fn always(mut args: Value) -> Value {
    args["autostash"] = json!("always");
    args
}

/// `main`: base, then line 1 edited ("1 head"). The branch is created at
/// the base commit, so checking it out is blocked by any edit of a.txt.
async fn create_rig(backend: Arc<dyn GitBackend>) -> (Rig, String) {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", BASE, "base")
        .unwrap()
        .commit_file("a.txt", "1 head\n2\n3\n4\n5\n", "head edit")
        .unwrap()
        .build();
    let rig = Rig::with_repo(backend, repo).await;
    let base = rig.rev("HEAD~1");
    (rig, base)
}

fn create_args(base: &str) -> Value {
    json!({ "name": "topic", "at": base, "checkout": true })
}

#[tokio::test]
async fn create_branch_on_a_dirty_tree_asks_then_stashes_creates_checks_out_and_pops() {
    let _env = ENV_LOCK.lock().await;
    std::env::remove_var(ENV);
    for (name, backend) in backends() {
        let (mut rig, base) = create_rig(backend.clone()).await;
        let dirty = "1 head\n2\n3\n4\n5 local\n";
        std::fs::write(rig.repo.root().join("a.txt"), dirty).unwrap();

        // ask (the default): the typed answer; the branch is not left behind.
        let e = rig
            .call(OperationKind::BranchCreate, create_args(&base))
            .await
            .unwrap_err();
        assert_asks(name, &e, "checkout");
        assert_eq!(rig.branch(), "main", "{name}");
        assert!(!rig.has_branch("topic"), "{name}: no half-created branch");
        assert!(rig.stashes().is_empty(), "{name}");
        assert_eq!(rig.file(), dirty, "{name}");

        // The dialog's yes: stash, create, check out, pop on the new branch.
        let response = rig
            .call_full(OperationKind::BranchCreate, always(create_args(&base)))
            .await;
        assert!(response.result.is_ok(), "{name}: {:?}", response.result);
        assert!(
            response.warnings.is_empty(),
            "{name}: {:?}",
            response.warnings
        );
        assert_eq!(rig.branch(), "topic", "{name}");
        assert_eq!(rig.file(), "1\n2\n3\n4\n5 local\n", "{name}");
        assert!(rig.stashes().is_empty(), "{name}: popped");
        assert!(!rig.pending().contains("pending_auto_stash"), "{name}");

        // Undo story: three entries; undone one by one, the repository is
        // back as it was before the request.
        let kinds = rig.journal_kinds().await;
        assert_eq!(
            kinds[..3],
            ["StashPop", "BranchCreate", "StashPush"],
            "{name}: {kinds:?}"
        );
        rig.undo(name).await;
        assert_eq!(rig.branch(), "topic", "{name}: the pop undone first");
        assert_eq!(rig.file(), BASE, "{name}");
        assert_eq!(rig.stashes().lines().count(), 1, "{name}");
        rig.undo(name).await;
        assert_eq!(rig.branch(), "main", "{name}");
        assert!(!rig.has_branch("topic"), "{name}");
        rig.undo(name).await;
        assert_eq!(rig.file(), dirty, "{name}: the changes are back");
        assert!(rig.stashes().is_empty(), "{name}");
        rig.stop().await;

        // always from the config: no question.
        std::env::set_var(ENV, "always");
        let (mut rig, base) = create_rig(backend.clone()).await;
        std::fs::write(rig.repo.root().join("a.txt"), dirty).unwrap();
        rig.ok(name, OperationKind::BranchCreate, create_args(&base))
            .await;
        assert_eq!(rig.branch(), "topic", "{name}");
        assert_eq!(rig.file(), "1\n2\n3\n4\n5 local\n", "{name}");
        assert!(rig.stashes().is_empty(), "{name}");
        rig.stop().await;
        std::env::remove_var(ENV);
    }
}

#[tokio::test]
async fn create_branch_whose_changes_conflict_there_keeps_them_as_a_plain_stash() {
    let _env = ENV_LOCK.lock().await;
    std::env::remove_var(ENV);
    for (name, backend) in backends() {
        for mode in ["ask", "always"] {
            std::env::set_var(ENV, mode);
            let (mut rig, base) = create_rig(backend.clone()).await;
            // Line 1 again: the stash conflicts on the new branch.
            let dirty = "1 local\n2\n3\n4\n5\n";
            std::fs::write(rig.repo.root().join("a.txt"), dirty).unwrap();
            let args = if mode == "ask" {
                let e = rig
                    .call(OperationKind::BranchCreate, create_args(&base))
                    .await
                    .unwrap_err();
                assert_asks(name, &e, "checkout");
                always(create_args(&base))
            } else {
                create_args(&base)
            };
            let response = rig.call_full(OperationKind::BranchCreate, args).await;
            assert!(
                response.result.is_ok(),
                "{name}/{mode}: {:?}",
                response.result
            );
            assert_eq!(
                response.warnings,
                [OpWarning::AutoStashKept { stash: 0 }],
                "{name}/{mode}"
            );
            assert_eq!(rig.branch(), "topic", "{name}/{mode}");
            // The partial apply was taken back out: the new branch as it is.
            assert_eq!(rig.file(), BASE, "{name}/{mode}");
            assert_eq!(
                rig.repo.git(&["status", "--porcelain"]),
                "",
                "{name}/{mode}"
            );
            assert_eq!(rig.stashes().lines().count(), 1, "{name}/{mode}");
            assert_eq!(
                rig.repo.git(&["show", "stash@{0}:a.txt"]),
                dirty.trim_end(),
                "{name}/{mode}: the stash holds the changes"
            );
            // An ordinary stash: no pending record, nothing refused.
            assert!(
                !rig.pending().contains("pending_auto_stash"),
                "{name}/{mode}: {}",
                rig.pending()
            );

            // Undo story: the stash push and the branch creation, no pop.
            let kinds = rig.journal_kinds().await;
            assert_eq!(
                kinds[..2],
                ["BranchCreate", "StashPush"],
                "{name}/{mode}: {kinds:?}"
            );
            rig.undo(name).await;
            assert_eq!(rig.branch(), "main", "{name}/{mode}");
            assert!(!rig.has_branch("topic"), "{name}/{mode}");
            rig.undo(name).await;
            assert_eq!(rig.file(), dirty, "{name}/{mode}: the changes are back");
            assert!(rig.stashes().is_empty(), "{name}/{mode}");
            rig.stop().await;
        }
    }
    std::env::remove_var(ENV);
}

/// `origin/feature` edits line 1; there is no local `feature`.
async fn tracking_rig(backend: Arc<dyn GitBackend>) -> Rig {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", BASE, "base")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .branch("feature")
        .unwrap()
        .checkout("feature")
        .unwrap()
        .commit_file("a.txt", "1 feature\n2\n3\n4\n5\n", "feature edit")
        .unwrap()
        .push("feature")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    repo.git(&["branch", "-q", "-D", "feature"]);
    let rig = Rig::with_repo(backend, repo).await;
    rig.dirty_last_line();
    rig
}

#[tokio::test]
async fn create_tracking_branch_on_a_dirty_tree() {
    let _env = ENV_LOCK.lock().await;
    std::env::remove_var(ENV);
    let args = json!({ "local_name": "feature", "upstream": "origin/feature" });
    for (name, backend) in backends() {
        let mut rig = tracking_rig(backend.clone()).await;
        let e = rig
            .call(OperationKind::BranchCreateTracking, args.clone())
            .await
            .unwrap_err();
        assert_asks(name, &e, "checkout");
        assert!(!rig.has_branch("feature"), "{name}");
        assert!(rig.stashes().is_empty(), "{name}");

        rig.ok(
            name,
            OperationKind::BranchCreateTracking,
            always(args.clone()),
        )
        .await;
        assert_eq!(rig.branch(), "feature", "{name}");
        assert_eq!(rig.file(), "1 feature\n2\n3\n4\n5 local\n", "{name}");
        assert!(rig.stashes().is_empty(), "{name}");
        let kinds = rig.journal_kinds().await;
        assert_eq!(
            kinds[..3],
            ["StashPop", "BranchCreateTracking", "StashPush"],
            "{name}: {kinds:?}"
        );
        for _ in 0..3 {
            rig.undo(name).await;
        }
        assert_eq!(rig.branch(), "main", "{name}");
        assert!(!rig.has_branch("feature"), "{name}");
        assert_eq!(rig.file(), "1\n2\n3\n4\n5 local\n", "{name}");
        assert!(rig.stashes().is_empty(), "{name}");
        rig.stop().await;

        std::env::set_var(ENV, "always");
        let mut rig = tracking_rig(backend.clone()).await;
        rig.ok(name, OperationKind::BranchCreateTracking, args.clone())
            .await;
        assert_eq!(rig.branch(), "feature", "{name}");
        assert_eq!(rig.file(), "1 feature\n2\n3\n4\n5 local\n", "{name}");
        rig.stop().await;
        std::env::remove_var(ENV);
    }
}

/// The remote has `refs/pull/7/head`, a commit editing line 1.
async fn pr_rig(backend: Arc<dyn GitBackend>) -> Rig {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", BASE, "base")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .branch("work")
        .unwrap()
        .checkout("work")
        .unwrap()
        .commit_file("a.txt", "1 pr\n2\n3\n4\n5\n", "pr commit")
        .unwrap()
        .push("work")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    let tip = repo.git(&["rev-parse", "work"]);
    repo.git_in_remote(&["update-ref", "refs/pull/7/head", tip.trim()]);
    repo.git(&["branch", "-q", "-D", "work"]);
    let rig = Rig::with_repo(backend, repo).await;
    rig.dirty_last_line();
    rig
}

#[tokio::test]
async fn fetch_pull_request_as_branch_and_check_it_out_on_a_dirty_tree() {
    let _env = ENV_LOCK.lock().await;
    std::env::remove_var(ENV);
    let args = json!({
        "remote": "origin",
        "remote_ref": "refs/pull/7/head",
        "branch": "pr/7",
        "checkout": true,
    });
    for (name, backend) in backends() {
        let mut rig = pr_rig(backend.clone()).await;
        let e = rig
            .call(OperationKind::FetchRefAsBranch, args.clone())
            .await
            .unwrap_err();
        assert_asks(name, &e, "checkout");
        assert!(
            !rig.has_branch("pr/7"),
            "{name}: the refused checkout's branch is taken back"
        );
        assert!(rig.stashes().is_empty(), "{name}");

        rig.ok(name, OperationKind::FetchRefAsBranch, always(args.clone()))
            .await;
        assert_eq!(rig.branch(), "pr/7", "{name}");
        assert_eq!(rig.file(), "1 pr\n2\n3\n4\n5 local\n", "{name}");
        assert!(rig.stashes().is_empty(), "{name}");
        let kinds = rig.journal_kinds().await;
        assert_eq!(
            kinds[..3],
            ["StashPop", "FetchRefAsBranch", "StashPush"],
            "{name}: {kinds:?}"
        );
        for _ in 0..3 {
            rig.undo(name).await;
        }
        assert_eq!(rig.branch(), "main", "{name}");
        assert!(!rig.has_branch("pr/7"), "{name}");
        assert_eq!(rig.file(), "1\n2\n3\n4\n5 local\n", "{name}");
        assert!(rig.stashes().is_empty(), "{name}");
        rig.stop().await;

        std::env::set_var(ENV, "always");
        let mut rig = pr_rig(backend.clone()).await;
        rig.ok(name, OperationKind::FetchRefAsBranch, args.clone())
            .await;
        assert_eq!(rig.branch(), "pr/7", "{name}");
        assert_eq!(rig.file(), "1 pr\n2\n3\n4\n5 local\n", "{name}");
        rig.stop().await;
        std::env::remove_var(ENV);
    }
}

/// Runs `command` on a tree whose line 5 is edited, in `ask` then (on a
/// fresh rig) `always`, checks `after` both times, then the undo story:
/// `StashPush`, the operation, `StashPop`; three undos put HEAD and the
/// edit back.
async fn ask_then_always(
    rig: impl Fn(Arc<dyn GitBackend>) -> std::pin::Pin<Box<dyn std::future::Future<Output = Rig>>>,
    command: OperationKind,
    args: impl Fn(&Rig) -> Value,
    operation: &str,
    after: &str,
) {
    let _env = ENV_LOCK.lock().await;
    std::env::remove_var(ENV);
    for (name, backend) in backends() {
        let mut r = rig(backend.clone()).await;
        r.dirty_last_line();
        let head = r.rev("HEAD");
        let e = r.call(command, args(&r)).await.unwrap_err();
        assert_asks(name, &e, operation);
        assert_eq!(r.rev("HEAD"), head, "{name}");
        assert!(r.stashes().is_empty(), "{name}");

        r.ok(name, command, always(args(&r))).await;
        assert_eq!(r.file(), after, "{name}");
        assert!(r.stashes().is_empty(), "{name}");
        assert!(!r.pending().contains("pending_auto_stash"), "{name}");
        let kinds = r.journal_kinds().await;
        let op = format!("{command:?}");
        assert_eq!(
            kinds[..3],
            ["StashPop", op.as_str(), "StashPush"],
            "{name}: {kinds:?}"
        );
        for _ in 0..3 {
            r.undo(name).await;
        }
        assert_eq!(r.rev("HEAD"), head, "{name}");
        assert_eq!(r.file(), "1\n2\n3\n4\n5 local\n", "{name}");
        assert!(r.stashes().is_empty(), "{name}");
        r.stop().await;

        std::env::set_var(ENV, "always");
        let mut r = rig(backend.clone()).await;
        r.dirty_last_line();
        r.ok(name, command, args(&r)).await;
        assert_eq!(r.file(), after, "{name}");
        assert!(r.stashes().is_empty(), "{name}");
        r.stop().await;
        std::env::remove_var(ENV);
    }
}

#[tokio::test]
async fn cherry_pick_on_a_dirty_tree() {
    ask_then_always(
        |b| Box::pin(Rig::new(b, "1 other\n2\n3\n4\n5\n")),
        OperationKind::CherryPick,
        |r| json!({ "commits": [r.rev("other")] }),
        "cherry-pick",
        "1 other\n2\n3\n4\n5 local\n",
    )
    .await;
}

#[tokio::test]
async fn revert_on_a_dirty_tree() {
    ask_then_always(
        |b| {
            Box::pin(async move {
                let rig = Rig::new(b, "1 other\n2\n3\n4\n5\n").await;
                rig.repo.git(&["merge", "-q", "--ff-only", "other"]);
                rig
            })
        },
        OperationKind::Revert,
        |r| json!({ "commit": r.rev("HEAD") }),
        "revert",
        "1\n2\n3\n4\n5 local\n",
    )
    .await;
}

#[tokio::test]
async fn interactive_rebase_on_a_dirty_tree() {
    // `main`: base, then b.txt, then c.txt; the plan swaps the two.
    let rig =
        |b: Arc<dyn GitBackend>| -> std::pin::Pin<Box<dyn std::future::Future<Output = Rig>>> {
            Box::pin(async move {
                let repo = FixtureRepoBuilder::new()
                    .unwrap()
                    .commit_file("a.txt", BASE, "base")
                    .unwrap()
                    .commit_file("b.txt", "b\n", "add b")
                    .unwrap()
                    .commit_file("c.txt", "c\n", "add c")
                    .unwrap()
                    .build();
                Rig::with_repo(b, repo).await
            })
        };
    ask_then_always(
        rig,
        OperationKind::RebaseInteractive,
        |r| {
            json!({ "request": {
                "upstream": r.rev("HEAD~2"),
                "onto": null,
                "steps": [
                    { "commit": r.rev("HEAD"), "action": "Pick" },
                    { "commit": r.rev("HEAD~1"), "action": "Pick" },
                ],
                "autosquash": false,
                "cherry_pick": false,
            } })
        },
        "rebase",
        "1\n2\n3\n4\n5 local\n",
    )
    .await;
}

/// a.txt committed; two stashes: `stash@{1}` "user-a" edits line 1,
/// `stash@{0}` "user-b" adds b.txt. The working tree then edits line 5.
async fn stash_rig(backend: Arc<dyn GitBackend>) -> Rig {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", BASE, "base")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "1 stashed\n2\n3\n4\n5\n").unwrap();
    repo.git(&["stash", "push", "-q", "-m", "user-a"]);
    std::fs::write(repo.root().join("b.txt"), "b stashed\n").unwrap();
    repo.git(&["stash", "push", "-q", "-m", "user-b"]);
    let rig = Rig::with_repo(backend, repo).await;
    rig.dirty_last_line();
    rig
}

#[tokio::test]
async fn stash_pop_and_apply_onto_a_dirty_tree_stash_the_changes_separately() {
    let _env = ENV_LOCK.lock().await;
    std::env::remove_var(ENV);
    for (name, backend) in backends() {
        for (command, word) in [
            (OperationKind::StashPop, "stash pop"),
            (OperationKind::StashApply, "stash apply"),
        ] {
            let mut rig = stash_rig(backend.clone()).await;
            let before = rig.stashes();
            let e = rig.call(command, json!({ "id": 1 })).await.unwrap_err();
            assert_asks(name, &e, word);
            assert_eq!(rig.stashes(), before, "{name}/{word}");

            // stash@{1} ("user-a") is chosen; the auto-stash is pushed on
            // top (a separate entry), so the chosen one is applied from
            // stash@{2}, then the auto-stash is popped back on top.
            rig.ok(name, command, always(json!({ "id": 1 }))).await;
            assert_eq!(rig.file(), "1 stashed\n2\n3\n4\n5 local\n", "{name}/{word}");
            let left = rig.stashes();
            assert!(!left.contains("auto-stash"), "{name}/{word}: {left}");
            assert!(left.contains("user-b"), "{name}/{word}: {left}");
            assert_eq!(
                left.contains("user-a"),
                command == OperationKind::StashApply,
                "{name}/{word}: {left}"
            );
            assert!(
                !rig.pending().contains("pending_auto_stash"),
                "{name}/{word}"
            );

            let kinds = rig.journal_kinds().await;
            let op = format!("{command:?}");
            assert_eq!(
                kinds[..3],
                ["StashPop", op.as_str(), "StashPush"],
                "{name}/{word}: {kinds:?}"
            );
            for _ in 0..3 {
                rig.undo(name).await;
            }
            assert_eq!(rig.file(), "1\n2\n3\n4\n5 local\n", "{name}/{word}");
            // The two stashes of the user, and no auto-stash (an undone pop
            // stores its stash back on top of the list).
            let list = rig.stashes();
            assert_eq!(list.lines().count(), 2, "{name}/{word}: {list}");
            assert!(
                list.contains("user-a") && list.contains("user-b"),
                "{name}/{word}: {list}"
            );
            rig.stop().await;
        }

        // always from the config.
        std::env::set_var(ENV, "always");
        let mut rig = stash_rig(backend.clone()).await;
        rig.ok(name, OperationKind::StashPop, json!({ "id": 1 }))
            .await;
        assert_eq!(rig.file(), "1 stashed\n2\n3\n4\n5 local\n", "{name}");
        assert_eq!(rig.stashes().lines().count(), 1, "{name}");
        rig.stop().await;
        std::env::remove_var(ENV);
    }
}

#[tokio::test]
async fn a_chosen_stash_that_conflicts_leaves_the_auto_stash_waiting() {
    let _env = ENV_LOCK.lock().await;
    std::env::set_var(ENV, "always");
    for (name, backend) in backends() {
        let mut rig = stash_rig(backend.clone()).await;
        // HEAD moves on line 1: "user-a" now conflicts on a clean tree.
        std::fs::write(rig.repo.root().join("a.txt"), "1 head\n2\n3\n4\n5\n").unwrap();
        rig.repo.git(&["commit", "-q", "-am", "head edit"]);
        rig.dirty_last_line();
        let e = rig
            .call(OperationKind::StashPop, json!({ "id": 1 }))
            .await
            .unwrap_err();
        assert!(e.message.contains("stash@{0}"), "{name}: {}", e.message);
        // The auto-stash waits as stash@{0}, the chosen one is kept by git.
        let list = rig.stashes();
        assert_eq!(list.lines().count(), 3, "{name}: {list}");
        assert!(
            list.lines().next().unwrap().contains("auto-stash"),
            "{name}: {list}"
        );
        let record = rig.pending();
        assert!(record.contains("PopFailed"), "{name}: {record}");
        rig.stop().await;
    }
    std::env::remove_var(ENV);
}

#[tokio::test]
async fn only_untracked_files_in_the_way_are_stashed_and_only_they() {
    let _env = ENV_LOCK.lock().await;
    std::env::remove_var(ENV);
    for (name, backend) in backends() {
        for mode in ["ask", "always"] {
            // `other` adds b.txt; the tree has an untracked b.txt (in the
            // way) and an untracked notes.txt (not in the way), nothing else.
            let repo = FixtureRepoBuilder::new()
                .unwrap()
                .commit_file("a.txt", BASE, "base")
                .unwrap()
                .branch("other")
                .unwrap()
                .checkout("other")
                .unwrap()
                .commit_file("b.txt", "b other\n", "add b")
                .unwrap()
                .checkout("main")
                .unwrap()
                .build();
            let mut rig = Rig::with_repo(backend.clone(), repo).await;
            std::fs::write(rig.repo.root().join("b.txt"), "b local\n").unwrap();
            std::fs::write(rig.repo.root().join("notes.txt"), "notes\n").unwrap();

            std::env::set_var(ENV, mode);
            let args = if mode == "ask" {
                let e = rig
                    .call(OperationKind::Checkout, to_other())
                    .await
                    .unwrap_err();
                assert_asks(name, &e, "checkout");
                assert!(rig.stashes().is_empty(), "{name}/{mode}");
                always(to_other())
            } else {
                to_other()
            };
            // Checked out; b.txt cannot come back next to the tracked one,
            // so the stash waits (pending), holding b.txt and not notes.txt.
            let _ = rig.call(OperationKind::Checkout, args).await;
            assert_eq!(rig.branch(), "other", "{name}/{mode}");
            assert_eq!(rig.b(), "b other\n", "{name}/{mode}");
            assert_eq!(
                std::fs::read_to_string(rig.repo.root().join("notes.txt")).unwrap(),
                "notes\n",
                "{name}/{mode}: notes.txt never left"
            );
            assert_eq!(rig.stashes().lines().count(), 1, "{name}/{mode}");
            let untracked = rig
                .repo
                .git(&["show", "--name-only", "--format=", "stash@{0}^3"]);
            assert_eq!(untracked.trim(), "b.txt", "{name}/{mode}");
            assert!(
                rig.pending().contains("pending_auto_stash"),
                "{name}/{mode}"
            );
            rig.stop().await;
        }
    }
    std::env::remove_var(ENV);
}
