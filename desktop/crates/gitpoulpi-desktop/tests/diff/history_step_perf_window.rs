//! The File History's step budget (`docs/developer/perf-budgets.md`, "Desktop File History step"): a step
//! through the list (Down, a click) reads the selected commit's file once and lays its rows out once, in the
//! Diff mode and in the File mode, and a held key (steps faster than the debounce) reads only where it stops.
//! Counted, not timed, so the guard holds on a loaded machine: a step that lays a 3000-line diff out twice,
//! or reads every row a held key passes, is what made browsing the history slow before.

use crate::commit_ops_common::*;
use gitpoulpi_desktop::panels::file_views::history::HistoryPanel;
use gitpoulpi_link::history_model::ViewMode;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use std::time::{Duration, Instant};

const COMMITS: usize = 12;
const LINES: usize = 3000;

/// A long file with a tab indent, every third line rewritten each round: big diffs, long lines.
fn content(round: usize) -> String {
    let mut s = String::new();
    for i in 0..LINES {
        if (i + round).is_multiple_of(3) {
            s.push_str(&format!(
                "\tlet value_{i} = compute(\"round {round}\", {i}, some_long_argument_name, another_one);\n"
            ));
        } else {
            s.push_str(&format!("\tlet value_{i} = compute({i});\n"));
        }
    }
    s
}

fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    for r in 0..COMMITS {
        git_commit(&repo, "big.rs", &content(r), &format!("round {r}"));
    }
    repo
}

/// Lets the debounce run out and the reads land, drawing as the window would, until `done` (10 s at most).
fn settle_until(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    what: &str,
    done: impl Fn(&mut TestAppContext) -> bool,
) {
    let t0 = Instant::now();
    loop {
        cx.executor().advance_clock(Duration::from_millis(10));
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        if done(cx) {
            return;
        }
        assert!(
            t0.elapsed() < Duration::from_secs(10),
            "{what}: not done after 10 s"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
fn a_file_history_step_reads_and_lays_out_once(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= COMMITS
    });
    run(cx, window, "palette.focus_log");
    select(cx, &ws, oid_of_head(&repo));
    select_commit_file(cx, &ws, "big.rs");
    run(cx, window, "palette.history");
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == COMMITS)
        })
    });
    let history: Entity<HistoryPanel> = ws
        .read_with(cx, |ws, _| ws.history_view().cloned())
        .unwrap();
    let diff = ws.read_with(cx, |ws, _| ws.diff.clone());
    settle_until(cx, window, "the first diff", |cx| {
        diff.read_with(cx, |d, _| !d.is_loading() && d.row_count() > LINES / 2)
    });

    // The Diff mode: one layout a step.
    for step in 0..3 {
        let before = diff.read_with(cx, |d, _| d.builds());
        history.update(cx, |h, cx| h.move_by(1, false, cx));
        settle_until(cx, window, "a diff step", |cx| {
            diff.read_with(cx, |d, _| d.builds() > before && !d.is_loading())
        });
        // A few more frames: nothing lays the rows out again once they are shown.
        settle_until(cx, window, "frames", |_| true);
        settle_until(cx, window, "frames", |_| true);
        let laid = diff.read_with(cx, |d, _| d.builds()) - before;
        assert_eq!(laid, 1, "Diff step {step} laid the rows out {laid} times");
    }

    // A held key: five steps inside the debounce read and lay out only the row it stops on.
    let before = diff.read_with(cx, |d, _| d.builds());
    for _ in 0..5 {
        history.update(cx, |h, cx| h.move_by(1, false, cx));
        cx.run_until_parked();
    }
    settle_until(cx, window, "the held key's diff", |cx| {
        diff.read_with(cx, |d, _| d.builds() > before && !d.is_loading())
    });
    settle_until(cx, window, "frames", |_| true);
    let laid = diff.read_with(cx, |d, _| d.builds()) - before;
    assert_eq!(laid, 1, "a held key laid the rows out {laid} times");

    // The File mode: one read a step.
    history.update(cx, |h, cx| h.set_mode(ViewMode::File, cx));
    settle_until(cx, window, "the File mode", |cx| {
        history.read_with(cx, |h, cx| {
            h.insight().is_some_and(|p| p.read(cx).rows() >= LINES)
        })
    });
    let panel = history.read_with(cx, |h, _| h.insight().cloned()).unwrap();
    for step in 0..3 {
        let before = panel.read_with(cx, |p, _| p.reads());
        history.update(cx, |h, cx| h.move_by(-1, false, cx));
        settle_until(cx, window, "a File step", |cx| {
            panel.read_with(cx, |p, _| p.reads() > before && p.rows() >= LINES)
        });
        settle_until(cx, window, "frames", |_| true);
        let read = panel.read_with(cx, |p, _| p.reads()) - before;
        assert_eq!(read, 1, "File step {step} read the file {read} times");
    }
}
