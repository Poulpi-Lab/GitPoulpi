//! Every column edge of the Log, dragged with the real mouse at 100 % and 125 %: the drag moves the edge it
//! holds, by the pointer's travel rounded to a device pixel, and no other edge. The terminal UI's rule
//! (`boundary_drag_widths`): the two columns on either side of the edge trade width, the one on the left
//! grows or shrinks and the one on the right gives up or takes back as much (Message, when it is that
//! neighbour, being the elastic column), so the columns further on keep their place and their width.

use crate::log_audit_common::*;

use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, Pixels, TestAppContext};

const SCALES: [f32; 2] = [1.0, 1.25];

fn repo() -> FixtureRepo {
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
    repo.git(&["tag", "v1", "HEAD~1"]);
    repo.git(&["branch", "side"]);
    repo
}

fn at_scale(cx: &mut TestAppContext, win: &mut Win, s: f32) {
    cx.simulate_window_scale_factor_change(win.window, s);
    redraw(cx, win);
}

/// The header cells' boundaries, left to right (every column edge, the row's two ends included).
fn edges(win: &mut Win) -> Vec<f32> {
    let mut out = Vec::new();
    let mut i = 0;
    while on_screen(win, &format!("log-head-{i}")) {
        let b = bounds(win, &format!("log-head-{i}"));
        if i == 0 {
            out.push(f32::from(b.left()));
        }
        out.push(f32::from(b.right()));
        i += 1;
    }
    out
}

/// The index in [`edges`] of the edge the band `handle` holds (its line starts on it).
fn held_edge(win: &mut Win, handle: &str) -> usize {
    let line = f32::from(bounds(win, &format!("{handle}-line")).left());
    let e = edges(win);
    e.iter()
        .position(|x| (x - line).abs() < 0.01)
        .unwrap_or_else(|| panic!("{handle}'s line ({line}) is on no column edge: {e:?}"))
}

/// Presses the band `handle`, moves the pointer `dx` logical pixels sideways and releases it.
fn drag_edge(cx: &mut TestAppContext, win: &mut Win, handle: &str, dx: f32) {
    let band = bounds(win, handle);
    // Low in the header row, clear of the header's own controls (the band is on top of them anyway).
    let from = point(band.center().x, band.top() + px(13.0));
    crate::gesture_common::drag(cx, win.window, from, point(from.x + px(dx), from.y));
    let rest = bounds(win, "log-row-0");
    win.v.simulate_mouse_move(
        point(rest.right() - px(40.0), rest.center().y),
        None,
        NO_MODS,
    );
    redraw(cx, win);
}

/// `dx` logical pixels rounded to a device pixel at the scale `s`.
fn device_rounded(dx: f32, s: f32) -> f32 {
    (dx * s).round() / s
}

fn assert_only_moved(before: &[f32], after: &[f32], k: usize, by: f32, what: &str) {
    assert_eq!(before.len(), after.len(), "{what}: the same columns drawn");
    for (i, (b, a)) in before.iter().zip(after).enumerate() {
        let want = if i == k { b + by } else { *b };
        assert!(
            (a - want).abs() < 0.01,
            "{what}: edge {i} at {a}, expected {want} (only edge {k} moves, by {by})\n before {before:?}\n after  {after:?}"
        );
    }
}

/// Each edge, dragged one way then back part of the way by amounts that end between device pixels, moves by the travel
/// rounded to a device pixel; every other edge stays where it was, so every column but the two beside the
/// held edge keeps its width.
///
/// Falsified: with the old drag (the held column alone resized, Message absorbing the change), dragging the
/// Ref|Graph edge moved the Graph|Message edge too, and dragging the Author|Date edge (held on Date's left)
/// moved the Message|Author edge.
#[gpui_kit::test]
fn each_column_edge_drag_moves_that_edge_only(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 3);
    win.v
        .simulate_resize(gpui_kit::size(px(1700.0), px(1000.0)));
    redraw(cx, &mut win);
    for s in SCALES {
        at_scale(cx, &mut win, s);
        // Ref and Graph hold their right edge, Author, Date and SHA (right of Message) their left one: each
        // column first grows, then gives some back, clear of every column's limits.
        for (handle, grow) in [
            ("log-handle-0", 1.0f32),
            ("log-handle-1", 1.0),
            ("log-handle-2", -1.0),
            ("log-handle-3", -1.0),
            ("log-handle-4", -1.0),
        ] {
            for dx in [23.3 * grow, -17.7 * grow] {
                let what = format!("{s}: {handle} by {dx}");
                let k = held_edge(&mut win, handle);
                let before = edges(&mut win);
                drag_edge(cx, &mut win, handle, dx);
                let after = edges(&mut win);
                assert_only_moved(&before, &after, k, device_rounded(dx, s), &what);
            }
        }
    }
}

/// The case seen on Windows: the Graph|Message edge dragged right further than Message has room for. The
/// edge moves right and stops where Message keeps its share of the pane; the Ref column is never squeezed
/// for it and no other edge moves.
///
/// Falsified: with the old drag the Graph column, having a width of its own, was served before Ref
/// (`resolve_fit`'s pinned first), so past Message's room Ref shrank, Graph grew and the Graph|Message edge
/// stood still.
#[gpui_kit::test]
fn dragging_graph_past_messages_room_never_squeezes_ref(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 3);
    win.v.simulate_resize(gpui_kit::size(px(1550.0), px(900.0)));
    redraw(cx, &mut win);
    for s in SCALES {
        at_scale(cx, &mut win, s);
        let what = format!("{s}");
        let k = held_edge(&mut win, "log-handle-1");
        let before = edges(&mut win);
        let message: Pixels = bounds(&mut win, &format!("log-head-{}", k)).size.width;
        drag_edge(cx, &mut win, "log-handle-1", f32::from(message) + 60.0);
        let after = edges(&mut win);
        assert!(
            after[k] > before[k] + 20.0,
            "{what}: the held edge moved right:\n before {before:?}\n after  {after:?}"
        );
        for i in (0..before.len()).filter(|i| *i != k) {
            assert!(
                (after[i] - before[i]).abs() < 0.01,
                "{what}: edge {i} stays: {before:?} -> {after:?}"
            );
        }
        // Message is down to its share: further right, nothing moves at all.
        drag_edge(cx, &mut win, "log-handle-1", 60.0);
        let stopped = edges(&mut win);
        assert_eq!(stopped, after, "{what}: the edge stays at Message's share");
        // Back to where it was, for the next scale.
        drag_edge(cx, &mut win, "log-handle-1", before[k] - after[k]);
    }
}
