//! A window with nothing to show draws nothing: once the start-up and the last action have settled, the
//! clock may run for seconds without a single frame, on the Log, a Diff, a Blame and the Settings. A
//! repaint that keeps coming (a timer that notifies for nothing, an animation that never ends, a render
//! that asks for the next frame) costs a core all day. Counted with `Shell::renders`: every frame of the
//! window draws the shell.
//!
//! Falsified: a 100 ms timer that notifies the workspace while it lives fails the Log (100 frames in
//! 10 s).

use std::time::{Duration, Instant};

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::app::tabs::shell_of;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// How far the clock runs, in steps, while the window must stay still.
const STEP: Duration = Duration::from_millis(100);
const STILL_STEPS: u32 = 100;

fn repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("f.txt", "one\n", "add f")
        .unwrap()
        .commit_file("f.txt", "one\ntwo\n", "edit f")
        .unwrap()
        .build()
}

/// The frames the window drew so far.
fn frames_drawn(cx: &mut TestAppContext) -> u64 {
    cx.update(|cx| shell_of(cx).expect("the window's shell").read(cx).renders())
}

/// Runs the clock `steps` times by [`STEP`], letting every timer that comes due fire.
fn run_clock(cx: &mut TestAppContext, steps: u32) {
    for _ in 0..steps {
        cx.executor().advance_clock(STEP);
        cx.run_until_parked();
    }
}

/// How many times a thread outside the test's clock (the daemon link, a worker) had something for the window.
fn answers(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> u64 {
    let own = ws.read_with(cx, |ws, _| ws.backend().notifier().epoch());
    own + gitpoulpi_desktop::hosting::wake::notifier().epoch()
}

/// The window draws no frame while the clock runs ten seconds, after it had fifteen to settle (a status
/// message that ends, a debounce, a fetch-on-open answer).
///
/// The fifteen seconds are the test's clock, a few real milliseconds, while what the view asked for is
/// answered by real threads: on a loaded machine an answer can land in the measured ten seconds, and the frame
/// that shows it is due. So a stretch with frames is measured again when an answer came in (or just before)
/// it, and fails at once when none did; a repaint that keeps coming spoils every stretch.
fn assert_still(cx: &mut TestAppContext, ws: &Entity<Workspace>, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        run_clock(cx, 100);
        let answered = answers(cx, ws);
        run_clock(cx, 50);
        let before = frames_drawn(cx);
        run_clock(cx, STILL_STEPS);
        let frames = frames_drawn(cx) - before;
        if frames == 0 {
            return;
        }
        let late_answer = answers(cx, ws) != answered;
        assert!(
            late_answer && Instant::now() < deadline,
            "{what}: {frames} frames drawn in {} s while nothing changed (an answer came: {late_answer})",
            STILL_STEPS as u64 * STEP.as_millis() as u64 / 1000
        );
    }
}

#[gpui_kit::test]
fn a_still_window_draws_no_frame_on_the_log_a_diff_a_blame_and_the_settings(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    assert_still(cx, &ws, "the Log");

    let on_log = frames_drawn(cx);
    // The commit's files open the plain Diff (`All`), the view Blame starts from.
    remember_all(cx, &ws);
    select(cx, &ws, oid_of_head(&repo));
    select_commit_file(cx, &ws, "f.txt");
    run(cx, window, "palette.open_diff");
    wait_until(cx, "the diff", |cx| {
        cx.executor().advance_clock(STEP);
        ws.read_with(cx, |ws, cx| {
            ws.diff_is_open()
                && ws.diff.read(cx).current_path().is_some()
                && !ws.diff.read(cx).is_loading()
        })
    });
    assert!(
        frames_drawn(cx) > on_log,
        "the count moves when something is shown"
    );
    assert_still(cx, &ws, "a Diff");

    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        cx.executor().advance_clock(STEP);
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    assert_still(cx, &ws, "a Blame");

    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::settings::open(None, w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| gitpoulpi_desktop::settings::current(cx).is_some()));
    assert_still(cx, &ws, "the Settings");
}
