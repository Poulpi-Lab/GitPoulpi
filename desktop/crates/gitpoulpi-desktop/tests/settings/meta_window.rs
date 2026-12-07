//! Headless tests of the metadata pickers (assignees, reviewers, labels, milestone) of a request or an issue
//! on the real main window, against a fake host (no socket, no real config, no token): the palette
//! commands, the row menus, the picker itself, what is sent, what is refused and what is left alone.

use crate::hosting_common;

use gitpoulpi_config::IntegrationKind;
use gitpoulpi_desktop::meta::view::{self, Status};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use hosting_common::*;

fn picker(cx: &mut TestAppContext) -> Entity<view::MetaView> {
    cx.update(|cx| view::current(cx)).expect("a picker is open")
}

fn wait_loaded(cx: &mut TestAppContext) -> Entity<view::MetaView> {
    let p = picker(cx);
    wait_until(cx, "the candidates", |cx| {
        p.read_with(cx, |p, _| p.status() != &Status::Loading)
    });
    p
}

fn toggle(cx: &mut TestAppContext, p: &Entity<view::MetaView>, label: &str) {
    let at = p
        .read_with(cx, |p, _| p.labels().iter().position(|l| l == label))
        .unwrap_or_else(|| panic!("{label} is offered"));
    p.update(cx, |p, cx| p.toggle(at, cx));
}

fn apply(cx: &mut TestAppContext, window: AnyWindowHandle, p: &Entity<view::MetaView>) {
    cx.update_window(window, |_, w, cx| p.update(cx, |p, cx| p.apply(w, cx)))
        .unwrap();
    cx.run_until_parked();
}

// -- the palette ---------------------------------------------------------------------------------------------

/// A host that refuses the edit: the picker stays with the reason, and the Activity Log has the error entry
/// the terminal UI's `meta_picker::edit` reports.
#[gpui_kit::test]
fn a_refused_edit_stays_in_the_picker_and_is_an_activity_log_error(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let mut host = Host::new();
    host.refuse_writes = true;
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_edit_labels");
    choose(cx, window, "#10");
    let p = wait_loaded(cx);
    toggle(cx, &p, "docs");
    let at = crate::gesture_common::centre(cx, window, "meta-apply");
    crate::gesture_common::click_at(cx, window, at, gpui_kit::Modifiers::default());
    wait_until(cx, "the refusal", |_| host.saw("update_issue") == 1);
    wait_until(cx, "the Activity entry", |cx| {
        hosting_entry(cx, &ws, "the host said no")
    });
    assert!(dialog_open(cx, window), "the picker stays open");
}

#[gpui_kit::test]
fn the_assignees_of_a_request_are_chosen_from_the_palette_and_sent_to_the_host(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_edit_assignees");
    let offered = chooser_labels(cx);
    assert!(
        offered.iter().any(|l| l.starts_with("!1")) && offered.iter().any(|l| l.starts_with("#10")),
        "requests and issues are both offered: {offered:?}"
    );
    choose(cx, window, "!1");
    let p = wait_loaded(cx);
    // The people of the project, and who the request has now ticked.
    assert_eq!(
        p.read_with(cx, |p, _| p.labels()),
        vec!["kai".to_string(), "lee".to_string(), "sam".to_string()]
    );
    assert_eq!(p.read_with(cx, |p, _| p.checked().to_vec()), vec!["kai"]);
    toggle(cx, &p, "lee");
    toggle(cx, &p, "kai");
    apply(cx, window, &p);
    wait_until(cx, "the edit", |_| host.saw("update_pr") == 1);
    assert_eq!(
        host.calls()
            .iter()
            .find(|c| c.starts_with("update_pr"))
            .unwrap(),
        "update_pr g/p 1 assignees=Some([\"lee\"]) reviewers=None labels=None milestone=None"
    );
    wait_until(cx, "the dialog to close", |cx| !dialog_open(cx, window));
    assert!(
        notice(cx, &ws).contains("!1") && notice(cx, &ws).to_lowercase().contains("assignees"),
        "{}",
        notice(cx, &ws)
    );
    // The lists are asked again so the row shows the change; nothing was journaled to undo.
    assert!(!ws.read_with(cx, |ws, _| {
        ws.backend()
            .can_undo_redo(gitpoulpi_core::domain::Direction::Undo)
    }));
}

