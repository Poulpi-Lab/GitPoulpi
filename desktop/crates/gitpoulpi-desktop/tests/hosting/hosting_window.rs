//! Headless tests of the PULL REQUESTS and ISSUES sections of the Refs sidebar on the real main window,
//! against a fake host (no socket, no real config, no token): the rows, groups, counts, search, filters,
//! refresh, the provider and repository choosers, the row menus, checking a request out, the create
//! forms, the palette and the keyboard.

use crate::hosting_common;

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
    // The terminal UI's first row on a provider with a review: Review..., and no conversation row.
    assert_eq!(at("Review"), 0, "{labels:?}");
    assert!(
        !labels.iter().any(|l| l.contains("conversation")),
        "{labels:?}"
    );
    assert!(at("Review") < at("Open in browser"));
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

    // The branch name is the number and the title, typed in the inline box on HEAD's row in the Log's
    // Ref column (the terminal UI's `HostingEffect::NewBranch`), not the name box.
    key(cx, window, "shift-f10");
    menu_run(cx, &ws, "branch from issue");
    assert!(!dialog_open(cx, window), "no name box");
    let name = ws.read_with(cx, |ws, cx| ws.log.read(cx).inline_name_text(cx));
    assert_eq!(name.as_deref(), Some("10-fix-the-thing-10"));
    key(cx, window, "enter");
    wait_until(cx, "the branch", |_| head(&repo) == "10-fix-the-thing-10");
    refs_undo(cx, window, &ws);
    wait_until(cx, "the creation undone", |_| head(&repo) == "topic");
}

// -- the create forms -------------------------------------------------------------------------------------------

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
        &Default::default(),
    )
    .unwrap();
    assert!(url.contains("Typed") && url.contains("new"), "{url}");
}

// -- the sections in the pane ------------------------------------------------------------------------------

/// The PULL REQUESTS and ISSUES sections share the Refs pane's height with the sections above them (the
/// terminal UI's sidebar): in a short window both stay in view, each scrolling on its own, and a click on
/// a field (the provider of ISSUES) opens its list at the field, the choice in force marked.
#[gpui_kit::test]
fn both_sections_stay_in_view_and_a_field_opens_its_list_at_it(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(640.0)));
    for _ in 0..6 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let pane = v.debug_bounds("refs-sections").expect("the Refs pane");
    let field = v
        .debug_bounds("hosting-field-1-1")
        .expect("the ISSUES provider field");
    assert!(
        field.top() >= pane.top() && field.bottom() <= pane.bottom() + gpui_kit::px(1.0),
        "the ISSUES section is in view: {field:?} in {pane:?}"
    );
    // A taller window gives the rows back: the sections grow again, so the ISSUES field moves down.
    let grown = |v: &mut gpui_kit::VisualTestContext, h: f32| {
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(h)));
        for _ in 0..6 {
            v.update(|w, _| w.refresh());
            v.run_until_parked();
        }
        v.debug_bounds("hosting-field-1-1").expect("the field")
    };
    let tall = grown(&mut v, 1000.0);
    assert!(
        tall.top() > field.top() + gpui_kit::px(24.0),
        "the sections grow back: {tall:?} vs {field:?}"
    );
    let field = grown(&mut v, 640.0);
    v.simulate_click(field.center(), gpui_kit::Modifiers::default());
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let combo = hosting(cx, &ws)
        .read_with(cx, |h, _| h.combo().cloned())
        .expect("the click opens the field's list");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::commands::picker::current(cx).is_none()),
        "no centred chooser"
    );
    let rows = combo.read_with(cx, |c, _| c.rows().to_vec());
    assert!(
        rows.iter()
            .any(|r| r.current && r.label.to_lowercase().contains("gitlab")),
        "the linked provider is marked: {rows:?}"
    );
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let list = v
        .debug_bounds("hosting-combo-list")
        .expect("the list is drawn");
    let touch = |a: gpui_kit::Pixels, b: gpui_kit::Pixels| (a - b).abs() <= gpui_kit::px(3.0);
    assert!(
        (touch(list.top(), field.bottom()) || touch(list.bottom(), field.top()))
            && touch(list.left(), field.left()),
        "{list:?} hangs from {field:?}"
    );
}

