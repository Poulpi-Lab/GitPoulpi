//! The Log at fractional display scales (125 %, 150 %, 175 %, and 100 %), with column widths that end
//! between two device pixels: the toolkit rounds every length and box edge to device pixels on its own,
//! so anything placed by its own arithmetic can land a pixel away from its neighbour. Checked through the
//! real window, with the widths set by dragging the column edges by fractional amounts:
//! - the line from a ref pill to its commit touches the pill;

use crate::gesture_common as g;
use crate::log_audit_common;

use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, AppContext as _, Pixels, TestAppContext};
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

/// Drags the edge band `sel` sideways by `dx` logical pixels with the mouse.
fn drag_edge(cx: &mut TestAppContext, win: &mut Win, sel: &str, dx: f32) {
    let from = bounds(win, sel).center();
    g::drag(cx, win.window, from, point(from.x + px(dx), from.y));
    let away = rest_point(win, 0);
    win.v.simulate_mouse_move(away, None, NO_MODS);
    redraw(cx, win);
}

/// The Ref and Graph columns given widths that end between device pixels at the scale `s`, set by
/// dragging their right edges: each ends 0.4 device pixel past a whole one, so the toolkit rounds each
/// width down while their sum (where the Graph column ends) rounds up. Laid side by side the cells end a
/// device pixel left of an edge placed by one offset: anything not derived from one snapped edge shows it.
fn fractional_widths(cx: &mut TestAppContext, win: &mut Win, s: f32) {
    for (sel, dev_w, pick) in [
        ("log-handle-0", 180.4f32, 0usize),
        ("log-handle-1", 100.4, 1),
    ] {
        let target = dev_w / s;
        let drawn = win.ws.read_with(cx, |ws, cx| {
            let l = ws.log.read(cx).column_layout();
            [l.ref_w, l.graph_w][pick]
        });
        drag_edge(cx, win, sel, target - drawn);
    }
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
