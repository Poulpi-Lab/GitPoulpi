//! The Log at fractional display scales (125 %, 150 %, 175 %, and 100 %), with column widths that end
//! between two device pixels: the toolkit rounds every length and box edge to device pixels on its own,
//! so anything placed by its own arithmetic can land a pixel away from its neighbour. Checked through the
//! real window, with fractional preferred widths (a drag lands its edge on a device pixel):
//! - the line from a ref pill to its commit touches the pill;
//! - the `+N` refs, expanded down the Ref column, stay inside it: the Log's left border shows down the
//!   list and the list ends on the column's edge;
//! - the row tint's right edge, the column's edge line (at rest and lit under the pointer) and the cells on
//!   both sides of the edge share one device pixel, on every row.

use crate::gesture_common as g;
use crate::log_audit_common;

use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, AppContext as _, Bounds, Pixels, TestAppContext};
use log_audit_common::*;

/// The scales the owner sees on Windows, and 100 %.
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 1.75];

/// Several lanes and tinted rows: `main` with two merged side branches, refs on most commits (single
/// pills, so each has its connector) and an open branch left beside `main`.
fn lanes_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let trunk = repo.git(&["branch", "--show-current"]).trim().to_string();
    let commit = |file: &str, msg: &str| {
        std::fs::write(repo.root().join(file), format!("{file}\n")).unwrap();
        repo.git(&["add", "--", file]);
        repo.git(&["commit", "-q", "-m", msg]);
    };
    repo.git(&["checkout", "-q", "-b", "feat"]);
    commit("f1.txt", "feat one");
    commit("f2.txt", "feat two");
    repo.git(&["checkout", "-q", &trunk]);
    commit("m1.txt", "main one");
    repo.git(&["checkout", "-q", "-b", "fix"]);
    commit("x1.txt", "fix one");
    repo.git(&["checkout", "-q", &trunk]);
    repo.git(&["merge", "-q", "--no-ff", "feat", "-m", "merge feat"]);
    commit("m2.txt", "main two");
    repo.git(&["merge", "-q", "--no-ff", "fix", "-m", "merge fix"]);
    repo.git(&["checkout", "-q", "-b", "open", "HEAD~1"]);
    commit("o1.txt", "open one");
    repo.git(&["checkout", "-q", &trunk]);
    repo.git(&["tag", "v1", "HEAD~2"]);
    // The first row carries four refs: `main` and a `+3` chip.
    repo.git(&["branch", "other"]);
    repo.git(&["branch", "zeta"]);
    repo.git(&["tag", "v2"]);
    repo
}

fn set(cx: &mut TestAppContext, win: &mut Win, key: &str, value: &str) {
    cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::set_setting(cx, key, value))
        .unwrap();
    redraw(cx, win);
}

/// The window at the display scale `s`, drawn.
fn at_scale(cx: &mut TestAppContext, win: &mut Win, s: f32) {
    cx.simulate_window_scale_factor_change(win.window, s);
    redraw(cx, win);
    let now = cx
        .update_window(win.window, |_, w, _| w.scale_factor())
        .unwrap();
    assert_eq!(now, s, "the window is at {s}");
}

/// `x` (logical) in device pixels at the scale `s`, checked to be a whole device pixel (every layout box
/// edge is one).
fn dev(x: Pixels, s: f32, what: &str) -> i32 {
    let d = f32::from(x) * s;
    assert!(
        (d - d.round()).abs() < 0.02,
        "{what}: {d} is not on a device pixel"
    );
    d.round() as i32
}

/// A point near the right end of row `ix`, clear of every column edge, pill and chip.
fn rest_point(win: &mut Win, ix: usize) -> gpui_kit::Point<Pixels> {
    let b = bounds(win, &format!("log-row-{ix}"));
    point(b.right() - px(40.0), b.center().y)
}