/// A field's list with many rows is no taller than twelve rows and the search line, scrolls with the wheel
/// and keeps the highlight in view (it used to grow to the window's height).
#[gpui_kit::test]
fn a_long_field_list_stops_at_twelve_rows_and_scrolls(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::combo_popup::ComboRow;
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(1000.0)));
    for _ in 0..6 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let field = v
        .debug_bounds("hosting-field-1-1")
        .expect("the ISSUES provider field");
    v.simulate_click(field.center(), gpui_kit::Modifiers::default());
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let combo = hosting(cx, &ws)
        .read_with(cx, |h, _| h.combo().cloned())
        .expect("the click opens the field's list");
    let many: Vec<ComboRow> = (0..80)
        .map(|n| ComboRow::new(format!("group/project-{n:02}"), format!("p{n}"), false))
        .collect();
    combo.update(cx, |c, cx| c.set_rows(many, false, cx));
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for _ in 0..4 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let list = v.debug_bounds("hosting-combo-list").expect("the list");
    assert!(
        list.size.height <= gpui_kit::px(13.0 * 22.0 + 4.0),
        "twelve rows and the search line at most, not {:?}",
        list.size.height
    );
    let first = v
        .debug_bounds("hosting-combo-row-0")
        .expect("the first row");
    v.simulate_event(gpui_kit::ScrollEvent {
        position: list.center(),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
            gpui_kit::px(0.0),
            gpui_kit::px(-120.0),
        )),
        ..Default::default()
    });
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let moved = v
        .debug_bounds("hosting-combo-row-0")
        .expect("the first row");
    assert!(
        moved.top() < first.top() - gpui_kit::px(20.0),
        "the wheel scrolls the rows: {first:?} -> {moved:?}"
    );
    // Down moves the highlight past the visible rows: it stays inside the list.
    for _ in 0..30 {
        v.simulate_keystrokes("down");
    }
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let list = v.debug_bounds("hosting-combo-list").expect("the list");
    let row = v
        .debug_bounds("hosting-combo-row-30")
        .expect("the highlighted row is drawn");
    assert!(
        row.top() >= list.top() && row.bottom() <= list.bottom() + gpui_kit::px(1.0),
        "row 30 {row:?} is inside the list {list:?}"
    );
}

/// Linking a GitLab project with the two fields, by clicks: the search field's hint and the status line
/// say "merge requests" as the terminal UI does (it reads the wording each time it draws them), not the
/// "pull requests" of the moment before the link.
#[gpui_kit::test]
fn a_gitlab_link_made_by_clicks_says_merge_requests_in_the_hint_and_the_status_line(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::hosting_ui as m;
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, false);
    let frames = |cx: &mut TestAppContext| {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        for _ in 0..3 {
            v.update(|w, _| w.refresh());
            v.run_until_parked();
        }
    };
    let click = |cx: &mut TestAppContext, sel: &'static str| {
        frames(cx);
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        let at = v.debug_bounds(sel).expect(sel).center();
        v.simulate_click(at, gpui_kit::Modifiers::default());
        v.run_until_parked();
    };
    click(cx, "hosting-field-0-1");
    frames(cx);
    choose(cx, window, "gitlab");
    // The repository is picked at once, before the window drew the provider's link: the message is said
    // while the wording is still "pull requests".
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let at = v
        .debug_bounds("hosting-field-0-2")
        .expect("the repository field")
        .center();
    v.simulate_click(at, gpui_kit::Modifiers::default());
    wait_until(cx, "the projects", |cx| {
        cx.run_until_parked();
        host.saw("projects") >= 1
    });
    choose(cx, window, "g/p");
    wait_until(cx, "the link", |cx| {
        hosting(cx, &ws).read_with(cx, |h, _| h.ui().linked_snapshot().is_some())
    });
    // The panel takes the provider's wording when it draws (under load, a few frames after the link).
    wait_until(cx, "the merge request wording", |cx| {
        frames(cx);
        hosting(cx, &ws).read_with(cx, |h, cx| h.search_hint(HostingList::Pulls, cx))
            == "Search merge requests"
    });
    let hint = hosting(cx, &ws).read_with(cx, |h, cx| h.search_hint(HostingList::Pulls, cx));
    assert_eq!(hint, "Search merge requests");
    assert_eq!(hint, m::SEARCH_PRS.get(), "the catalog says the same now");
    let said = ws
        .update(cx, |ws, cx| ws.status_line_text(cx))
        .unwrap_or_default();
    assert_eq!(said, "merge requests now come from g/p");
}

