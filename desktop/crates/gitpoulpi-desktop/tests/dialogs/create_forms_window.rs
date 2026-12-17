//! The New issue and Create pull request forms against the terminal UI's: the provider's dropdown (Type,
//! List, Status), the provider tabs, the repository and branch lists, the pickers of assignees, reviewers,
//! labels and the milestone, and what reaches the host. Real gestures: typing into the focused field, clicks
//! at the drawn chips, rows and buttons, on the real main window over a fake host.

use crate::gesture_common;
use crate::hosting_common;

use gitpoulpi_config::{Integration, IntegrationKind};
use gitpoulpi_hosting::Choice;
use gpui_kit::{AnyWindowHandle, AppContext as _, Modifiers, TestAppContext};
use hosting_common::*;

fn head_oid(repo: &gitpoulpi_testkit::FixtureRepo) -> gitpoulpi_core::domain::Oid {
    gitpoulpi_core::domain::Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap()
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = gesture_common::centre(cx, window, sel);
    gesture_common::click_at(cx, window, at, Modifiers::default());
}

fn chips(cx: &mut TestAppContext) -> Vec<String> {
    form(cx).read_with(cx, |f, _| f.chip_labels())
}

/// Opens the picker behind chip `chip`, ticks the rows `rows` with clicks and applies.
fn pick(cx: &mut TestAppContext, window: AnyWindowHandle, chip: usize, rows: &[usize]) {
    click(cx, window, &format!("form-chip-{chip}"));
    let picker = cx
        .update(|cx| gitpoulpi_desktop::meta::view::current(cx))
        .expect("the picker opened over the form");
    wait_until(cx, "the candidates", |cx| {
        picker.read_with(cx, |p, _| !p.labels().is_empty())
    });
    for row in rows {
        click(cx, window, &format!("meta-row-{row}"));
    }
    click(cx, window, "meta-apply");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some(),
        "the form is still there after the picker"
    );
}

fn github() -> Integration {
    Integration::new("hub", IntegrationKind::Github, "https://github.com")
}

fn jira() -> Integration {
    Integration::new(
        "corp",
        IntegrationKind::JiraCloud,
        "https://x.atlassian.net",
    )
}

/// Points only the ISSUES list at `g/p` (a provider with no pull requests).
fn link_issues(repo: &gitpoulpi_testkit::FixtureRepo) {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let state = gitpoulpi_session::RepoState {
        issues_source: Some(gitpoulpi_session::IssuesSource {
            integration: "corp".into(),
            project: "g/p".into(),
            filter: None,
        }),
        ..Default::default()
    };
    state.save(&path).unwrap();
}

// -- New issue ---------------------------------------------------------------------------------------------------

/// A host that refuses the new issue: the status line says a hosting request failed and the Activity Log has
/// its error entry with the host's words, as the terminal UI's `report_problem_as("Hosting request: create
/// issue")`.
#[gpui_kit::test]
fn a_refused_new_issue_is_an_activity_log_error(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = Host::new();
    host.refuse_writes = true;
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    type_into(cx, window, 0, "A new problem");
    submit(cx, window);
    wait_until(cx, "the refusal", |_| host.saw("create_issue") == 1);
    wait_until(cx, "the Activity entry", |cx| {
        failed_with(cx, &ws, "the host said no")
    });
}

#[gpui_kit::test]
fn the_new_issue_form_of_gitlab_picks_assignees_labels_and_milestone_from_the_project(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.spec().title.clone()),
        "New issue"
    );
    // GitLab has pickers instead of a typed labels line, and no dropdown.
    // The terminal UI's chips: the name, then what is chosen.
    assert_eq!(
        chips(cx),
        ["Assignees: none", "Labels: none", "Milestone: none"]
    );
    assert_eq!(form(cx).read_with(cx, |f, _| f.spec().fields.len()), 2);
    type_into(cx, window, 0, "");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "an empty title is refused");
    assert_eq!(host.saw("create_issue"), 0);
    type_into(cx, window, 0, "A new problem");
    type_into(cx, window, 1, "It does not work");
    pick(cx, window, 1, &[0, 1]); // bug, docs
    pick(cx, window, 2, &[1]); // row 0 is "no milestone": v1
    pick(cx, window, 0, &[0]); // kai
    assert_eq!(
        chips(cx),
        ["Assignees: kai", "Labels: bug +1", "Milestone: v1"],
        "what the pickers chose is shown in their chips"
    );
    // Reopening a picker starts on what was chosen: untick docs.
    pick(cx, window, 1, &[1]);
    submit(cx, window);
    wait_until(cx, "the issue created", |_| host.saw("create_issue") == 1);
    let calls = host.calls();
    assert_eq!(
        calls
            .iter()
            .find(|c| c.starts_with("create_issue"))
            .unwrap(),
        "create_issue g/p \"A new problem\" \"It does not work\" [\"bug\"]"
    );
    assert_eq!(
        calls.iter().find(|c| c.starts_with("issue_extra")).unwrap(),
        "issue_extra assignees=[\"kai\"] milestone=Some(1) type=None list=None"
    );
    wait_until(cx, "the status line", |cx| notice(cx, &ws).contains("#12"));
}

