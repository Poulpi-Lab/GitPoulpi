//! The Log's look settings, through the real window: the row spacing (`desktop.ui.log_row_spacing`), the
//! size of the graph's circles (`desktop.ui.log_node_size`) and the avatar in the author tooltip
//! (`desktop.ui.author_tooltip_avatar`). Their defaults keep the look as it was (22 px rows, the 19 px
//! avatar circles, a text-only tooltip); every spacing and size keeps the circles, the lanes and the work
//! in progress circle on the row's centre line; a value that cannot be read is the default; each is a
//! Settings row and a palette row (the tooltip's avatar is the shared `ui.author_tooltip_avatar`). The
//! circles are measured with the Avatars node style, whose circles hold the pictures.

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

/// The window on `repo` with the Avatars node style, so the circles hold the authors' pictures (the
/// desktop's `ui.avatars` is `graph` by default; the default Dots style never holds one).
fn open_avatars(cx: &mut TestAppContext, repo: gitpoulpi_testkit::FixtureRepo, rows: usize) -> Win {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("desktop.toml"),
        "[ui]\nlog_node_style = \"avatars\"\n",
    )
    .unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    open_drawn_in(cx, repo, rows, path)
}

fn dirty_repo() -> gitpoulpi_testkit::FixtureRepo {
    let repo = small_repo();
    std::fs::write(repo.root().join("wip.txt"), "wip\n").unwrap();
    repo
}

