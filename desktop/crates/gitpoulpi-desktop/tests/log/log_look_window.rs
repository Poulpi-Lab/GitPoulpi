//! The Log's look settings, through the real window: the row spacing (`desktop.ui.log_row_spacing`), the
//! size of the graph's circles (`desktop.ui.log_node_size`) and the avatar in the author tooltip
//! (`desktop.ui.author_tooltip_avatar`). Their defaults keep the look as it was (22 px rows, the 19 px
//! avatar circles, a text-only tooltip); every spacing and size keeps the circles, the lanes and the work
//! in progress circle on the row's centre line; a value that cannot be read is the default; each is a
//! Settings row and a palette row (the tooltip's avatar is the shared `ui.author_tooltip_avatar`).

use crate::log_audit_common;
use std::time::Duration;

use gpui_kit::{point, px, AppContext as _, Bounds, Pixels, TestAppContext};
use log_audit_common::*;

fn set(cx: &mut TestAppContext, win: &mut Win, key: &str, value: &str) {
    cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::set_setting(cx, key, value))
        .unwrap();
    redraw(cx, win);
}

/// Rests the pointer at `at` long enough for a tooltip to come.
fn rest(cx: &mut TestAppContext, win: &mut Win, at: gpui_kit::Point<Pixels>) {
    win.v.simulate_mouse_move(at, None, NO_MODS);
    redraw(cx, win);
    for _ in 0..2 {
        cx.executor().advance_clock(Duration::from_millis(900));
        redraw(cx, win);
    }
}

/// The rows of the commits on screen (the WIP row has no avatar).
fn commit_rows(cx: &mut TestAppContext, win: &mut Win) -> Vec<usize> {
    let n = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
    (0..n)
        .filter(|ix| on_screen(win, &format!("log-avatar-graph-{ix}")))
        .collect()
}

/// Each commit row's height and its avatar circle (window bounds), checking on the way that the
/// circle, the graph cell and the work-in-progress row are centred on the row.
fn look(cx: &mut TestAppContext, win: &mut Win) -> (f32, f32) {
    redraw(cx, win);
    let rows = commit_rows(cx, win);
    assert!(rows.len() >= 3, "commit rows on screen: {rows:?}");
    let mut sizes = Vec::new();
    for ix in rows {
        let row: Bounds<Pixels> = bounds(win, &format!("log-row-{ix}"));
        let graph = bounds(win, &format!("log-graph-{ix}"));
        let pic = bounds(win, &format!("log-avatar-graph-{ix}"));
        assert_eq!(
            graph.size.height, row.size.height,
            "row {ix}: the graph cell fills the row"
        );
        let dy = (f32::from(pic.center().y) - f32::from(row.center().y)).abs();
        assert!(
            dy <= 0.5,
            "row {ix}: the circle is {dy} px off the row's centre line"
        );
        assert!(
            pic.size.height <= row.size.height,
            "row {ix}: the circle ({}) fits its row ({})",
            f32::from(pic.size.height),
            f32::from(row.size.height)
        );
        // The node the lanes meet is the circle's centre (the lanes are stroked through `node_x`).
        let node_x = win
            .ws
            .read_with(cx, |ws, cx| ws.log.read(cx).row_graphic(ix))
            .and_then(|g| g.node_x())
            .expect("a node");
        let dx = (f32::from(graph.left()) + node_x - f32::from(pic.center().x)).abs();
        assert!(dx <= 0.5, "row {ix}: the circle is {dx} px off its lane");
        sizes.push((f32::from(row.size.height), f32::from(pic.size.width)));
    }
    sizes.dedup();
    assert_eq!(sizes.len(), 1, "every commit row looks the same: {sizes:?}");
    // The work-in-progress row (a dirty tree) is as tall as the others: its circle is on the same line.
    if on_screen(win, "log-row-0") && !on_screen(win, "log-avatar-graph-0") {
        let wip = bounds(win, "log-row-0");
        assert_eq!(f32::from(wip.size.height), sizes[0].0);
    }
    sizes[0]
}

fn dirty_repo() -> gitpoulpi_testkit::FixtureRepo {
    let repo = small_repo();
    std::fs::write(repo.root().join("wip.txt"), "wip\n").unwrap();
    repo
}

#[gpui_kit::test]
fn the_defaults_keep_the_compact_rows_and_the_circles(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, dirty_repo(), 4);
    let (row, circle) = look(cx, &mut win);
    assert_eq!(row, 22.0, "compact rows by default");
    let built_in =
        2.0 * (gitpoulpi_desktop::graph::AVATAR_NODE_R - 2.0 * (9.0f32 / 7.0) * 0.8 + 0.5);
    assert!(
        (circle - built_in).abs() < 0.6,
        "the avatar circle keeps its size: {circle} vs {built_in}"
    );
}