/// A section cut for want of room grows back as soon as a fold above it gives the room, without waiting
/// for some other repaint (the terminal UI lays the sidebar out again on the fold).
#[gpui_kit::test]
fn a_fold_above_gives_the_room_back_to_a_cut_section_at_once(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = Host::new();
    host.issues = (10..22)
        .map(gitpoulpi_link::hosting_task::fake::issue)
        .collect();
    let (window, _ws) = open(cx, &repo, &host, true);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(560.0)));
    for _ in 0..6 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let body = |v: &mut gpui_kit::VisualTestContext| {
        v.debug_bounds("hosting-body-1")
            .expect("the ISSUES rows")
            .size
            .height
    };
    let cut = body(&mut v);
    // The folds, clicked on the LOCAL and REMOTE headers; nothing else repaints the window.
    for head in ["sec-head-0", "sec-head-1"] {
        let at = v.debug_bounds(head).expect(head).center();
        v.simulate_click(at, gpui_kit::Modifiers::default());
        v.run_until_parked();
    }
    let after = body(&mut v);
    // What the same layout settles at once repainted again and again.
    for _ in 0..6 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let settled = body(&mut v);
    assert!(settled > cut, "the folds give room: {cut:?} -> {settled:?}");
    assert_eq!(
        after, settled,
        "the section grew at once, not on a later repaint"
    );
}

// -- the palette and the keyboard ----------------------------------------------------------------------------

#[gpui_kit::test]
fn the_palette_grays_out_what_the_state_does_not_allow(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::commands::{context::window_state, palette};
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, false);
    let context = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| window_state(w, cx).palette_context())
            .unwrap()
    };
    // The command is offered once the profiles are known to the window (they load on their own thread):
    // the state is waited for, not a time.
    wait_until(cx, "the hosting commands", |cx| {
        !palette::rows("Pull Requests: Create Pull Request", context(cx)).is_empty()
    });
    let ctx = context(cx);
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

/// The repository field opens its list at the field, as the terminal UI's custom combo: the linked
/// repository marked, the search line saying "type your own value", and a typed path the list does not
/// hold offered as `Use "..."` and taken as typed.
///
/// Falsified: with `pick_repo` opening the list without `custom`, the typed path offers no row (only the
/// search's "no match"); without the keystroke interceptor handing the keys to the list first, the Refs
/// pane's `h` binding eats a letter ("team/oter").
#[gpui_kit::test]
fn the_repository_field_opens_a_list_that_takes_a_typed_path(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    wait_until(cx, "the issues", |cx| {
        item_labels(cx, &ws, HostingList::Issues).len() == 2
    });
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let field = v
        .debug_bounds("hosting-field-1-2")
        .expect("the ISSUES repository field");
    v.simulate_click(field.center(), gpui_kit::Modifiers::default());
    v.run_until_parked();
    wait_until(cx, "the repositories", |cx| {
        cx.run_until_parked();
        hosting(cx, &ws)
            .read_with(cx, |h, _| h.combo().cloned())
            .is_some_and(|c| c.read_with(cx, |c, _| !c.rows().is_empty()))
    });
    assert!(
        cx.update(|cx| gitpoulpi_desktop::commands::picker::current(cx).is_none()),
        "no centred chooser"
    );
    let combo = hosting(cx, &ws)
        .read_with(cx, |h, _| h.combo().cloned())
        .expect("the field's list");
    let rows = combo.read_with(cx, |c, _| c.rows().to_vec());
    assert!(
        rows.iter().any(|r| r.current && r.label == "g/p"),
        "the linked repository is marked: {rows:?}"
    );
    assert!(combo.read_with(cx, |c, _| c.searchable()));
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    assert!(
        v.debug_bounds("hosting-combo-list").is_some(),
        "the list is drawn"
    );
    v.simulate_keystrokes("t e a m / o t h e r");
    v.run_until_parked();
    assert_eq!(
        combo.read_with(cx, |c, _| c.custom_row()),
        Some("team/other".to_string())
    );
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes("enter");
    v.run_until_parked();
    wait_until(cx, "the typed repository to be remembered", |_| {
        gitpoulpi_session::RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(
            repo.root(),
        ))
        .ok()
        .and_then(|s| s.issues_source)
        .is_some_and(|s| s.project == "team/other")
    });
}

