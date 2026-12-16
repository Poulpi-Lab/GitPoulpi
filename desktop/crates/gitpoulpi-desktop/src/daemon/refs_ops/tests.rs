use super::*;
use gitpoulpi_core::domain::{RefVisibility, StashId, TagSync};

fn oid(n: u8) -> Oid {
    Oid([n; 20])
}

fn base(kind: RefKind, at: u8) -> Ref {
    Ref {
        kind,
        target: oid(at),
        visibility: RefVisibility::Shown,
        is_head: false,
        upstream: None,
        tag_sync: None,
        multi_remote: None,
    }
}

fn local(name: &str, at: u8, head: bool, upstream: Option<&str>) -> Ref {
    Ref {
        is_head: head,
        upstream: upstream.map(str::to_string),
        ..base(RefKind::LocalBranch { name: name.into() }, at)
    }
}

fn remote(r: &str, name: &str, at: u8) -> Ref {
    base(
        RefKind::RemoteBranch {
            remote: r.into(),
            name: name.into(),
        },
        at,
    )
}

fn tag(name: &str, sync: Option<TagSync>) -> Ref {
    Ref {
        tag_sync: sync,
        ..base(RefKind::Tag { name: name.into() }, 1)
    }
}

fn snap() -> Snapshot {
    Snapshot::new(
        vec![
            local("main", 1, true, Some("origin/main")),
            local("feature/x", 2, false, None),
            remote("origin", "main", 1),
            remote("origin", "topic", 3),
            tag("v1", None),
        ],
        vec![Stash {
            id: StashId(0),
            message: "wip".into(),
            branch_at_creation: "main".into(),
            timestamp: 0,
            commit: Some(oid(9)),
            base: None,
        }],
    )
}

#[test]
fn names_are_checked_like_the_terminal_ui_checks_them() {
    let refs = snap().refs;
    assert_eq!(
        validate_new_ref(NewRef::Branch, " feat/y ", &refs).as_deref(),
        Ok("feat/y")
    );
    for bad in ["", "a b", "a..b", "-x", "x/", "a.lock", "@", "a~1", "a//b"] {
        assert!(
            validate_new_ref(NewRef::Branch, bad, &refs).is_err(),
            "{bad}"
        );
    }
    assert!(validate_new_ref(NewRef::Branch, "main", &refs).is_err());
    assert!(
        validate_new_ref(NewRef::Branch, "feature", &refs).is_err(),
        "a branch named like a folder of another clashes"
    );
    assert!(validate_new_ref(NewRef::Branch, "feature/x/y", &refs).is_err());
    assert!(
        validate_new_ref(NewRef::Tag, "main", &refs).is_ok(),
        "tags and branches have their own namespaces"
    );
    assert!(validate_new_ref(NewRef::Tag, "v1", &refs).is_err());
    assert!(validate_rename("main", "main", &refs).is_ok());
    assert!(validate_rename("main", "feature/x", &refs).is_err());
}

#[test]
fn an_upstream_must_exist_and_empty_unsets() {
    let refs = snap().refs;
    assert_eq!(validate_upstream("", &refs), Ok(None));
    assert_eq!(
        validate_upstream("origin/topic", &refs),
        Ok(Some("origin/topic".into()))
    );
    assert!(validate_upstream("origin/nope", &refs).is_err());
}