#[gpui_kit::test]
fn the_new_issue_form_of_jira_has_a_type_dropdown_from_the_host_and_a_labels_line(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    link_issues(&repo);
    let mut host = Host::new();
    host.options.types = vec![
        Choice {
            id: "10001".into(),
            label: "Bug".into(),
        },
        Choice {
            id: "10002".into(),
            label: "Task".into(),
        },
    ];
    host.options.default_type = Some("10002".into());
    let (window, _ws) = open_with(cx, &repo, &host, false, vec![jira()]);
    run(cx, window, "palette.hosting_create_issue");
    wait_until(cx, "the host asked for the types", |_| {
        host.saw("issue_options g/p") == 1
    });
    // Title, Type, Description, Labels; no pickers (Jira has none).
    assert!(chips(cx).is_empty());
    assert_eq!(form(cx).read_with(cx, |f, _| f.spec().fields.len()), 4);
    wait_until(cx, "the default type", |cx| {
        form(cx).read_with(cx, |f, cx| f.values(cx).texts[1] == "10002")
    });
    // The terminal UI draws only the Type dropdown's label left of it; Title and Labels keep theirs above.
    crate::gesture_common::assert_label_beside(cx, window, 1, true);
    crate::gesture_common::assert_label_beside(cx, window, 0, false);
    crate::gesture_common::assert_label_beside(cx, window, 3, false);
    // Typing in the dropdown filters it and a row picks: the host's id is what is sent.
    let f = form(cx);
    cx.update_window(window, |_, w, cx| {
        f.update(cx, |f, cx| f.focus_field(1, w, cx))
    })
    .unwrap();
    key(cx, window, "ctrl-a");
    cx.simulate_input(window, "Bu");
    cx.run_until_parked();
    assert_eq!(form(cx).read_with(cx, |f, cx| f.combo_rows(1, cx)), ["Bug"]);
    press_key(cx, window, "down");
    press_key(cx, window, "enter");
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.values(cx).texts[1].clone()),
        "10001"
    );
    type_into(cx, window, 0, "Crash");
    type_into(cx, window, 3, "ui, crash");
    submit(cx, window);
    wait_until(cx, "the issue created", |_| host.saw("create_issue") == 1);
    let calls = host.calls();
    assert_eq!(
        calls
            .iter()
            .find(|c| c.starts_with("create_issue"))
            .unwrap(),
        "create_issue g/p \"Crash\" \"\" [\"ui\", \"crash\"]"
    );
    assert_eq!(
        calls.iter().find(|c| c.starts_with("issue_extra")).unwrap(),
        "issue_extra assignees=[] milestone=None type=Some(\"10001\") list=None"
    );
}

fn press_key(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    key(cx, window, keys);
}

