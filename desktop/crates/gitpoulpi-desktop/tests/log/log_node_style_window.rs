//! The commit node style (`desktop.ui.log_node_style`), through the real window: Dots (default) keeps
//! the small circles and never a picture, Large dots draws one large disc in the lane's colour, Avatars
//! puts the author's picture in a large circle only while `ui.avatars` is `graph` (the plain dots
//! otherwise). Picked from the command palette, it applies at once, round-trips through `desktop.toml`,
//! is a Settings row of Log & Graph, and a value that cannot be read is the default.

use crate::log_audit_common::*;
use gitpoulpi_desktop::graph::Mark;
use gpui_kit::{AppContext as _, Hsla, TestAppContext};

fn set(cx: &mut TestAppContext, win: &mut Win, key: &str, value: &str) {
    cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::set_setting(cx, key, value))
        .unwrap();
    redraw(cx, win);
}

/// Runs the palette row labelled `label`, as a click on it does.
fn run_palette(cx: &mut TestAppContext, win: &mut Win, label: &str) {
    cx.update_window(win.window, |_, w, cx| {
        let state = gitpoulpi_desktop::commands::context::window_state(w, cx);
        let rows =
            gitpoulpi_desktop::commands::palette::rows("node style", state.palette_context());
        let row = rows
            .into_iter()
            .find(|r| r.label.as_ref() == label)
            .unwrap_or_else(|| panic!("the palette lists {label}"));
        (row.run)(w, cx);
    })
    .unwrap();
    redraw(cx, win);
}

/// The commit nodes the next frame draws: per row, its circles and their colour.
fn nodes(cx: &mut TestAppContext, win: &mut Win) -> Vec<(usize, Vec<Mark>, Hsla)> {
    gitpoulpi_desktop::graph::take_drawn_nodes();
    redraw(cx, win);
    let mut out = gitpoulpi_desktop::graph::take_drawn_nodes();
    out.sort_by_key(|(row, _, _)| *row);
    out.dedup_by_key(|(row, _, _)| *row);
    assert!(out.len() >= 3, "the commits' nodes are drawn: {out:?}");
    out
}

fn avatars_shown(cx: &mut TestAppContext, win: &mut Win) -> usize {
    let n = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
    (0..n)
        .filter(|ix| on_screen(win, &format!("log-avatar-graph-{ix}")))
        .count()
}

fn outer(m: &Mark) -> f32 {
    match *m {
        Mark::Ring { r, half_w } => r + half_w,
        Mark::Disc { r } => r,
    }
}

/// Every node is a small dot and no circle holds a picture.
fn assert_small_dots(cx: &mut TestAppContext, win: &mut Win, why: &str) {
    for (row, marks, _) in nodes(cx, win) {
        let r = outer(marks.first().expect("a circle"));
        assert!(
            r < 6.0,
            "{why}: row {row} is a small dot ({r} px): {marks:?}"
        );
    }
    assert_eq!(avatars_shown(cx, win), 0, "{why}: no picture in the graph");
}

