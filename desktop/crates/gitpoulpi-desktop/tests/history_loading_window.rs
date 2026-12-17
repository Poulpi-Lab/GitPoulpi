//! The File History says it is reading while its first page is on the way (the terminal UI's line), never an
//! empty pane, and the window keeps answering meanwhile. The daemon's test gate holds the read, which is
//! process-wide: this test has a binary of its own so no other History read meets the gate.

mod commit_ops_common;
mod gesture_common;

use commit_ops_common::*;
use gesture_common::{drawn, settle};
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_daemon::Hold;
use gitpoulpi_i18n::msg::history_view as hv;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_history_says_it_is_reading_while_the_first_page_is_on_the_way(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\n", "add a")
        .unwrap()
        .build();
    git_commit(&repo, "a.txt", "one\ntwo\n", "a two");
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid_of_head(&repo));
    select_commit_file(cx, &ws, "a.txt");
    let hold = Hold::arm(OperationKind::FileHistory);
    run(cx, window, "palette.history");
    hold.wait_reached();
    settle(cx, window);
    assert!(
        drawn(cx, window, "history-message"),
        "the pane says something while the page is read"
    );
    let shown = ws.read_with(cx, |ws, cx| {
        ws.history_view().map(|h| {
            (
                h.read(cx).model().entries.len(),
                h.read(cx).model().loading(),
            )
        })
    });
    assert_eq!(shown, Some((0, true)), "no row yet, the page is in flight");
    // The window answers while the read is held: the status line takes a message.
    run(cx, window, "palette.focus_refs");
    hold.release();
    wait_until(cx, "the rows", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == 2)
        })
    });
    settle(cx, window);
    assert!(
        !drawn(cx, window, "history-message"),
        "the rows replace the line"
    );
    let _ = hv::LOADING.get();
}
