//! Real gestures: a Log row left out by the author filter (picked in the funnel's popup) or by the find
//! bar draws EVERY text column (Message, Author, Date, SHA) in one dimmed colour, not bold, while the
//! lit rows keep theirs and the left-out row's graph and ref pill paint exactly what they painted before
//! the filter (the terminal UI's rule, `log_table::row`).

use crate::log_audit_common;

use gitpoulpi_core::domain::Oid;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{Bounds, Hsla, Pixels, TestAppContext};
use log_audit_common::*;

/// Newest first: delta (Bob), gamma (Alice), beta (Bob, tag `v1`), alpha (Alice).
fn repo() -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap();
    for (who, email, message) in [
        ("Alice Example", "alice@example.com", "alpha init"),
        ("Bob Example", "bob@example.com", "beta fix"),
        ("Alice Example", "alice@example.com", "gamma add"),
        ("Bob Example", "bob@example.com", "delta more"),
    ] {
        b = b
            .config("user.name", who)
            .unwrap()
            .config("user.email", email)
            .unwrap()
            .commit(message)
            .unwrap();
        if message == "beta fix" {
            b = b.annotated_tag("v1").unwrap();
        }
    }
    b.build()
}

/// The Log row of `rev`.
fn row(cx: &mut TestAppContext, win: &Win, rev: &str) -> usize {
    let oid = Oid::from_hex(win.repo.git(&["rev-parse", rev]).trim()).unwrap();
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).row_of(oid))
        .unwrap_or_else(|| panic!("{rev} has a row"))
}

/// The colour and weight of each text column of row `ix`, as the last frame drew them.
fn text_columns(cx: &mut TestAppContext, win: &mut Win, ix: usize) -> Vec<(String, Hsla, bool)> {
    redraw(cx, win);
    [
        "log-message",
        "log-author-tip",
        "log-date-tip",
        "log-sha-tip",
    ]
    .iter()
    .map(|name| {
        let sel = format!("{name}-{ix}");
        // On screen, so the colour noted is this frame's.
        bounds(win, &sel);
        let color = gitpoulpi_desktop::weight::drawn_color(&sel)
            .unwrap_or_else(|| panic!("`{sel}` noted no colour"));
        let bold =
            sel.starts_with("log-message") && crate::gesture_common::is_bold(cx, win.window, &sel);
        (sel, color, bold)
    })
    .collect()
}

/// The fills painted inside the Ref and Graph cells of row `ix` (the pill's fill, the lane band), with
/// where: what the graph and the pill look like, left of the Message.
fn graph_and_pill(
    cx: &mut TestAppContext,
    win: &mut Win,
    ix: usize,
) -> Vec<(Bounds<Pixels>, Hsla)> {
    redraw(cx, win);
    let row = bounds(win, &format!("log-row-{ix}"));
    let graph = bounds(win, &format!("log-graph-{ix}"));
    let region = Bounds::from_corners(row.origin, gpui_kit::point(graph.right(), row.bottom()));
    crate::gesture_common::fills(cx, win.window)
        .into_iter()
        .filter(|p| crate::gesture_common::within(&p.bounds, &region))
        .map(|p| (p.bounds, p.color))
        .collect()
}

/// Checks a filtered frame against the frame before the filter: `out` (the tagged beta) dimmed in every
/// text column, `lit` (gamma) not, and `out`'s graph and pill unchanged.
fn assert_dimmed(
    cx: &mut TestAppContext,
    win: &mut Win,
    before: &[(String, Hsla, bool)],
    before_paint: &[(Bounds<Pixels>, Hsla)],
) {
    let out = row(cx, win, "HEAD~2");
    let lit = row(cx, win, "HEAD~1");
    let skin = crate::gesture_common::window_skin(cx);
    let after = text_columns(cx, win, out);
    let dim = after[0].1;
    assert_ne!(
        dim, skin.muted,
        "the dimmed colour is not the lit rows' muted"
    );
    assert_ne!(dim, skin.text);
    for ((sel, color, bold), (_, was, _)) in after.iter().zip(before) {
        assert_eq!(*color, dim, "`{sel}` is in the one dimmed colour");
        assert!(!bold, "`{sel}` is not bold");
        assert_ne!(*was, dim, "`{sel}` was not dimmed before the filter");
    }
    for (sel, color, _) in text_columns(cx, win, lit) {
        assert_ne!(color, dim, "lit `{sel}` keeps its colour");
    }
    let paint = graph_and_pill(cx, win, out);
    assert!(!paint.is_empty(), "the pill paints a fill");
    assert_eq!(
        paint, before_paint,
        "the graph and the pill are left as they are"
    );
}

#[gpui_kit::test]
fn the_author_filter_dims_every_text_column_of_the_other_rows(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 4);
    let out = row(cx, &win, "HEAD~2");
    let before = text_columns(cx, &mut win, out);
    let before_paint = graph_and_pill(cx, &mut win, out);
    // Alice (the first author row, under Clear) through the funnel's popup, then Esc keeps the filter.
    let funnel = bounds(&mut win, "author-funnel");
    click_at(cx, &mut win, funnel.center(), NO_MODS);
    let alice = bounds(&mut win, "author-popup-row-1");
    click_at(cx, &mut win, alice.center(), NO_MODS);
    press_key(cx, &mut win, "escape");
    let (on, open) = win.ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        (log.author_filter_on(), log.author_popup_open())
    });
    assert!(on && !open, "Alice chosen, the popup closed");
    assert_dimmed(cx, &mut win, &before, &before_paint);
}

#[gpui_kit::test]
fn the_find_bar_dims_every_text_column_of_the_other_rows(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 4);
    let out = row(cx, &win, "HEAD~2");
    let before = text_columns(cx, &mut win, out);
    let before_paint = graph_and_pill(cx, &mut win, out);
    press_key(cx, &mut win, "f");
    win.v.simulate_input("gamma");
    redraw(cx, &mut win);
    let hits = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).search_hits());
    assert_eq!(hits.len(), 1, "gamma only: {hits:?}");
    assert_dimmed(cx, &mut win, &before, &before_paint);
}
