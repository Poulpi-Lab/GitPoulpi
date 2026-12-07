//! Headless tests of the local Markdown issues in the ISSUES section on the real main window, against a fake
//! host (no socket, no real config, no token; the notes folder is a temporary one): close and reopen from
//! the row menu and the palette, open in Obsidian, the Base, the issue query row, and what a source that is
//! not a notes folder says. The Gerrit "Push for review" list is here too: it is the other palette command
//! of the section that is not a form.

use crate::hosting_common;

use gitpoulpi_config::{Integration, IntegrationKind};
use gitpoulpi_hosting::IssueState;
use gpui_kit::AppContext as _;
use gpui_kit::TestAppContext;
use hosting_common::*;

fn notes() -> Integration {
    Integration::new("notes", IntegrationKind::LocalMarkdown, "")
}

/// A vault with a notes folder, and the host's issues pointing at notes in it: #10 open in the vault, #11
/// closed, #12 outside any vault.
struct Vault {
    _dir: tempfile::TempDir,
    folder: std::path::PathBuf,
}

fn vault(host: &mut Host) -> Vault {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("vault").join("notes");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(dir.path().join("vault").join(".obsidian")).unwrap();
    let outside = dir.path().join("plain");
    std::fs::create_dir_all(&outside).unwrap();
    let url = |p: &std::path::Path| gitpoulpi_hosting::local_markdown::file_url(p);
    host.issues[0].web_url = url(&folder.join("10.md"));
    host.issues[1].state = IssueState::Closed;
    host.issues[1].web_url = url(&folder.join("11.md"));
    let mut third = host.issues[0].clone();
    third.number = 12;
    third.iid_label = "#12".into();
    third.title = "Fix the thing 12".into();
    third.web_url = url(&outside.join("12.md"));
    host.issues.push(third);
    Vault { _dir: dir, folder }
}

fn open_local(
    cx: &mut TestAppContext,
    repo: &gitpoulpi_testkit::FixtureRepo,
    host: &Host,
    v: &Vault,
) -> Opened {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let state = gitpoulpi_session::RepoState {
        issues_source: Some(gitpoulpi_session::IssuesSource {
            integration: "notes".into(),
            project: v.folder.to_string_lossy().into_owned(),
            filter: None,
        }),
        ..Default::default()
    };
    state.save(&path).unwrap();
    let opened = open_with(cx, repo, host, false, vec![profile(), notes()]);
    let ws = opened.1.clone();
    wait_until(cx, "the notes", |cx| {
        !item_labels(cx, &ws, gitpoulpi_link::hosting_rows::HostingList::Issues).is_empty()
    });
    opened
}

fn closed_calls(host: &Host) -> Vec<String> {
    host.calls()
        .into_iter()
        .filter(|c| c.starts_with("set_issue_state"))
        .collect()
}

// -- close and reopen ------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn an_issue_is_closed_from_its_menu_and_reopened_from_the_palette(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = Host::new();
    let v = vault(&mut host);
    let (window, ws) = open_local(cx, &repo, &host, &v);
    select_item(cx, &ws, "#10");
    focus_sections(cx, window, &ws);
    key(cx, window, "shift-f10");
    let labels = menu_labels(cx, &ws);
    assert!(
        labels.iter().any(|l| l.contains("Close issue"))
            && !labels.iter().any(|l| l.contains("Reopen")),
        "{labels:?}"
    );
    menu_run(cx, &ws, "Close issue");
    let folder = v.folder.display().to_string();
    wait_until(cx, "the host to take it", |_| {
        closed_calls(&host).len() == 1
    });
    assert_eq!(
        closed_calls(&host)[0],
        format!("set_issue_state {folder} 10 closed=true")
    );
    wait_until(cx, "the line", |cx| notice(cx, &ws).contains("closed"));

    // The palette lists only the closed ones for a reopen (the list shows every issue once asked to).
    run(cx, window, "palette.hosting_choose_issue_filter");
    choose(cx, window, "all");
    wait_until(cx, "the closed issue listed", |cx| {
        item_labels(cx, &ws, gitpoulpi_link::hosting_rows::HostingList::Issues).len() == 3
    });
    run(cx, window, "palette.hosting_reopen_issue");
    assert_eq!(
        chooser_labels(cx),
        vec!["#11  Fix the thing 11".to_string()]
    );
    choose(cx, window, "#11");
    wait_until(cx, "the reopen", |_| closed_calls(&host).len() == 2);
    assert!(closed_calls(&host)[1].ends_with("11 closed=false"));
    // And the open ones for a close.
    run(cx, window, "palette.hosting_close_issue");
    let offered = chooser_labels(cx);
    assert!(!offered.iter().any(|l| l.contains("#11")), "{offered:?}");
}