/// "Integrations: Manage This Repository's Profile" opens Settings on the profile the repository's lists
/// come from, as the terminal UI's (`HostingEffect::Preferences(profile)`), not on the first connected one.
/// Falsified: with the command opening on the first connected profile, the page is on `first`.
#[gpui_kit::test]
fn manage_this_repositorys_profile_opens_on_the_linked_profile(cx: &mut TestAppContext) {
    use gitpoulpi_app::palette::vocab::hosting_command::HostingCommand;
    use gitpoulpi_app::palette::PaletteCommand;
    let repo = repo();
    let host = Host::new();
    // Two connected profiles in Settings, the repository's second.
    let connected = |id: &str, kind, url: &str| {
        let mut i = gitpoulpi_config::Integration::new(id, kind, url);
        i.user = Some(gitpoulpi_config::ConnectedUser {
            login: "kai".into(),
            name: String::new(),
            id: "1".into(),
        });
        i
    };
    let stored = [
        connected(
            "first",
            gitpoulpi_config::IntegrationKind::Github,
            "https://github.com",
        ),
        connected(
            "corp",
            gitpoulpi_config::IntegrationKind::GitlabSelfManaged,
            "https://gitlab.example.com",
        ),
    ];
    let (window, _ws) = open_with_config(cx, &repo, &host, true, vec![profile()], "", &stored);
    hosting_common::refs::run_palette(
        cx,
        window,
        PaletteCommand::Hosting(HostingCommand::IntegrationsPreferences),
    );
    let view = cx
        .update(|cx| gitpoulpi_desktop::settings::current(cx))
        .expect("Settings opened");
    crate::gesture_common::settle(cx, window);
    assert_eq!(
        view.read_with(cx, |v, _| v.selected_profile()),
        Some("corp".to_string())
    );
}

/// A request row ends with the terminal UI's pencil (`HostingHit::EditRow`), not a checks mark: a click on it
/// opens the request's edit page on the host. Falsified: without the pencil the click finds nothing (red).
#[gpui_kit::test]
fn the_pencil_at_a_request_rows_end_opens_its_edit_page(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    // Room for the section's every row.
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(1600.0)));
    v.run_until_parked();
    let h = hosting(cx, &ws);
    // The "All" group starts folded: unfolded, the requests are listed.
    h.update(cx, |h, cx| {
        h.select(HostingList::Pulls, HostingRow::Group(PrGroup::All), cx);
    });
    cx.update_window(window, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    cx.run_until_parked();
    crate::gesture_common::settle(cx, window);
    let rows = h.read_with(cx, |h, _| h.rows(HostingList::Pulls));
    let ix = rows
        .iter()
        .position(|r| matches!(r, HostingRow::Pull(..)))
        .expect("a request row");
    let at = crate::gesture_common::centre(cx, window, &format!("hosting-edit-{ix}"));
    crate::gesture_common::click_at(cx, window, at, Default::default());
    wait_until(cx, "the edit page", |cx| {
        notice(cx, &ws).contains("merge_requests/1/edit")
    });
    // The click selected the row, as the terminal UI's.
    let cursor = h.read_with(cx, |h, _| h.cursor().map(|c| c.row.clone()));
    assert_eq!(cursor, Some(rows[ix].clone()));
}

/// In a short window every section of the Refs pane gives rows back until the last one, the ISSUES list,
/// ends inside the pane, as the terminal UI's sidebar shrinks its sections (`sidebar_layout::
/// section_heights`) instead of pushing the last ones out of view.
#[gpui_kit::test]
fn a_short_window_shrinks_the_refs_sections_until_the_issues_end_inside_the_pane(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let mut host = Host::new();
    host.issues = (10..22)
        .map(gitpoulpi_link::hosting_task::fake::issue)
        .collect();
    let (window, _ws) = open(cx, &repo, &host, true);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for h in [900.0, 700.0] {
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(h)));
        for _ in 0..6 {
            v.update(|w, _| w.refresh());
            v.run_until_parked();
        }
        let pane = v.debug_bounds("refs-sections").expect("the Refs stack");
        let issues = v.debug_bounds("hosting-body-1").expect("the ISSUES rows");
        assert!(
            issues.bottom() <= pane.bottom() + gpui_kit::px(0.5),
            "at {h}: the ISSUES rows end at {:?}, the pane at {:?}",
            issues.bottom(),
            pane.bottom()
        );
    }
}
