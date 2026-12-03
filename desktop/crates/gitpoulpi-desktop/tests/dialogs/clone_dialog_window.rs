//! The Clone dialog of the terminal UI on the desktop: one dialog with the sources on the left and the
//! destination, URL (or repository list), folder name, full path, options and footer on the right. Every
//! test performs the real gestures: clicks at the drawn bounds, typing into the focused field, key chords.

use crate::gesture_common;
use crate::tabs_common;

use std::path::Path;
use std::sync::Arc;

use gesture_common::*;
use gitpoulpi_desktop::app::tabs::store::SessionStore;
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::clone_view::{self, CloneView};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Entity, Pixels, TestAppContext, VisualTestContext,
};
use tabs_common::*;

fn home(cx: &mut TestAppContext) -> (Win, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let _ = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
        "home",
    );
    let outside = tempfile::tempdir().unwrap();
    let w = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some("home".into()),
            ..Launch::default()
        },
        dir,
    );
    (w, outside)
}

fn view(cx: &mut TestAppContext) -> Entity<CloneView> {
    cx.update(|cx| clone_view::current(cx))
        .expect("the Clone dialog is open")
}

fn bounds(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &'static str) -> Bounds<Pixels> {
    settle(cx, window);
    VisualTestContext::from_window(window, cx)
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("`{sel}` was not drawn"))
}

/// Clicks the element drawn as `sel`.
fn click(cx: &mut TestAppContext, w: &Win, sel: &'static str) {
    let at = bounds(cx, w.window, sel).center();
    click_at(cx, w.window, at, gpui_kit::Modifiers::default());
}

fn type_text(cx: &mut TestAppContext, w: &Win, sel: &'static str, text: &str) {
    click(cx, w, sel);
    cx.simulate_input(w.window, text);
    cx.run_until_parked();
}