#[gpui_kit::test]
fn a_host_that_refuses_the_write_is_heard_in_the_status_line(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = Host::new();
    host.refuse_state = true;
    let v = vault(&mut host);
    let (window, ws) = open_local(cx, &repo, &host, &v);
    run(cx, window, "palette.hosting_close_issue");
    choose(cx, window, "#10");
    // As the terminal UI's `report_problem_clear`: the status line names what failed, the Activity Log's
    // error entry keeps the host's words.
    wait_until(cx, "the refusal", |cx| {
        failed_with(cx, &ws, "the host said no")
    });
}

/// The status line says a hosting request failed and the Activity Log's error entry holds `words`.
fn failed_with(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    words: &str,
) -> bool {
    let title = gitpoulpi_i18n::msg::failure_card::TITLE_HOSTING.get();
    notice(cx, ws).starts_with(title)
        && ws
            .read_with(cx, |ws, _| ws.backend().host().feed())
            .iter()
            .any(|e| e.title == title && e.details.iter().any(|d| d.contains(words)))
}

#[gpui_kit::test]
fn a_source_that_is_not_a_notes_folder_has_none_of_these_rows(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    select_item(cx, &ws, "#10");
    focus_sections(cx, window, &ws);
    key(cx, window, "shift-f10");
    let labels = menu_labels(cx, &ws);
    assert!(
        !labels
            .iter()
            .any(|l| l.contains("Obsidian") || l.contains("Close issue")),
        "{labels:?}"
    );
    key(cx, window, "escape");
    run(cx, window, "palette.hosting_close_issue");
    assert!(!dialog_open(cx, window));
    assert!(
        notice(cx, &ws).contains("local") || notice(cx, &ws).contains("notes"),
        "{}",
        notice(cx, &ws)
    );
    assert_eq!(closed_calls(&host).len(), 0);
}

// -- Obsidian ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_note_in_a_vault_opens_in_obsidian_and_one_outside_says_why(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = Host::new();
    let v = vault(&mut host);
    let (window, ws) = open_local(cx, &repo, &host, &v);
    select_item(cx, &ws, "#10");
    focus_sections(cx, window, &ws);
    key(cx, window, "shift-f10");
    menu_run(cx, &ws, "Open in Obsidian");
    assert!(
        notice(cx, &ws).contains("10.md") && notice(cx, &ws).contains("Obsidian"),
        "{}",
        notice(cx, &ws)
    );
    // Outside a vault the row is there, dimmed, and running it says why.
    select_item(cx, &ws, "#12");
    key(cx, window, "shift-f10");
    menu_run(cx, &ws, "Open in Obsidian");
    // The palette command: the same refusal when the picked note is not in a vault.
    run(cx, window, "palette.hosting_open_in_obsidian");
    choose(cx, window, "#12");
    assert!(
        notice(cx, &ws).to_lowercase().contains("vault"),
        "{}",
        notice(cx, &ws)
    );
}

#[gpui_kit::test]
fn the_base_is_written_once_and_never_over_a_file(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = Host::new();
    let v = vault(&mut host);
    let (window, ws) = open_local(cx, &repo, &host, &v);
    run(cx, window, "palette.hosting_create_obsidian_base");
    wait_until(cx, "the file", |_| v.folder.join("issues.base").exists());
    wait_until(cx, "the line", |cx| notice(cx, &ws).contains("issues.base"));
    std::fs::write(v.folder.join("issues.base"), "mine\n").unwrap();
    run(cx, window, "palette.hosting_create_obsidian_base");
    wait_until(cx, "the refusal", |cx| {
        failed_with(cx, &ws, "already exists")
    });
    assert_eq!(
        std::fs::read_to_string(v.folder.join("issues.base")).unwrap(),
        "mine\n"
    );
}