// -- Create pull request -----------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_pull_request_form_has_the_repository_and_branch_lists_and_checks_them_in_order(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    // The Log has the branch tip loaded, so the form can name it.
    let tip = head_oid(&repo);
    wait_until(cx, "the tip in the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).subject_of(tip).is_some())
    });
    run(cx, window, "palette.hosting_create_pull_request");
    // One provider: no tabs. From repo, branch, To repo, branch, Title, Description, Draft.
    let f = form(cx);
    assert_eq!(f.read_with(cx, |f, _| f.spec().fields.len()), 7);
    let v = f.read_with(cx, |f, cx| f.values(cx));
    assert_eq!(
        (v.text(0), v.text(1), v.text(2), v.text(3)),
        ("g/p", "topic", "g/p", "main")
    );
    // Title: the branch tip's subject, as the terminal UI prefills it.
    assert_eq!(v.text(4), "topic work");
    // The repositories the host lists arrive in the lists, the branches are the remote's.
    wait_until(cx, "the repositories", |_| host.saw("projects") >= 1);
    cx.update_window(window, |_, w, cx| {
        f.update(cx, |f, cx| f.focus_field(2, w, cx))
    })
    .unwrap();
    key(cx, window, "ctrl-a");
    cx.simulate_input(window, "g/");
    cx.run_until_parked();
    wait_until(cx, "the repository rows", |cx| {
        form(cx).read_with(cx, |f, cx| f.combo_rows(2, cx)).len() == 2
    });
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.combo_rows(2, cx)),
        ["g/p", "g/q"]
    );
    type_into(cx, window, 2, "g/p");
    // The checks run in the terminal UI's order, each with its reason.
    type_into(cx, window, 4, "");
    submit(cx, window);
    assert_eq!(form_error(cx).as_deref(), Some("choose a title"));
    type_into(cx, window, 4, "Ship the topic");
    type_into(cx, window, 3, "topic");
    submit(cx, window);
    assert_eq!(
        form_error(cx).as_deref(),
        Some("the branches are the same: nothing to merge")
    );
    type_into(cx, window, 1, "");
    submit(cx, window);
    assert_eq!(
        form_error(cx).as_deref(),
        Some("choose the branch to merge from")
    );
    type_into(cx, window, 2, "");
    submit(cx, window);
    assert_eq!(
        form_error(cx).as_deref(),
        Some("choose the repository to merge into")
    );
    assert_eq!(host.saw("create_pr"), 0);
}

/// The terminal UI's Create pull request layout (`pull_request/render.rs`): the provider tab row on top
/// (one tab for one provider) with "Create on" at its right end, From and To side by side with an arrow
/// between the repositories, each branch under its repository, a tall description, the pickers right before
/// the draft box.
#[gpui_kit::test]
fn the_pull_request_form_is_laid_out_as_the_terminal_uis(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_pull_request");
    gesture_common::settle(cx, window);
    let b = |cx: &mut TestAppContext, sel: &str| gesture_common::bounds(cx, window, sel);
    // The tab row, and the provider's own form at its right end.
    let tab = b(cx, "form-tab-row-0");
    let web = b(cx, "form-tool-web");
    assert!(
        (tab.center().y - web.center().y).abs() < gpui_kit::px(8.0),
        "{tab:?} {web:?}"
    );
    // From (0) left of To (2) on one row, the arrow between; each branch (1, 3) under its repository.
    let (from, to) = (b(cx, "form-field-0"), b(cx, "form-field-2"));
    assert!(
        from.right() < to.left() && (from.top() - to.top()).abs() < gpui_kit::px(2.0),
        "{from:?} {to:?}"
    );
    let arrow = b(cx, "form-pair-arrow-2");
    assert!(arrow.left() >= from.right() && arrow.right() <= to.left());
    let (from_b, to_b) = (b(cx, "form-field-1"), b(cx, "form-field-3"));
    assert!(
        from_b.top() > from.bottom() && (from_b.left() - from.left()).abs() < gpui_kit::px(2.0)
    );
    assert!(to_b.top() > to.bottom() && (to_b.left() - to.left()).abs() < gpui_kit::px(2.0));
    // The title under the branches; the description eight rows tall.
    let title = b(cx, "form-field-4");
    assert!(title.top() > from_b.bottom());
    let body = b(cx, "form-field-5");
    assert!(body.size.height > gpui_kit::px(130.0), "{body:?}");
    // The pickers right before the draft box.
    let chip = b(cx, "form-chip-0");
    let draft = b(cx, "form-check-6");
    assert!(
        chip.top() > body.bottom() && chip.bottom() <= draft.top(),
        "{chip:?} {draft:?}"
    );
}

