//! The pointer over things that can be carried (`util::grab`): the open hand while a dialog's title bar, a
//! Log ref pill or a Log column header is only hovered (the owner's call for the pills and headers: they are
//! carried more than clicked), the arrow over a changed file's row (a row), the closed hand while it is
//! really dragged (press, move in steps), and no closed hand once the button is up. A resize grip keeps its
//! arrow during its drag, a column edge its resize arrow, and the controls inside a header or a pill keep
//! their pointing hand. Real mouse events on the headless window.

use crate::commit_ops_common;
use crate::log_audit_common;

use gitpoulpi_desktop::util::grab;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    point, px, AppContext as _, CursorStyle, MouseButton, Pixels, Point, TestAppContext,
};
use log_audit_common::*;

/// Two commits, `side` on the first, `main` on the second: the Log shows a pill on each row.
fn two_pills() -> FixtureRepo {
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

/// The carried-thing shape the window asks for now.
fn shown(cx: &mut TestAppContext, win: &Win) -> Option<CursorStyle> {
    cx.update_window(win.window, |_, w, cx| grab::shown(w, cx))
        .unwrap()
}

fn hover(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_move(at, None, NO_MODS);
    redraw(cx, win);
}

/// Presses at `from` and moves to `to` in steps with the button held, without letting go.
fn press_and_carry(cx: &mut TestAppContext, win: &mut Win, from: Point<Pixels>, to: Point<Pixels>) {
    win.v.simulate_mouse_down(from, MouseButton::Left, NO_MODS);
    redraw(cx, win);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, Some(MouseButton::Left), NO_MODS);
        redraw(cx, win);
    }
}

fn release(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_up(at, MouseButton::Left, NO_MODS);
    redraw(cx, win);
}

fn dragging(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| cx.has_active_drag())
}

#[gpui_kit::test]
fn a_ref_pill_shows_the_open_hand_on_hover_and_the_closed_hand_only_while_carried(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, two_pills(), 3);
    let pill = bounds(&mut win, "log-pill-1").center();
    assert_eq!(shown(cx, &win), None, "nothing carried, nothing hovered");
    hover(cx, &mut win, pill);
    // A pill is carried onto other rows: the open hand, not the pointing one.
    assert_eq!(shown(cx, &win), Some(grab::HOVER), "hovered: the open hand");
    assert!(!pointing(cx, &win), "hovered: no pointing hand");
    // Carried down the Log, over other rows: the closed hand all the way.
    let away = point(pill.x + px(260.0), pill.y + px(70.0));
    press_and_carry(cx, &mut win, pill, away);
    assert!(dragging(cx), "the pill is really carried");
    assert_eq!(
        shown(cx, &win),
        Some(grab::HELD),
        "carried: the closed hand"
    );
    release(cx, &mut win, away);
    assert!(!dragging(cx));
    assert_ne!(shown(cx, &win), Some(grab::HELD), "let go: no closed hand");
    // Whatever the drop opened goes; back on the pill, the open hand again.
    commit_ops_common::press(cx, win.window, "escape");
    hover(cx, &mut win, pill);
    assert_eq!(shown(cx, &win), Some(grab::HOVER));
}

/// The Log's column headers are carried to reorder the columns: the open hand on hover, the closed hand while
/// one is carried. The column edges between them keep their resize arrow, and the Author header's filter
/// keeps the pointing hand of a button.
#[gpui_kit::test]
fn a_log_column_header_shows_the_open_hand_and_its_edges_and_filter_keep_theirs(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, two_pills(), 3);
    let head = bounds(&mut win, "log-head-3");
    // Over the label, away from the edges and the filter.
    let at = point(head.left() + px(14.0), head.center().y);
    hover(cx, &mut win, at);
    assert_eq!(
        shown(cx, &win),
        Some(grab::HOVER),
        "a header: the open hand"
    );
    assert!(!pointing(cx, &win), "a header: no pointing hand");

    let funnel = bounds(&mut win, "author-funnel").center();
    hover(cx, &mut win, funnel);
    assert!(pointing(cx, &win), "the filter: the pointing hand");
    assert_eq!(shown(cx, &win), None, "the filter: no open hand");

    let edge = (0..16)
        .map(|i| format!("log-handle-{i}"))
        .find(|sel| on_screen(&mut win, sel))
        .expect("a column edge is drawn");
    let band = bounds(&mut win, &edge);
    hover(cx, &mut win, point(band.center().x, head.center().y));
    assert_eq!(
        under(cx, &win),
        Some(CursorStyle::ResizeColumn),
        "a column edge: the resize arrow"
    );
    assert_eq!(shown(cx, &win), None, "a column edge: no open hand");

    // Carried along the header row: the closed hand all the way.
    let to = point(at.x + px(160.0), at.y);
    press_and_carry(cx, &mut win, at, to);
    assert_eq!(
        shown(cx, &win),
        Some(grab::HELD),
        "a carried header: the closed hand"
    );
    release(cx, &mut win, to);
    assert_ne!(shown(cx, &win), Some(grab::HELD), "let go: no closed hand");
}