#[gpui_kit::test]
fn each_node_style_draws_its_own_nodes_and_applies_at_once(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    // The default style is Dots, and Dots never holds a picture, even with the desktop's default
    // `ui.avatars = graph`.
    assert_eq!(
        cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::get(cx)
            .ui()
            .log_node_style),
        gitpoulpi_config::LogNodeStyle::Dots
    );
    set(cx, &mut win, "desktop.ui.avatars", "graph");
    assert_small_dots(cx, &mut win, "dots with avatars on the graph");
    let dots = nodes(cx, &mut win);
    let head = dots
        .iter()
        .find(|(_, m, _)| matches!(m[..], [Mark::Ring { .. }]));
    let (head_row, _, lane_color) = head.expect("a plain commit ring").clone();

    // Large dots: one large disc in the lane's colour, still no picture with avatars on the graph.
    run_palette(cx, &mut win, "Settings: Commit node style: Large dots");
    let large = nodes(cx, &mut win);
    assert_eq!(avatars_shown(cx, &mut win), 0, "large dots hold no picture");
    let (_, marks, color) = large.iter().find(|(r, _, _)| *r == head_row).unwrap();
    match marks[..] {
        [Mark::Disc { r }] => assert!(
            (r - gitpoulpi_desktop::graph::AVATAR_NODE_R).abs() < 0.6,
            "a large disc ({r} px)"
        ),
        _ => panic!("one filled disc: {marks:?}"),
    }
    assert_eq!(*color, lane_color, "filled with the lane's colour");

    // Avatars with `ui.avatars = graph`: the author's picture (or its fallback) in a large ring.
    run_palette(cx, &mut win, "Settings: Commit node style: Avatars");
    let pics = nodes(cx, &mut win);
    assert!(
        avatars_shown(cx, &mut win) >= 3,
        "every commit holds its avatar"
    );
    let (_, marks, _) = pics.iter().find(|(r, _, _)| *r == head_row).unwrap();
    match marks[..] {
        [Mark::Ring { r, half_w }] => assert!(r + half_w > 8.0, "a large ring: {marks:?}"),
        _ => panic!("a ring around the picture: {marks:?}"),
    }
    assert!(
        on_screen(&mut win, &format!("log-avatar-picture-{head_row}"))
            || on_screen(&mut win, &format!("log-avatar-identicon-{head_row}"))
            || on_screen(&mut win, &format!("log-avatar-initials-{head_row}")),
        "the picture or its fallback is in the circle"
    );

    // Avatars with the pictures elsewhere or off: the plain dots, as Dots.
    set(cx, &mut win, "desktop.ui.avatars", "author");
    assert_small_dots(cx, &mut win, "avatars with ui.avatars = author");
    set(cx, &mut win, "desktop.ui.avatars", "off");
    assert_small_dots(cx, &mut win, "avatars with ui.avatars = off");

    // Back on the graph, the pictures come back at once; Dots takes them away again.
    set(cx, &mut win, "desktop.ui.avatars", "graph");
    assert!(avatars_shown(cx, &mut win) >= 3);
    run_palette(cx, &mut win, "Settings: Commit node style: Dots");
    assert_small_dots(cx, &mut win, "dots again");
}

#[gpui_kit::test]
fn the_node_style_round_trips_and_is_a_log_and_graph_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    set(cx, &mut win, "desktop.ui.log_node_style", "large_dots");
    let raw = std::fs::read_to_string(win.prefs.join("desktop.toml")).unwrap();
    assert!(raw.contains("log_node_style = \"large_dots\""), "{raw}");
    let row = cx.update(|cx| {
        gitpoulpi_desktop::settings::model::pages(gitpoulpi_desktop::prefs::PrefsStore::get(cx))
            .into_iter()
            .filter(|p| p.page == gitpoulpi_app::settings::Page::LogGraph)
            .flat_map(|p| p.items)
            .find(|i| i.key.as_deref() == Some("desktop.ui.log_node_style"))
            .map(|i| i.row.value_text(|t| t.to_string()))
    });
    assert_eq!(
        row.as_deref(),
        Some("Large dots"),
        "on Log & Graph, showing the value"
    );
    assert!(cx
        .update(|cx| gitpoulpi_desktop::prefs::PrefsStore::set_setting(
            cx,
            "desktop.ui.log_node_style",
            "squares"
        ))
        .is_err());
}

#[gpui_kit::test]
fn a_node_style_that_cannot_be_read_is_the_default(cx: &mut TestAppContext) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("desktop.toml"),
        "[ui]\navatars = \"off\"\nlog_node_style = \"squares\"\n",
    )
    .unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    let mut win = open_drawn_in(cx, small_repo(), 3, path);
    assert_eq!(
        cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::get(cx)
            .ui()
            .log_node_style),
        gitpoulpi_config::LogNodeStyle::Dots
    );
    for (row, marks, _) in nodes(cx, &mut win) {
        assert!(outer(&marks[0]) < 6.0, "row {row}: the small dots");
    }
}
