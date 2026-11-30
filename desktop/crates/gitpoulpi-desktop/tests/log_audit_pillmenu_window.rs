//! The menu of a ref pill: the ref's rows and its commit's in one list, in the terminal UI's groups.

mod commit_ops_common;
mod log_audit_common;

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
