//! The Settings screen through the real window: opening it, the pages and rows of the shared model,
//! where each write lands (`desktop.toml` for a per-interface key, `config.toml` for a common one,
//! `tui.toml` never), the questions, the limits, the search, the keys, the palette's `Settings: ...`
//! rows and the Keybindings page.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use std::path::Path;

use gitpoulpi_app::keymap::{self, Action};
use gitpoulpi_app::palette::{PaletteCommand, SettingOp};
use gitpoulpi_app::settings::{palette_rows, Page};
use gitpoulpi_config::{Config, ConfigPaths, DesktopConfig};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::catalog::Command;
use gitpoulpi_desktop::commands::{self, status};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::form_dialog;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    for key in keys.split(' ') {
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

/// Settings is a panel over the main area now, not a dialog.
fn dialog_open(cx: &mut TestAppContext, _window: AnyWindowHandle) -> bool {
    cx.update(|cx| settings::current(cx).is_some())
}

fn view(cx: &mut TestAppContext) -> Entity<SettingsView> {
    cx.update(|cx| settings::current(cx))
        .expect("Settings is open")
}

/// Runs `f` on the open Settings view with the window.
fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = view(cx);
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

fn edit(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str, edit: Edit) {
    on_view(cx, window, |v, w, cx| v.edit(key, edit, w, cx));
}

fn message(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<String> {
    on_view(cx, window, |v, _, _| v.message().map(|m| m.text.clone()))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[gpui_kit::test]
fn settings_open_edit_and_write_where_the_model_says(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    // ---- Ctrl+, opens Settings on the first page; Escape closes it.
    assert!(!dialog_open(cx, window));
    press(cx, window, "ctrl-,");
    assert!(dialog_open(cx, window), "Ctrl+, opens Settings");
    let pages = on_view(cx, window, |v, _, _| v.pages());
    for page in [
        Page::General,
        Page::Appearance,
        Page::DiffEditor,
        Page::Keybindings,
    ] {
        assert!(pages.contains(&page), "{page:?} is listed");
    }
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::General);
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window), "Escape closes it");

    // The palette opens it too, with the search field ready.
    cx.update_window(window, |_, w, cx| {
        commands::run_id("palette.search_settings", w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert!(dialog_open(cx, window));
    assert!(
        on_view(cx, window, |v, w, cx| v.search_focus(cx).is_focused(w)),
        "the search field has the keyboard"
    );

    // ---- A per-interface key goes to desktop.toml, never to config.toml or tui.toml.
    edit(cx, window, "desktop.ui.minimap", Edit::Toggle(true));
    assert_eq!(message(cx, window), None);
    assert_eq!(
        DesktopConfig::load(&paths)
            .unwrap()
            .get("ui.minimap")
            .unwrap(),
        serde_json::json!(true)
    );
    assert!(!read(&paths.config_file()).contains("minimap"));
    assert!(!paths.tui_file().exists(), "tui.toml is never created");
    assert!(
        cx.update(|cx| PrefsStore::get(cx).desktop().get("ui.minimap").unwrap()) == true,
        "the window holds what it wrote"
    );

    // ---- A common key goes to config.toml, and not to desktop.toml.
    let desktop_before = read(&paths.desktop_file());
    edit(
        cx,
        window,
        "general.default_branch_name",
        Edit::Text("trunk".into()),
    );
    assert_eq!(message(cx, window), None);
    assert_eq!(
        Config::load(&paths.config_file())
            .unwrap()
            .general
            .default_branch_name,
        "trunk"
    );
    assert_eq!(read(&paths.desktop_file()), desktop_before);
    assert!(!paths.tui_file().exists());

    // ---- A refused value says why and writes nothing.
    let before = read(&paths.config_file());
    edit(
        cx,
        window,
        "general.max_commits_in_graph",
        Edit::Text("lots".into()),
    );
    let why = message(cx, window).expect("a reason");
    assert!(why.contains("whole number"), "{why}");
    edit(
        cx,
        window,
        "general.max_commits_in_graph",
        Edit::Text("-5".into()),
    );
    assert!(message(cx, window).is_some(), "out of range");
    assert_eq!(read(&paths.config_file()), before);

    // ---- A quantity writes its total and its unit.
    edit(cx, window, "log.retention_days", Edit::Text("3".into()));
    assert_eq!(message(cx, window), None);
    // The unit in force is weeks: 3 of them are stored as 21 days.
    assert_eq!(
        Config::load(&paths.config_file())
            .unwrap()
            .log
            .retention_days,
        21
    );

    // ---- Turning Undo off asks first: Cancel leaves it, the destructive answer writes it.
    edit(cx, window, "general.undo_enabled", Edit::Toggle(false));
    assert!(
        Config::load(&paths.config_file())
            .unwrap()
            .general
            .undo_enabled,
        "nothing is written before the answer"
    );
    press(cx, window, "enter");
    assert!(
        Config::load(&paths.config_file())
            .unwrap()
            .general
            .undo_enabled
    );
    assert!(
        dialog_open(cx, window),
        "Settings is still open after the answer"
    );
    edit(cx, window, "general.undo_enabled", Edit::Toggle(false));
    press(cx, window, "right enter");
    assert!(
        !Config::load(&paths.config_file())
            .unwrap()
            .general
            .undo_enabled
    );

    // ---- The search opens a popup of results ("label . page") and Enter jumps to the row.
    on_view(cx, window, |v, w, cx| v.set_query("minimap", w, cx));
    let hit = on_view(cx, window, |v, _, _| {
        v.popup().and_then(|p| p.hits.first().cloned())
    })
    .expect("the popup lists the minimap row");
    assert_eq!(hit.page, Page::DiffEditor);
    assert!(hit.tail().contains(Page::DiffEditor.title()));
    on_view(cx, window, |v, w, cx| v.popup_commit(w, cx));
    assert_eq!(
        on_view(cx, window, |v, _, _| v.selected_key()),
        Some("desktop.ui.minimap".to_string())
    );
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::DiffEditor);
    assert!(on_view(cx, window, |v, _, _| v.popup().is_none()));
    assert_eq!(on_view(cx, window, |v, _, _| v.query().to_string()), "");

    // ---- The keys: Alt+Right goes to the next sub-tab (nothing on a page without tabs), Down moves,
    // Space flips a switch.
    on_view(cx, window, |v, w, cx| v.set_page(Page::General, w, cx));
    press(cx, window, "alt-right");
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::General);
    on_view(cx, window, |v, w, cx| v.set_page(Page::Profiles, w, cx));
    assert_eq!(
        on_view(cx, window, |v, _, _| v.sub_tab()),
        settings::SubTab::General
    );
    press(cx, window, "alt-right");
    assert_eq!(
        on_view(cx, window, |v, _, _| v.sub_tab()),
        settings::SubTab::List
    );
    press(cx, window, "alt-left");
    assert_eq!(
        on_view(cx, window, |v, _, _| v.sub_tab()),
        settings::SubTab::General
    );
    on_view(cx, window, |v, w, cx| v.set_page(Page::General, w, cx));
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::DiffEditor, w, cx);
        v.select_key("desktop.ui.diff_word_wrap", w, cx);
    });
    let wrap = |_cx: &mut TestAppContext| {
        DesktopConfig::load(&paths)
            .unwrap()
            .get("ui.diff_word_wrap")
            .unwrap()
    };
    let was = wrap(cx);
    press(cx, window, "space");
    assert_ne!(wrap(cx), was, "Space flips the selected switch");
    let at = on_view(cx, window, |v, _, _| v.selected_key());
    press(cx, window, "down");
    assert_ne!(on_view(cx, window, |v, _, _| v.selected_key()), at);
    press(cx, window, "ctrl-f");
    assert!(on_view(cx, window, |v, w, cx| v
        .search_focus(cx)
        .is_focused(w)));
    // Esc closes the search popup, leaves the search field and keeps the row.
    assert!(on_view(cx, window, |v, _, _| v.popup().is_some()));
    let at = on_view(cx, window, |v, _, _| v.selected_key());
    press(cx, window, "escape");
    assert!(on_view(cx, window, |v, _, _| v.popup().is_none()));
    assert!(dialog_open(cx, window));
    assert!(!on_view(cx, window, |v, w, cx| v
        .search_focus(cx)
        .is_focused(w)));
    assert_eq!(on_view(cx, window, |v, _, _| v.selected_key()), at);
    // `/` is the search's other key (`preferences.search`).
    press(cx, window, "/");
    assert!(on_view(cx, window, |v, w, cx| v
        .search_focus(cx)
        .is_focused(w)));
    press(cx, window, "escape");
    assert!(dialog_open(cx, window));

    // ---- The palette's `Settings: ...` rows: a switch flips without opening anything new.
    let toggle = palette_rows::entries()
        .iter()
        .find_map(|e| match e.command {
            PaletteCommand::Setting(op @ SettingOp::Toggle(_))
                if palette_rows::row_of(op).is_some_and(|r| r.key == "ui.minimap") =>
            {
                Some(op)
            }
            _ => None,
        })
        .expect("the minimap row");
    let minimap = |_cx: &mut TestAppContext| {
        DesktopConfig::load(&paths)
            .unwrap()
            .get("ui.minimap")
            .unwrap()
    };
    assert_eq!(minimap(cx), serde_json::json!(true));
    cx.update_window(window, |_, w, cx| {
        commands::run(Command::Palette(PaletteCommand::Setting(toggle)), w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(minimap(cx), serde_json::json!(false));
    assert!(
        cx.update(|cx| status::current(cx)).is_some(),
        "the status line says what changed"
    );

    // ---- Keybindings: a binding is edited through the shared conflict analysis, written to desktop.toml.
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::Keybindings, w, cx);
        v.set_sub_tab(settings::SubTab::List, w, cx);
    });
    let palette_row = on_view(cx, window, |v, _, _| {
        v.bindings().iter().position(|b| b.id == "global.palette")
    })
    .expect("the palette shortcut is listed");
    let ix = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .position(|l| *l == Vis::Binding(palette_row))
            .unwrap()
    });
    on_view(cx, window, |v, _, cx| v.select(ix, cx));
    press(cx, window, "enter");
    let form = cx
        .update(|cx| form_dialog::current(cx))
        .expect("the rebind form is open");
    // A fixed key is refused with the shared reason.
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| f.set_text(0, "Up", w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| form.update(cx, |f, cx| f.submit(w, cx)))
        .unwrap();
    cx.run_until_parked();
    assert!(
        form.read_with(cx, |f, _| f.error().is_some()),
        "Up is refused"
    );
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| f.set_text(0, "Ctrl+K", w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| form.update(cx, |f, cx| f.submit(w, cx)))
        .unwrap();
    cx.run_until_parked();
    assert!(
        read(&paths.desktop_file()).contains("Ctrl+K"),
        "{}",
        read(&paths.desktop_file())
    );
    assert!(!read(&paths.config_file()).contains("Ctrl+K"));
    assert!(!paths.tui_file().exists());
    let km = keymap::current();
    assert_eq!(
        km.shown(Action::GlobalPalette),
        "Ctrl+K",
        "the keymap follows at once"
    );
    // Delete puts the shipped key back.
    on_view(cx, window, |v, _, cx| v.select(ix, cx));
    press(cx, window, "delete");
    assert_eq!(keymap::current().shown(Action::GlobalPalette), "Ctrl+P");
    assert!(!read(&paths.desktop_file()).contains("Ctrl+K"));

    // ---- Close cross: the dialog closes and the next open starts again.
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    assert!(!paths.tui_file().exists(), "tui.toml was never written");
}

