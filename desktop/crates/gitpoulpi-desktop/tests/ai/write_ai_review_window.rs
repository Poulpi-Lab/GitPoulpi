//! Headless tests of "Write with AI" in the review's comment box and Finish summary, on the real main window
//! against the fake host: AI off shows nothing and runs nothing, `Alt+E` (and the palette row) opens the panel,
//! a draft is asked off the UI thread with what the helper is told about the request and the thread, and it
//! fills the box in one undo step; Escape stops a run (its answer never lands) and then closes the panel. A
//! fake client (the `ai::set_test_client` seam) stands in for the model; the config is a temporary directory's.
//! The AI only drafts: nothing reaches the host before the box's own Post, Save or Submit.
#![cfg(feature = "ai")]

use crate::review_common;
use crate::write_ai_common;

use gitpoulpi_desktop::panels::review::Compose;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use review_common::*;
use write_ai_common::*;

type Ws = Entity<gitpoulpi_desktop::app::Workspace>;

fn composer(cx: &mut TestAppContext, ws: &Ws) -> String {
    view(cx, ws).read_with(cx, |v, cx| v.composer_text(cx))
}

fn panel(cx: &mut TestAppContext, ws: &Ws) -> Entity<gitpoulpi_desktop::ai::write::WriteAi> {
    view(cx, ws)
        .read_with(cx, |v, _| v.write_panel().cloned())
        .expect("the panel was made")
}

/// The review open, a comment on line 3 started with `text` typed in.
fn comment_box(
    cx: &mut TestAppContext,
    enabled: bool,
    fake: &std::sync::Arc<Fake>,
    text: &str,
) -> (AnyWindowHandle, Ws, Host, gitpoulpi_testkit::FixtureRepo) {
    let host = Host::new();
    let repo = repo();
    configure(enabled, fake);
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, text);
    (window, ws, host, repo)
}

fn draft_with(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    p: &Entity<gitpoulpi_desktop::ai::write::WriteAi>,
    hint: &str,
) {
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| {
            p.set_hint(hint, w, cx);
            p.start(w, cx);
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn with_ai_off_there_is_no_panel_and_nothing_runs(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("never asked");
    let (window, ws, host, _repo) = comment_box(cx, false, &fake, "a draft");
    let v = view(cx, &ws);
    assert!(v.read_with(cx, |v, cx| v.composer_avail(cx).is_none()));
    key(cx, window, "alt-e");
    assert!(
        notice(cx).contains("turned off"),
        "Alt+E says AI is off: {}",
        notice(cx)
    );
    assert!(v.read_with(cx, |v, _| v.write_panel().is_none()));
    assert!(fake.calls().is_empty());
    assert_eq!(host.saw("submit") + host.saw("reply") + host.saw("post"), 0);
}

#[gpui_kit::test]
fn alt_e_opens_the_panel_and_a_draft_fills_the_comment_in_one_undo_step(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("Prefer a clearer name here.");
    let (window, ws, host, _repo) = comment_box(cx, true, &fake, "my own draft");
    assert!(view(cx, &ws).read_with(cx, |v, cx| v.composer_avail(cx).is_some()));
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    assert!(p.read_with(cx, |p, _| p.is_open()), "Alt+E opens it");
    assert!(
        p.read_with(cx, |p, _| p.improve()),
        "Improve my draft starts ticked: there is a text"
    );
    draft_with(cx, window, &p, "ask for a better name");
    wait_until(cx, "the draft", |cx| {
        composer(cx, &ws) == "Prefer a clearer name here."
    });
    // The helper was told the instruction, the draft, the request and what the text is for (a line).
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    let user = &calls[0].1;
    assert!(user.contains("ask for a better name"), "{user}");
    assert!(user.contains("my own draft"), "{user}");
    assert!(user.contains("Add the topic"), "{user}");
    assert!(
        user.contains("src/lib.rs"),
        "the line comment's path: {user}"
    );
    // Nothing was sent anywhere: the draft is text in the box until Save.
    assert_eq!(host.saw("submit") + host.saw("reply") + host.saw("post"), 0);
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.draft().comments.len()),
        0
    );
    // One undo step gives the previous text back.
    key(cx, window, "ctrl-z");
    assert_eq!(composer(cx, &ws), "my own draft");
}

#[gpui_kit::test]
fn the_palette_rows_and_the_button_reach_the_same_panel_and_escape_stops_then_closes(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::hanging();
    let (window, ws, _host, _repo) = comment_box(cx, true, &fake, "mine");
    run(cx, window, "palette.composer_write_with_ai");
    let p = panel(cx, &ws);
    assert!(
        p.read_with(cx, |p, _| p.is_open()),
        "the palette row opens it"
    );
    draft_with(cx, window, &p, "anything");
    wait_until(cx, "the request", |_| !fake.calls().is_empty());
    assert!(p.read_with(cx, |p, _| p.running()));
    key(cx, window, "escape");
    assert!(!p.read_with(cx, |p, _| p.running()), "Escape stopped it");
    assert!(p.read_with(cx, |p, _| p.is_open()), "and kept the panel");
    assert_eq!(composer(cx, &ws), "mine", "its answer never lands");
    assert!(
        view(cx, &ws).read_with(cx, |v, _| v.composing().is_some()),
        "the comment box is still open"
    );
    // Escape again closes the panel (the cross has the same effect), the box stays.
    key(cx, window, "escape");
    assert!(!p.read_with(cx, |p, _| p.is_open()));
    assert!(view(cx, &ws).read_with(cx, |v, _| v.composing().is_some()));
    // Cancelling the comment drops the panel with it.
    run(cx, window, "palette.composer_write_with_ai");
    assert!(p.read_with(cx, |p, _| p.is_open()));
    let v = view(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| v.cancel_compose(w, cx))
    })
    .unwrap();
    // The box holds "mine": the terminal's "Discard changes?" comes first, Discard closes the box.
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::dialogs::answer_open(1, w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!p.read_with(cx, |p, _| p.is_open()), "closed with the box");
}

#[gpui_kit::test]
fn the_finish_summary_and_a_thread_reply_have_their_own_purpose_and_draft_into_their_box(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("Looks good overall.");
    let (window, ws, host, _repo) = comment_box(cx, true, &fake, "");
    // The Finish review panel: the summary of the review.
    key(cx, window, "escape");
    focus_review(cx, window, &ws);
    key(cx, window, "f");
    assert!(matches!(
        view(cx, &ws).read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::Finish)
    ));
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    draft_with(cx, window, &p, "short and kind");
    wait_until(cx, "the summary", |cx| {
        composer(cx, &ws) == "Looks good overall."
    });
    assert_eq!(host.saw("submit"), 0, "the AI only drafts the summary");
    let first = fake.calls()[0].1.clone();
    assert!(first.contains("short and kind"), "{first}");
    // An answer in a thread: the helper is told which one.
    key(cx, window, "escape");
    focus_review(cx, window, &ws);
    key(cx, window, "tab");
    key(cx, window, "r");
    assert!(matches!(
        view(cx, &ws).read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::Reply { .. })
    ));
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    draft_with(cx, window, &p, "thank them");
    wait_until(cx, "the reply draft", |_| fake.calls().len() == 2);
    wait_until(cx, "the reply draft", |cx| {
        composer(cx, &ws) == "Looks good overall."
    });
    let second = fake.calls()[1].1.clone();
    assert_ne!(first, second, "another purpose, another request");
    assert_eq!(host.saw("reply"), 0, "nothing is posted by the AI");
}
