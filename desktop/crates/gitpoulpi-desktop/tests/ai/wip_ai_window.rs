//! The AI buttons of the working-changes pane, placed as the terminal UI's third pane places them: the
//! sparkle "Explain working changes" at the right end of the header, "Compose commits with AI" at the right
//! end of the Amend row, and the sparkle that drafts the message in the summary row between `#` and the
//! counter. With AI off none of them is drawn (the form test in the `diff` group).
#![cfg(feature = "ai")]

use crate::commit_ops_common;
use crate::gesture_common;
use crate::write_ai_common;

use commit_ops_common::{open, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::TestAppContext;
use write_ai_common::*;

#[gpui_kit::test]
fn with_ai_on_the_header_the_amend_row_and_the_summary_row_carry_the_ai_buttons(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    isolate_process_env();
    let fake = Fake::new("feat: draft");
    configure(true, &fake);
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a2\n").unwrap();
    repo.git(&["add", "a.txt"]);
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            let r = ws.right.read(cx);
            r.section_len(StatusSection::Staged) == 1 && r.shows_working_changes()
        })
    });
    settle(cx, window);
    let (title, explain) = (
        bounds(cx, window, "wip-title"),
        bounds(cx, window, "explain-wip"),
    );
    assert!(
        explain.left() >= title.left() && explain.center().y - title.center().y < gpui_kit::px(4.0),
        "the sparkle is in the header row, after the title"
    );
    let (amend, compose) = (
        bounds(cx, window, "composer-amend"),
        bounds(cx, window, "composer-ai-compose"),
    );
    assert!(
        amend.right() <= compose.left(),
        "Compose is at the right end of the Amend row: {amend:?} {compose:?}"
    );
    assert!((amend.center().y - compose.center().y).abs() < gpui_kit::px(4.0));
    let (hash, draft, counter) = (
        bounds(cx, window, "composer-issue-ref"),
        bounds(cx, window, "composer-ai-message"),
        bounds(cx, window, "summary-counter"),
    );
    assert!(
        hash.right() <= draft.left() && draft.right() <= counter.left(),
        "# then the sparkle then the counter"
    );
    // The sparkle drafts the message from the staged changes (one request), off the UI thread.
    let p = centre(cx, window, "composer-ai-message");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the model was asked", |_| !fake.calls().is_empty());
    configure(false, &fake);
}

/// The AI buttons of the working-changes pane are clicks inside the right column's own update, and their
/// commands read the window state (the right column included): each one runs once the click is over,
/// instead of panicking on a double lease ("cannot read RightPanel while it is already being updated").
#[gpui_kit::test]
fn the_compose_button_runs_its_command_without_a_double_lease(cx: &mut TestAppContext) {
    click_an_ai_button(cx, "composer-ai-compose");
}

#[gpui_kit::test]
fn the_explain_sparkle_runs_its_command_without_a_double_lease(cx: &mut TestAppContext) {
    click_an_ai_button(cx, "explain-wip");
}

fn click_an_ai_button(cx: &mut TestAppContext, button: &str) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    isolate_process_env();
    let fake = Fake::new("feat: draft");
    configure(true, &fake);
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a2\n").unwrap();
    repo.git(&["add", "a.txt"]);
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            let r = ws.right.read(cx);
            r.section_len(StatusSection::Staged) == 1 && r.shows_working_changes()
        })
    });
    let p = centre(cx, window, button);
    click_at(cx, window, p, NONE);
    settle(cx, window);
    wait_until(cx, "the model was asked", |_| !fake.calls().is_empty());
    configure(false, &fake);
}

/// "Compose commits with AI" shrinks as the terminal UI's does (`render_compose_button`): the long label in
/// a roomy pane, then the short one, then the sparkle alone, while the Amend label keeps its words; it is
/// never the Amend label that gives way to it.
#[gpui_kit::test]
fn the_compose_button_shrinks_before_the_amend_label(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    isolate_process_env();
    let fake = Fake::new("feat: draft");
    configure(true, &fake);
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a2\n").unwrap();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    let resize = |cx: &mut TestAppContext, w: f32| {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(800.0)));
        v.run_until_parked();
        settle(cx, window);
        settle(cx, window);
    };
    resize(cx, 2400.0);
    let (wide_amend, wide) = (
        bounds(cx, window, "composer-amend"),
        bounds(cx, window, "composer-ai-compose"),
    );
    resize(cx, 900.0);
    let (amend, narrow) = (
        bounds(cx, window, "composer-amend"),
        bounds(cx, window, "composer-ai-compose"),
    );
    assert!(
        narrow.size.width < wide.size.width - gpui_kit::px(20.0),
        "the button shrank: {wide:?} -> {narrow:?}"
    );
    assert!(
        (amend.size.width - wide_amend.size.width).abs() < gpui_kit::px(1.0),
        "the Amend label kept its words: {wide_amend:?} -> {amend:?}"
    );
    assert!(amend.right() <= narrow.left(), "{amend:?} {narrow:?}");
    configure(false, &fake);
}