/// The shape the markers say the window shows now.
fn under(cx: &mut TestAppContext, win: &Win) -> Option<CursorStyle> {
    cx.update_window(win.window, |_, w, cx| grab::under_pointer(w, cx))
        .unwrap()
}

#[gpui_kit::test]
fn a_dialog_title_bar_shows_the_open_hand_and_the_closed_hand_while_it_moves(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, two_pills(), 3);
    {
        win.v
            .simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
        redraw(cx, &mut win);
    }
    let head = commit_ops_common::oid_of_head(&win.repo);
    commit_ops_common::select(cx, &win.ws, head);
    commit_ops_common::run(cx, win.window, "git_prefix.edit_message");
    assert!(commit_ops_common::dialog_open(cx, win.window));
    redraw(cx, &mut win);
    let bar = bounds(&mut win, "dialog-bar-reword");
    let at = point(bar.left() + px(120.0), bar.top() + px(10.0));
    hover(cx, &mut win, at);
    assert_eq!(
        shown(cx, &win),
        Some(grab::HOVER),
        "the title bar: the open hand"
    );
    let to = point(at.x + px(40.0), at.y + px(30.0));
    press_and_carry(cx, &mut win, at, to);
    assert!(dragging(cx));
    assert_eq!(shown(cx, &win), Some(grab::HELD), "moving: the closed hand");
    release(cx, &mut win, to);
    assert!(!dragging(cx));
    // The dialog came along, so the pointer is still on its title bar: the open hand again.
    assert_eq!(shown(cx, &win), Some(grab::HOVER), "let go: the open hand");

    // A corner grip resizes: its arrow stays during the drag, never a hand.
    let corner = bounds(&mut win, "dialog-grip-bottom-right-reword").center();
    let out = point(corner.x + px(30.0), corner.y + px(20.0));
    press_and_carry(cx, &mut win, corner, out);
    assert!(dragging(cx));
    assert_eq!(
        shown(cx, &win),
        Some(CursorStyle::ResizeUpLeftDownRight),
        "a resize keeps its arrow"
    );
    release(cx, &mut win, out);
    assert_ne!(shown(cx, &win), Some(grab::HELD));
}

/// The shapes GPUI is asked for: the hands themselves, except on Windows, whose toolkit platform shows both
/// hands as the arrow: there they are stand-ins the window turns into our own hand cursors.
#[test]
fn the_carried_shapes_are_the_hands_or_their_windows_stand_ins() {
    #[cfg(not(windows))]
    assert_eq!(
        (grab::HOVER, grab::HELD),
        (CursorStyle::OpenHand, CursorStyle::ClosedHand)
    );
    #[cfg(windows)]
    assert_eq!(
        (grab::HOVER, grab::HELD),
        (CursorStyle::Crosshair, CursorStyle::OperationNotAllowed)
    );
}

/// Whether the window shows the pointing hand of a button now.
fn pointing(cx: &mut TestAppContext, win: &Win) -> bool {
    cx.update_window(win.window, |_, w, cx| grab::pointing(w, cx))
        .unwrap()
}

/// `two_pills` with a changed file, so the working changes list it.
fn pills_and_a_change() -> FixtureRepo {
    let repo = two_pills();
    std::fs::write(repo.root().join("a.txt"), "a\nmore\n").unwrap();
    repo
}

/// A row of the changed files is a row, as in the terminal UI: the plain arrow at rest (neither hand), the
/// closed hand only while it is carried. A ref pill: the open hand, then the closed hand.
#[gpui_kit::test]
fn a_changed_file_row_shows_the_arrow_and_a_pill_the_open_hand_both_closed_while_carried(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, pills_and_a_change(), 3);
    let ws = win.ws.clone();
    commit_ops_common::wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .section_len(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
                == 1
                && ws.right.read(cx).shows_working_changes()
        })
    });
    redraw(cx, &mut win);
    let row = bounds(&mut win, "wip-row-ufiles-0");
    // Over the file name, away from the row's Stage button.
    let at = point(row.left() + px(60.0), row.center().y);
    hover(cx, &mut win, at);
    assert!(
        !pointing(cx, &win),
        "a file row is not a button: no pointing hand"
    );
    assert_eq!(shown(cx, &win), None, "a file row: no open hand either");
    let away = point(at.x, at.y + px(120.0));
    press_and_carry(cx, &mut win, at, away);
    assert!(dragging(cx), "the row is really carried");
    assert_eq!(
        shown(cx, &win),
        Some(grab::HELD),
        "carried: the closed hand"
    );
    release(cx, &mut win, away);
    commit_ops_common::press(cx, win.window, "escape");

    let pill = bounds(&mut win, "log-pill-1").center();
    hover(cx, &mut win, pill);
    assert_eq!(
        shown(cx, &win),
        Some(grab::HOVER),
        "a ref pill: the open hand"
    );
    let away = point(pill.x + px(260.0), pill.y + px(70.0));
    press_and_carry(cx, &mut win, pill, away);
    assert_eq!(
        shown(cx, &win),
        Some(grab::HELD),
        "a carried pill: the closed hand"
    );
    release(cx, &mut win, away);
}