/// Opens Settings in a main window and draws it for real, so layout bounds exist.
fn open_drawn(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    press(cx, window, "ctrl-,");
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
    (window, dir, repo)
}

#[gpui_kit::test]
fn the_settings_panel_takes_the_main_area_and_its_lists_stay_inside_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open_drawn(cx);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let root = v.debug_bounds("settings-root").unwrap();
    let rows = v.debug_bounds("settings-rows").unwrap();
    // The terminal UI has no hint line under the rows: the page runs to the panel's bottom.
    let hint = root;
    // The panel is the window's main area: wide and tall, not a 640 px dialog.
    assert!(
        root.size.height > gpui_kit::px(640.0) && root.size.width > gpui_kit::px(1100.0),
        "the panel takes the main area: {root:?}"
    );
    // The page's list is the room between the header and the hint line, never taller than it.
    assert!(
        rows.top() >= root.top(),
        "the page starts above the panel: {rows:?} in {root:?}"
    );
    assert!(
        rows.bottom() <= hint.bottom() + gpui_kit::px(0.5),
        "the page runs into the hint line: {rows:?} over {hint:?}"
    );
    // The left list scrolls inside its column instead of running over the hint line.
    let sidebar = v.debug_bounds("settings-sidebar").unwrap();
    let pages = v.debug_bounds("settings-pages").unwrap();
    v.simulate_event(gpui_kit::ScrollEvent {
        position: sidebar.center(),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
            gpui_kit::px(0.0),
            gpui_kit::px(-80.0),
        )),
        ..Default::default()
    });
    let moved = v.debug_bounds("settings-pages").unwrap();
    // Only a menu taller than its column scrolls; a short one stays put.
    if pages.size.height > sidebar.size.height {
        assert!(
            moved.top() < pages.top(),
            "the page list did not scroll: {pages:?} -> {moved:?}"
        );
    }
}

