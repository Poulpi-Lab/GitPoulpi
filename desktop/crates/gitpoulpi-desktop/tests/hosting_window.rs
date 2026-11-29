//! Headless tests of the PULL REQUESTS and ISSUES sections of the Refs sidebar on the real main window,
//! against a fake host (no socket, no real config, no token): the rows, groups, counts, search, filters,
//! refresh, the provider and repository choosers, the row menus, checking a request out, the create
//! forms, the palette and the keyboard.

mod hosting_common;

use gitpoulpi_link::hosting_rows::{HostingList, HostingRow, PrGroup};
use gpui_kit::{AppContext as _, TestAppContext};
use hosting_common::*;

fn titles(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Vec<String> {
    hosting(cx, ws).read_with(cx, |h, _| h.section_titles())
}

// -- the rows --------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_sections_list_the_requests_and_issues_with_their_counts(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (_window, ws) = open(cx, &repo, &host, true);
    let titles = titles(cx, &ws);
    assert!(titles[0].contains("(2)"), "{titles:?}");
    assert!(titles[1].contains("(2)"), "{titles:?}");
    // The "All" group starts folded, as in the terminal UI: the requests are under it.
    let h = hosting(cx, &ws);
    let rows = h.read_with(cx, |h, _| h.rows(HostingList::Pulls));
    assert!(rows.contains(&HostingRow::Group(PrGroup::All)));
    assert!(rows.contains(&HostingRow::Search) && rows.contains(&HostingRow::Filter));
    assert!(item_labels(cx, &ws, HostingList::Pulls).is_empty());
    // The issues are listed at once, with the host's own references.
    let issues = item_labels(cx, &ws, HostingList::Issues);
    assert_eq!(issues, vec!["#10 Fix the thing 10", "#11 Fix the thing 11"]);
    // Unfolding the group lists the requests.
    h.update(cx, |h, cx| {
        h.select(HostingList::Pulls, HostingRow::Group(PrGroup::All), cx);
    });
    let window = cx.windows()[0];
    cx.update_window(window, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    cx.run_until_parked();
    let pulls = item_labels(cx, &ws, HostingList::Pulls);
    assert_eq!(pulls, vec!["!1 Add the topic", "!2 Change number 2"]);
    // What the host was asked: open requests and open issues of the chosen repository.
    assert!(
        host.saw("prs g/p Open") >= 1 && host.saw("issues g/p Open") >= 1,
        "{:?}",
        host.calls()
    );
}

#[gpui_kit::test]
fn the_search_box_narrows_a_list_without_asking_the_host(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    let asked = host.saw("issues");
    let h = hosting(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        h.update(cx, |h, cx| {
            h.set_search(HostingList::Issues, "thing 11", w, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        item_labels(cx, &ws, HostingList::Issues),
        vec!["#11 Fix the thing 11"]
    );
    assert!(
        titles(cx, &ws)[1].contains("(2)"),
        "the count is the list's, not the match's"
    );
    assert_eq!(host.saw("issues"), asked, "a search is local");
    cx.update_window(window, |_, w, cx| {
        h.update(cx, |h, cx| h.set_search(HostingList::Issues, "", w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(item_labels(cx, &ws, HostingList::Issues).len(), 2);
}

#[gpui_kit::test]
fn the_filter_chooser_changes_the_state_and_asks_the_host_again(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_choose_pull_request_filter");
    let offered = chooser_labels(cx);
    assert_eq!(offered.len(), 3, "{offered:?}");
    choose(cx, window, "merged");
    wait_until(cx, "the request list asked again", |_| {
        host.saw("prs g/p Closed") >= 1
    });
    assert!(
        notice(cx, &ws).to_lowercase().contains("merged"),
        "{}",
        notice(cx, &ws)
    );

    run(cx, window, "palette.hosting_choose_issue_filter");
    assert_eq!(chooser_labels(cx).len(), 4);
    choose(cx, window, "closed");
    wait_until(cx, "the issue list asked again", |_| {
        host.saw("issues g/p Closed") >= 1
    });
}

#[gpui_kit::test]
fn refresh_asks_the_host_again_and_says_so(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    let before = host.saw("prs");
    run(cx, window, "palette.hosting_refresh_hosting");
    assert!(
        notice(cx, &ws).contains("refreshing"),
        "{}",
        notice(cx, &ws)
    );
    wait_until(cx, "a second request", |_| host.saw("prs") > before);
}

// -- the provider and repository choosers ---------------------------------------------------------------

#[gpui_kit::test]
fn the_provider_and_repository_choosers_link_a_list_and_unlink_it(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, false);
    // Nothing is linked: the section shows its two choosers and no request.
    assert!(item_labels(cx, &ws, HostingList::Issues).is_empty());
    assert!(titles(cx, &ws)[1].contains("(0)"));
    // Without a provider the repository chooser says what to do first.
    run(cx, window, "palette.hosting_choose_issue_repository");
    assert!(
        notice(cx, &ws).to_lowercase().contains("provider"),
        "{}",
        notice(cx, &ws)
    );

    run(cx, window, "palette.hosting_choose_issue_provider");
    choose(cx, window, "gitlab");
    wait_until(cx, "the provider to be remembered", |_| {
        gitpoulpi_session::RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(
            repo.root(),
        ))
        .ok()
        .and_then(|s| s.issues_source)
        .is_some_and(|s| s.integration == "corp")
    });
    run(cx, window, "palette.hosting_choose_issue_repository");
    wait_until(cx, "the repositories", |cx| {
        cx.run_until_parked();
        host.saw("projects") >= 1
    });
    choose(cx, window, "g/p");
    wait_until(cx, "the issues", |cx| {
        item_labels(cx, &ws, HostingList::Issues).len() == 2
    });
    let saved = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(repo.root()),
    )
    .unwrap()
    .issues_source
    .unwrap();
    assert_eq!(
        (saved.integration.as_str(), saved.project.as_str()),
        ("corp", "g/p")
    );

    // The same for the requests, then unlinking forgets the choice.
    run(cx, window, "palette.hosting_choose_pull_provider");
    choose(cx, window, "gitlab");
    run(cx, window, "palette.hosting_choose_pull_repository");
    choose(cx, window, "g/p");
    wait_until(cx, "the requests", |cx| titles(cx, &ws)[0].contains("(2)"));
    run(cx, window, "palette.hosting_unlink_issue_source");
    wait_until(cx, "the issues unlinked", |cx| {
        item_labels(cx, &ws, HostingList::Issues).is_empty()
    });
    assert!(
        gitpoulpi_session::RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(
            repo.root()
        ))
        .unwrap()
        .issues_source
        .is_none()
    );
}

// -- the row menus -------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_request_menu_has_the_terminal_uis_rows_and_checks_the_branch_out(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["checkout", "main"]);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    let h = hosting(cx, &ws);
    h.update(cx, |h, cx| {
        h.select(HostingList::Pulls, HostingRow::Group(PrGroup::All), cx)
    });
    cx.update_window(window, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    cx.run_until_parked();
    select_item(cx, &ws, "Add the topic");
    focus_sections(cx, window, &ws);
    key(cx, window, "shift-f10");
    let labels = menu_labels(cx, &ws);
    let at = |needle: &str| {
        labels
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("{needle} in {labels:?}"))
    };
    assert!(at("conversation") < at("Open in browser"));
    assert!(at("Open in browser") < at("Edit on"));
    assert!(at("Edit on") < at("Copy URL") && at("Copy URL") < at("Copy number"));
    assert!(at("Copy number") < at("Check out") && at("Check out") < at("View"));
    // Escape closes it.
    key(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));

    // Check out the source branch from the menu: a journaled checkout, one undo entry.
    key(cx, window, "shift-f10");
    menu_run(cx, &ws, "Check out");
    wait_until(cx, "the branch checked out", |_| head(&repo) == "topic");
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_none()),
        "the menu closed"
    );
    refs_undo(cx, window, &ws);
    wait_until(cx, "the checkout undone", |_| head(&repo) == "main");
}

