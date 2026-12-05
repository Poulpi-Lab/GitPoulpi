//! The Git operations tab lists what the terminal UI's lists (`activity_log::report_success`,
//! `timing::record`, `note_message`): the finished operations by name ("Stash - 12 ms"), never the
//! in-flight words ("stashing..."), the opening of the repository and the loading of the graph, and the
//! line a fetch said. The fetch the window started on its own is a background operation: its line is the
//! fetch's message, not a "Fetch - 30 ms" timing.

use crate::gesture_common::{centre, click_at};
use crate::refs_ops_common::*;
use gitpoulpi_i18n::msg;
use gpui_kit::{Modifiers, TestAppContext};

fn titles(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Vec<String> {
    ws.read_with(cx, |ws, _| {
        ws.backend()
            .host()
            .feed()
            .into_iter()
            .map(|e| e.title)
            .collect()
    })
}

#[gpui_kit::test]
fn the_git_operations_tab_lists_finished_operations_by_name(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    // The fetch on open stays on (the default): its line is one of those checked.
    let (window, ws) = open_in(cx, &repo, prefs.path());
    let fetched = msg::link::fetched_all(0);
    wait_until(cx, "the fetch on open's line", |cx| {
        titles(cx, &ws).contains(&fetched)
    });
    let first = titles(cx, &ws);
    let open = msg::activity_log::OP_OPEN.get().to_string();
    let graph = msg::activity_log::OP_GRAPH.get().to_string();
    assert!(first.contains(&open), "the opening is listed: {first:?}");
    assert!(
        first.contains(&graph),
        "the graph load is listed: {first:?}"
    );
    let fetch = msg::activity_log::OP_FETCH.get().to_string();
    assert!(
        !first.contains(&fetch),
        "the window's own fetch is a background operation: {first:?}"
    );

    // A stash from the toolbar button: listed as "Stash", never as its in-flight words.
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    wait_until(cx, "the change shows", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).has_wip_row())
    });
    let at = centre(cx, window, "tb-stash");
    click_at(cx, window, at, Modifiers::default());
    let stash = msg::activity_log::OP_STASH.get().to_string();
    wait_until(cx, "the stash's line", |cx| {
        titles(cx, &ws).contains(&stash)
    });
    let all = titles(cx, &ws);
    assert!(
        all.iter().all(|t| !t.ends_with("...")),
        "no in-flight words: {all:?}"
    );

    // The Activity button opens the log on those lines.
    let at = centre(cx, window, "status-activity");
    click_at(cx, window, at, Modifiers::default());
    let view = cx
        .update(|cx| gitpoulpi_desktop::panels::activity::activity_log::current(cx))
        .expect("the Activity Log");
    let lines: Vec<String> = view.read_with(cx, |v, _| (0..v.len()).map(|i| v.line(i)).collect());
    for want in [&stash, &open, &fetched] {
        assert!(
            lines.iter().any(|l| l.contains(want.as_str())),
            "{want} shown: {lines:?}"
        );
    }
}