#[test]
fn a_remote_branch_checks_out_through_a_tracking_branch() {
    let s = snap();
    match checkout_plan(&RefTarget::Remote("origin/topic".into()), &s) {
        Plan::Confirm { action, danger, .. } => {
            assert!(!danger);
            assert_eq!(
                action,
                Action::BranchCreateTracking {
                    local_name: "topic".into(),
                    upstream: "origin/topic".into()
                }
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        checkout_plan(&RefTarget::Remote("origin/main".into()), &s),
        Plan::Say(_)
    ));
    assert!(matches!(
        checkout_plan(&RefTarget::Local("feature/x".into()), &s),
        Plan::Submit {
            action: Action::CheckoutBranch(_),
            ..
        }
    ));
}

#[test]
fn deleting_a_branch_asks_the_daemon_what_it_would_lose_first() {
    let s = snap();
    // The checked-out one too: the daemon's answer is the question (check out another, then delete).
    for name in ["main", "feature/x"] {
        match delete_branch_plan(&s, name) {
            Plan::Submit {
                action: Action::BranchDeleteCheck(n),
                ..
            } => assert_eq!(n, name),
            other => panic!("{other:?}"),
        }
    }
    // main has a remote twin: both deletes are offered, but the local half is the checked-out one.
    assert!(matches!(
        delete_remote_plan(&s, &RefTarget::Local("main".into()), true),
        Plan::Say(_)
    ));
    assert!(matches!(
        delete_remote_plan(&s, &RefTarget::Local("main".into()), false),
        Plan::Confirm {
            action: Action::BranchDeleteRemote {
                and_local: None,
                ..
            },
            ..
        }
    ));
    assert!(matches!(
        delete_remote_plan(&s, &RefTarget::Local("feature/x".into()), false),
        Plan::Say(_)
    ));
    let by_remote = delete_targets(&s, &RefTarget::Remote("origin/topic".into()));
    assert_eq!(by_remote.local, None);
    assert_eq!(by_remote.remote, Some(("origin".into(), "topic".into())));
}

#[test]
fn a_fast_forward_needs_a_branch_and_a_difference() {
    let s = snap();
    assert!(matches!(
        ff_plan(&s, &RefTarget::Local("feature/x".into()), true),
        Plan::Submit {
            action: Action::FastForward { .. },
            ..
        }
    ));
    assert!(matches!(
        ff_plan(&s, &RefTarget::Remote("origin/main".into()), false),
        Plan::Say(_)
    ));
    let detached = Snapshot::new(vec![local("a", 1, false, None)], vec![]);
    assert!(matches!(
        ff_plan(&detached, &RefTarget::Local("a".into()), true),
        Plan::Say(_)
    ));
}

#[test]
fn the_tag_delete_question_follows_where_the_tag_lives() {
    let only_here = Snapshot::new(vec![tag("t", Some(TagSync::default()))], vec![]);
    assert!(matches!(
        tag_delete_start(&only_here, "t", false),
        TagDelete::Plan(p) if matches!(*p, Plan::Confirm { .. })
    ));
    let both = Snapshot::new(
        vec![tag(
            "t",
            Some(TagSync {
                pushed_to: vec!["origin".into()],
                differs_on: vec![],
                local: true,
                deleted_on: Box::default(),
            }),
        )],
        vec![],
    );
    match tag_delete_start(&both, "t", true) {
        TagDelete::Ask(rows, first) => {
            // The palette's "delete from remote" starts on the remote row.
            assert_eq!(first, 1);
            assert_eq!(
                rows,
                vec![
                    TagScope::Local,
                    TagScope::Remote("origin".into()),
                    TagScope::Both("origin".into())
                ]
            );
        }
        _ => panic!("asks where"),
    }
    // Deleting here while a remote has it runs at once and says the remote still has it.
    assert!(matches!(
        tag_scope_plan(&both, "t", &TagScope::Local, &["origin".to_string()]),
        Plan::Submit {
            action: Action::TagDeleteKeepRemote { .. },
            ..
        }
    ));
    assert!(matches!(
        tag_scope_plan(&both, "t", &TagScope::Both("origin".into()), &[]),
        Plan::Confirm {
            danger: true,
            action: Action::TagDeleteBoth { .. },
            ..
        }
    ));
}

#[test]
fn pushing_a_tag_needs_a_default_remote() {
    let s = snap();
    assert!(matches!(
        push_tag_plan(&s, "v1"),
        Plan::Submit {
            action: Action::TagPush { .. },
            ..
        }
    ));
    let none = Snapshot::new(vec![local("a", 1, true, None)], vec![]);
    assert!(matches!(push_tag_plan(&none, "v1"), Plan::Say(_)));
}

#[test]
fn a_drop_offers_merge_rebase_interactive_rebase_and_fast_forward_and_checks_the_branch_out_first()
{
    let s = snap();
    let src = RefTarget::Local("main".into());
    let dst = RefTarget::Local("feature/x".into());
    let rows = drop_rows(&s, &src, &dst);
    let ops: Vec<_> = rows.iter().map(|r| r.op).collect();
    // No history read: the ancestry is unknown, so the rows that move the target lead and those that
    // move the dragged branch follow below a rule.
    assert_eq!(
        ops,
        [
            Some(DropOp::Merge),
            Some(DropOp::Rebase),
            Some(DropOp::InteractiveRebase),
            Some(DropOp::FastForward),
            None,
            Some(DropOp::MergeIntoSource),
            Some(DropOp::FastForwardSource),
        ],
        "the terminal UI's order"
    );
    assert!(drop_rows(&s, &src, &src).is_empty());
    // A tag is dropped on any ref (the terminal UI's rule); a stash is never a drop source.
    assert!(drop_is_valid(&RefTarget::Tag("v1".into()), &dst));
    assert!(!drop_is_valid(&RefTarget::Stash(0), &dst));
    match drop_plan(&s, DropOp::Merge, &src, &dst, Default::default()) {
        Plan::Submit {
            action: Action::CheckoutThen { branch, then },
            ..
        } => {
            assert_eq!(branch, "feature/x");
            assert!(matches!(*then, Action::Merge(_)));
        }
        other => panic!("{other:?}"),
    }
    // Rebase of the checked-out source needs no checkout.
    assert!(matches!(
        drop_plan(&s, DropOp::Rebase, &src, &dst, Default::default()),
        Plan::Submit {
            action: Action::Rebase(_),
            ..
        }
    ));
}

#[test]
fn the_qualified_spelling_is_git_s() {
    assert_eq!(
        qualified_ref_name(&RefTarget::Remote("origin/x".into())).as_deref(),
        Some("refs/remotes/origin/x")
    );
    assert_eq!(qualified_ref_name(&RefTarget::Stash(1)), None);
}

#[test]
fn the_tag_fetch_take_and_force_push_plans_follow_where_the_tag_differs() {
    // A tag only a remote has: Fetch asks the default remote that has it.
    let remote_only = Snapshot::new(
        vec![
            remote("origin", "main", 1),
            tag(
                "t",
                Some(TagSync {
                    pushed_to: vec!["origin".into()],
                    differs_on: vec![],
                    local: false,
                    deleted_on: Box::default(),
                }),
            ),
        ],
        vec![],
    );
    assert!(matches!(
        tag_fetch_plan(&remote_only, "t"),
        Plan::Submit { action: Action::TagFetch { remote, .. }, .. } if remote == "origin"
    ));
    // A tag no remote has: nothing to fetch, and nothing to take or force push either.
    let only_here = Snapshot::new(vec![tag("t", Some(TagSync::default()))], vec![]);
    assert!(matches!(tag_fetch_plan(&only_here, "t"), Plan::Say(_)));
    assert!(matches!(
        tag_take_remote_plan(&only_here, "t"),
        Plan::Say(_)
    ));
    assert!(matches!(tag_force_push_plan(&only_here, "t"), Plan::Say(_)));
    // A tag that differs: take the remote's at once, replace the remote's only after asking.
    let differs = Snapshot::new(
        vec![
            remote("origin", "main", 1),
            tag(
                "t",
                Some(TagSync {
                    pushed_to: vec![],
                    differs_on: vec!["origin".into()],
                    local: true,
                    deleted_on: Box::default(),
                }),
            ),
        ],
        vec![],
    );
    assert!(matches!(
        tag_take_remote_plan(&differs, "t"),
        Plan::Submit {
            action: Action::TagTakeRemote { .. },
            ..
        }
    ));
    assert!(matches!(
        tag_force_push_plan(&differs, "t"),
        Plan::Confirm {
            danger: true,
            action: Action::TagForcePush { .. },
            ..
        }
    ));
}

fn ops(rows: &[DropRow]) -> Vec<Option<DropOp>> {
    rows.iter().map(|r| r.op).collect()
}

#[test]
fn a_local_branch_dropped_on_a_remote_one_offers_a_push_that_plans_one() {
    let s = snap();
    let (src, dst) = (
        RefTarget::Local("feature/x".into()),
        RefTarget::Remote("origin/topic".into()),
    );
    assert!(drop_is_valid(&src, &dst));
    let rows = drop_rows(&s, &src, &dst);
    // The push, then (below a rule) the request rows: feature/x was never pushed, so "Start a pull
    // request" is grayed with the reason and "Push and start" is the way. Below another rule, the rows
    // that bring feature/x up to origin/topic (after the push: feature/x is not known to be behind).
    assert_eq!(
        ops(&rows),
        [
            Some(DropOp::Push),
            None,
            Some(DropOp::PullRequest),
            Some(DropOp::PushAndPullRequest),
            None,
            Some(DropOp::MergeIntoSource),
            Some(DropOp::FastForwardSource),
        ]
    );
    assert!(rows[2]
        .why
        .as_deref()
        .unwrap_or_default()
        .contains("push feature/x first"));
    assert!(rows[3].why.is_none());
    assert!(rows[0].label.contains("feature/x") && rows[0].label.contains("origin/topic"));
    assert!(matches!(
        drop_plan(&s, DropOp::Push, &src, &dst, Default::default()),
        Plan::Submit {
            action: Action::Push { .. },
            ..
        }
    ));
    // The other way round offers nothing: a remote branch is not pushed onto a local one.
    assert!(drop_rows(&s, &dst, &src)
        .iter()
        .all(|r| r.op != Some(DropOp::Push)));
}

#[test]
fn a_remote_branch_dropped_on_a_local_one_offers_merge_rebase_fast_forward_and_a_pull_from_its_upstream(
) {
    let s = snap();
    let (src, dst) = (
        RefTarget::Remote("origin/main".into()),
        RefTarget::Local("feature/x".into()),
    );
    let rows = drop_rows(&s, &src, &dst);
    assert_eq!(
        ops(&rows),
        [
            Some(DropOp::Merge),
            Some(DropOp::Rebase),
            Some(DropOp::FastForward)
        ],
        "feature/x does not track origin/main: no pull"
    );
    // `main` tracks `origin/main`: the pull row is there.
    let main = RefTarget::Local("main".into());
    let rows = drop_rows(&s, &src, &main);
    assert_eq!(rows.last().and_then(|r| r.op), Some(DropOp::Pull));
    assert!(matches!(
        drop_plan(&s, DropOp::Pull, &src, &main, Default::default()),
        Plan::Submit { .. }
    ));
}

#[test]
fn a_tag_dropped_on_a_branch_offers_the_move_and_the_two_merges_below_a_rule() {
    let s = snap();
    let tag = RefTarget::Tag("v1".into());
    let rows = drop_rows(&s, &tag, &RefTarget::Local("feature/x".into()));
    assert_eq!(
        ops(&rows),
        [
            Some(DropOp::MoveTag),
            Some(DropOp::MergeTagIntoBranch),
            None,
            Some(DropOp::MergeBranchIntoTag)
        ]
    );
    // On a remote branch or another tag: only the move.
    let on_remote = drop_rows(&s, &tag, &RefTarget::Remote("origin/topic".into()));
    assert_eq!(ops(&on_remote), [Some(DropOp::MoveTag)]);
    // A tag already on the target's commit has nothing to move: the row is grayed with the reason.
    let with_log = s
        .clone()
        .with_history(Default::default(), Default::default());
    let same = drop_rows(&with_log, &tag, &RefTarget::Local("main".into()));
    assert!(same[0].why.is_some(), "{same:?}");
    // The move plans a tag move.
    assert!(matches!(
        drop_plan(
            &s,
            DropOp::MoveTag,
            &tag,
            &RefTarget::Local("feature/x".into()),
            Default::default()
        ),
        Plan::Submit {
            action: Action::TagMove { .. },
            ..
        }
    ));
}

#[test]
fn the_merge_row_names_what_the_fast_forward_policy_does() {
    use gitpoulpi_core::domain::{CommitGraph, CommitNode, MergeFastForward as P};
    let node = |id: u8, parents: &[u8]| CommitNode {
        id: oid(id),
        parents: parents.iter().map(|p| oid(*p)).collect(),
        summary: String::new(),
        message: String::new(),
        author_name: String::new(),
        author_email: String::new(),
        timestamp: 0,
        refs: Vec::new(),
    };
    // 1 <- 2 (main) <- 3 (feature), and 4 (side) branching from 1.
    let graph = CommitGraph {
        nodes: vec![node(4, &[1]), node(3, &[2]), node(2, &[1]), node(1, &[])],
    };
    let refs = vec![
        local("main", 2, true, None),
        local("feature", 3, false, None),
        local("side", 4, false, None),
    ];
    let rows = |policy: P, from: &str, to: &str| {
        let snap = Snapshot::new(refs.clone(), vec![]).with_history(graph.clone(), policy);
        drop_rows(
            &snap,
            &RefTarget::Local(from.into()),
            &RefTarget::Local(to.into()),
        )
    };
    let merge = |policy: P, from: &str, to: &str| rows(policy, from, to).remove(0);
    assert!(merge(P::Never, "feature", "main")
        .label
        .ends_with("(merge commit)"));
    assert!(merge(P::Allowed, "feature", "main")
        .label
        .ends_with("(fast-forwards)"));
    assert!(merge(P::Only, "feature", "main")
        .label
        .ends_with("(fast-forward only)"));
    // The explicit Fast-forward row stays beside it under every policy.
    for policy in P::ALL {
        assert!(rows(*policy, "feature", "main")
            .iter()
            .any(|r| r.op == Some(DropOp::FastForward) && r.why.is_none()));
    }
    // A diverged pair: nothing to explain, and `only` grays the row with the reason.
    assert!(!merge(P::Never, "side", "main").label.contains('('));
    let only = merge(P::Only, "side", "main");
    assert!(only.why.is_some(), "{only:?}");
    // The diverged Fast-forward row is grayed as well.
    let ff = rows(P::Never, "side", "main")
        .into_iter()
        .find(|r| r.op == Some(DropOp::FastForward))
        .unwrap();
    assert!(ff.why.is_some());
}

/// `1 <- 2 (main, checked out) <- 3 (feature)`, `4 (side)` branching from 1, `origin/main` at 1: the
/// terminal UI's `ref_drop` fixture.
fn ancestry() -> Snapshot {
    use gitpoulpi_core::domain::{CommitGraph, CommitNode, MergeFastForward};
    let node = |id: u8, parents: &[u8]| CommitNode {
        id: oid(id),
        parents: parents.iter().map(|p| oid(*p)).collect(),
        summary: String::new(),
        message: String::new(),
        author_name: String::new(),
        author_email: String::new(),
        timestamp: 0,
        refs: Vec::new(),
    };
    let graph = CommitGraph {
        nodes: vec![node(4, &[1]), node(3, &[2]), node(2, &[1]), node(1, &[])],
    };
    let refs = vec![
        local("main", 2, true, Some("origin/main")),
        local("feature", 3, false, None),
        local("side", 4, false, None),
        remote("origin", "main", 1),
        remote("origin", "feature", 3),
    ];
    Snapshot::new(refs, vec![]).with_history(graph, MergeFastForward::default())
}

/// Each row of a drop: its op, its glyph and text, the reason when grayed; rules left out.
fn rows_of(s: &Snapshot, src: RefTarget, dst: RefTarget) -> Vec<(DropOp, String, Option<String>)> {
    drop_rows(s, &src, &dst)
        .into_iter()
        .filter_map(|r| {
            r.op.map(|op| (op, format!("{} {}", r.glyph, r.label), r.why))
        })
        .collect()
}

/// `main` (2) is behind `feature` (3): dragging main onto feature moves main. The rows that do it come
/// first and are offered; the ones that would move feature stay, grayed with the reason.
#[test]
fn a_branch_dragged_onto_one_it_is_behind_offers_to_move_the_dragged_branch_first() {
    let s = ancestry();
    let rows = rows_of(
        &s,
        RefTarget::Local("main".into()),
        RefTarget::Local("feature".into()),
    );
    let order: Vec<DropOp> = rows.iter().map(|r| r.0).collect();
    assert_eq!(
        order,
        [
            DropOp::FastForwardSource,
            DropOp::MergeIntoSource,
            DropOp::Rebase,
            DropOp::InteractiveRebase,
            DropOp::Merge,
            DropOp::FastForward,
        ],
        "{rows:?}"
    );
    assert_eq!(rows[0].1, "\u{21A0} Fast-forward main to feature");
    assert!(rows[0].2.is_none() && rows[1].2.is_none() && rows[2].2.is_none());
    assert!(rows[1].1.contains("Merge feature into main"), "{rows:?}");
    assert_eq!(
        rows[3].2.as_deref(),
        Some("main has nothing the target lacks: nothing to replay")
    );
    assert_eq!(rows[4].2.as_deref(), Some("feature already contains main"));
    assert_eq!(rows[5].2.as_deref(), Some("feature is already ahead"));
    // The rule sits between the two groups.
    let all = drop_rows(
        &s,
        &RefTarget::Local("main".into()),
        &RefTarget::Local("feature".into()),
    );
    assert_eq!(all[4].op, None, "{all:?}");
}

/// The other way round (`feature` ahead of `main`): the rows that move the target lead, the dragged
/// branch's own moves are grayed.
#[test]
fn a_branch_dragged_onto_one_behind_it_offers_to_move_the_target_first() {
    let s = ancestry();
    let rows = rows_of(
        &s,
        RefTarget::Local("feature".into()),
        RefTarget::Local("main".into()),
    );
    assert_eq!(rows[0].0, DropOp::Merge, "{rows:?}");
    let find = |op| rows.iter().find(|r| r.0 == op).unwrap();
    assert!(find(DropOp::FastForward).2.is_none());
    assert_eq!(
        find(DropOp::FastForwardSource).2.as_deref(),
        Some("feature is already ahead")
    );
    assert_eq!(
        find(DropOp::MergeIntoSource).2.as_deref(),
        Some("feature already contains main")
    );
    assert_eq!(rows.last().unwrap().0, DropOp::FastForwardSource);
}

/// Diverged (`side` vs `main`): both merges and both rebases are offered, both fast-forwards grayed as
/// diverged.
#[test]
fn diverged_branches_offer_both_merges_and_gray_both_fast_forwards() {
    let s = ancestry();
    let rows = rows_of(
        &s,
        RefTarget::Local("side".into()),
        RefTarget::Local("main".into()),
    );
    for op in [
        DropOp::Merge,
        DropOp::MergeIntoSource,
        DropOp::Rebase,
        DropOp::InteractiveRebase,
    ] {
        assert!(
            rows.iter().any(|r| r.0 == op && r.2.is_none()),
            "{op:?}: {rows:?}"
        );
    }
    let diverged = rows
        .iter()
        .filter(|r| {
            r.1.contains("Fast-forward") && r.2.as_deref().is_some_and(|w| w.contains("diverged"))
        })
        .count();
    assert_eq!(diverged, 2, "{rows:?}");
}

/// A local branch behind a remote one: its fast-forward and the merge into it first, then the push.
#[test]
fn a_local_branch_behind_a_remote_one_offers_its_fast_forward_first() {
    let s = ancestry();
    let rows = rows_of(
        &s,
        RefTarget::Local("main".into()),
        RefTarget::Remote("origin/feature".into()),
    );
    let offered: Vec<&str> = rows
        .iter()
        .filter(|r| r.2.is_none())
        .map(|r| r.1.as_str())
        .collect();
    assert_eq!(
        offered[..3],
        [
            "\u{21A0} Fast-forward main to origin/feature",
            "\u{21C6} Merge origin/feature into main (merge commit)",
            "\u{21E7} Push main to origin/feature",
        ],
        "{rows:?}"
    );
}

/// A remote branch the local one already contains (`origin/main` at 1, `main` at 2): the Merge row stays,
/// grayed with the new reason, and the pull is still offered.
#[test]
fn a_remote_branch_already_merged_grays_the_merge_row() {
    let s = ancestry();
    let rows = rows_of(
        &s,
        RefTarget::Remote("origin/main".into()),
        RefTarget::Local("main".into()),
    );
    let merge = rows.iter().find(|r| r.0 == DropOp::Merge).unwrap();
    assert_eq!(
        merge.2.as_deref(),
        Some("main already contains origin/main")
    );
    assert!(rows.iter().any(|r| r.0 == DropOp::Pull && r.2.is_none()));
}

/// The two rows that move the dragged branch plan its fast-forward (no checkout) and the target merged
/// into it (after checking it out).
#[test]
fn the_source_side_rows_plan_the_dragged_branchs_move() {
    let s = ancestry();
    let (src, dst) = (
        RefTarget::Local("feature".into()),
        RefTarget::Local("main".into()),
    );
    match drop_plan(
        &s,
        DropOp::FastForwardSource,
        &dst,
        &src,
        Default::default(),
    ) {
        Plan::Submit {
            action: Action::FastForward {
                branch, checkout, ..
            },
            ..
        } => assert_eq!((branch.as_str(), checkout), ("main", false)),
        other => panic!("{other:?}"),
    }
    match drop_plan(&s, DropOp::MergeIntoSource, &src, &dst, Default::default()) {
        Plan::Submit {
            action: Action::CheckoutThen { branch, then },
            ..
        } => {
            assert_eq!(branch, "feature");
            assert!(matches!(*then, Action::Merge(_)));
        }
        other => panic!("{other:?}"),
    }
}

fn hosted(url: &str) -> Vec<gitpoulpi_core::domain::Remote> {
    vec![gitpoulpi_core::domain::Remote {
        name: "origin".into(),
        fetch_url: url.into(),
        push_url: None,
    }]
}

#[test]
fn a_remote_branch_dropped_on_another_of_its_remote_offers_a_pull_request() {
    let mut s = snap();
    let (src, dst) = (
        RefTarget::Remote("origin/main".into()),
        RefTarget::Remote("origin/topic".into()),
    );
    assert!(drop_is_valid(&src, &dst));
    s.remotes = Some(hosted("https://github.com/acme/app.git"));
    let rows = drop_rows(&s, &src, &dst);
    assert_eq!(ops(&rows), [Some(DropOp::PullRequest)]);
    assert_eq!(rows[0].glyph, "\u{21F1}");
    assert_eq!(
        rows[0].label,
        gitpoulpi_i18n::msg::menu_drop::start_pr("origin/topic", "origin/main")
    );
    assert!(rows[0].why.is_none());
    // An unknown host: the row stays, grayed with the existing reason.
    s.remotes = Some(hosted("https://host.example.invalid/acme/app.git"));
    let rows = drop_rows(&s, &src, &dst);
    assert_eq!(
        rows[0].why.as_deref(),
        Some(gitpoulpi_i18n::msg::pull_request::HOST_UNKNOWN.get())
    );
    // The same plan for both: the shared rule decides, the pair keeps the remote's own spelling.
    match drop_plan(&s, DropOp::PullRequest, &src, &dst, Default::default()) {
        Plan::PullRequest(pr) => {
            assert_eq!(
                (
                    pr.remote.as_str(),
                    pr.source_branch.as_str(),
                    pr.target_branch.as_str()
                ),
                ("origin", "main", "topic")
            );
            assert_eq!(pr.local_branch, None);
        }
        other => panic!("{other:?}"),
    }
    // A remote branch on itself offers nothing.
    assert!(drop_rows(&s, &src, &src).is_empty());
}

#[test]
fn a_pushed_local_branch_on_a_remote_one_offers_both_request_rows_and_the_push_one_pushes_first() {
    let mut s = snap();
    s.refs[1] = local("feature/x", 2, false, Some("origin/feature/x"));
    s.refs.push(remote("origin", "feature/x", 2));
    s.remotes = Some(hosted("https://github.com/acme/app.git"));
    let (src, dst) = (
        RefTarget::Local("feature/x".into()),
        RefTarget::Remote("origin/topic".into()),
    );
    let rows = drop_rows(&s, &src, &dst);
    assert_eq!(
        ops(&rows),
        [
            Some(DropOp::Push),
            None,
            Some(DropOp::PullRequest),
            Some(DropOp::PushAndPullRequest),
            None,
            Some(DropOp::MergeIntoSource),
            Some(DropOp::FastForwardSource),
        ]
    );
    assert!(rows.iter().all(|r| r.why.is_none()), "{rows:?}");
    assert_eq!(
        rows[3].label,
        gitpoulpi_i18n::msg::menu_drop::push_start_pr("feature/x", "origin/topic")
    );
    assert!(matches!(
        drop_plan(
            &s,
            DropOp::PushAndPullRequest,
            &src,
            &dst,
            Default::default()
        ),
        Plan::PushThenPullRequest {
            action: Action::Push { .. },
            ..
        }
    ));
    // A host nothing can address grays both rows, with the same reason.
    s.remotes = Some(hosted("https://host.example.invalid/acme/app.git"));
    let rows = drop_rows(&s, &src, &dst);
    for row in &rows[2..4] {
        assert_eq!(
            row.why.as_deref(),
            Some(gitpoulpi_i18n::msg::pull_request::HOST_UNKNOWN.get()),
            "{row:?}"
        );
    }
}