fn refs_undo(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) {
    wait_until(cx, "an entry to undo", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend()
                .can_undo_redo(gitpoulpi_core::domain::Direction::Undo)
        })
    });
    run(cx, window, "global.undo");
}

#[gpui_kit::test]
fn an_issue_menu_copies_opens_and_offers_a_branch_named_after_the_issue(cx: &mut TestAppContext) {
    use gpui_kit::ClipboardItem;
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    select_item(cx, &ws, "#10");
    focus_sections(cx, window, &ws);
    key(cx, window, "shift-f10");
    let labels = menu_labels(cx, &ws);
    assert!(
        labels.iter().any(|l| l.contains("branch from issue")),
        "{labels:?}"
    );
    menu_run(cx, &ws, "Copy URL");
    let copied: Option<ClipboardItem> = cx.read_from_clipboard();
    assert_eq!(
        copied.and_then(|c| c.text()),
        Some("https://gitlab.example.com/g/p/-/issues/10".to_string())
    );
    assert!(notice(cx, &ws).contains("copied"), "{}", notice(cx, &ws));

    key(cx, window, "shift-f10");
    menu_run(cx, &ws, "Open in browser");
    assert!(notice(cx, &ws).contains("issues/10"), "{}", notice(cx, &ws));

    // The branch name is the number and the title, in the new-branch form.
    key(cx, window, "shift-f10");
    menu_run(cx, &ws, "branch from issue");
    wait_until(cx, "the form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    let name = form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string());
    assert_eq!(name, "10-fix-the-thing-10");
    submit(cx, window);
    wait_until(cx, "the branch", |_| head(&repo) == "10-fix-the-thing-10");
    refs_undo(cx, window, &ws);
    wait_until(cx, "the creation undone", |_| head(&repo) == "topic");
}

// -- the create forms -------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_new_issue_form_asks_for_a_title_and_creates_the_issue_on_the_host(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    type_into(cx, window, 0, "");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "an empty title is refused");
    assert_eq!(host.saw("create_issue"), 0);
    type_into(cx, window, 0, "A new problem");
    type_into(cx, window, 1, "It does not work");
    type_into(cx, window, 2, "bug, ui");
    submit(cx, window);
    wait_until(cx, "the issue created", |_| host.saw("create_issue") == 1);
    assert_eq!(
        host.calls()
            .iter()
            .find(|c| c.starts_with("create_issue"))
            .unwrap(),
        "create_issue g/p \"A new problem\" \"It does not work\" [\"bug\", \"ui\"]"
    );
    wait_until(cx, "the status line", |cx| notice(cx, &ws).contains("#12"));
}