/// The Ref and Graph columns given widths that end between device pixels at the scale `s`: each ends 0.4
/// device pixel past a whole one, so the toolkit rounds each width down while their sum (where the Graph
/// column ends) rounds up. Laid side by side the cells end a device pixel left of an edge placed by one
/// offset: anything not derived from one snapped edge shows it. Set as preferences (a width a fit to the
/// content or the zoom can give): a drag puts the edge it holds on a device pixel.
fn fractional_widths(cx: &mut TestAppContext, win: &mut Win, s: f32) {
    let log = win.ws.read_with(cx, |ws, _| ws.log.clone());
    cx.update(|cx| {
        log.update(cx, |log, cx| {
            let mut w = log.column_prefs();
            w.ref_w = 180.4 / s;
            w.graph_w = 100.4 / s;
            log.set_column_prefs(w, cx);
        })
    });
    redraw(cx, win);
    let l = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_prefs());
    for (what, w) in [("Ref", l.ref_w), ("Graph", l.graph_w)] {
        let frac = w * s - (w * s).floor();
        assert!(
            (frac - 0.4).abs() < 0.05,
            "{what} at {s}: the preference ({w}) ends 0.4 device pixel past a whole one ({frac})"
        );
    }
}

/// The rows on screen that have a node (a commit or the work in progress).
fn node_rows(cx: &mut TestAppContext, win: &Win) -> Vec<usize> {
    let n = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
    (0..n)
        .filter(|ix| {
            win.ws
                .read_with(cx, |ws, cx| ws.log.read(cx).row_graphic(*ix))
                .is_some_and(|g| g.node_x().is_some())
        })
        .collect()
}

/// The header cell of the Message column (its left edge is the Graph column's right edge).
fn message_head(cx: &mut TestAppContext, win: &mut Win) -> Bounds<Pixels> {
    let i = win.ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        log.shown_columns()
            .iter()
            .position(|c| *c == gitpoulpi_app::palette::vocab::log_table::LogColumn::Message)
            .expect("Message is drawn")
    });
    bounds(win, &format!("log-head-{i}"))
}

/// The tint ends where the Graph column ends, on one device pixel with the header's and the rows' cells.
/// At rest the column's edge tick starts on that pixel. Lit under the pointer, the edge's line ends on it
/// and covers the tint's edge bar exactly: on every tinted row and at every scale, every device pixel of
/// the bar shows the accent line, drawn over the tint, never the tint beside the line (the owner's rule).
///
/// Falsified: with the column edges unsnapped (each width rounded on its own in the cells, the edge line
/// placed by one rounded offset), the tick starts a device pixel right of the cells' edge; with the lit
/// line starting on the edge (f5641d0b8's geometry, beside the tint), it does not end on the edge and the
/// bar's pixels show the tint.
#[gpui_kit::test]
fn the_tint_the_edge_line_and_the_cells_share_one_device_pixel_at_every_scale(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, lanes_repo(), 8);
    set(cx, &mut win, "desktop.ui.graph_lane_background", "row_tint");
    for s in SCALES {
        at_scale(cx, &mut win, s);
        fractional_widths(cx, &mut win, s);
        let head = message_head(cx, &mut win);
        let edge = dev(head.left(), s, "the Message header's left");
        let rows = node_rows(cx, &win);
        let mut tinted = 0;
        for &ix in &rows {
            let at = format!("{s}: row {ix}");
            let graph = bounds(&mut win, &format!("log-graph-{ix}"));
            assert_eq!(
                dev(graph.right(), s, &at),
                edge,
                "{at}: the row's Graph cell ends on the header's edge"
            );
            if !on_screen(&mut win, &format!("log-tint-{ix}")) {
                continue;
            }
            tinted += 1;
            for what in ["tint", "tint-bar"] {
                let b = bounds(&mut win, &format!("log-{what}-{ix}"));
                assert_eq!(
                    dev(b.right(), s, &at),
                    edge,
                    "{at}: the {what} ends on the column's edge"
                );
            }
        }
        assert!(tinted >= 5, "{s}: tinted rows on screen: {tinted}");
        // At rest: the header's tick starts on the edge.
        let tick = bounds(&mut win, "log-handle-1-tick");
        assert_eq!(
            dev(tick.left(), s, "the resting tick"),
            edge,
            "{s}: the resting tick starts on the edge"
        );
        // Lit under the pointer: the line down the whole table ends on the edge, over the tint's bar.
        let band = bounds(&mut win, "log-handle-1").center();
        win.v.simulate_mouse_move(band, None, NO_MODS);
        redraw(cx, &mut win);
        let line = bounds(&mut win, "log-handle-1-line");
        assert_eq!(
            dev(line.right(), s, "the lit line's end"),
            edge,
            "{s}: the lit line ends on the edge"
        );
        let first = bounds(&mut win, &format!("log-row-{}", rows[0]));
        assert!(
            line.top() <= first.top() && line.size.width > px(0.0),
            "{s}: the lit line runs down the rows: {line:?}"
        );
        let accent = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().accent);
        let fills = g::fills(cx, win.window);
        let mut covered = 0;
        for &ix in &rows {
            if !on_screen(&mut win, &format!("log-tint-bar-{ix}")) {
                continue;
            }
            let at = format!("{s}: row {ix}");
            let bar = bounds(&mut win, &format!("log-tint-bar-{ix}"));
            let (from, to) = (dev(bar.left(), s, &at), dev(bar.right(), s, &at));
            assert_eq!(
                dev(line.left(), s, "the lit line"),
                from,
                "{at}: the lit line starts where the tint's bar does"
            );
            assert!(
                line.top() <= bar.top() && line.bottom() >= bar.bottom(),
                "{at}: the lit line runs over the bar: {line:?} {bar:?}"
            );
            for d in from..to {
                let p = point(px((d as f32 + 0.5) / s), bar.center().y);
                assert_eq!(
                    top_fill(&fills, p),
                    Some(accent),
                    "{at}: device pixel {d} of the tint's bar shows the lit line, drawn over the tint"
                );
            }
            covered += 1;
        }
        assert!(covered >= 5, "{s}: tinted rows checked: {covered}");
        // The Ref / Graph edge: its tick starts where the rows' Graph cells start.
        let away = rest_point(&mut win, rows[0]);
        win.v.simulate_mouse_move(away, None, NO_MODS);
        redraw(cx, &mut win);
        let ref_edge = dev(
            bounds(&mut win, &format!("log-graph-{}", rows[0])).left(),
            s,
            "the Graph cell's left",
        );
        assert_eq!(
            dev(
                bounds(&mut win, "log-handle-0-tick").left(),
                s,
                "the Ref tick"
            ),
            ref_edge,
            "{s}: the Ref column's tick starts on its edge"
        );
    }
}

