//! Naming a branch or a tag inline in the Log's Ref column, as the terminal UI does: the box sits on the
//! commit's row, Enter confirms, a refused name is written on the row and the box stays, Esc cancels.

use crate::commit_ops_common::wait_until;
use crate::log_audit_common;

use gitpoulpi_desktop::panels::log::InlineKind;
use gitpoulpi_i18n::msg::{menu_log as m, menu_pill as p};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;
use log_audit_common::*;

fn repo() -> FixtureRepo {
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

fn pick(cx: &mut TestAppContext, win: &mut Win, row: usize, label: &str) {
    let at = message_point(win, row);
    right_click_at(cx, win, at);
    let rows = menu_rows(cx, win).unwrap();
    let ix = rows
        .iter()
        .position(|r| r.contains(label))
        .unwrap_or_else(|| panic!("no {label:?} in {rows:?}"));
    click_menu_row(cx, win, ix);
}

fn inline(cx: &mut TestAppContext, win: &Win) -> Option<(gitpoulpi_core::domain::Oid, InlineKind)> {
    win.ws.read_with(cx, |ws, cx| ws.log.read(cx).inline_open())
}

#[gpui_kit::test]
fn create_branch_here_opens_a_box_on_the_commits_row_refuses_a_bad_name_on_the_row_and_creates_a_good_one(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, repo(), 3);
    pick(cx, &mut win, 1, m::CREATE_BRANCH_HERE.get());
    let (commit, kind) = inline(cx, &win).expect("the box opened");
    assert_eq!(kind, InlineKind::Branch);
    assert_eq!(
        commit.to_hex(),
        win.repo.git(&["rev-parse", "HEAD~1"]).trim(),
        "on the commit the menu was opened on"
    );
    assert!(on_screen(&mut win, "log-inline-box"), "the box is drawn");
    // The box sits in the Ref column of that commit's row.
    let row = bounds(&mut win, "log-row-1");
    let boxed = bounds(&mut win, "log-inline-box");
    assert!(boxed.origin.y >= row.origin.y && boxed.bottom() <= row.bottom() + gpui_kit::px(1.0));
    // A name git refuses is written on the same row and the box stays open.
    win.v.simulate_input("bad name");
    press_key(cx, &mut win, "enter");
    assert!(inline(cx, &win).is_some(), "the box stays open");
    let why = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).inline_error())
        .expect("the refusal is kept");
    assert!(!why.is_empty());
    assert!(
        on_screen(&mut win, "log-inline-error"),
        "written on the row"
    );
    assert!(win
        .repo
        .git(&["branch", "--list", "bad*"])
        .trim()
        .is_empty());
    // Typing again clears it; a good name creates the branch there and closes the box.
    for _ in 0.."bad name".len() {
        press_key(cx, &mut win, "backspace");
    }
    win.v.simulate_input("feature-x");
    press_key(cx, &mut win, "enter");
    assert!(inline(cx, &win).is_none(), "closed");
    wait_until(cx, "the branch", |_| {
        win.repo
            .git(&["branch", "--list", "feature-x"])
            .contains("feature-x")
    });
    assert_eq!(
        win.repo.git(&["rev-parse", "feature-x"]).trim(),
        win.repo.git(&["rev-parse", "side"]).trim(),
        "created on the commit of the row (where `side` also is)"
    );
}

#[gpui_kit::test]
fn escape_cancels_the_box_and_creates_nothing_and_an_existing_name_is_refused(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, repo(), 3);
    pick(cx, &mut win, 1, m::CREATE_BRANCH_HERE.get());
    win.v.simulate_input("side");
    press_key(cx, &mut win, "enter");
    assert!(
        inline(cx, &win).is_some(),
        "`side` exists: refused, box open"
    );
    assert!(win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).inline_error())
        .is_some());
    press_key(cx, &mut win, "escape");
    assert!(inline(cx, &win).is_none(), "Esc closed the box");
    assert!(!on_screen(&mut win, "log-inline-box"));
    assert_eq!(win.repo.git(&["branch", "--list"]).lines().count(), 2);
}

#[gpui_kit::test]
fn create_tag_here_names_the_tag_in_the_box(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 3);
    pick(cx, &mut win, 1, m::CREATE_TAG_HERE.get());
    assert_eq!(inline(cx, &win).map(|i| i.1), Some(InlineKind::Tag));
    win.v.simulate_input("v9");
    press_key(cx, &mut win, "enter");
    wait_until(cx, "the tag", |_| {
        win.repo.git(&["tag", "--list", "v9"]).contains("v9")
    });
    assert_eq!(
        win.repo.git(&["rev-parse", "v9^{commit}"]).trim(),
        win.repo.git(&["rev-parse", "HEAD~1"]).trim()
    );
}

#[gpui_kit::test]
fn renaming_a_branch_from_its_pill_edits_its_name_in_the_box_over_the_pill(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, repo(), 3);
    // `side` is the pill on "add a".
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).unwrap();
    let rename = rows
        .iter()
        .position(|r| r.contains("Rename"))
        .unwrap_or_else(|| panic!("{rows:?}"));
    click_menu_row(cx, &mut win, rename);
    assert_eq!(
        inline(cx, &win).map(|i| i.1),
        Some(InlineKind::Rename("side".into()))
    );
    // The box starts with the old name; replace it.
    for _ in 0.."side".len() {
        press_key(cx, &mut win, "backspace");
    }
    win.v.simulate_input("flank");
    press_key(cx, &mut win, "enter");
    wait_until(cx, "the rename", |_| {
        win.repo
            .git(&["branch", "--list", "flank"])
            .contains("flank")
    });
    let _ = p::CHECKOUT;
}