#[gpui_kit::test]
fn the_forms_open_the_providers_web_form_with_the_web_key_and_stay_open(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    type_into(cx, window, 0, "Typed on the form");
    // `Alt+W` (the registry's `dialog.web`) opens the provider's form and says so; the dialog stays.
    run(cx, window, "dialog.web");
    let said = notice(cx, &ws);
    assert!(said.contains("form in your browser"), "{said}");
    assert!(dialog_open(cx, window), "the form is still there");
    assert_eq!(
        host.saw("create_issue"),
        0,
        "nothing was created through the API"
    );
    // The address carries what was typed.
    let seed = hosting(cx, &ws)
        .read_with(cx, |h, _| h.ui().issue_seed())
        .expect("a seed");
    let url = gitpoulpi_desktop::hosting::forms::issue_web_url(
        &seed,
        &form(cx).read_with(cx, |f, cx| f.values(cx)),
    )
    .unwrap();
    assert!(url.contains("Typed") && url.contains("new"), "{url}");
}

#[gpui_kit::test]
fn the_create_pull_request_form_checks_the_branches_and_creates_the_request(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_pull_request");
    type_into(cx, window, 0, "Ship the topic");
    type_into(cx, window, 2, "topic");
    submit(cx, window);
    assert!(
        form_error(cx).is_some(),
        "the same branch on both sides is refused"
    );
    type_into(cx, window, 2, "main");
    form(cx).update(cx, |f, cx| f.set_check(3, true, cx));
    submit(cx, window);
    wait_until(cx, "the request created", |_| host.saw("create_pr") == 1);
    assert_eq!(
        host.calls()
            .iter()
            .find(|c| c.starts_with("create_pr"))
            .unwrap(),
        "create_pr g/p topic->main \"Ship the topic\" draft=true"
    );
}