// -- the issue query row ----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_issue_query_is_saved_and_the_host_is_asked_again(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    // This provider takes no extra query: the palette says so instead of opening a field.
    run(cx, window, "palette.hosting_edit_issue_query");
    assert!(!dialog_open(cx, window));
    assert!(
        notice(cx, &ws).to_lowercase().contains("no extra query"),
        "{}",
        notice(cx, &ws)
    );
    // The query row of a Jira / Azure / Trello source opens this field: its text is saved for the repository.
    let h = hosting(cx, &ws);
    let asked = host.saw("issues");
    cx.update_window(window, |_, w, cx| {
        h.update(cx, |h, cx| h.edit_issue_query(w, cx))
    })
    .unwrap();
    assert_eq!(form(cx).read_with(cx, |f, _| f.spec().fields.len()), 1);
    type_into(cx, window, 0, "project = ABC");
    submit(cx, window);
    assert!(
        notice(cx, &ws).contains("project = ABC"),
        "{}",
        notice(cx, &ws)
    );
    wait_until(cx, "the host asked again", |_| host.saw("issues") > asked);
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let state = gitpoulpi_session::RepoState::load(&path).unwrap();
    assert_eq!(
        state.issues_source.and_then(|s| s.filter).as_deref(),
        Some("project = ABC")
    );
    // An empty field clears it.
    cx.update_window(window, |_, w, cx| {
        h.update(cx, |h, cx| h.edit_issue_query(w, cx))
    })
    .unwrap();
    type_into(cx, window, 0, "");
    submit(cx, window);
    assert!(notice(cx, &ws).contains("cleared"), "{}", notice(cx, &ws));
}

// -- push for review ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn push_for_review_is_for_gerrit_and_the_pick_pushes_head_to_the_review_ref(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    // The linked project is not a Gerrit one: the palette says so and opens nothing.
    run(cx, window, "palette.hosting_push_for_review");
    assert!(!dialog_open(cx, window));
    assert!(
        notice(cx, &ws).to_lowercase().contains("gerrit"),
        "{}",
        notice(cx, &ws)
    );
    // The list of target branches (what the listed requests already target) and the push it starts.
    let h = hosting(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        h.update(cx, |h, cx| h.push_for_review(w, cx))
    })
    .unwrap();
    assert_eq!(chooser_labels(cx), vec!["main".to_string()]);
    choose(cx, window, "main");
    wait_until(cx, "the review ref on the remote", |_| {
        hosting_common::refs::remote_has(&repo, "refs/for/main")
    });
}

fn drawn(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &'static str) -> bool {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
    gpui_kit::VisualTestContext::from_window(window, cx)
        .debug_bounds(sel)
        .is_some()
}

#[gpui_kit::test]
fn a_note_s_conversation_takes_the_window_with_its_opening_entry_and_reply(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let mut host = Host::new();
    let v = vault(&mut host);
    let (window, ws) = open_local(cx, &repo, &host, &v);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.item().is_some_and(|v| {
                *v.read(cx).phase() == gitpoulpi_desktop::panels::item::Phase::Ready
            })
        })
    });
    // The terminal UI's item view: the whole window, no Refs, no right pane, no toolbar.
    assert!(!drawn(cx, window, "pane-refs"), "the Refs pane is hidden");
    assert!(!drawn(cx, window, "pane-right"), "the right pane is hidden");
    // The description is the timeline's first entry, with its Reply.
    assert!(drawn(cx, window, "item-opening"));
    let at = gpui_kit::VisualTestContext::from_window(window, cx)
        .debug_bounds("item-opening-reply")
        .expect("Reply on the opening entry")
        .center();
    let mut vcx = gpui_kit::VisualTestContext::from_window(window, cx);
    let m = gpui_kit::Modifiers::default();
    vcx.simulate_mouse_move(at, None, m);
    vcx.simulate_event(gpui_kit::MouseDownEvent {
        position: at,
        modifiers: m,
        button: gpui_kit::MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    vcx.simulate_event(gpui_kit::MouseUpEvent {
        position: at,
        modifiers: m,
        button: gpui_kit::MouseButton::Left,
        click_count: 1,
    });
    cx.run_until_parked();
    let (text, body) = ws.read_with(cx, |ws, cx| {
        let v = ws.item().unwrap().read(cx);
        (
            v.composer_text(cx),
            v.page()
                .map(|p| p.header.body.text.clone())
                .unwrap_or_default(),
        )
    });
    let first = body.lines().next().unwrap_or_default();
    assert!(
        text.starts_with(&format!("> {first}")),
        "Reply quotes the description: {text:?}"
    );
}

/// The New issue form of a notes folder given relative to the repository, as the terminal UI's: the
/// heading names the profile and the folder read against the repository, the form has no "Create on"
/// button (a folder has no web form) and keeps the footer keys.
///
/// Falsified: with the seed's project left as typed the heading reads `notes -> docs/issues`; with the Web
/// button always drawn `form-tool-web` is drawn.
#[gpui_kit::test]
fn the_new_issue_form_of_a_relative_notes_folder_names_it_from_the_repository(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg;
    let repo = repo();
    let host = Host::new();
    std::fs::create_dir_all(repo.root().join("docs").join("issues")).unwrap();
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let state = gitpoulpi_session::RepoState {
        issues_source: Some(gitpoulpi_session::IssuesSource {
            integration: "notes".into(),
            project: "docs/issues".into(),
            filter: None,
        }),
        ..Default::default()
    };
    state.save(&path).unwrap();
    let (window, _ws) = open_with(cx, &repo, &host, false, vec![profile(), notes()]);
    run(cx, window, "palette.hosting_create_issue");
    let folder = gitpoulpi_hosting::resolve_local_folder(repo.root(), "docs/issues");
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.spec().intro.clone()),
        vec![format!("notes \u{2192} {}", folder.to_string_lossy())]
    );
    assert!(!drawn(cx, window, "form-tool-web"));
    assert!(form(cx)
        .read_with(cx, |f, _| f.hint_line())
        .contains(msg::issue_form::HINT_WEB.get()));
}

