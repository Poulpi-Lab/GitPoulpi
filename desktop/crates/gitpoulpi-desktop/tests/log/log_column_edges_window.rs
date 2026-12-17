//! Every column edge of the Log, dragged with the real mouse at 100 % and 125 %: the drag moves the edge it
//! holds, by the pointer's travel rounded to a device pixel, and no other edge. The terminal UI's rule
//! (`boundary_drag_widths`): the two columns on either side of the edge trade width, the one on the left
//! grows or shrinks and the one on the right gives up or takes back as much (Message, when it is that
//! neighbour, being the elastic column), so the columns further on keep their place and their width.
//! Past Message's share, an edge into Message squeezes the column on the held one's other side.

use crate::log_audit_common::*;

use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, TestAppContext};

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

/// The terminal UI's rule for the Graph|Message edge dragged right further than Message has room for: the
/// edge moves right until Message is down to its share of the pane, then Message stays there and the Ref
/// column is squeezed (Graph keeps growing, on its left), down to Ref's least width. No other edge moves.
///
/// Falsified: with the drag stopped at Message's share (the earlier rule), Ref kept its width and the
/// Ref|Graph edge never moved.
#[gpui_kit::test]
fn dragging_graph_past_messages_room_squeezes_ref(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 3);
    win.v.simulate_resize(gpui_kit::size(px(1550.0), px(900.0)));
    redraw(cx, &mut win);
    let original = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_prefs());
    for s in SCALES {
        at_scale(cx, &mut win, s);
        let what = format!("{s}");
        let k = held_edge(&mut win, "log-handle-1");
        assert!(k >= 2, "{what}: Ref is drawn left of Graph");
        let before = edges(&mut win);
        // Right by steps: only the held edge moves, Message giving the width, until Message is down to its
        // share; the step that reaches it squeezes Ref by the rest.
        let mut last = before.clone();
        let mut at_share = None;
        for _ in 0..60 {
            drag_edge(cx, &mut win, "log-handle-1", 40.0);
            let now = edges(&mut win);
            if now[k] - last[k] < 39.0 {
                at_share = Some(now);
                break;
            }
            for i in (0..before.len()).filter(|i| *i != k) {
                assert!(
                    (now[i] - before[i]).abs() < 0.01,
                    "{what}: edge {i} stays while Message gives: {before:?} -> {now:?}"
                );
            }
            last = now;
        }
        let after = at_share.expect("the held edge stops at Message's share");
        assert!(
            after[k] > before[k] + 20.0,
            "{what}: the held edge moved right:\n before {before:?}\n after  {after:?}"
        );
        // Message is at its share: further right, the held edge stays and Ref is squeezed.
        drag_edge(cx, &mut win, "log-handle-1", 20.0);
        let more = edges(&mut win);
        assert!(
            (more[k] - after[k]).abs() < 0.01,
            "{what}: the held edge stays at Message's share: {after:?} -> {more:?}"
        );
        assert!(
            more[k - 1] < after[k - 1] - 15.0,
            "{what}: the Ref|Graph edge moved left, Ref squeezed: {after:?} -> {more:?}"
        );
        for i in (0..before.len()).filter(|i| *i != k && *i != k - 1) {
            assert!(
                (more[i] - before[i]).abs() < 0.01,
                "{what}: edge {i} stays: {before:?} -> {more:?}"
            );
        }
        // Down to Ref's least width, then nothing moves.
        drag_edge(cx, &mut win, "log-handle-1", 2000.0);
        let floor = edges(&mut win);
        assert_eq!(floor[k], more[k], "{what}: the held edge still stays");
        drag_edge(cx, &mut win, "log-handle-1", 60.0);
        assert_eq!(
            edges(&mut win),
            floor,
            "{what}: Ref stops at its least width"
        );
        assert!(
            floor[k - 1] - floor[k - 2] < before[k - 1] - before[k - 2] - 60.0,
            "{what}: Ref is narrower: {before:?} -> {floor:?}"
        );
        // The widths back as they were, for the next scale.
        let log = win.ws.read_with(cx, |ws, _| ws.log.clone());
        cx.update(|cx| log.update(cx, |log, cx| log.set_column_prefs(original, cx)));
        redraw(cx, &mut win);
    }
}
