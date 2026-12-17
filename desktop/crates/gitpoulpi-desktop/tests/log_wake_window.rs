//! A link wake reads the refs, not the whole Log (`docs/developer/perf-budgets.md`, "Desktop loading and
//! action latency"): the group strip's check on every wake took `Workspace::snapshot`, which copies every
//! commit the Log holds and reads the repository's settings files, so on a big repository a held key paid
//! for it on each daemon answer. Counted (`LogPanel::graph_copies`), not timed. The counter is
//! process-wide, so this test has a binary of its own.

mod commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::panels::log::LogPanel;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, TestAppContext};
use std::time::Duration;

#[gpui_kit::test]
fn link_wakes_and_held_keys_copy_no_log(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    for r in 0..30 {
        git_commit(&repo, "file.txt", &format!("{r}\n"), &format!("c{r}"));
    }
    let (window, ws) = open_log(cx, &repo, 30);
    // Settled: the first loads, their wakes and frames are done.
    for _ in 0..20 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    let before = LogPanel::graph_copies();
    // Outside edits: each one is a poll, a refresh and the link's wakes that carry it.
    for r in 0..3 {
        std::fs::write(repo.root().join(format!("outside-{r}.txt")), "x\n").unwrap();
        wait_until(cx, "the WIP row", |cx| {
            cx.executor().advance_clock(Duration::from_millis(100));
            ws.read_with(cx, |ws, cx| {
                ws.log.read(cx).has_wip_row()
                    && ws.right.read(cx).row_paths(StatusSection::Unstaged).len() > r
            })
        });
    }
    // A held key over the Log, each step drawn.
    for _ in 0..20 {
        press(cx, window, "down");
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .unwrap();
    }
    cx.run_until_parked();
    assert_eq!(
        LogPanel::graph_copies(),
        before,
        "a link wake or a key step copied the Log's commits"
    );
}