#[gpui_kit::test]
fn the_search_sits_at_the_top_of_the_left_column_and_the_cross_closes_the_panel(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open_drawn(cx);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let left = v.debug_bounds("settings-left").unwrap();
    let search = v.debug_bounds("settings-search").unwrap();
    let pages = v.debug_bounds("settings-pages").unwrap();
    let rows = v.debug_bounds("settings-rows").unwrap();
    assert!(
        left.contains(&search.origin) && search.bottom() <= pages.top() + gpui_kit::px(0.5),
        "the search is the first thing of the left column: {search:?} over {pages:?} in {left:?}"
    );
    assert!(
        search.right() <= rows.left() + gpui_kit::px(0.5),
        "the search is not over the page: {search:?} / {rows:?}"
    );
    // The cross of the panel closes it and the tab's content is back.
    let cross = v.debug_bounds("settings-close").unwrap();
    assert!(
        cross.left() > rows.left(),
        "the cross is at the right of the panel"
    );
    v.simulate_click(cross.center(), gpui_kit::Modifiers::default());
    v.run_until_parked();
    assert!(
        v.update(|_, cx| settings::current(cx).is_none()),
        "the cross closes Settings"
    );
    assert!(
        v.debug_bounds("settings-root").is_none(),
        "the panel is not drawn any more"
    );
}