#[gpui_kit::test]
fn a_request_cannot_be_started_from_a_branch_that_was_not_pushed(cx: &mut TestAppContext) {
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
    assert!(
        notice(cx, &ws).contains("local-only"),
        "{}",
        notice(cx, &ws)
    );
    assert!(!dialog_open(cx, window), "no form opens");
}

// -- the palette and the keyboard ----------------------------------------------------------------------------

#[gpui_kit::test]
fn the_palette_grays_out_what_the_state_does_not_allow(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::commands::{context::window_state, palette};
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, false);
    let ctx = cx
        .update_window(window, |_, w, cx| window_state(w, cx).palette_context())
        .unwrap();
    let rows = palette::rows("Pull Requests: Create Pull Request", ctx);
    assert!(
        !rows[0].dim,
        "a profile is connected, so a request can be created"
    );
    // Nothing is chosen for the issues yet: New issue and Search say why.
    let rows = palette::rows("Hosting: New Issue", ctx);
    assert!(rows[0].dim && rows[0].reason.is_some());
    let rows = palette::rows("Issues: Search", ctx);
    assert!(rows[0].dim && rows[0].reason.is_some());
}

#[gpui_kit::test]
fn n_and_v_act_on_the_list_the_cursor_is_in(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    key(cx, window, "n");
    assert!(
        dialog_open(cx, window),
        "`n` on an issue row opens the New issue form"
    );
    key(cx, window, "escape");
    cx.run_until_parked();
    focus_sections(cx, window, &ws);
    key(cx, window, "v");
    assert_eq!(chooser_labels(cx).len(), 4, "`v` opens the issue filter");
}

#[gpui_kit::test]
fn the_arrow_keys_walk_the_rows_and_enter_opens_the_conversation(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    focus_sections(cx, window, &ws);
    let h = hosting(cx, &ws);
    h.update(cx, |h, cx| {
        h.select(HostingList::Issues, HostingRow::Issue(0), cx)
    });
    key(cx, window, "down");
    let cursor = h.read_with(cx, |h, _| h.cursor().cloned()).unwrap();
    assert_eq!(cursor.row, HostingRow::Issue(1));
    key(cx, window, "up");
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, _| ws.item().is_some())
    });
    assert!(ws.read_with(cx, |ws, _| ws.item_is_open()));
}

// -- the mouse ---------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_right_click_opens_the_row_menu_and_a_click_opens_the_conversation(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton, MouseDownEvent, MouseUpEvent};
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    select_item(cx, &ws, "#11");
    frames_n(cx, window, 3);
    let at = hosting(cx, &ws)
        .read_with(cx, |h, _| h.selected_row_origin())
        .expect("the selected row was drawn");
    let at = gpui_kit::Point::new(at.x + gpui_kit::px(20.0), at.y + gpui_kit::px(8.0));
    let none = gpui_kit::Modifiers::default();
    sim_event(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: none,
            button: MouseButton::Right,
            click_count: 1,
            first_mouse: false,
        },
    );
    let labels = menu_labels(cx, &ws);
    assert!(labels.iter().any(|l| l.contains("Copy URL")), "{labels:?}");
    key(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));

    // A left click on the row is Enter: the conversation opens.
    sim_event(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: none,
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        },
    );
    sim_event(
        cx,
        window,
        MouseUpEvent {
            position: at,
            modifiers: none,
            button: MouseButton::Left,
            click_count: 1,
        },
    );
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, _| ws.item().is_some())
    });
}

fn frames_n(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, n: usize) {
    for _ in 0..n {
        cx.update_window(window, |_, w, _| w.refresh()).ok();
        cx.run_until_parked();
    }
}

fn sim_event<E: gpui_kit::InputEvent>(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    event: E,
) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_event(event);
    v.run_until_parked();
}
