//! Opening a repository: the Refs pane keeps its loading look until the refs are known (never "(0)" and
//! "(none)" sections), and the Log's first graph is built from the link's first refresh instead of a read of
//! its own (so it is not waiting for a later one, nor reading the commits twice). The daemon's test gate
//! holds the status read, which is process-wide: this test has a binary of its own.

mod commit_ops_common;
mod gesture_common;

use commit_ops_common::*;
use gesture_common::{drawn, settle};
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_daemon::Hold;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_first_graph_comes_from_the_first_refresh_and_the_refs_wait_for_theirs(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    // The section titles are read below: not in the machine's language.
    std::env::set_var("GITPOULPI_LANG", "en");
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\n", "add a")
        .unwrap()
        .commit_file("b.txt", "two\n", "add b")
        .unwrap()
        .build();
    // The first refresh waits for the working tree's status: nothing is known yet.
    let hold = Hold::arm(OperationKind::Status);
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    hold.wait_reached();
    settle(cx, window);
    let loaded = ws.read_with(cx, |ws, cx| {
        (ws.refs.read(cx).loaded(), ws.log.read(cx).loaded())
    });
    assert_eq!(loaded, (false, false), "neither pane has read anything");
    // Whatever asks the pane to build its rows meanwhile (the workflow report, the hidden sections) must not
    // make sections that say "(0)" and "(none)".
    ws.update(cx, |ws, cx| ws.refs.update(cx, |r, cx| r.rebuild(cx)));
    settle(cx, window);
    assert!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles().is_empty()),
        "no section is built before the refs are known"
    );
    assert!(
        drawn(cx, window, "refs-loading"),
        "the pane keeps its loading look"
    );
    assert!(
        !drawn(cx, window, "sec-none-0"),
        "no empty-section line while loading"
    );
    hold.release();
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    settle(cx, window);
    assert!(
        !drawn(cx, window, "refs-loading"),
        "the sections replace the loading look"
    );
    let titles = ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles());
    assert!(
        titles.iter().any(|t| t.contains("LOCAL (1)")),
        "the counts are the real ones: {titles:?}"
    );
    // The graph was built from the first refresh: the panel read nothing of its own for it.
    let counts = ws.read_with(cx, |ws, cx| ws.log.read(cx).load_counts());
    assert_eq!(
        (counts.from_first_refresh, counts.own_reads),
        (1, 0),
        "one load, taken from the first refresh: {counts:?}"
    );
}
