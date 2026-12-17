//! The leftovers of the issue and pull request forms pass, with real gestures on the real main window over a
//! fake host: a branch not pushed yet opens the Create pull request form (empty source, its note), the Gerrit
//! "Push for review" list reached from the section's `+`, and the AI "Generate title and description" button.

use crate::gesture_common;
use crate::hosting_common;
#[cfg(feature = "ai")]
use crate::write_ai_common;

use gitpoulpi_config::{Integration, IntegrationKind};
use gpui_kit::{AnyWindowHandle, Modifiers, TestAppContext};
use hosting_common::*;

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = gesture_common::centre(cx, window, sel);
    gesture_common::click_at(cx, window, at, Modifiers::default());
}

fn notes(cx: &mut TestAppContext) -> Vec<String> {
    form(cx).read_with(cx, |f, _| f.notes())
}

fn form_open(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .is_some()
}

// -- a branch not pushed yet ---------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_branch_not_pushed_yet_opens_the_form_with_an_empty_source_and_its_note(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    repo.git(&["checkout", "-b", "local-only"]);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    wait_until(cx, "the new branch", |cx| {
        hosting(cx, &ws).read_with(cx, |h, _| {
            h.ui()
                .inputs()
                .is_some_and(|i| i.head_branch.as_deref() == Some("local-only"))
        })
    });
    run(cx, window, "palette.hosting_create_pull_request");
    // The form opens (the terminal UI never refuses the header's `+`): source empty, target the default.
    let v = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert_eq!(
        (v.text(0), v.text(1), v.text(2), v.text(3)),
        ("g/p", "", "g/p", "main")
    );
    assert!(
        notes(cx).iter().any(|n| n == "push local-only first"),
        "{:?}",
        notes(cx)
    );
    // Creating without a source is refused by the form's own check, with its reason.
    type_into(cx, window, 4, "A title");
    submit(cx, window);
    assert_eq!(
        form_error(cx).as_deref(),
        Some("choose the branch to merge from")
    );
    assert_eq!(host.saw("create_pr"), 0);
    // A source chosen ends the note and the request goes through.
    type_into(cx, window, 1, "topic");
    cx.run_until_parked();
    assert!(
        !notes(cx).iter().any(|n| n.contains("push")),
        "{:?}",
        notes(cx)
    );
    submit(cx, window);
    wait_until(cx, "the request created", |_| host.saw("create_pr") == 1);
}

// -- Gerrit: push for review -----------------------------------------------------------------------------------------

fn gerrit() -> Integration {
    Integration::new(
        "corp",
        IntegrationKind::Gerrit,
        "https://gerrit.example.com",
    )
}

#[gpui_kit::test]
fn on_a_gerrit_project_the_plus_of_the_pull_requests_section_lists_the_target_branches_and_pushes(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    // Only the PULL REQUESTS list is linked (Gerrit has no issues).
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let state = gitpoulpi_session::RepoState {
        pulls_source: Some(gitpoulpi_session::IssuesSource {
            integration: "corp".into(),
            project: "g/p".into(),
            filter: None,
        }),
        ..Default::default()
    };
    state.save(&path).unwrap();
    let (window, ws) = open_with(cx, &repo, &host, false, vec![gerrit()]);
    wait_until(cx, "the Gerrit project is linked", |cx| {
        hosting(cx, &ws).read_with(cx, |h, _| h.ui().gerrit_pulls())
    });
    // The section's `+` creates a change by pushing, not by a form: the target branches are listed.
    click(cx, window, "hosting-plus-0");
    assert!(!form_open(cx), "no pull request form on Gerrit");
    assert_eq!(chooser_labels(cx), vec!["main".to_string()]);
    choose(cx, window, "main");
    wait_until(cx, "the review ref on the remote", |_| {
        hosting_common::refs::remote_has(&repo, "refs/for/main")
    });
    let said = notice(cx, &ws);
    assert!(said.contains("refs/for/main"), "{said}");
    // The palette's own row is the same list.
    run(cx, window, "palette.hosting_push_for_review");
    assert_eq!(chooser_labels(cx), vec!["main".to_string()]);
}

// -- Generate title and description ------------------------------------------------------------------------------------

#[cfg(feature = "ai")]
mod generate {
    use super::*;

    use super::write_ai_common::{serial, Fake};

    const LABEL: &str = "\u{2726} Generate title and description";

    fn ai(enabled: bool, fake: &std::sync::Arc<Fake>) {
        gitpoulpi_desktop::ai::set_test_client(None);
        let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
        let text = format!(
            "[ai]\nenabled = {enabled}\n[ai.sent_preview]\npull_request_description = false\n\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '/bin/true'\nargs = []\n"
        );
        std::fs::write(std::path::Path::new(&dir).join("config.toml"), text).unwrap();
        gitpoulpi_desktop::ai::set_test_client(Some(
            fake.clone() as std::sync::Arc<dyn gitpoulpi_ai::AiClient>
        ));
    }

