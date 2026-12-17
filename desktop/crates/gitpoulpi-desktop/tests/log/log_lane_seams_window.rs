//! The graph's lanes run unbroken from row to row, whatever the scroll position and the display scale.
//! Each row paints its own lane pieces inside its own box, and the box edges reach the screen through
//! the layout's and the scroll's own roundings: at some offsets two rows left a device pixel between
//! them that neither painted, a thin break across every lane. Through the real window, at 100, 125, 150
//! and 200 %, after wheel scrolls of fractional amounts: along every lane, the solid pieces of two
//! consecutive rows (as they show, cut to the box they are painted in) overlap by at least a whole
//! device pixel, straight lanes and the vertical arms of the curves alike, so no rounding opens a gap.

use crate::commit_ops_common::git_commit;
use crate::log_audit_common::*;
use gitpoulpi_desktop::graph::LaneSpan;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, Point, TestAppContext};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
/// Wheel steps (pixels) that leave the list at offsets between two device pixels at every scale.
const STEPS: [f32; 6] = [-7.3, -11.65, -3.1, -13.37, -5.55, -9.9];

/// Forty commits on main with a side branch running beside most of them and merged back near the top,
/// so two lanes cross every row boundary on screen, and a fork and a merge give curve arms.
fn lanes_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(&repo, "s1.txt", "one\n", "side one");
    repo.git(&["checkout", "-q", &main]);
    for i in 0..40 {
        git_commit(
            &repo,
            &format!("m{i}.txt"),
            &format!("{i}\n"),
            &format!("main {i}"),
        );
    }
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    git_commit(&repo, "top.txt", "top\n", "on top");
    repo
}

fn at_scale(cx: &mut TestAppContext, win: &mut Win, s: f32) {
    cx.simulate_window_scale_factor_change(win.window, s);
    redraw(cx, win);
}

fn wheel(cx: &mut TestAppContext, win: &mut Win, at: Point<gpui_kit::Pixels>, dy: f32) {
    win.v.simulate_event(gpui_kit::ScrollEvent {
        position: at,
        delta: gpui_kit::ScrollDelta::Pixels(Point::new(px(0.0), px(dy))),
        ..Default::default()
    });
    redraw(cx, win);
}

/// The lane pieces the next frame paints.
fn spans(cx: &mut TestAppContext, win: &mut Win) -> Vec<LaneSpan> {
    gitpoulpi_desktop::graph::take_drawn_lane_spans();
    redraw(cx, win);
    gitpoulpi_desktop::graph::take_drawn_lane_spans()
}

/// The weak joints along the lanes at the scale `s`: two consecutive rows meeting on one lane whose
/// pieces do not overlap by a whole device pixel. Returns them and how many row boundaries were checked.
fn breaks(spans: &[LaneSpan], s: f32) -> (Vec<String>, usize) {
    let mut by_x: Vec<(f32, Vec<LaneSpan>)> = Vec::new();
    for sp in spans {
        match by_x.iter_mut().find(|(x, _)| (x - sp.x).abs() < 0.01) {
            Some((_, v)) => v.push(*sp),
            None => by_x.push((sp.x, vec![*sp])),
        }
    }
    let (mut out, mut checked) = (Vec::new(), 0);
    for (x, list) in by_x {
        let rows: std::collections::BTreeSet<usize> = list.iter().map(|sp| sp.row).collect();
        for r in rows {
            let Some(low) = list
                .iter()
                .filter(|sp| sp.row == r)
                .map(|sp| sp.bottom)
                .max_by(f32::total_cmp)
            else {
                continue;
            };
            let Some(high) = list
                .iter()
                .filter(|sp| sp.row == r + 1)
                .map(|sp| sp.top)
                .min_by(f32::total_cmp)
            else {
                continue;
            };
            // Only where the lane goes on across the boundary (a piece reaching each side of it).
            if high - low > 3.0 {
                continue;
            }
            checked += 1;
            // The two pieces overlap by at least one whole device pixel, so however each row's box edge
            // rounds on screen, the pixels between them stay covered.
            if (low - high) * s < 1.0 {
                out.push(format!(
                    "x {x:.2}: rows {r}/{} overlap by {:.3} device pixels (upper ends at {low:.3}, \
                     lower starts at {high:.3})",
                    r + 1,
                    (low - high) * s
                ));
            }
        }
    }
    (out, checked)
}

#[gpui_kit::test]
fn the_lanes_run_unbroken_between_rows_at_any_scroll_offset(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, lanes_repo(), 30);
    for s in SCALES {
        at_scale(cx, &mut win, s);
        let row = bounds_of(&mut win, "log-graph-3");
        let at = row.center();
        for (k, dy) in STEPS.iter().enumerate() {
            wheel(cx, &mut win, at, *dy);
            let drawn = spans(cx, &mut win);
            let (found, checked) = breaks(&drawn, s);
            assert!(
                checked >= 10,
                "at {s}, step {k}: the lanes cross {checked} row boundaries on screen"
            );
            assert!(
                found.is_empty(),
                "at {s}, step {k} ({dy} px): breaks in the lanes:\n{}",
                found.join("\n")
            );
        }
        // Back to the top for the next scale.
        wheel(cx, &mut win, at, 10_000.0);
    }
}

fn bounds_of(win: &mut Win, sel: &str) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    win.v
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("`{sel}` was drawn"))
}