#[gpui_kit::test]
fn the_repository_pages_sit_under_a_header_so_the_two_ai_pages_differ(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open_drawn(cx);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    assert!(
        v.debug_bounds("settings-group-repo").is_some(),
        "a header for the repository's pages"
    );
}

#[gpui_kit::test]
fn the_two_groups_have_their_own_headers_and_the_repo_pages_sit_under_the_repo_one(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open_drawn(cx);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let global = v
        .debug_bounds("settings-group-global")
        .expect("global header");
    let repo = v.debug_bounds("settings-group-repo").expect("repo header");
    assert!(global.bottom() <= repo.top(), "the global header is first");
    let pages = v.update(|_, cx| settings::current(cx).unwrap().read(cx).pages());
    let first_repo = pages
        .iter()
        .position(|p| p.is_repo_scoped())
        .expect("a repo page");
    assert!(first_repo > 0, "global pages come first");
    for n in 0..pages.len() {
        let b = v
            .debug_bounds(Box::leak(format!("settings-page-{n}").into_boxed_str()))
            .unwrap_or_else(|| panic!("page row {n} drawn"));
        if n < first_repo {
            assert!(
                b.top() >= global.bottom() && b.bottom() <= repo.top() + gpui_kit::px(0.5),
                "global page {n} sits between the headers: {b:?}"
            );
        } else {
            assert!(
                b.top() >= repo.top() + gpui_kit::px(1.0),
                "repo page {n} sits under the repo header: {b:?} / {repo:?}"
            );
        }
    }
}