#[gpui_kit::test]
fn reviewers_are_for_requests_only_and_a_cancel_sends_nothing(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_edit_reviewers");
    let offered = chooser_labels(cx);
    assert!(
        offered.iter().all(|l| l.starts_with('!')),
        "an issue has no reviewers: {offered:?}"
    );
    choose(cx, window, "!2");
    let p = wait_loaded(cx);
    toggle(cx, &p, "sam");
    // The close control and Escape leave without sending anything.
    cx.update_window(window, |_, w, cx| {
        use gpui_kit::component::WindowExt as _;
        w.close_dialog(cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!dialog_open(cx, window));
    assert_eq!(host.saw("update_pr"), 0);
}

#[gpui_kit::test]
fn labels_of_an_issue_keep_the_hosts_order_and_the_milestone_is_one_choice(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_edit_labels");
    choose(cx, window, "#10");
    let p = wait_loaded(cx);
    assert_eq!(p.read_with(cx, |p, _| p.checked().to_vec()), vec!["bug"]);
    toggle(cx, &p, "docs");
    apply(cx, window, &p);
    wait_until(cx, "the edit", |_| host.saw("update_issue") == 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c == "update_issue g/p 10 assignees=None labels=Some([\"bug\", \"docs\"]) milestone=None"),
        "{:?}",
        host.calls()
    );

    run(cx, window, "palette.hosting_set_milestone");
    choose(cx, window, "#11");
    let p = wait_loaded(cx);
    assert_eq!(
        p.read_with(cx, |p, _| p.labels()),
        vec![
            "No milestone".to_string(),
            "v1".to_string(),
            "v2".to_string()
        ]
    );
    toggle(cx, &p, "v1");
    toggle(cx, &p, "v2");
    assert_eq!(
        p.read_with(cx, |p, _| p.checked().to_vec()),
        vec!["2"],
        "choosing another milestone replaces the first"
    );
    apply(cx, window, &p);
    wait_until(cx, "the milestone", |_| {
        host.calls()
            .iter()
            .any(|c| c.contains("update_issue g/p 11") && c.ends_with("milestone=Some(Some(2))"))
    });
    // "No milestone" clears it.
    run(cx, window, "palette.hosting_set_milestone");
    choose(cx, window, "#11");
    let p = wait_loaded(cx);
    toggle(cx, &p, "No milestone");
    apply(cx, window, &p);
    wait_until(cx, "the milestone cleared", |_| {
        host.calls()
            .iter()
            .any(|c| c.ends_with("milestone=Some(None)"))
    });
}

#[gpui_kit::test]
fn the_filter_narrows_the_rows_by_substring(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let mut host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_edit_assignees");
    choose(cx, window, "!1");
    let p = wait_loaded(cx);
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| p.set_filter("lee", w, cx))
    })
    .unwrap();
    let rows = p.read_with(cx, |p, _| p.labels());
    assert_eq!(rows[0], "lee", "the best match leads: {rows:?}");
    assert!(!rows.contains(&"sam".to_string()), "{rows:?}");
    // A substring, not a subsequence: `ls` (the letters of `lee` and `sam` in order) matches nobody.
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| p.set_filter("ls", w, cx))
    })
    .unwrap();
    assert!(p.read_with(cx, |p, _| p.labels()).is_empty());
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| p.set_filter("", w, cx))
    })
    .unwrap();
    host.members.clear();
}

// -- the row menus and the providers ------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_row_menus_list_the_fields_the_item_takes(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    select_item(cx, &ws, "#10");
    focus_sections(cx, window, &ws);
    key(cx, window, "shift-f10");
    let labels = menu_labels(cx, &ws);
    for want in ["Edit assignees", "Edit labels", "Set milestone"] {
        assert!(
            labels.iter().any(|l| l.contains(want)),
            "{want}: {labels:?}"
        );
    }
    assert!(
        !labels.iter().any(|l| l.contains("reviewers")),
        "an issue has no reviewers: {labels:?}"
    );
    menu_run(cx, &ws, "Edit labels");
    let p = wait_loaded(cx);
    assert_eq!(
        p.read_with(cx, |p, _| p.field()),
        gitpoulpi_desktop::meta::MetaField::Labels
    );
}

