//! The menu of a ref pill: the ref's rows and its commit's in one list, in the terminal UI's groups.

use crate::log_audit_common;

use gitpoulpi_i18n::msg::{menu_log as m, menu_pill as p, menu_ref};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;
use log_audit_common::*;

/// main at "add b", `side` on "add a" (its own row).
fn branches_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    repo.git(&["branch", "side", "HEAD~1"]);
    repo
}

#[gpui_kit::test]
fn right_clicking_a_pill_opens_the_merged_menu_of_the_ref_and_its_commit(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, branches_repo(), 3);
    // `side` is on "add a", not the checked-out branch.
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    let pos = |label: &str| -> usize {
        rows.iter()
            .position(|r| r.contains(label))
            .unwrap_or_else(|| panic!("no row {label:?} in {rows:?}"))
    };
    // The terminal UI's groups: check out (a submenu of the ref and the commit) comes before the merge
    // rows, the history rows of the commit after the worktree submenu, copy rows after the rename and
    // delete rows, the tag rows last.
    let checkout = pos(p::CHECKOUT.get());
    let merge = pos(&menu_ref::merge_into("side", "main"));
    let worktree = pos(p::WORKTREE_FROM.get());
    let branch_here = pos(m::CREATE_BRANCH_HERE.get());
    let rename = pos(&menu_ref::rename("side"));
    let copy_name = pos(p::COPY_BRANCH_NAME.get());
    let copy_more = pos(p::COPY_MORE.get());
    let tag_here = pos(m::CREATE_TAG_HERE.get());
    assert!(
        checkout < merge && merge < worktree && worktree < branch_here,
        "{rows:?}"
    );
    assert!(
        branch_here < rename && rename < copy_name && copy_name < copy_more,
        "{rows:?}"
    );
    assert!(copy_more < tag_here, "{rows:?}");
    // Rows of both kinds are there.
    pos(m::REVERT.get());
    pos(m::APPLY_PATCH.get());
    // No rule leads, trails or doubles.
    assert_ne!(rows.first().map(String::as_str), Some("-"));
    assert_ne!(rows.last().map(String::as_str), Some("-"));
    assert!(
        !rows.windows(2).any(|w| w[0] == "-" && w[1] == "-"),
        "{rows:?}"
    );
    // A row of the ref runs on that ref: Rename opens its prompt, and the menu closes.
    click_menu_row(cx, &mut win, rename);
    assert!(
        menu_rows(cx, &win).is_none(),
        "the menu closed after a row ran"
    );
}

#[gpui_kit::test]
fn the_pill_menu_keeps_the_pull_request_row_grayed_with_its_reason(cx: &mut TestAppContext) {
    // The fixture has no remote, so the pull request row cannot run: like the terminal UI's pill menu it
    // stays in its own group (after the history rows, before Apply patch) and carries its reason.
    let mut win = open_drawn(cx, branches_repo(), 3);
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let (rows, pr) = win.ws.read_with(cx, |ws, cx| {
        let items = ws.log.read(cx).menu().unwrap().read(cx).items().to_vec();
        let rows: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        let pr = items
            .iter()
            .find(|i| i.label.contains(p::HINT_START_PR.get()))
            .map(|i| (i.label.clone(), i.disabled.clone()));
        (rows, pr)
    });
    let (label, why) = pr.unwrap_or_else(|| panic!("no pull request row in {rows:?}"));
    assert!(why.is_some_and(|w| !w.is_empty()), "grayed with a reason");
    let at_pr = rows.iter().position(|r| *r == label).unwrap();
    let patch = rows.iter().position(|r| r == m::APPLY_PATCH.get()).unwrap();
    let revert = rows.iter().position(|r| r == m::REVERT.get()).unwrap();
    assert!(revert < at_pr && at_pr < patch, "{rows:?}");
}

#[gpui_kit::test]
fn the_pill_menus_copy_rows_and_branch_link_sit_in_the_copy_group(cx: &mut TestAppContext) {
    // The terminal UI's `pill_menu`: the ref's Copy submenu folds into "Copy..." and "Copy link to branch on
    // remote" follows "Copy commit SHA"; neither is left among the rename and delete rows.
    let repo = branches_repo();
    let bare = tempfile::tempdir().unwrap();
    let bare_path = bare.path().join("origin.git");
    let bare_str = bare_path.to_str().unwrap();
    repo.git(&["init", "-q", "--bare", bare_str]);
    repo.git(&["remote", "add", "origin", bare_str]);
    repo.git(&["push", "-q", "-u", "origin", "side"]);
    let mut win = open_drawn(cx, repo, 3);
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    let pos = |label: &str| -> usize {
        rows.iter()
            .position(|r| r.contains(label))
            .unwrap_or_else(|| panic!("no row {label:?} in {rows:?}"))
    };
    let copy_sha = pos(p::COPY_COMMIT_SHA.get());
    let branch_link = pos(menu_ref::COPY_BRANCH_LINK.get());
    let copy_more = pos(p::COPY_MORE.get());
    assert!(
        copy_sha < branch_link && branch_link < copy_more,
        "{rows:?}"
    );
    let copy_subs = rows
        .iter()
        .filter(|r| r.ends_with(" >") && r.contains(menu_ref::COPY.get()))
        .count();
    assert_eq!(copy_subs, 1, "only Copy...: {rows:?}");
    // No rule splits the copy group.
    assert!(
        !rows[copy_sha..=copy_more].iter().any(|r| r == "-"),
        "{rows:?}"
    );
}
