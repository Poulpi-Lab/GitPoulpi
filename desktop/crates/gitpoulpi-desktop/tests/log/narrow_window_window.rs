//! A 1000 x 700 window, as the terminal UI at the same size: the title bar keeps Global search and the
//! gear in the window (the path is cut, "Open in" goes when the whole path leaves no room for it), and
//! the Log gives the Ref column up whole and keeps the graph instead of squeezing every column.

use crate::log_audit_common;

use gpui_kit::{px, size, AppContext as _, TestAppContext};
use log_audit_common::*;

fn resize(cx: &mut TestAppContext, win: &mut Win, w: f32, h: f32) {
    win.v.simulate_resize(size(px(w), px(h)));
    redraw(cx, win);
    redraw(cx, win);
}

#[gpui_kit::test]
fn at_1000_by_700_search_and_the_gear_stay_in_the_title_bar(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    for asked in [1000.0, 760.0, 640.0] {
        resize(cx, &mut win, asked, 700.0);
        // The window keeps its own least size: what it really is.
        let width = cx
            .update_window(win.window, |_, w, _| w.viewport_size().width)
            .unwrap()
            .as_f32();
        let search = bounds(&mut win, "title-search");
        let gear = bounds(&mut win, "title-gear");
        assert!(
            gear.right() <= px(width) && gear.size.width > px(0.0),
            "the gear is in a {width} px window: {gear:?}"
        );
        assert!(
            search.right() <= gear.left(),
            "Global search is left of the gear at {width}: {search:?}"
        );
        let row = bounds(&mut win, "title-path");
        assert!(
            row.right() <= search.left(),
            "the path ends before Global search at {width}: {row:?} {search:?}"
        );
        // "Open in" is either wholly on the title's line or pushed off it, never drawn over the search.
        let open_in = bounds(&mut win, "title-open-in");
        let on_line = open_in.top() < row.bottom();
        assert!(
            !on_line || open_in.left() >= row.right() && open_in.right() <= search.left(),
            "Open in sits between the path and the search when it is on the line at {width}: {open_in:?} {row:?}"
        );
    }
    // In the narrowest the temporary repository's path leaves no room for "Open in".
    let row = bounds(&mut win, "title-path");
    let open_in = bounds(&mut win, "title-open-in");
    assert!(
        open_in.top() >= row.bottom(),
        "Open in gave way: {open_in:?} {row:?}"
    );
}

#[gpui_kit::test]
fn at_1000_by_700_the_log_gives_up_the_ref_column_and_keeps_the_graph(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    resize(cx, &mut win, 1000.0, 700.0);
    let layout = win
        .ws
        .read_with(&win.v, |ws, cx| ws.log.read(cx).column_layout());
    assert_eq!(layout.ref_w, 0.0, "Ref is given up: {layout:?}");
    assert!(layout.graph_w > 0.0, "the graph stays: {layout:?}");
    assert!(on_screen(&mut win, "log-graph-1"), "the graph is drawn");
    // Every header cell drawn is a real column: none squeezed to a sliver.
    let mut cells = 0;
    while on_screen(&mut win, &format!("log-head-{cells}")) {
        let cell = bounds(&mut win, &format!("log-head-{cells}"));
        assert!(cell.size.width >= px(30.0), "header {cells} is {cell:?}");
        cells += 1;
    }
    let drawn = [
        layout.graph_w,
        layout.author_w,
        layout.date_w,
        layout.sha_w,
        layout.message_w,
    ]
    .iter()
    .filter(|w| **w > 0.0)
    .count();
    assert_eq!(cells, drawn, "one header per drawn column");
}

/// At 800 x 600 the Author column keeps four letters of a name and the ellipsis ("Dana..."), as the terminal
/// UI's cells show "Dana": its floor carries the cell's padding and the ellipsis' room.
///
/// Falsified: without the ellipsis room in the floor the column is 56 px and draws "Da...".
#[gpui_kit::test]
fn at_800_by_600_the_author_column_keeps_four_letters(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    resize(cx, &mut win, 800.0, 600.0);
    let layout = win
        .ws
        .read_with(&win.v, |ws, cx| ws.log.read(cx).column_layout());
    assert_eq!(layout.ref_w, 0.0, "Ref is given up: {layout:?}");
    assert!(layout.author_w > 0.0, "Author stays: {layout:?}");
    // Four 10 px cells, the 16 px padding and the 16 px ellipsis.
    assert!(layout.author_w >= 72.0, "Author is {}", layout.author_w);
}