fn set_where(cx: &mut TestAppContext, w: &Win, at: &Path) {
    let v = view(cx);
    let at = at.to_str().unwrap().to_string();
    cx.update_window(w.window, |_, win, cx| {
        v.update(cx, |v, cx| v.set_where(&at, win, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn dialog_open(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| clone_view::current(cx)).is_some()
}

#[gpui_kit::test]
fn the_clone_dialog_is_one_two_pane_dialog_with_the_terminal_uis_footer(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    w.run(cx, "global.clone");
    // One dialog: no form, no separate "Clone from..." list.
    assert!(cx
        .update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .is_none());
    let v = view(cx);
    assert_eq!(
        v.read_with(cx, |v, _| v.source_labels()),
        ["Clone with URL"]
    );
    for sel in [
        "clone-source-0",
        "clone-where",
        "clone-browse",
        "clone-url",
        "clone-name",
        "clone-full-path",
        "clone-shallow",
        "clone-sparse",
        "clone-go",
        "clone-cancel",
        "clone-hints",
    ] {
        assert!(drawn(cx, w.window, sel), "`{sel}` is part of the dialog");
    }
    // The sources are the left pane, the fields the right one; the footer is below both.
    let (source, url, hints) = (
        bounds(cx, w.window, "clone-source-0"),
        bounds(cx, w.window, "clone-url"),
        bounds(cx, w.window, "clone-hints"),
    );
    assert!(source.right() <= url.left(), "{source:?} {url:?}");
    assert!(hints.top() > url.bottom(), "{hints:?} {url:?}");
    assert_eq!(
        v.read_with(cx, |v, _| v.hint_line()),
        "Tab next \u{00b7} Enter clone \u{00b7} Ctrl+B browse \u{00b7} Alt+S sources \u{00b7} Ctrl+U clear field"
    );
}

#[gpui_kit::test]
fn typing_the_url_fills_the_folder_name_and_the_full_path(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let root = tempfile::tempdir().unwrap();
    w.run(cx, "global.clone");
    set_where(cx, &w, root.path());
    let v = view(cx);
    // Nothing typed: Clone is refused with its reason and the full path is empty.
    assert!(v.read_with(cx, |v, cx| v.plan(cx)).is_err());
    assert_eq!(v.read_with(cx, |v, cx| v.full_path(cx)), None);
    type_text(cx, &w, "clone-url", "https://host/owner/tools.git");
    let (url, _, name) = v.read_with(cx, |v, cx| v.values(cx));
    assert_eq!(url, "https://host/owner/tools.git");
    assert_eq!(name, "tools", "the folder name follows the URL");
    assert_eq!(
        v.read_with(cx, |v, cx| v.full_path(cx)),
        Some(root.path().join("tools"))
    );
    // An edited name is kept when the URL changes.
    click(cx, &w, "clone-name");
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, "mine");
    cx.run_until_parked();
    assert_eq!(v.read_with(cx, |v, cx| v.values(cx).2), "mine");
    assert_eq!(
        v.read_with(cx, |v, cx| v.full_path(cx)),
        Some(root.path().join("mine"))
    );
    click(cx, &w, "clone-url");
    cx.simulate_input(w.window, "x");
    cx.run_until_parked();
    assert_eq!(v.read_with(cx, |v, cx| v.values(cx).2), "mine");
    // Ctrl+U clears the field that has the keyboard (the URL).
    press(cx, w.window, "ctrl-u");
    assert_eq!(v.read_with(cx, |v, cx| v.values(cx).0), "");
}

#[gpui_kit::test]
fn the_clone_button_runs_a_clone_and_opens_it_in_a_tab(cx: &mut TestAppContext) {
    let (_keep, bare) = bare_remote();
    let (w, _o) = home(cx);
    let parent = tempfile::tempdir().unwrap();
    w.run(cx, "global.clone");
    set_where(cx, &w, parent.path());
    type_text(cx, &w, "clone-url", bare.to_str().unwrap());
    // A relative folder is refused: the button is off and a click does nothing.
    set_where(cx, &w, Path::new("relative"));
    click(cx, &w, "clone-go");
    assert!(dialog_open(cx), "Clone is off while the entry is unusable");
    set_where(cx, &w, parent.path());
    click(cx, &w, "clone-go");
    let dest = parent.path().join("remote");
    wait_until(cx, "the clone's tab", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
    assert!(dest.join(".git").exists() && dest.join("f1.txt").exists());
    assert!(!dialog_open(cx), "the dialog closed when the clone started");
}

#[gpui_kit::test]
fn an_existing_folder_is_asked_about_and_the_free_name_is_offered(cx: &mut TestAppContext) {
    let (_keep, bare) = bare_remote();
    let (w, _o) = home(cx);
    let parent = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(parent.path().join("remote")).unwrap();
    std::fs::write(parent.path().join("remote/file"), "x").unwrap();
    w.run(cx, "global.clone");
    set_where(cx, &w, parent.path());
    type_text(cx, &w, "clone-url", bare.to_str().unwrap());
    let v = view(cx);
    // The warning under the full path appears once the probe answered.
    wait_until(cx, "the destination probe", |cx| {
        v.update(cx, |_, cx| cx.notify());
        v.read_with(cx, |v, cx| v.warning(cx))
            == Some("warning: that folder exists and is not empty".to_string())
    });
    click(cx, &w, "clone-go");
    wait_until(cx, "the question", |cx| v.read_with(cx, |v, _| v.asking()));
    assert!(drawn(cx, w.window, "clone-ask-go"));
    // Esc goes back from the question, not out of the dialog.
    press(cx, w.window, "escape");
    assert!(!v.read_with(cx, |v, _| v.asking()));
    assert!(dialog_open(cx));
    click(cx, &w, "clone-go");
    wait_until(cx, "the question again", |cx| {
        v.read_with(cx, |v, _| v.asking())
    });
    click(cx, &w, "clone-ask-go");
    wait_until(cx, "the tab of the free name", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
    assert!(parent.path().join("remote-2/.git").exists());
    assert_eq!(w.names(cx), ["remote-2".to_string()]);
}

#[gpui_kit::test]
fn shallow_and_sparse_are_boxes_and_sparse_needs_directories(cx: &mut TestAppContext) {
    let (_keep, bare) = bare_remote();
    let (w, _o) = home(cx);
    let parent = tempfile::tempdir().unwrap();
    w.run(cx, "global.clone");
    set_where(cx, &w, parent.path());
    type_text(cx, &w, "clone-url", bare.to_str().unwrap());
    let v = view(cx);
    assert!(!drawn(cx, w.window, "clone-dirs"));
    // The shared box (`crate::check`), with an edge that shows unticked too.
    let box_size = gesture_common::size_of(cx, w.window, "check-clone-shallow");
    assert!(box_size.width >= gpui_kit::px(14.0), "{box_size:?}");
    click(cx, &w, "clone-shallow");
    assert!(v.read_with(cx, |v, _| v.is_shallow()));
    click(cx, &w, "clone-sparse");
    assert!(v.read_with(cx, |v, _| v.is_sparse()));
    assert!(
        drawn(cx, w.window, "clone-dirs"),
        "the directories field follows the box"
    );
    // Checked with no directory: refused, with the reason where the plan shows it.
    assert!(v.read_with(cx, |v, cx| v.plan(cx)).is_err());
    type_text(cx, &w, "clone-dirs", "docs");
    let (_, _, opts) = v.read_with(cx, |v, cx| v.plan(cx)).unwrap();
    assert!(
        opts.shallow_depth.is_some() && opts.sparse.is_some(),
        "{opts:?}"
    );
    click(cx, &w, "clone-go");
    wait_until(cx, "the clone", |cx| {
        let said = notice(cx);
        assert!(!said.contains("failed"), "{said}");
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
}

#[gpui_kit::test]
fn an_account_lists_its_repositories_by_owner_and_a_click_chooses_one(cx: &mut TestAppContext) {
    use gitpoulpi_config::{ConnectedUser, Integration, IntegrationKind};
    use gitpoulpi_link::hosting_task::fake::{project, FakeFactory};
    let (w, _o) = home(cx);
    let mut profile = Integration::new(
        "corp",
        IntegrationKind::GitlabSelfManaged,
        "https://gitlab.example.com",
    );
    profile.user = Some(ConnectedUser {
        login: "me".into(),
        name: String::new(),
        id: String::new(),
    });
    let mut factory = FakeFactory::new();
    factory.projects = vec![project("g/alpha"), project("g/beta"), project("me/mine")];
    cx.update(|cx| {
        gitpoulpi_desktop::hosting::testing::install(
            Arc::new(factory),
            Arc::new(move || vec![profile.clone()]),
            cx,
        )
    });
    let parent = tempfile::tempdir().unwrap();
    w.run(cx, "global.clone");
    set_where(cx, &w, parent.path());
    let v = view(cx);
    let labels = v.read_with(cx, |v, _| v.source_labels());
    assert!(
        labels[0].contains("URL") && labels[1].contains("GitLab"),
        "{labels:?}"
    );
    // Clicking the account shows its repositories: the URL field gives way to the search and the list.
    click(cx, &w, "clone-source-1");
    assert!(drawn(cx, w.window, "clone-search"));
    assert!(!drawn(cx, w.window, "clone-url"));
    wait_until(cx, "the repositories", |cx| {
        v.update(cx, |_, cx| cx.notify());
        !v.read_with(cx, |v, cx| v.repos(cx)).is_empty()
    });
    // The user's own repositories come first, then one section per owner.
    let names: Vec<String> = v
        .read_with(cx, |v, cx| v.repos(cx))
        .into_iter()
        .map(|p| p.full_name)
        .collect();
    assert_eq!(names, ["me/mine", "g/alpha", "g/beta"]);
    // The search narrows the list as it is typed.
    type_text(cx, &w, "clone-search", "bet");
    let names: Vec<String> = v
        .read_with(cx, |v, cx| v.repos(cx))
        .into_iter()
        .map(|p| p.full_name)
        .collect();
    assert_eq!(names, ["g/beta"]);
    // A click on the row chooses it: the clone URL and the folder name follow, and Clone is allowed.
    wait_until(cx, "the row", |cx| drawn(cx, w.window, "clone-repo-0"));
    click(cx, &w, "clone-repo-0");
    assert_eq!(
        v.read_with(cx, |v, _| v.chosen().map(str::to_string)),
        Some("g/beta".into())
    );
    assert_eq!(v.read_with(cx, |v, cx| v.values(cx).2), "beta");
    let (url, dest, _) = v.read_with(cx, |v, cx| v.plan(cx)).unwrap();
    assert_eq!(url, "https://gitlab.example.com/g/beta.git");
    assert_eq!(dest, parent.path().join("beta"));
    // Back on "Clone with URL" the chosen repository is forgotten.
    click(cx, &w, "clone-source-0");
    assert_eq!(v.read_with(cx, |v, _| v.chosen().map(str::to_string)), None);
    assert!(drawn(cx, w.window, "clone-url"));
}

#[gpui_kit::test]
fn the_keyboard_walks_the_sources_and_the_list(cx: &mut TestAppContext) {
    use gitpoulpi_config::{ConnectedUser, Integration, IntegrationKind};
    use gitpoulpi_link::hosting_task::fake::{project, FakeFactory};
    let (w, _o) = home(cx);
    let mut profile = Integration::new(
        "corp",
        IntegrationKind::GitlabSelfManaged,
        "https://gitlab.example.com",
    );
    profile.user = Some(ConnectedUser {
        login: "me".into(),
        name: String::new(),
        id: String::new(),
    });
    let mut factory = FakeFactory::new();
    factory.projects = vec![project("g/alpha"), project("g/beta")];
    cx.update(|cx| {
        gitpoulpi_desktop::hosting::testing::install(
            Arc::new(factory),
            Arc::new(move || vec![profile.clone()]),
            cx,
        )
    });
    let parent = tempfile::tempdir().unwrap();
    w.run(cx, "global.clone");
    set_where(cx, &w, parent.path());
    let v = view(cx);
    // Alt+S (the registry's `dialog.sources`) moves the keyboard to the sources; Down highlights the
    // account, Enter picks it and moves on to its search.
    press(cx, w.window, "alt-s");
    press(cx, w.window, "down");
    assert_eq!(v.read_with(cx, |v, _| v.source()), 1);
    press(cx, w.window, "enter");
    wait_until(cx, "the repositories", |cx| {
        v.update(cx, |_, cx| cx.notify());
        v.read_with(cx, |v, cx| v.repos(cx)).len() == 2
    });
    // Down in the search walks the list, Enter chooses the highlighted repository.
    press(cx, w.window, "down");
    press(cx, w.window, "enter");
    assert_eq!(
        v.read_with(cx, |v, _| v.chosen().map(str::to_string)),
        Some("g/beta".into())
    );
    // Up from the sources goes back to the URL form.
    press(cx, w.window, "alt-s");
    press(cx, w.window, "up");
    assert_eq!(v.read_with(cx, |v, _| v.source()), 0);
}

#[gpui_kit::test]
fn browse_opens_the_folder_picker_and_its_choice_fills_where_to_clone_to(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let tree = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tree.path().join("sub")).unwrap();
    w.run(cx, "global.clone");
    set_where(cx, &w, tree.path());
    click(cx, &w, "clone-browse");
    let picker = cx
        .update(|cx| gitpoulpi_desktop::folder_picker::current(cx))
        .expect("the folder picker opened");
    wait_until(cx, "the listing", |cx| {
        picker.read_with(cx, |p, _| p.loaded())
    });
    assert_eq!(
        picker.read_with(cx, |p, _| p.dir().to_path_buf()),
        tree.path()
    );
    // Down to the folder, Ctrl+S selects it.
    press(cx, w.window, "down");
    press(cx, w.window, "down");
    press(cx, w.window, "ctrl-s");
    cx.run_until_parked();
    let (_, at, _) = view(cx).read_with(cx, |v, cx| v.values(cx));
    assert_eq!(Path::new(&at), tree.path().join("sub"));
}

fn any_dialog(cx: &mut TestAppContext, w: &Win) -> bool {
    use gpui_kit::component::WindowExt as _;
    cx.update_window(w.window, |_, win, cx| win.has_active_dialog(cx))
        .unwrap()
}

fn install_account(
    cx: &mut TestAppContext,
    factory: gitpoulpi_link::hosting_task::fake::FakeFactory,
) {
    use gitpoulpi_config::{ConnectedUser, Integration, IntegrationKind};
    let mut profile = Integration::new(
        "corp",
        IntegrationKind::GitlabSelfManaged,
        "https://gitlab.example.com",
    );
    profile.user = Some(ConnectedUser {
        login: "me".into(),
        name: String::new(),
        id: String::new(),
    });
    cx.update(|cx| {
        gitpoulpi_desktop::hosting::testing::install(
            Arc::new(factory),
            Arc::new(move || vec![profile.clone()]),
            cx,
        )
    });
}

#[gpui_kit::test]
fn a_saved_list_shows_at_once_and_stays_with_a_note_when_the_refresh_fails(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_link::hosting_task::fake::{project, FakeFactory};
    let (w, _o) = home(cx);
    let mut factory = FakeFactory::new();
    factory.projects = vec![project("g/alpha")];
    install_account(cx, factory);
    w.run(cx, "global.clone");
    click(cx, &w, "clone-source-1");
    let v = view(cx);
    wait_until(cx, "the list and its end", |cx| {
        v.update(cx, |_, cx| cx.notify());
        !v.read_with(cx, |v, cx| v.repos(cx)).is_empty()
            && v.read_with(cx, |v, _| v.list_note()).is_none()
    });
    press(cx, w.window, "escape");
    assert!(!any_dialog(cx, &w));
    // The host is unreachable now: the copy saved by the first run still shows, and says why it is old.
    let mut failing = FakeFactory::new();
    failing.fail = Some(|| gitpoulpi_hosting::Error::Unsupported("offline".into()));
    install_account(cx, failing);
    w.run(cx, "global.clone");
    click(cx, &w, "clone-source-1");
    let v = view(cx);
    wait_until(cx, "the saved list with the failure note", |cx| {
        v.update(cx, |_, cx| cx.notify());
        v.read_with(cx, |v, cx| v.repos(cx).len()) == 1
            && v.read_with(cx, |v, _| v.list_note()).as_deref()
                == Some("saved list (refresh failed, see the Activity Log)")
    });
}

#[gpui_kit::test]
fn a_click_outside_is_ignored_while_the_form_holds_typed_work(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    w.run(cx, "global.clone");
    let outside = gpui_kit::Point::new(gpui_kit::px(2.0), gpui_kit::px(500.0));
    // Nothing typed: a click outside closes it.
    click_at(cx, w.window, outside, gpui_kit::Modifiers::default());
    assert!(
        !any_dialog(cx, &w),
        "an empty form closes on a click outside"
    );
    w.run(cx, "global.clone");
    type_text(cx, &w, "clone-url", "https://example.org/x.git");
    click_at(cx, w.window, outside, gpui_kit::Modifiers::default());
    assert!(any_dialog(cx, &w), "typed work is kept");
    press(cx, w.window, "escape");
    assert!(!any_dialog(cx, &w), "Esc is the terminal UI's Cancel");
}

#[gpui_kit::test]
fn the_radars_clone_opens_on_the_rows_account_with_its_project_chosen(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg;
    use gitpoulpi_link::hosting_task::fake::{project, FakeFactory};
    let (w, _o) = home(cx);
    let mut factory = FakeFactory::new();
    factory.projects = vec![project("g/alpha"), project("g/beta")];
    install_account(cx, factory);
    cx.update_window(w.window, |_, window, cx| {
        w.shell.update(cx, |s, cx| {
            s.clone_dialog_radar(
                "https://gitlab.example.com/g/beta.git",
                "corp",
                "g/beta",
                window,
                cx,
            )
        })
    })
    .unwrap();
    cx.run_until_parked();
    // The terminal's `with_target`: the account is the source, not "Clone with URL", and once its list has
    // landed the project is the chosen row, with the Radar's note under the dialog.
    let v = view(cx);
    assert!(drawn(cx, w.window, "clone-search"));
    wait_until(cx, "the project chosen", |cx| {
        v.update(cx, |_, cx| cx.notify());
        v.read_with(cx, |v, _| v.chosen().map(str::to_string)) == Some("g/beta".into())
    });
    assert_eq!(
        v.read_with(cx, |v, _| v.message().map(str::to_string)),
        Some(msg::radar::msg_clone_note("g/beta"))
    );
    let (url, _, _) = v.read_with(cx, |v, cx| v.plan(cx)).unwrap();
    assert_eq!(url, "https://gitlab.example.com/g/beta.git");
}

#[gpui_kit::test]
fn a_project_missing_from_the_list_leaves_the_search_on_it_and_says_so(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg;
    use gitpoulpi_link::hosting_task::fake::{project, FakeFactory};
    let (w, _o) = home(cx);
    let mut factory = FakeFactory::new();
    factory.projects = vec![project("g/alpha")];
    install_account(cx, factory);
    cx.update_window(w.window, |_, window, cx| {
        w.shell.update(cx, |s, cx| {
            s.clone_dialog_radar(
                "https://gitlab.example.com/g/gone.git",
                "corp",
                "g/gone",
                window,
                cx,
            )
        })
    })
    .unwrap();
    let v = view(cx);
    wait_until(cx, "the note", |cx| {
        v.update(cx, |_, cx| cx.notify());
        v.read_with(cx, |v, _| v.message().map(str::to_string))
            == Some(msg::clone::review_project_missing("g/gone"))
    });
    assert_eq!(v.read_with(cx, |v, _| v.chosen().map(str::to_string)), None);
}

/// The repository list follows the dialog's frame (the terminal's list grows with the window rect): a real
/// drag on the bottom right grip makes it smaller, then taller, by what the dialog lost or gained.
#[gpui_kit::test]
fn the_repository_list_follows_a_grip_drag(cx: &mut TestAppContext) {
    use gitpoulpi_link::hosting_task::fake::{project, FakeFactory};
    let (w, _o) = home(cx);
    {
        let v = VisualTestContext::from_window(w.window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1200.0)));
        v.run_until_parked();
    }
    let mut factory = FakeFactory::new();
    factory.projects = vec![project("g/alpha"), project("g/beta")];
    install_account(cx, factory);
    let parent = tempfile::tempdir().unwrap();
    w.run(cx, "global.clone");
    set_where(cx, &w, parent.path());
    click(cx, &w, "clone-source-1");
    let v = view(cx);
    wait_until(cx, "the repositories", |cx| {
        v.update(cx, |_, cx| cx.notify());
        !v.read_with(cx, |v, cx| v.repos(cx)).is_empty()
    });
    let px = gpui_kit::px;
    for (dx, dy) in [(-20.0, -60.0), (80.0, 200.0)] {
        let s0 = bounds(cx, w.window, "dialog-0");
        let l0 = bounds(cx, w.window, "clone-repo-list");
        let corner = bounds(cx, w.window, "dialog-grip-bottom-right-clone").center();
        drag(
            cx,
            w.window,
            corner,
            gpui_kit::Point::new(corner.x + px(dx), corner.y + px(dy)),
        );
        let s1 = bounds(cx, w.window, "dialog-0");
        let l1 = bounds(cx, w.window, "clone-repo-list");
        let (dw, dh) = (
            s1.size.width - s0.size.width,
            s1.size.height - s0.size.height,
        );
        assert!((dh - px(dy)).abs() <= px(2.0), "{s0:?} {s1:?}");
        assert!(
            ((l1.size.height - l0.size.height) - dh).abs() <= px(3.0),
            "the list's height follows: {l0:?} {l1:?}"
        );
        assert!(
            ((l1.size.width - l0.size.width) - dw).abs() <= px(3.0),
            "the list's width follows: {l0:?} {l1:?}"
        );
    }
}

/// `Ctrl+N` over the clone dialog badges its own controls and not the close cross, as the terminal's
/// `CloneDialog::nav_targets` does.
#[gpui_kit::test]
fn ctrl_n_badges_the_clone_dialogs_controls_but_not_its_cross(cx: &mut TestAppContext) {
    use crate::badges_common::{badge_at, cross_badged, keys_in, shown};
    let (w, _o) = home(cx);
    w.run(cx, "global.clone");
    assert!(dialog_open(cx));
    keys_in(cx, w.window, "ctrl-n");
    assert!(!shown(cx, w.window).is_empty(), "the controls wear badges");
    assert!(badge_at(cx, w.window, "clone-cancel").is_some());
    assert!(
        !cross_badged(cx, w.window),
        "the close cross wears no badge"
    );
}