/// The ref connector starts on the pill: no gap between the pill's fill and the line, at every scale and
/// with fractional column widths.
///
/// Falsified: with the line's old 2 px margin (and the pill's transparent 1 px frame before it), the line
/// starts 3 px (in logical pixels) right of the pill at every scale.
#[gpui_kit::test]
fn the_ref_connector_touches_its_pill_at_every_scale(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, lanes_repo(), 8);
    set(cx, &mut win, "desktop.ui.ref_connector", "true");
    for s in SCALES {
        at_scale(cx, &mut win, s);
        fractional_widths(cx, &mut win, s);
        let fills = g::fills(cx, win.window);
        let n = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
        let mut seen = 0;
        for ci in 0..n {
            let link_sel = format!("log-ref-link-{ci}");
            if !on_screen(&mut win, &link_sel) {
                continue;
            }
            let at = format!("{s}: commit {ci}");
            let link = bounds(&mut win, &link_sel);
            let pill = bounds(&mut win, &format!("log-pill-{ci}"));
            let y = link.center().y;
            // The pill's fill: the rightmost painted fill inside the pill's box on the line's row.
            let fill_right = fills
                .iter()
                .filter(|f| {
                    f.bounds.top() <= y
                        && f.bounds.bottom() >= y
                        && f.bounds.left() >= pill.left() - px(0.01)
                        && f.bounds.right() <= pill.right() + px(0.01)
                        && f.bounds.size.width < pill.size.width + px(0.01)
                })
                .map(|f| f.bounds.right())
                .max_by(|a, b| a.partial_cmp(b).unwrap())
                .unwrap_or_else(|| panic!("{at}: the pill's fill is painted"));
            let (line_start, pill_end) = (
                dev(link.left(), s, &format!("{at} link")),
                (f32::from(fill_right) * s).round() as i32,
            );
            assert!(
                line_start <= pill_end,
                "{at}: the connector starts at device x {line_start}, the pill ends at {pill_end}"
            );
            assert!(
                link.right() > pill.right(),
                "{at}: the connector runs on past the pill"
            );
            seen += 1;
        }
        assert!(seen >= 3, "{s}: connectors on screen: {seen}");
    }
}