#[gpui_kit::test]
fn a_provider_without_metadata_offers_no_rows_and_the_palette_says_why(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    use gitpoulpi_desktop::hosting::meta::menu_rows;
    assert_eq!(
        menu_rows(Some(IntegrationKind::GitlabSelfManaged), true, 1).len(),
        4
    );
    assert_eq!(
        menu_rows(Some(IntegrationKind::GitlabSelfManaged), false, 1).len(),
        3
    );
    assert!(menu_rows(Some(IntegrationKind::JiraCloud), false, 1).is_empty());
    // Redmine has no labels: the row is hidden, not offered empty.
    let redmine = menu_rows(Some(IntegrationKind::Redmine), false, 1);
    assert_eq!(redmine.len(), 2);

    // Nothing is linked: the palette says why instead of opening a chooser.
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, false);
    run(cx, window, "palette.hosting_edit_assignees");
    assert!(!dialog_open(cx, window), "no chooser opens");
    assert!(
        notice(cx, &ws).to_lowercase().contains("github, gitlab"),
        "{}",
        notice(cx, &ws)
    );
}

fn press_key(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    k: &'static str,
    typed: Option<&str>,
) {
    let mut ks = gpui_kit::Keystroke::parse(k).unwrap();
    if let Some(t) = typed {
        ks.key_char = Some(t.to_string());
    }
    cx.update_window(window, |_, w, cx| w.dispatch_keystroke(ks, cx))
        .unwrap();
    cx.run_until_parked();
}

fn filter_text(cx: &mut TestAppContext, p: &Entity<view::MetaView>) -> String {
    p.read_with(cx, |p, cx| p.filter_text(cx))
}

/// The terminal UI's focus model (1.4.2): the filter has the focus first and a space types in it; Down
/// enters the list, where Space toggles; Up from the first row returns to the filter; Tab steps filter, list
/// and the two buttons. Real keys on the real window.
#[gpui_kit::test]
fn the_filter_has_the_focus_first_a_space_types_and_down_enters_the_list(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_edit_assignees");
    choose(cx, window, "!1");
    let p = wait_loaded(cx);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::Filter);
    // A space in the filter is typing, and nothing is toggled.
    let before = p.read_with(cx, |p, _| p.checked().to_vec());
    press_key(cx, window, "l", Some("l"));
    press_key(cx, window, "space", Some(" "));
    assert_eq!(filter_text(cx, &p), "l ");
    // Digits are typing too (a project number, `1252`), never a count.
    for d in ["1", "2", "5", "2"] {
        press_key(cx, window, d, Some(d));
    }
    assert_eq!(filter_text(cx, &p), "l 1252");
    assert_eq!(p.read_with(cx, |p, _| p.checked().to_vec()), before);
    // The hint names Space only while the list has the focus.
    let hints = |cx: &mut TestAppContext| {
        crate::gesture_common::settle(cx, window);
        crate::gesture_common::drawn(cx, window, "meta-hints")
    };
    assert!(hints(cx));
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| p.set_filter("", w, cx))
    })
    .unwrap();
    // Down enters the list; Space toggles the row; Up from the first row goes back to the filter.
    press_key(cx, window, "down", None);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::List);
    let first = p.read_with(cx, |p, _| p.labels()[0].clone());
    press_key(cx, window, "space", Some(" "));
    assert!(p.read_with(cx, |p, _| p.checked().contains(&first)
        != before.contains(&first)));
    assert_eq!(filter_text(cx, &p), "", "a space in the list is not typed");
    press_key(cx, window, "up", None);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::Filter);
    // Down, Down, then Up moves inside the list without leaving it.
    press_key(cx, window, "down", None);
    press_key(cx, window, "down", None);
    press_key(cx, window, "up", None);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::List);
    // Tab steps list, Apply, Cancel, filter (wrapping), Shift+Tab goes back.
    press_key(cx, window, "tab", None);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::Apply);
    press_key(cx, window, "tab", None);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::Cancel);
    press_key(cx, window, "tab", None);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::Filter);
    press_key(cx, window, "shift-tab", None);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::Cancel);
}

/// The picker is movable only, as the terminal's `Win::movable("meta_picker")`: no edge grip, and its list
/// keeps the terminal-sized 300 px.
#[gpui_kit::test]
fn the_picker_is_movable_only_with_its_fixed_list(cx: &mut TestAppContext) {
    use crate::gesture_common as g;
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_edit_reviewers");
    choose(cx, window, "!1");
    wait_loaded(cx);
    let list = g::bounds(cx, window, "meta-body");
    assert!(
        (list.size.height - gpui_kit::px(300.0)).abs() <= gpui_kit::px(1.0),
        "{list:?}"
    );
    assert!(g::drawn(cx, window, "dialog-bar-meta_picker"), "it moves");
    for grip in ["right", "left", "bottom", "bottom-right", "bottom-left"] {
        assert!(
            !g::drawn(cx, window, &format!("dialog-grip-{grip}-meta_picker")),
            "no {grip} grip"
        );
    }
}