// -- the New issue form ---------------------------------------------------------------------------------------------

/// A notes folder linked relative to the repository is read against the repository root, as the terminal
/// UI's form: the Status choices are asked of that folder (not of the app's working directory, where it is
/// "No such file or directory"), and the form's head names the profile and the folder.
///
/// Falsified: with the seed keeping the relative folder, the host is asked for `notes` (red).
#[gpui_kit::test]
fn a_relative_notes_folder_is_read_against_the_repository_in_the_new_issue_form(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    std::fs::create_dir_all(repo.root().join("notes")).unwrap();
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let state = gitpoulpi_session::RepoState {
        issues_source: Some(gitpoulpi_session::IssuesSource {
            integration: "notes".into(),
            project: "notes".into(),
            filter: None,
        }),
        ..Default::default()
    };
    state.save(&path).unwrap();
    let mut notes = notes();
    notes.name = "Notes".into();
    let (window, _ws) = open_with(cx, &repo, &host, false, vec![profile(), notes]);
    run(cx, window, "palette.hosting_create_issue");
    assert!(dialog_open(cx, window));
    let folder = gitpoulpi_hosting::resolve_local_folder(repo.root(), "notes")
        .to_string_lossy()
        .into_owned();
    let intro = form(cx).read_with(cx, |f, _| f.spec().intro.clone());
    assert_eq!(intro, vec![format!("Notes \u{2192} {folder}")]);
    let asked = format!("issue_options {folder}");
    wait_until(cx, "the choices of the folder", |_| {
        host.calls().contains(&asked)
    });
}

// -- picking the provider -------------------------------------------------------------------------------------------

/// Picking a notes profile in the ISSUES provider list links its folder at once, as the terminal UI's
/// picker (`hosting_ui/picker.rs`, "a folder source is its profile's folder: nothing to pick"): no
/// "Select repository..." step, the status line says where the issues come from.
///
/// Falsified: with `apply_provider` treating a folder profile as a host profile, the source is stored
/// with no project and the status line asks to pick a repository (red).
#[gpui_kit::test]
fn picking_a_notes_profile_links_its_folder_without_a_repository_step(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg;
    let repo = repo();
    let host = Host::new();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("notes").to_string_lossy().into_owned();
    let mut notes = notes();
    notes.url = folder.clone();
    let (window, ws) = open_with(cx, &repo, &host, false, vec![profile(), notes]);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let field = v
        .debug_bounds("hosting-field-1-1")
        .expect("the ISSUES provider field");
    v.simulate_click(field.center(), gpui_kit::Modifiers::default());
    v.run_until_parked();
    let combo = hosting(cx, &ws)
        .read_with(cx, |h, _| h.combo().cloned())
        .expect("the provider list");
    let at = combo
        .read_with(cx, |c, _| {
            c.rows().iter().position(|r| r.label.contains("notes"))
        })
        .expect("the notes profile is listed");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for _ in 0..3 {
        v.update(|w, _| w.refresh());
        v.run_until_parked();
    }
    let row = v
        .debug_bounds(Box::leak(
            format!("hosting-combo-row-{at}").into_boxed_str(),
        ))
        .expect("the notes row is drawn");
    v.simulate_click(row.center(), gpui_kit::Modifiers::default());
    v.run_until_parked();
    let stored = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(repo.root()),
    )
    .ok()
    .and_then(|s| s.issues_source);
    assert_eq!(
        stored.map(|s| (s.integration, s.project)),
        Some(("notes".to_string(), folder.clone()))
    );
    let said = cx.update(|cx| {
        gitpoulpi_desktop::commands::status::notice(cx)
            .map(|n| n.text)
            .unwrap_or_default()
    });
    assert_ne!(said, msg::hosting_ui::ISSUES_PICK_REPO.get());
    assert_eq!(said, msg::hosting_ui::issues_come_from(&folder));
}