/// The topmost solid fill painted over the logical point `at` in the last frame.
fn top_fill(fills: &[g::Painted], at: gpui_kit::Point<Pixels>) -> Option<gpui_kit::Hsla> {
    fills
        .iter()
        .filter(|f| f.bounds.contains(&at))
        .max_by_key(|f| (f.order, f.index))
        .map(|f| f.color)
}

/// The `+N` refs expanded down the Ref column stay inside it at every scale: the list starts past the
/// pane divider's hairline on the Log's left edge (which stays visible down the list, as it is beside
/// the rows below it) and ends on the column's right edge; with the left pane hidden (no divider) it
/// fills the column.
///
/// Falsified: with the list hung from the Ref cell's left edge as before, the topmost fill on the Log's
/// first pixel column is the list's at every scale (the border is hidden down the list).
#[gpui_kit::test]
fn the_expanded_refs_stay_inside_the_ref_column_and_leave_its_border_visible_at_every_scale(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, lanes_repo(), 8);
    for s in SCALES {
        at_scale(cx, &mut win, s);
        fractional_widths(cx, &mut win, s);
        let column = bounds(&mut win, "log-head-0");
        let chip = bounds(&mut win, "log-chip-0").center();
        win.v.simulate_mouse_move(chip, None, NO_MODS);
        redraw(cx, &mut win);
        assert!(
            on_screen(&mut win, "log-ref-popup"),
            "{s}: the pointer on the chip expands the refs"
        );
        let list = bounds(&mut win, "log-ref-popup");
        let (left, right) = (
            dev(column.left(), s, "the Ref column's left"),
            dev(column.right(), s, "the Ref column's right"),
        );
        let (l, r) = (
            dev(list.left(), s, "the list's left"),
            dev(list.right(), s, "the list's right"),
        );
        assert!(
            l > left && r == right,
            "{s}: the list [{l}, {r}) is inside the Ref column [{left}, {right}) past its border"
        );
        // The border's pixel column: down the list it shows what it shows beside the rows below it.
        let fills = g::fills(cx, win.window);
        let x = column.left() + px(0.5 / s);
        let in_list = point(x, list.bottom() - px(2.0));
        let below = point(x, list.bottom() + px(6.0));
        let (over, beside) = (top_fill(&fills, in_list), top_fill(&fills, below));
        assert!(beside.is_some(), "{s}: the Log's left border is painted");
        assert_eq!(
            over, beside,
            "{s}: the border shows down the list as beside the rows below it"
        );
        let list_bg = top_fill(&fills, list.center());
        assert_ne!(over, list_bg, "{s}: the list does not cover the border");
        // Away: closed, for the next scale.
        let away = rest_point(&mut win, 7);
        win.v.simulate_mouse_move(away, None, NO_MODS);
        redraw(cx, &mut win);
    }
    // With the left pane hidden no divider bounds the Log: the list fills the column from its left edge.
    let collapse = bounds(&mut win, "refs-collapse").center();
    click_at(cx, &mut win, collapse, NO_MODS);
    for s in [1.25f32, 1.5] {
        at_scale(cx, &mut win, s);
        let column = bounds(&mut win, "log-head-0");
        let chip = bounds(&mut win, "log-chip-0").center();
        win.v.simulate_mouse_move(chip, None, NO_MODS);
        redraw(cx, &mut win);
        let list = bounds(&mut win, "log-ref-popup");
        assert_eq!(
            (
                dev(list.left(), s, "the list's left"),
                dev(list.right(), s, "the list's right")
            ),
            (
                dev(column.left(), s, "the column's left"),
                dev(column.right(), s, "the column's right")
            ),
            "{s}: with no pane on the left the list is the column's width"
        );
        let away = rest_point(&mut win, 7);
        win.v.simulate_mouse_move(away, None, NO_MODS);
        redraw(cx, &mut win);
    }
}