#[gpui_kit::test]
fn the_row_spacing_grows_the_rows_and_keeps_everything_centred(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, dirty_repo(), 4);
    let (_, circle) = look(cx, &mut win);
    set(cx, &mut win, "desktop.ui.log_row_spacing", "comfortable");
    assert_eq!(
        look(cx, &mut win),
        (26.0, circle),
        "4 px more, same circles"
    );
    set(cx, &mut win, "desktop.ui.log_row_spacing", "spacious");
    assert_eq!(
        look(cx, &mut win),
        (30.0, circle),
        "8 px more, same circles"
    );
    set(cx, &mut win, "desktop.ui.log_row_spacing", "compact");
    assert_eq!(look(cx, &mut win), (22.0, circle));
}

#[gpui_kit::test]
fn the_circle_size_follows_its_setting_and_never_outgrows_the_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, dirty_repo(), 4);
    let (_, normal) = look(cx, &mut win);
    set(cx, &mut win, "desktop.ui.log_node_size", "small");
    let (row, small) = look(cx, &mut win);
    assert_eq!(row, 22.0, "the rows keep their height");
    assert!(small < normal - 2.0, "small {small} < normal {normal}");
    set(cx, &mut win, "desktop.ui.log_node_size", "large");
    let (_, large_compact) = look(cx, &mut win);
    assert!(
        large_compact > normal,
        "large {large_compact} > normal {normal}"
    );
    set(cx, &mut win, "desktop.ui.log_row_spacing", "spacious");
    let (row, large) = look(cx, &mut win);
    assert_eq!(row, 30.0);
    assert!(
        large >= large_compact,
        "a taller row gives a large circle its whole size"
    );
}

#[gpui_kit::test]
fn the_author_tooltip_shows_the_avatar_only_when_asked(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let cell = bounds(&mut win, "log-author-tip-1");
    let at = point(cell.origin.x + px(10.0), cell.center().y);
    rest(cx, &mut win, at);
    assert_eq!(
        gitpoulpi_desktop::panels::log::tips::last_author_avatar(),
        Some(false),
        "the author's text only, as before"
    );
    set(cx, &mut win, "desktop.ui.author_tooltip_avatar", "true");
    win.v
        .simulate_mouse_move(point(px(1.0), px(1.0)), None, NO_MODS);
    redraw(cx, &mut win);
    rest(cx, &mut win, at);
    assert_eq!(
        gitpoulpi_desktop::panels::log::tips::last_author_avatar(),
        Some(true),
        "the avatar beside the name"
    );
}

#[gpui_kit::test]
fn look_values_that_cannot_be_read_are_the_default(cx: &mut TestAppContext) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("desktop.toml"),
        "[ui]\nlog_row_spacing = \"huge\"\nlog_node_size = 3\n",
    )
    .unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    let mut win = open_drawn_in(cx, dirty_repo(), 4, path);
    let (row, _) = look(cx, &mut win);
    assert_eq!(row, 22.0);
    assert!(cx
        .update(|cx| gitpoulpi_desktop::prefs::PrefsStore::set_setting(
            cx,
            "desktop.ui.log_row_spacing",
            "huge"
        ))
        .is_err());
}

#[gpui_kit::test]
fn the_look_settings_are_settings_rows_and_palette_rows(cx: &mut TestAppContext) {
    let win = open_drawn(cx, small_repo(), 3);
    let keys: Vec<String> = cx.update(|cx| {
        gitpoulpi_desktop::settings::model::pages(gitpoulpi_desktop::prefs::PrefsStore::get(cx))
            .into_iter()
            .filter(|p| p.page == gitpoulpi_app::settings::Page::LogGraph)
            .flat_map(|p| p.items)
            .filter_map(|i| i.key)
            .collect()
    });
    for key in ["desktop.ui.log_row_spacing", "desktop.ui.log_node_size"] {
        assert!(keys.iter().any(|k| k == key), "{key} is on Log & Graph");
    }
    // The tooltip's avatar is a shared row (both interfaces), on Appearance beside the avatars.
    let appearance: Vec<String> = cx.update(|cx| {
        gitpoulpi_desktop::settings::model::pages(gitpoulpi_desktop::prefs::PrefsStore::get(cx))
            .into_iter()
            .filter(|p| p.page == gitpoulpi_app::settings::Page::Appearance)
            .flat_map(|p| p.items)
            .filter_map(|i| i.key.or_else(|| i.row.key().map(str::to_string)))
            .collect()
    });
    assert!(
        appearance
            .iter()
            .any(|k| k.ends_with("ui.author_tooltip_avatar")),
        "the tooltip's avatar is on Appearance: {appearance:?}"
    );
    let rows: Vec<String> = cx
        .update_window(win.window, |_, w, cx| {
            let state = gitpoulpi_desktop::commands::context::window_state(w, cx);
            gitpoulpi_desktop::commands::palette::rows("settings", state.palette_context())
                .into_iter()
                .map(|r| r.label.to_string())
                .collect()
        })
        .unwrap();
    for label in [
        "Settings: Row spacing: Comfortable",
        "Settings: Graph circle size: Large",
        "Settings: Toggle Show the avatar in the author tooltip",
    ] {
        assert!(rows.iter().any(|r| r == label), "palette lists {label}");
    }
}