/// The terminal UI's buttons are filled cells (`dialog_kit::button`): the pickers, Cancel, the provider's
/// form and the description's views (the current one on the accent), Create on the accent or dim.
/// The form is the terminal's 86 columns wide, so the four pickers stand on one row and the buttons share
/// the footer keys' row.
#[gpui_kit::test]
fn the_pull_request_forms_buttons_are_filled_cells_on_one_row(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_pull_request");
    gesture_common::settle(cx, window);
    // Past the dialog's fade-in, so its own fills are painted.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    let skin = gesture_common::window_skin(cx);
    let filled = |cx: &mut TestAppContext, sel: &str, color: gpui_kit::Hsla| {
        use gesture_common::{bounds, fills, within};
        let b = bounds(cx, window, sel);
        let near = |a: gpui_kit::Hsla| {
            (a.h - color.h).abs() < 0.01
                && (a.s - color.s).abs() < 0.01
                && (a.l - color.l).abs() < 0.01
        };
        fills(cx, window).iter().any(|p| {
            near(p.color) && within(&p.bounds, &b) && p.bounds.size.width > b.size.width * 0.8
        })
    };
    for sel in [
        "form-chip-0",
        "form-chip-3",
        "form-cancel",
        "form-tool-web",
        "form-md-preview",
    ] {
        assert!(filled(cx, sel, skin.button), "{sel} is a filled cell");
    }
    assert!(
        filled(cx, "form-md-write", skin.accent),
        "the current view is lit"
    );
    assert!(
        filled(cx, "form-submit", skin.tb_disabled_bg) || filled(cx, "form-submit", skin.accent),
        "Create is a filled cell: on the accent, or dim while it cannot be sent"
    );
    let b = |cx: &mut TestAppContext, sel: &str| gesture_common::bounds(cx, window, sel);
    let (first, last) = (b(cx, "form-chip-0"), b(cx, "form-chip-3"));
    assert!(
        (first.top() - last.top()).abs() < gpui_kit::px(1.0),
        "{first:?} {last:?}"
    );
    let (cancel, submit) = (b(cx, "form-cancel"), b(cx, "form-submit"));
    assert!(
        (cancel.top() - submit.top()).abs() < gpui_kit::px(1.0),
        "{cancel:?} {submit:?}"
    );
}

#[gpui_kit::test]
fn a_pull_request_from_another_repository_carries_the_draft_box_and_the_pickers(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_pull_request");
    assert_eq!(
        chips(cx),
        [
            "Assignees: none",
            "Reviewers: none",
            "Labels: none",
            "Milestone: none"
        ]
    );
    type_into(cx, window, 4, "Ship the topic");
    type_into(cx, window, 0, "g/q"); // a fork: the source lives elsewhere
    type_into(cx, window, 3, "main");
    pick(cx, window, 1, &[1]); // lee
    pick(cx, window, 2, &[0]); // bug
    form(cx).update(cx, |f, cx| f.set_check(6, true, cx));
    submit(cx, window);
    wait_until(cx, "the request created", |_| host.saw("create_pr") == 1);
    let calls = host.calls();
    assert_eq!(
        calls.iter().find(|c| c.starts_with("create_pr")).unwrap(),
        "create_pr g/p topic->main \"Ship the topic\" draft=true"
    );
    assert_eq!(
        calls.iter().find(|c| c.starts_with("pr_extra")).unwrap(),
        "pr_extra from=Some(\"g/q\") assignees=[] reviewers=[\"lee\"] labels=[\"bug\"] milestone=None"
    );
    wait_until(cx, "the status line", |cx| notice(cx, &ws).contains("#7"));
}

#[gpui_kit::test]
fn with_two_providers_the_form_has_tabs_and_switching_one_forgets_the_other_ones_choices(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open_with(cx, &repo, &host, true, vec![profile(), github()]);
    run(cx, window, "palette.hosting_create_pull_request");
    let f = form(cx);
    // The provider tabs come first (the terminal UI's row), on the tab of the repository's own provider.
    assert_eq!(f.read_with(cx, |f, _| f.spec().fields.len()), 8);
    assert_eq!(f.read_with(cx, |f, cx| f.values(cx).choice(0)), 0);
    pick(cx, window, 0, &[0]);
    assert!(chips(cx).join(" ").contains("kai"));
    // The other tab: its own repositories (none chosen yet) and no pickers' memory.
    click(cx, window, "form-tab-row-1");
    wait_until(cx, "the other tab", |cx| {
        form(cx).read_with(cx, |f, cx| f.values(cx).choice(0) == 1)
    });
    let v = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert_eq!(
        (v.text(1), v.text(3)),
        ("", ""),
        "no repository on another tab"
    );
    assert!(
        !chips(cx).join(" ").contains("kai"),
        "the choices of the other provider are forgotten"
    );
    // Back to the first: the repository of the remote returns.
    click(cx, window, "form-tab-row-0");
    wait_until(cx, "the first tab", |cx| {
        form(cx).read_with(cx, |f, cx| f.values(cx).texts[1] == "g/p")
    });
    // Nothing of the first visit's picker travels to the request.
    type_into(cx, window, 3, "g/p");
    type_into(cx, window, 2, "topic");
    type_into(cx, window, 4, "main");
    type_into(cx, window, 5, "A title");
    submit(cx, window);
    wait_until(cx, "the request created", |_| host.saw("create_pr") == 1);
    assert!(host
        .calls()
        .iter()
        .any(|c| c.starts_with("pr_extra") && c.contains("assignees=[]")));
}

