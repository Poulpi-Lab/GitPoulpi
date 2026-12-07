//! Headless tests of "Write with AI" in the description of the New issue and Create pull request forms, on
//! the real main window against the fake host: AI off shows no button and `Alt+E` does nothing, `Alt+E` opens
//! the panel, the helper is told the title (issue) or the branch pair (pull request) as the form holds them
//! now, the draft fills the description in one undo step, and nothing is created before the form's own
//! submit. A fake client (the `ai::set_test_client` seam) stands in for the model; the config is temporary.
#![cfg(feature = "ai")]

use crate::hosting_common;
use crate::write_ai_common;

use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use hosting_common::*;
use write_ai_common::*;

fn panel(cx: &mut TestAppContext) -> Entity<gitpoulpi_desktop::ai::write::WriteAi> {
    form(cx)
        .read_with(cx, |f, _| f.write_panel().cloned())
        .expect("the panel was made")
}

fn description(cx: &mut TestAppContext) -> String {
    description_at(cx, 1)
}

fn description_at(cx: &mut TestAppContext, ix: usize) -> String {
    form(cx).read_with(cx, |f, cx| f.values(cx).texts[ix].clone())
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
fn with_ai_off_the_issue_form_has_no_panel(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("never asked");
    let repo = repo();
    configure(false, &fake);
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    type_into(cx, window, 0, "A title");
    key(cx, window, "alt-e");
    assert!(form(cx).read_with(cx, |f, _| f.write_panel().is_none()));
    assert!(
        !form(cx).read_with(cx, |f, _| f.has_write_ai()),
        "no button"
    );
    assert!(fake.calls().is_empty());
    assert_eq!(host.saw("create_issue"), 0);
}

/// The form's "✦ Write with AI" button has its sparkle in the AI colour, the words in the button's colour, as
/// the terminal UI tints the sparkle of its AI buttons.
#[gpui_kit::test]
fn the_write_with_ai_button_has_a_purple_sparkle(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("never asked");
    let repo = repo();
    configure(true, &fake);
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    let skin = crate::gesture_common::window_skin(cx);
    let spark = crate::gesture_common::text_color_of(cx, window, "form-write-ai-spark");
    assert_eq!(spark, skin.ai, "the sparkle is in the AI colour");
    assert_ne!(skin.ai, skin.on_button);
}

#[gpui_kit::test]
fn the_issue_description_is_drafted_from_the_title_in_one_undo_step(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("Steps to reproduce:\n1. Open it.");
    let repo = repo();
    configure(true, &fake);
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    assert!(
        form(cx).read_with(cx, |f, _| f.has_write_ai()),
        "the button is there"
    );
    type_into(cx, window, 0, "Crash when opening the settings");
    type_into(cx, window, 1, "rough notes");
    key(cx, window, "alt-e");
    let p = panel(cx);
    assert!(p.read_with(cx, |p, _| p.is_open()), "Alt+E opens it");
    draft_with(cx, window, &p, "write it as a bug report");
    wait_until(cx, "the draft", |cx| {
        description(cx) == "Steps to reproduce:\n1. Open it."
    });
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    assert!(
        calls[0].1.contains("Crash when opening the settings"),
        "the helper is told the title as typed: {}",
        calls[0].1
    );
    assert!(
        calls[0].1.contains("rough notes"),
        "and the text to improve"
    );
    assert_eq!(host.saw("create_issue"), 0, "the AI only drafts");
    // The form is still open, with the title untouched; one undo step gives the notes back.
    assert!(dialog_open(cx, window));
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.values(cx).texts[0].clone()),
        "Crash when opening the settings"
    );
    key(cx, window, "ctrl-z");
    assert_eq!(description(cx), "rough notes");
    // Then the form's own submit creates it with the (undone) description.
    submit(cx, window);
    wait_until(cx, "the issue created", |_| host.saw("create_issue") == 1);
}

#[gpui_kit::test]
fn the_pull_request_description_is_drafted_from_the_branches_and_escape_keeps_the_form(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("Add the topic\n\nAdds the topic branch.");
    let repo = repo();
    configure(true, &fake);
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_pull_request");
    // From repo, branch, To repo, branch, then the title and the description.
    type_into(cx, window, 4, "Ship the topic");
    // The target is read from the form as it is now.
    type_into(cx, window, 3, "main");
    let f = form(cx);
    cx.update_window(window, |_, w, cx| {
        f.update(cx, |f, cx| f.toggle_write_ai(w, cx))
    })
    .unwrap();
    let p = panel(cx);
    assert!(p.read_with(cx, |p, _| p.is_open()), "the button opens it");
    draft_with(cx, window, &p, "summarize");
    wait_until(cx, "the draft", |cx| {
        if let Some(n) = p.read_with(cx, |p, _| p.note().map(str::to_string)) {
            let _ = n;
        }
        description_at(cx, 5) == "Adds the topic branch."
    });
    let user = fake.calls()[0].1.clone();
    assert!(
        user.contains("topic work") && user.contains("t.txt"),
        "the commits and the diff of the branch pair the form holds: {user}"
    );
    assert_eq!(host.saw("create_pr"), 0);
    // Escape closes the panel and keeps the form; the cross of the panel does the same.
    cx.update_window(window, |_, w, cx| p.update(cx, |p, cx| p.open(w, cx)))
        .unwrap();
    cx.run_until_parked();
    key(cx, window, "escape");
    assert!(!p.read_with(cx, |p, _| p.is_open()));
    assert!(dialog_open(cx, window), "the form is still open");
}