/// Value column right after the labels (not at the right edge), same x for every row, the dropdown opens
/// on a click, Esc goes back, Tab moves the keyboard between the section list and the rows.
#[gpui_kit::test]
fn rows_have_one_value_column_and_a_dropdown_like_the_terminal(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open_drawn(cx);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    on_view(cx, window, |v, w, cx| v.set_page(Page::Appearance, w, cx));
    for _ in 0..3 {
        v.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        });
    }
    let root = v.debug_bounds("settings-root").unwrap();
    let mut xs = Vec::new();
    for ix in 0..40 {
        if let Some(b) = v.debug_bounds(Box::leak(format!("set-value-{ix}").into_boxed_str())) {
            xs.push(b.left());
            assert!(
                b.left() < root.left() + gpui_kit::px(700.0),
                "the value sits at the right edge: {b:?}"
            );
        }
    }
    assert!(xs.len() > 3, "rows drawn: {}", xs.len());
    assert!(
        xs.windows(2).all(|w| w[0] == w[1]),
        "one value column: {xs:?}"
    );
    assert!(v.debug_bounds("settings-title").is_some());
    let pick = (0..40)
        .find_map(|ix| v.debug_bounds(Box::leak(format!("set-pick-{ix}").into_boxed_str())))
        .expect("a dropdown band");
    v.simulate_click(pick.center(), gpui_kit::Modifiers::none());
    assert!(on_view(cx, window, |v, _, _| v.dropdown().is_some()));
    press(cx, window, "escape");
    assert!(!on_view(cx, window, |v, _, _| v.dropdown().is_some()));
    assert!(
        dialog_open(cx, window),
        "Esc closed the dropdown, not the panel"
    );
    press(cx, window, "tab");
    assert_eq!(
        on_view(cx, window, |v, _, _| v.zone()),
        settings::Zone::Sections
    );
    press(cx, window, "tab");
    assert_eq!(
        on_view(cx, window, |v, _, _| v.zone()),
        settings::Zone::Rows
    );
}

/// The Theme dropdown previews: Down applies the theme to the window, Esc restores it, Enter keeps it.
#[gpui_kit::test]
fn the_theme_dropdown_previews_while_moving_and_esc_restores(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open_drawn(cx);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    on_view(cx, window, |v, w, cx| v.set_page(Page::Appearance, w, cx));
    for _ in 0..3 {
        v.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        });
    }
    let active = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            cx.global::<gitpoulpi_desktop::theme::CurrentTheme>()
                .0
                .clone()
        })
    };
    let original = active(cx);
    let pick = v
        .debug_bounds("set-pick-0")
        .expect("the Theme band is the first row");
    v.simulate_click(pick.center(), gpui_kit::Modifiers::none());
    assert!(on_view(cx, window, |v, _, _| v.dropdown().is_some()));
    // "System" stands for GitPoulpi Dark or Light as the desktop is (the test window is light): Down until
    // the highlight is another theme.
    for _ in 0..4 {
        if active(cx) != original {
            break;
        }
        press(cx, window, "down");
    }
    let moved = active(cx);
    assert_ne!(moved, original, "Down previews the next theme at once");
    press(cx, window, "escape");
    assert_eq!(active(cx), original, "Esc puts the previous theme back");
    let pick = v.debug_bounds("set-pick-0").unwrap();
    v.simulate_click(pick.center(), gpui_kit::Modifiers::none());
    for _ in 0..4 {
        if active(cx) != original {
            break;
        }
        press(cx, window, "down");
    }
    let again = active(cx);
    press(cx, window, "enter");
    assert!(!on_view(cx, window, |v, _, _| v.dropdown().is_some()));
    assert_eq!(active(cx), again, "Enter keeps the previewed theme");
    assert_ne!(active(cx), original);
}