/// The terminal UI's `build_seed` chooses the tab: the provider the remote belongs to, else the first tab. The
/// linked profile does not: here the remote (a local bare repository) matches no provider, so the section's
/// `+` opens the form on the first tab (GitHub) although the lists are linked to the GitLab profile.
#[gpui_kit::test]
fn the_form_opens_on_the_remotes_provider_else_the_first_tab_not_the_linked_one(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open_with(cx, &repo, &host, true, vec![github(), profile()]);
    click(cx, window, "hosting-plus-0");
    wait_until(cx, "the form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    let v = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert_eq!(v.choice(0), 0, "the first tab, as the terminal UI");
    assert_eq!(
        (v.text(1), v.text(3)),
        ("", ""),
        "no repository of the linked profile on another provider's tab"
    );
}

// -- The words the terminal's forms have around the fields -------------------------------------------------------

/// "Create on <provider>" sits at the right end of the form's top row (the terminal's tab row) and its tip
/// takes the message line while the pointer is on it. Real hover, real click.
#[gpui_kit::test]
fn the_create_on_button_is_at_the_right_of_the_top_row_and_its_tip_takes_the_message_line(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg;
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    let provider = gitpoulpi_link::hosting_rows::provider_name(profile().kind);
    run(cx, window, "palette.hosting_create_issue");
    gesture_common::settle(cx, window);
    let web = gesture_common::bounds(cx, window, "form-tool-web");
    let title = gesture_common::bounds(cx, window, "form-submit");
    // The top row, not the footer: above the fields, at the dialog's right end.
    assert!(web.bottom() < title.top(), "{web:?} over {title:?}");
    assert!(
        (web.right().as_f32() - title.right().as_f32()).abs() < 40.0,
        "right end: {web:?} / {title:?}"
    );
    // No tip on the message line until the pointer is on the button.
    assert_ne!(
        form(cx).read_with(cx, |f, cx| f.message_line(cx).map(|l| l.0)),
        Some(msg::issue_form::tip_web(provider))
    );
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(
        gesture_common::centre(cx, window, "form-tool-web"),
        None,
        Modifiers::default(),
    );
    gesture_common::settle(cx, window);
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.message_line(cx).map(|l| l.0)),
        Some(msg::issue_form::tip_web(provider))
    );
    assert!(gesture_common::drawn(cx, window, "form-preview"));
    // The pointer leaves: the line is the form's again.
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(
        gpui_kit::point(gpui_kit::px(5.0), gpui_kit::px(5.0)),
        None,
        Modifiers::default(),
    );
    gesture_common::settle(cx, window);
    assert_ne!(
        form(cx).read_with(cx, |f, cx| f.message_line(cx).map(|l| l.0)),
        Some(msg::issue_form::tip_web(provider))
    );
}

/// The form's keys, as the terminal UI's (`dialog.*`): `Alt+W` opens the provider's own web form, `Ctrl+S`
/// sends the form from its title field.
#[gpui_kit::test]
fn alt_w_opens_the_web_form_and_ctrl_s_sends_the_issue(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    key(cx, window, "alt-w");
    let url = cx.opened_url().expect("Alt+W opened the provider's form");
    assert!(url.contains("issues/new"), "{url}");
    // The form stays, as the terminal UI's.
    assert!(cx
        .update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .is_some());
    type_into(cx, window, 0, "Sent by key");
    key(cx, window, "ctrl-s");
    wait_until(cx, "the issue created", |_| host.saw("create_issue") == 1);
}