#[gpui_kit::test]
fn the_defaults_keep_the_compact_rows_and_the_circles(cx: &mut TestAppContext) {
    let mut win = open_avatars(cx, dirty_repo(), 4);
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
    let mut win = open_avatars(cx, dirty_repo(), 4);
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
    let mut win = open_avatars(cx, dirty_repo(), 4);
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
        "[ui]\nlog_node_style = \"avatars\"\nlog_row_spacing = \"huge\"\nlog_node_size = 3\n",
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

/// With the row tint on, at every spacing and circle size: each commit row's tint band and its selection
/// and hover band start at the node's centre in the Graph column, and every band keeps the compact row's
/// height, centred on the row. So in Compact the bands of two rows touch, and with more spacing the extra
/// height shows as a gap of plain background between two bands.
#[gpui_kit::test]
fn the_row_tint_and_the_selection_start_at_the_node_and_keep_the_compact_height(
    cx: &mut TestAppContext,
) {
    let mut win = open_avatars(cx, dirty_repo(), 4);
    set(cx, &mut win, "desktop.ui.graph_lane_background", "row_tint");
    // A commit row selected (the first row is the work in progress).
    press_key(cx, &mut win, "down");
    press_key(cx, &mut win, "down");
    let mut compact_h: Option<f32> = None;
    for (spacing, node) in [
        ("compact", "normal"),
        ("comfortable", "normal"),
        ("spacious", "normal"),
        ("spacious", "large"),
    ] {
        set(cx, &mut win, "desktop.ui.log_row_spacing", spacing);
        set(cx, &mut win, "desktop.ui.log_node_size", node);
        let rows = commit_rows(cx, &mut win);
        let row_h = f32::from(
            bounds(&mut win, &format!("log-row-{}", rows[0]))
                .size
                .height,
        );
        let band_h = *compact_h.get_or_insert(row_h);
        if spacing != "compact" {
            assert!(
                row_h > band_h,
                "{spacing}: the rows grow ({row_h} over {band_h})"
            );
        }
        let mut last: Option<(usize, f32, f32)> = None;
        for &ix in &rows {
            let row = bounds(&mut win, &format!("log-row-{ix}"));
            let graph = bounds(&mut win, &format!("log-graph-{ix}"));
            let pic = bounds(&mut win, &format!("log-avatar-graph-{ix}"));
            let node_x = f32::from(pic.center().x);
            let at = format!("{spacing}/{node} row {ix}");
            for what in ["tint", "tint-bar", "band"] {
                let b = bounds(&mut win, &format!("log-{what}-{ix}"));
                assert!(
                    (f32::from(b.size.height) - band_h).abs() <= 0.01,
                    "{at}: the {what} keeps the compact height ({} for {band_h})",
                    f32::from(b.size.height)
                );
                let dy = (f32::from(b.center().y) - f32::from(row.center().y)).abs();
                assert!(
                    dy <= 0.01,
                    "{at}: the {what} is centred on the row ({dy} off)"
                );
            }
            let tint = bounds(&mut win, &format!("log-tint-{ix}"));
            let dx = (f32::from(tint.left()) - node_x).abs();
            assert!(dx <= 0.5, "{at}: the tint starts {dx} px off the node");
            assert!(
                tint.right() <= graph.right(),
                "{at}: the tint stays in the Graph column"
            );
            // The selection and hover band starts at the node's centre too and runs to the row's end
            // (nothing left of the Graph column: the Ref column stays plain).
            let band = bounds(&mut win, &format!("log-band-{ix}"));
            let dx = (f32::from(band.left()) - node_x).abs();
            assert!(
                dx <= 0.5,
                "{at}: the highlight starts {dx} px off the node's centre"
            );
            assert_eq!(
                band.right(),
                row.right(),
                "{at}: the highlight runs to the row's end"
            );
            // Two rows' bands touch in Compact; with more spacing a gap as tall as the extra height.
            if let Some((prev, bottom, prev_row_bottom)) = last.filter(|(p, _, _)| *p + 1 == ix) {
                assert_eq!(
                    f32::from(row.top()),
                    prev_row_bottom,
                    "{at}: rows {prev} and {ix} touch"
                );
                let gap = f32::from(tint.top()) - bottom;
                assert!(
                    (gap - (row_h - band_h)).abs() <= 0.01,
                    "{at}: {gap} px of plain background between the bands of rows {prev} and {ix}"
                );
            }
            last = Some((ix, f32::from(tint.bottom()), f32::from(row.bottom())));
        }
        let sel = selected(cx, &win);
        assert!(
            rows.contains(&sel),
            "the selected row {sel} is a commit row on screen: {rows:?}"
        );
    }
}

/// A repository with a merge on main, and a change in the working tree (the WIP row).
fn merge_repo() -> gitpoulpi_testkit::FixtureRepo {
    let repo = small_repo();
    repo.git(&["checkout", "-q", "-b", "feat", "HEAD~1"]);
    std::fs::write(repo.root().join("f.txt"), "f\n").unwrap();
    repo.git(&["add", "f.txt"]);
    repo.git(&["commit", "-q", "-m", "add f"]);
    repo.git(&["checkout", "-q", "main"]);
    repo.git(&["merge", "-q", "--no-ff", "feat", "-m", "merge feat"]);
    std::fs::write(repo.root().join("wip.txt"), "wip\n").unwrap();
    repo
}

/// Inside every circle of the graph (the work-in-progress ring, plain and avatar commits, merges) is
/// the plain background: neither the row tint nor the selection or hover shows through, since a disc of
/// the background sits under the circle; the selection and hover bands start at the node's centre, as
/// the tint does, and go around the circle. Checked at every spacing and circle size.
#[gpui_kit::test]
fn inside_every_circle_is_plain_and_the_highlight_starts_at_its_centre(cx: &mut TestAppContext) {
    let mut win = open_avatars(cx, merge_repo(), 5);
    set(cx, &mut win, "desktop.ui.graph_lane_background", "row_tint");
    press_key(cx, &mut win, "down");
    let bg = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().bg);
    for (spacing, node) in [
        ("compact", "normal"),
        ("comfortable", "normal"),
        ("spacious", "normal"),
        ("compact", "large"),
        ("spacious", "large"),
        ("compact", "small"),
    ] {
        set(cx, &mut win, "desktop.ui.log_row_spacing", spacing);
        set(cx, &mut win, "desktop.ui.log_node_size", node);
        let n = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
        let (mut wip, mut merge, mut avatar) = (false, false, false);
        let mut avatar_d = None;
        for ix in 0..n {
            let Some(g) = win
                .ws
                .read_with(cx, |ws, cx| ws.log.read(cx).row_graphic(ix))
            else {
                continue;
            };
            let Some(node_x) = g.node_x() else { continue };
            let at = format!("{spacing}/{node} row {ix}");
            let sel = format!("log-node-mask-{ix}");
            assert!(
                on_screen(&mut win, &sel),
                "{at}: a plain disc under the circle"
            );
            let row = bounds(&mut win, &format!("log-row-{ix}"));
            let graph = bounds(&mut win, &format!("log-graph-{ix}"));
            let mask = bounds(&mut win, &sel);
            let dx = (f32::from(mask.center().x) - f32::from(graph.left()) - node_x).abs();
            let dy = (f32::from(mask.center().y) - f32::from(row.center().y)).abs();
            assert!(
                dx <= 0.5 && dy <= 0.5,
                "{at}: the disc is on the node ({dx}, {dy})"
            );
            assert_eq!(
                gitpoulpi_desktop::weight::drawn_color(&sel),
                Some(bg),
                "{at}: the disc is the plain background"
            );
            let d = f32::from(mask.size.width);
            // The disc covers the whole circle: its ring's outer edge, or the dashed work-in-progress
            // ring, as wide as an avatar circle.
            let outer = g
                .node_marks(true)
                .iter()
                .map(|m| match *m {
                    gitpoulpi_desktop::graph::Mark::Ring { r, half_w } => r + half_w,
                    gitpoulpi_desktop::graph::Mark::Disc { r } => r,
                })
                .fold(0.0f32, f32::max);
            assert!(
                d + 0.5 >= 2.0 * outer,
                "{at}: the disc ({d}) covers the circle ({outer})"
            );
            let marks = g.node_marks(true);
            if marks.is_empty() {
                wip = true;
            } else if matches!(
                marks.as_slice(),
                [gitpoulpi_desktop::graph::Mark::Disc { .. }]
            ) {
                merge = true;
            }
            if on_screen(&mut win, &format!("log-avatar-graph-{ix}")) {
                avatar = true;
                avatar_d = Some(d);
            }
            // The selection and hover band of the row starts at the node's centre, as the tint does.
            let band = bounds(&mut win, &format!("log-band-{ix}"));
            let gap = (f32::from(band.left()) - f32::from(mask.center().x)).abs();
            assert!(
                gap <= 0.5,
                "{at}: the highlight starts {gap} px off the node's centre"
            );
        }
        assert!(
            wip && merge && avatar,
            "{spacing}/{node}: every kind of node was checked"
        );
        // The work-in-progress disc is as wide as an avatar circle's.
        let wip_d = f32::from(bounds(&mut win, "log-node-mask-0").size.width);
        assert_eq!(Some(wip_d), avatar_d, "{spacing}/{node}: the WIP disc");
    }
}
