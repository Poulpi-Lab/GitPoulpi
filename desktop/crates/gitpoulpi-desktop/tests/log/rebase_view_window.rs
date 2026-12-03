//! The interactive rebase as the terminal UI shows it: a full view in the Log's column (not a popup), the
//! header with its Cancel at the right, the rows (drag handle, the action button, the node, the hash and
//! message, "split..."), the footer with the keys line and Autosquash, the shortcuts line with Reset, Cancel
//! and Start, driven by real mouse gestures.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_core::domain::RebaseAction;
use gitpoulpi_desktop::history::rebase::{self, RebaseView};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, AppContext as _, Entity, TestAppContext};

fn linear() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two")
        .unwrap()
        .commit_file("three.txt", "3\n", "three")
        .unwrap()
        .build()
}

fn view(cx: &mut TestAppContext) -> Entity<RebaseView> {
    cx.update(|cx| rebase::current(cx))
        .expect("the view is open")
}

fn open_view(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    let opened = open_log(cx, repo, 4);
    select(cx, &opened.1, oid(repo, "HEAD~3"));
    run(
        cx,
        opened.0,
        "palette.interactive_rebase_from_selected_commit",
    );
    assert!(rebase_open(cx, opened.0));
    settle(cx, opened.0);
    opened
}

fn summaries(cx: &mut TestAppContext) -> Vec<String> {
    view(cx).read_with(cx, |v, _| v.rows().into_iter().map(|r| r.summary).collect())
}

#[gpui_kit::test]
fn the_view_takes_the_logs_column_and_lays_out_header_rows_footer_and_buttons_like_the_terminal_ui(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, _ws) = open_view(cx, &repo);
    // No popup: a view in the column between the Refs and the details panes.
    assert!(!dialog_open(cx, window));
    let panel = bounds(cx, window, "rebase-view");
    let win = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    assert!(panel.origin.x > px(100.0), "{panel:?}");
    assert!(panel.right() < win.width, "{panel:?}");
    assert!(panel.size.width > px(400.0) && panel.size.height > px(200.0));

    // The header's Cancel is at the top right; the footer's buttons at the bottom right in the terminal
    // UI's order: Reset, Cancel, Start.
    let top_cancel = bounds(cx, window, "rebase-cancel-top");
    assert!(top_cancel.right() <= panel.right());
    assert!(top_cancel.top() < bounds(cx, window, "rebase-rows").top());
    let (reset, cancel, start) = (
        bounds(cx, window, "rebase-reset"),
        bounds(cx, window, "rebase-cancel"),
        bounds(cx, window, "rebase-start"),
    );
    assert!(reset.right() <= cancel.left() && cancel.right() <= start.left());
    assert!(
        start.right() <= panel.right() && start.top() > bounds(cx, window, "rebase-rows").bottom()
    );

    // A row: the drag handle, the action button, then the text; three rows, newest on top.
    let (h, a) = (
        bounds(cx, window, "rebase-handle-0"),
        bounds(cx, window, "rebase-action-0"),
    );
    assert!(h.right() <= a.left());
    let r0 = bounds(cx, window, "rebase-line-0");
    let r1 = bounds(cx, window, "rebase-line-1");
    assert!(r0.bottom() <= r1.top() + px(1.0));
    assert_eq!(r0.size.height, r1.size.height, "the rows are one height");
    // "split..." sits at the right end of a row.
    let split = bounds(cx, window, "rebase-split-0");
    assert!(split.left() > a.right() && split.right() <= r0.right());
    assert_eq!(summaries(cx), ["three", "two", "one"]);
    // The title on the frame's top border, in a notch of the line (no line through the text).
    let title = bounds(cx, window, "rebase-title");
    assert!(
        title.top() < panel.top() && title.bottom() > panel.top(),
        "{title:?} {panel:?}"
    );
    assert_title_notched(cx, window, "rebase-title");
}

#[gpui_kit::test]
fn the_action_button_opens_its_list_and_a_click_on_a_choice_sets_it(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_view(cx, &repo);
    let p = centre(cx, window, "rebase-action-1");
    click_at(cx, window, p, NONE);
    assert!(view(cx).read_with(cx, |v, _| v.dropdown_open()));
    assert!(drawn(cx, window, "rebase-dropdown"));
    // The list: Pick, Reword, Squash, Fixup, Drop, Edit (a rebase has them all); Drop is the fifth.
    let p = centre(cx, window, "rebase-choice-4");
    click_at(cx, window, p, NONE);
    let actions: Vec<_> =
        view(cx).read_with(cx, |v, _| v.rows().into_iter().map(|r| r.action).collect());
    assert_eq!(actions[1], RebaseAction::Drop);
    assert!(!view(cx).read_with(cx, |v, _| v.dropdown_open()));
    // A click on the button again closes a list it opened.
    let p = centre(cx, window, "rebase-action-0");
    click_at(cx, window, p, NONE);
    assert!(drawn(cx, window, "rebase-dropdown"));
    click_at(cx, window, p, NONE);
    assert!(!drawn(cx, window, "rebase-dropdown"));
}

#[gpui_kit::test]
fn dragging_a_rows_handle_onto_another_row_moves_it_and_a_double_click_rewords(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, _ws) = open_view(cx, &repo);
    let from = centre(cx, window, "rebase-handle-0");
    let to = centre(cx, window, "rebase-line-2");
    drag(cx, window, from, to);
    assert_eq!(summaries(cx), ["two", "one", "three"]);
    // A double click on a row is Reword with its message editor open.
    let p = centre(cx, window, "rebase-line-1");
    double_click_at(cx, window, p);
    assert!(view(cx).read_with(cx, |v, _| v.is_editing_message()));
    assert_eq!(
        view(cx).read_with(cx, |v, _| v.rows()[1].action),
        RebaseAction::Reword
    );
}

#[gpui_kit::test]
fn the_buttons_start_cancel_and_reset_do_what_their_keys_do(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_view(cx, &repo);
    let before = oid_of_head(&repo);
    // Drop the newest, Reset by the button, then Cancel by the header's button: nothing changed.
    press(cx, window, "d");
    assert_eq!(
        view(cx).read_with(cx, |v, _| v.rows()[0].action),
        RebaseAction::Drop
    );
    let p = centre(cx, window, "rebase-reset");
    click_at(cx, window, p, NONE);
    assert!(!view(cx).read_with(cx, |v, _| v.is_edited()));
    let p = centre(cx, window, "rebase-cancel-top");
    click_at(cx, window, p, NONE);
    assert!(!rebase_open(cx, window), "Cancel closes the view");
    assert!(ws.read_with(cx, |ws, _| ws.rebase_view().is_none()));
    assert_eq!(oid_of_head(&repo), before);

    // Start by the button: one undo entry.
    select(cx, &ws, oid(&repo, "HEAD~3"));
    run(
        cx,
        window,
        "palette.interactive_rebase_from_selected_commit",
    );
    settle(cx, window);
    press(cx, window, "d");
    let p = centre(cx, window, "rebase-start");
    click_at(cx, window, p, NONE);
    assert!(!rebase_open(cx, window), "Start closes the view");
    wait_until(cx, "the rebase", |_| subjects(&repo)[0] == "two");
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
}