#[gpui_kit::test]
fn both_forms_have_the_create_on_provider_button_its_tip_and_the_footer_keys(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg;
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    let tip = head_oid(&repo);
    wait_until(cx, "the tip in the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).subject_of(tip).is_some())
    });
    // The provider of the fixture is a self-managed GitLab.
    let provider = gitpoulpi_link::hosting_rows::provider_name(profile().kind);
    // New issue: "Create on <provider>", and `Tab next . create . web . preview` as the footer.
    run(cx, window, "palette.hosting_create_issue");
    assert!(gesture_common::drawn(cx, window, "form-tool-web"));
    let hints = form(cx).read_with(cx, |f, _| f.hint_line());
    for word in [
        msg::issue_form::KEY_TAB.get(),
        msg::issue_form::HINT_NEXT.get(),
        msg::issue_form::HINT_CREATE.get(),
        msg::issue_form::HINT_WEB.get(),
        msg::md_editor::HINT_PREVIEW.get(),
    ] {
        assert!(hints.contains(word), "{word} in {hints}");
    }
    assert_eq!(
        form(cx).read_with(cx, |f, _| f
            .tool_label(gitpoulpi_desktop::form_dialog::Tool::Web)),
        Some(msg::issue_form::create_on_host(provider))
    );
    assert_eq!(
        form(cx).read_with(cx, |f, _| f
            .tool_tip(gitpoulpi_desktop::form_dialog::Tool::Web)),
        Some(msg::issue_form::tip_web(provider))
    );
    key(cx, window, "escape");
    // Create pull request: the same, with the request's own tip, and the status line says the form opens.
    run(cx, window, "palette.hosting_create_pull_request");
    assert!(
        notice(cx, &ws).contains(msg::pull_request::OPENING_FORM.get()),
        "{}",
        notice(cx, &ws)
    );
    assert_eq!(
        form(cx).read_with(cx, |f, _| f
            .tool_label(gitpoulpi_desktop::form_dialog::Tool::Web)),
        Some(msg::issue_form::create_on_host(provider))
    );
    assert_eq!(
        form(cx).read_with(cx, |f, _| f
            .tool_tip(gitpoulpi_desktop::form_dialog::Tool::Web)),
        Some(msg::pull_request::tip_web(provider))
    );
    assert!(form(cx)
        .read_with(cx, |f, _| f.hint_line())
        .contains(msg::pull_request::HINT_CREATE.get()));
}

/// On `main`, the branch the request would go into: the form says at once that the branches are the same
/// and greys Create, a click on it creates nothing and keeps the form, and the Title is the subject of the
/// Log's first commit (here the other branch's), as the terminal UI's form.
///
/// Falsified: without `set_live_check` in `open_pull_form` the reason is not shown at open; with the title
/// back to the checked-out branch's tip it reads "add a".
#[gpui_kit::test]
fn the_same_branches_are_said_at_once_and_create_stays_grey(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg;
    let repo = repo();
    repo.git(&["checkout", "-q", "main"]);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).top_subject().is_some())
    });
    run(cx, window, "palette.hosting_create_pull_request");
    let v = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert_eq!((v.text(1), v.text(3)), ("main", "main"));
    assert_eq!(v.text(4), "topic work", "the Log's first commit");
    assert_eq!(
        form_error(cx).as_deref(),
        Some(msg::pull_request::SAME_BRANCHES.get()),
        "said at open"
    );
    assert!(!form(cx).read_with(cx, |f, _| f.can_submit()));
    click(cx, window, "form-submit");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some(),
        "the form stays"
    );
    assert_eq!(host.saw("create_pr"), 0);
    // Another target: the reason goes and Create can be pressed.
    type_into(cx, window, 3, "topic");
    assert_eq!(form_error(cx), None);
    assert!(form(cx).read_with(cx, |f, _| f.can_submit()));
}