    fn extra(cx: &mut TestAppContext) -> Option<String> {
        form(cx).read_with(cx, |f, _| f.extra_label())
    }

    #[gpui_kit::test]
    fn with_ai_off_the_form_has_no_generate_button(cx: &mut TestAppContext) {
        let _g = serial();
        let fake = Fake::new("never asked");
        let repo = repo();
        ai(false, &fake);
        let host = Host::new();
        let (window, _ws) = open(cx, &repo, &host, true);
        run(cx, window, "palette.hosting_create_pull_request");
        assert_eq!(extra(cx), None);
        assert!(fake.calls().is_empty());
        gitpoulpi_desktop::ai::set_test_client(None);
    }

    /// The terminal UI draws the button at the right end of the Title row (`pull_request/render.rs`), not
    /// beside Cancel.
    #[gpui_kit::test]
    fn the_generate_button_stands_at_the_right_end_of_the_title_row(cx: &mut TestAppContext) {
        let _g = serial();
        let fake = Fake::new("never asked");
        let repo = repo();
        ai(true, &fake);
        let host = Host::new();
        let (window, _ws) = open(cx, &repo, &host, true);
        run(cx, window, "palette.hosting_create_pull_request");
        gesture_common::settle(cx, window);
        let b = |cx: &mut TestAppContext, sel: &str| gesture_common::bounds(cx, window, sel);
        let (button, label, title) = (
            b(cx, "form-extra"),
            b(cx, "form-label-4"),
            b(cx, "form-field-4"),
        );
        let cancel = b(cx, "form-cancel");
        assert!(
            button.bottom() <= title.top() + gpui_kit::px(1.0) && button.bottom() > label.top(),
            "on the label row: {button:?} {label:?} {title:?}"
        );
        assert!(
            (button.right() - title.right()).abs() < gpui_kit::px(4.0),
            "at its right end: {button:?} {title:?}"
        );
        assert!(button.bottom() < cancel.top(), "not beside Cancel");
        gitpoulpi_desktop::ai::set_test_client(None);
    }

    #[gpui_kit::test]
    fn the_generate_button_checks_the_branches_then_fills_title_and_description(
        cx: &mut TestAppContext,
    ) {
        let _g = serial();
        let fake = Fake::new(
            "Fix the empty config\n\nThe loader crashed on an empty file.\nNow it falls back.",
        );
        let repo = repo();
        ai(true, &fake);
        let host = Host::new();
        let (window, _ws) = open(cx, &repo, &host, true);
        run(cx, window, "palette.hosting_create_pull_request");
        assert_eq!(extra(cx).as_deref(), Some(LABEL));
        // Both branches are needed first: the form says which one is missing and asks nothing.
        type_into(cx, window, 1, "");
        click(cx, window, "form-extra");
        assert_eq!(
            form_error(cx).as_deref(),
            Some("choose the branch to merge from")
        );
        assert!(fake.calls().is_empty());
        // With the pair chosen the button asks, and the answer fills the Title and the Description.
        type_into(cx, window, 1, "topic");
        type_into(cx, window, 3, "main");
        click(cx, window, "form-extra");
        wait_until(cx, "the title", |cx| {
            form(cx).read_with(cx, |f, cx| f.values(cx).texts[4] == "Fix the empty config")
        });
        let v = form(cx).read_with(cx, |f, cx| f.values(cx));
        assert_eq!(
            v.text(5),
            "The loader crashed on an empty file.\nNow it falls back."
        );
        assert_eq!(form_error(cx), None);
        assert_eq!(extra(cx).as_deref(), Some(LABEL), "the button is back");
        let calls = fake.calls();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].1.contains("topic work"), "{}", calls[0].1);
        assert_eq!(host.saw("create_pr"), 0, "nothing is created by generating");
        gitpoulpi_desktop::ai::set_test_client(None);
    }

    #[gpui_kit::test]
    fn a_failed_generation_is_said_in_the_form_and_keeps_the_fields(cx: &mut TestAppContext) {
        let _g = serial();
        let fake = Fake::new("");
        let repo = repo();
        ai(true, &fake);
        let host = Host::new();
        let (window, _ws) = open(cx, &repo, &host, true);
        run(cx, window, "palette.hosting_create_pull_request");
        type_into(cx, window, 4, "My own title");
        click(cx, window, "form-extra");
        wait_until(cx, "the failure", |cx| form_error(cx).is_some());
        assert!(form_error(cx).unwrap().starts_with("AI: "));
        let v = form(cx).read_with(cx, |f, cx| f.values(cx));
        assert_eq!(v.text(4), "My own title");
        assert_eq!(extra(cx).as_deref(), Some(LABEL));
        gitpoulpi_desktop::ai::set_test_client(None);
    }
}
