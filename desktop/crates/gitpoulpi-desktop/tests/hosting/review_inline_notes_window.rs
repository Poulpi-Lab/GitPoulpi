//! Notes that sit on a line are drawn under that line inside the diff's own rows (the terminal's
//! annotation rows), not in a panel under the diff; the ones the rows do not carry go after the hunks.

use crate::gesture_common as g;
use crate::review_common::*;

use gpui_kit::{px, AppContext as _, Entity, TestAppContext};

fn row_of_line(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
    line: u32,
) -> usize {
    let diff = view(cx, ws).read_with(cx, |v, _| v.diff().clone());
    diff.read_with(cx, |d, _| {
        (0..d.row_count())
            .find(|r| d.row_numbers(*r).is_some_and(|n| n[1] == Some(line)))
            .expect("the line is in the diff")
    })
}

/// The host's thread on line 2 is a card right under the row of line 2, inside the diff body, and the
/// next row of the diff comes after it.
#[gpui_kit::test]
fn a_thread_is_drawn_under_its_line_inside_the_diff_rows(cx: &mut TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    g::settle(cx, window);
    let row = row_of_line(cx, &ws, 2);
    let (above, card, body) = (
        g::bounds(cx, window, &format!("drow-{row}")),
        g::bounds(cx, window, "rv-note-0"),
        g::bounds(cx, window, "diff-body"),
    );
    assert!(card.top() >= above.bottom() - px(1.0), "under its line");
    assert!(
        card.top() >= body.top() && card.bottom() <= body.bottom(),
        "{card:?} inside {body:?}"
    );
    assert!(g::drawn(cx, window, &format!("drow-{}", row + 1)));
    let below = g::bounds(cx, window, &format!("drow-{}", row + 1));
    assert!(
        below.top() >= card.bottom() - px(1.0),
        "the next row follows the card"
    );
    assert!(
        !g::drawn(cx, window, "rv-notes-scroll"),
        "no separate panel under the diff"
    );
}

/// The notes follow the layout: a toggle that rebuilds the rows keeps them under their line.
#[gpui_kit::test]
fn the_notes_stay_under_their_line_when_the_layout_changes(cx: &mut TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    g::settle(cx, window);
    let diff = view(cx, &ws).read_with(cx, |v, _| v.diff().clone());
    cx.update_window(window, |_, _, cx| {
        diff.update(cx, |d, cx| d.agent_set_split(true, cx));
    })
    .unwrap();
    for _ in 0..30 {
        g::settle(cx, window);
    }
    let row = row_of_line(cx, &ws, 2);
    let above = g::bounds(cx, window, &format!("drow-{row}"));
    let card = g::bounds(cx, window, "rv-note-0");
    assert!(
        card.top() >= above.bottom() - px(1.0),
        "{card:?} under {above:?}"
    );
}