/// The New issue form's description is the terminal's Markdown editor: Write, Preview and Split on a bar
/// over the text, Preview shows the rendered text, Split says it needs a wider window, Alt+P goes back to
/// Write, and the form has no "Enter: new line" key line. Create is greyed until a title is typed.
/// Real gestures: clicks at the drawn mode buttons, the Alt+P key.
///
/// Falsified: without `set_markdown` in `open_issue_form` the bar is not drawn; with `set_md_mode` not
/// refusing Split the view turns to Split.
#[gpui_kit::test]
fn the_new_issue_description_has_write_preview_and_split(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::form_dialog::md::MdMode;
    use gitpoulpi_i18n::msg;
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    assert!(gesture_common::drawn(cx, window, "form-md-bar"));
    assert!(!gesture_common::drawn(cx, window, "form-keys-hint"));
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.md_mode()),
        Some(MdMode::Write)
    );
    assert!(
        !form(cx).read_with(cx, |f, _| f.can_submit()),
        "Create is greyed with no title"
    );
    type_into(cx, window, 0, "Moons overlay flickers");
    assert!(form(cx).read_with(cx, |f, _| f.can_submit()));
    type_into(cx, window, 1, "Seen with **two** moons.");
    click(cx, window, "form-md-preview");
    cx.run_until_parked();
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.md_mode()),
        Some(MdMode::Preview)
    );
    assert!(gesture_common::drawn(cx, window, "form-md-rendered"));
    click(cx, window, "form-md-split");
    cx.run_until_parked();
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.md_mode()),
        Some(MdMode::Preview),
        "the form is too narrow for Split"
    );
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.md_note().map(str::to_string)),
        Some(msg::md_editor::SPLIT_NEEDS_WIDTH.get().to_string())
    );
    assert!(gesture_common::drawn(cx, window, "form-md-note"));
    key(cx, window, "alt-p");
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.md_mode()),
        Some(MdMode::Write)
    );
    assert!(!gesture_common::drawn(cx, window, "form-md-rendered"));
}

/// Esc on a New issue form holding typed text asks "Discard changes?" as the terminal's `DiscardGuard`:
/// Keep editing highlighted (the safe default), Discard lit on the accent and not in the danger colour; a
/// click on Discard closes the form.
///
/// Falsified: with Discard back to `Choice::destructive` it is not lit.
#[gpui_kit::test]
fn discard_changes_has_keep_editing_highlighted_and_discard_lit(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    type_into(cx, window, 0, "Moons overlay flickers");
    key(cx, window, "escape");
    let ask = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("Discard changes? is open");
    let (highlighted, lit, red) = ask.read_with(cx, |d, _| {
        (
            d.highlighted(),
            d.spec()
                .choices
                .iter()
                .map(|c| c.primary)
                .collect::<Vec<_>>(),
            d.spec()
                .choices
                .iter()
                .map(|c| c.destructive)
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(highlighted, Some(0), "Keep editing is highlighted");
    assert_eq!(lit, [false, true], "Discard is lit");
    assert_eq!(red, [false, false], "nothing in the danger colour");
    click(cx, window, "choice-1");
    cx.run_until_parked();
    assert!(
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_none(),
        "Discard closed the form"
    );
}

/// The first Esc from the focused Title, after typing into it with the keyboard, asks "Discard changes?"
/// as the terminal UI's form does: the field does not keep that Esc for itself.
/// Real gestures: the form opened from the palette with the keyboard on its Title, keystrokes typed in,
/// one Esc.
#[gpui_kit::test]
fn the_first_esc_from_a_typed_in_title_asks(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    gesture_common::settle(cx, window);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("Moons");
    v.run_until_parked();
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string()),
        "Moons",
        "typed into the focused Title"
    );
    key(cx, window, "escape");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
            .is_some(),
        "the first Esc asks Discard changes?"
    );
    assert!(cx
        .update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .is_some());
}

/// The Create pull request form opens as the terminal UI's: every list closed, the keyboard on the Title,
/// also once the host's repositories have arrived in the From and To lists. Real gestures: the palette,
/// then keystrokes typed.
#[gpui_kit::test]
fn the_pull_request_form_opens_with_its_lists_closed_and_the_keyboard_on_the_title(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_pull_request");
    wait_until(cx, "the repositories", |_| host.saw("projects") >= 1);
    gesture_common::settle(cx, window);
    gesture_common::settle(cx, window);
    let f = form(cx);
    for ix in 0..4 {
        assert!(
            f.read_with(cx, |f, cx| f.combo_rows(ix, cx)).is_empty(),
            "list {ix} is closed"
        );
    }
    let before = f.read_with(cx, |f, cx| f.values(cx).text(4).to_string());
    cx.simulate_input(window, "!");
    cx.run_until_parked();
    let after = f.read_with(cx, |f, cx| f.values(cx).text(4).to_string());
    assert_ne!(before, after, "the keys go to the Title");
}
