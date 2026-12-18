//! What the Log's everyday inputs cost in frames: a wheel notch draws one frame, the pointer crossing the
//! rows one frame per row it enters, and the pointer moving within a row none. A notify left in a hover
//! or a scroll handler (one per pointer move, one more after each frame) multiplies the frames the
//! window draws, and each one rebuilds the whole window (`docs/developer/perf-budgets.md`, "Desktop
//! frames"). Counted with `Shell::renders`: every frame of the window draws the shell. Each count gets three
//! tries after the window went quiet: background work landing inside a try draws frames of its own.
//!
//! Falsified: `pointer_on_row` notifying on every move, not only when the hovered row changes, fails the
//! within-a-row count (20 frames for 20 moves).

use std::time::Duration;

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::app::tabs::shell_of;
use gitpoulpi_desktop::util::render_count::{renders, Pane};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{
    point, px, AnyWindowHandle, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent, ScrollSource,
    TestAppContext, TouchPhase, VisualTestContext,
};

fn frames_drawn(cx: &mut TestAppContext) -> u64 {
    cx.update(|cx| shell_of(cx).expect("the window's shell").read(cx).renders())
}

/// The frames `input` draws, run `n` times, each step left to settle.
fn frames_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    n: usize,
    mut input: impl FnMut(&mut VisualTestContext, usize),
) -> u64 {
    cx.run_until_parked();
    let before = frames_drawn(cx);
    let mut v = VisualTestContext::from_window(window, cx);
    for i in 0..n {
        input(&mut v, i);
        v.run_until_parked();
    }
    frames_drawn(cx) - before
}

fn wheel(v: &mut VisualTestContext, at: Point<Pixels>, notches: f32) {
    v.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(0.0, -3.0 * notches)),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
}

/// Lets the clock run until the window has drawn nothing for half a second (a daemon answer, an avatar or
/// a page landing late draws frames of its own that are not the input's).
fn settle(cx: &mut TestAppContext) {
    let mut quiet = 0;
    for _ in 0..300 {
        let before = frames_drawn(cx);
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        quiet = if frames_drawn(cx) == before {
            quiet + 1
        } else {
            0
        };
        if quiet >= 5 {
            return;
        }
    }
}

/// `check` passes on one of three tries, each after [`settle`]: on a loaded machine a frame of background
/// work can still land inside a try, while a notify too many shows on every try.
fn within_budget(
    cx: &mut TestAppContext,
    mut check: impl FnMut(&mut TestAppContext) -> Result<(), String>,
) {
    let mut last = String::new();
    for _ in 0..3 {
        settle(cx);
        match check(cx) {
            Ok(()) => return,
            Err(e) => last = e,
        }
    }
    panic!("{last}");
}

#[gpui_kit::test]
fn the_logs_wheel_and_hover_draw_one_frame_per_change(cx: &mut TestAppContext) {
    isolate_process_env();
    let mut builder = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for i in 0..120 {
        builder = builder
            .commit_file("f.txt", &format!("{i}\n"), &format!("change {i}"))
            .unwrap();
    }
    let repo = builder.build();
    let (window, ws) = open_log(cx, &repo, 100);
    settle(cx);
    let list = ws
        .read_with(cx, |ws, cx| ws.log.read(cx).list_bounds())
        .expect("the Log's rows drawn");

    // A wheel notch scrolls the list: one frame each, the Log drawn once per frame.
    let notches = 10;
    within_budget(cx, |cx| {
        let log_before = renders(Pane::Log);
        let frames = frames_of(cx, window, notches, |v, i| {
            wheel(v, list.center(), if i < notches / 2 { 1.0 } else { -1.0 })
        });
        let logs = renders(Pane::Log) - log_before;
        if frames == 0 {
            return Err("the wheel scrolled nothing".into());
        }
        if frames > notches as u64 || logs != frames {
            return Err(format!(
                "{frames} frames for {notches} wheel notches, the Log rendered {logs} times"
            ));
        }
        Ok(())
    });

    // The pointer within one row: the frames of entering it, then none.
    let at = point(
        list.origin.x + list.size.width * 0.45,
        list.origin.y + px(6.0),
    );
    frames_of(cx, window, 1, |v, _| {
        v.simulate_mouse_move(at, None, Modifiers::default())
    });
    within_budget(cx, |cx| {
        let frames = frames_of(cx, window, 20, |v, i| {
            v.simulate_mouse_move(
                point(at.x + px((i % 10) as f32 * 2.0), at.y),
                None,
                Modifiers::default(),
            )
        });
        match frames {
            0 => Ok(()),
            n => Err(format!("{n} frames for 20 moves within one row")),
        }
    });

    // Crossing rows: one frame per row entered (2 px steps over about ten rows, down then back up).
    let mut down = true;
    within_budget(cx, |cx| {
        let mut rows_entered = 0u64;
        let mut last = ws.read_with(cx, |ws, cx| ws.log.read(cx).hovered_row());
        let before = frames_drawn(cx);
        for i in 0..120 {
            let step = if down { i } else { 119 - i } as f32;
            let mut v = VisualTestContext::from_window(window, cx);
            v.simulate_mouse_move(
                point(at.x, at.y + px(step * 2.0)),
                None,
                Modifiers::default(),
            );
            v.run_until_parked();
            let now = ws.read_with(cx, |ws, cx| ws.log.read(cx).hovered_row());
            if now != last {
                rows_entered += 1;
                last = now;
            }
        }
        down = !down;
        let frames = frames_drawn(cx) - before;
        if rows_entered < 5 {
            return Err(format!("the pointer entered only {rows_entered} rows"));
        }
        if frames > rows_entered {
            return Err(format!(
                "{frames} frames for the pointer entering {rows_entered} rows"
            ));
        }
        Ok(())
    });
}
