//! Settings and theme parity with the terminal UI, with real gestures: the global SSH & credentials page,
//! the search corpus, where the keyboard starts, the palette's `App: Theme...` and `App: Change Theme...`,
//! and the questions drawn as a row of buttons with no numbers.

use crate::gesture_common::{bounds, click_at, drawn, settle};
use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::picker;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::settings::{self, SettingsView, Zone};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, TestAppContext};

fn open(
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
    (window, dir, repo)
}

fn view(cx: &mut TestAppContext) -> Entity<SettingsView> {
    cx.update(|cx| settings::current(cx))
        .expect("Settings is open")
}

fn read<R>(cx: &mut TestAppContext, f: impl FnOnce(&SettingsView) -> R) -> R {
    let v = view(cx);
    cx.read(|cx| f(v.read(cx)))
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    for key in keys.split(' ') {
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        settle(cx, window);
    }
}

fn type_text(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input(text);
    v.run_until_parked();
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
}

/// The sidebar entry of `page` (its index among the pages listed).
fn page_entry(cx: &mut TestAppContext, page: Page) -> String {
    let n = read(cx, |v| v.pages().iter().position(|p| *p == page))
        .unwrap_or_else(|| panic!("{page:?} is listed"));
    format!("settings-page-{n}")
}

#[gpui_kit::test]
fn settings_opens_with_the_keyboard_on_the_page_list_and_down_walks_the_pages(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    press(cx, window, "ctrl-,");
    assert_eq!(read(cx, |v| v.zone()), Zone::Sections);
    assert_eq!(read(cx, |v| v.page()), Page::General);
    press(cx, window, "down");
    assert_eq!(
        read(cx, |v| v.page()),
        Page::Launcher,
        "Down moves the page list"
    );
}

#[gpui_kit::test]
fn the_global_ssh_page_lists_the_keys_and_its_two_buttons_ask_like_the_terminal(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    press(cx, window, "ctrl-,");
    let pages = read(cx, |v| v.pages());
    let at = pages
        .iter()
        .position(|p| *p == Page::Ssh)
        .expect("SSH listed");
    assert_eq!(
        pages[at - 1],
        Page::Profiles,
        "after Profiles, as the terminal UI"
    );
    let entry = page_entry(cx, Page::Ssh);
    click(cx, window, &entry);
    assert_eq!(read(cx, |v| v.page()), Page::Ssh);
    let keys: Vec<String> = read(cx, |v| {
        v.page_rows(Page::Ssh)
            .iter()
            .filter_map(|i| i.key.clone())
            .collect()
    });
    for key in [
        "ssh.private_key_path",
        "ssh.public_key_path",
        "ssh.key_type",
        "credentials.https_mode",
    ] {
        assert!(keys.iter().any(|k| k == key), "{key} in {keys:?}");
    }
    // The empty key path says "(not set)", as the terminal UI's value.
    let row = read(cx, |v| {
        v.page_rows(Page::Ssh)
            .iter()
            .find(|i| i.key.as_deref() == Some("ssh.private_key_path"))
            .map(|i| i.row.clone())
    })
    .unwrap();
    assert_eq!(
        settings::empty_text(&row),
        gitpoulpi_i18n::msg::settings_screen::NOT_SET.get()
    );
    // "Forget all usernames and passwords": the terminal UI's question, buttons and no numbers.
    let forget = read(cx, |v| {
        v.page_rows(Page::Ssh).iter().position(|i| {
            matches!(&i.row.control, Control::Buttons(b) if b[0].label
                == gitpoulpi_i18n::msg::settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS.get())
        })
    })
    .expect("the Forget row");
    let ix = read(cx, |v| {
        v.visible().iter().position(|x| {
            *x == settings::Vis::Item(
                v.pages().iter().position(|p| *p == Page::Ssh).unwrap(),
                forget,
            )
        })
    })
    .unwrap();
    click(cx, window, &format!("set-btn-{ix}-0"));
    let dialog = cx
        .update(|cx| dialogs::current(cx))
        .expect("the question is up");
    let (title, line, labels, buttons, focused) = cx.read(|cx| {
        let d = dialog.read(cx);
        (
            d.spec().title.clone(),
            d.spec().lines.first().cloned().unwrap_or_default(),
            d.spec()
                .choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>(),
            d.is_buttons(),
            d.highlighted(),
        )
    });
    let label = gitpoulpi_i18n::msg::settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS.get();
    assert_eq!(title, label);
    assert_eq!(
        line,
        gitpoulpi_i18n::msg::settings_screen::confirm_action(label)
    );
    assert_eq!(
        labels,
        [gitpoulpi_i18n::msg::settings_screen::CANCEL.get(), label]
    );
    assert!(buttons, "a row of buttons, no numbers");
    assert_eq!(focused, Some(0), "Cancel has the focus, as the terminal UI");
    press(cx, window, "escape");
    let open = cx
        .update_window(window, |_, w, cx| {
            use gpui_kit::component::WindowExt as _;
            w.has_active_dialog(cx)
        })
        .unwrap();
    assert!(!open, "Esc closes it");
}

#[gpui_kit::test]
fn the_search_finds_the_rows_the_terminal_ui_finds(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    press(cx, window, "ctrl-,");
    click(cx, window, "settings-search");
    type_text(cx, window, "private key");
    let hits: Vec<(String, Page)> = read(cx, |v| {
        v.popup()
            .map(|p| p.hits.iter().map(|h| (h.label.clone(), h.page)).collect())
            .unwrap_or_default()
    });
    let pages: Vec<Page> = hits.iter().map(|(_, p)| *p).collect();
    assert_eq!(hits.len(), 5, "{hits:?}");
    assert_eq!(
        pages.iter().filter(|p| **p == Page::Ssh).count(),
        2,
        "both key paths"
    );
    assert!(
        pages.contains(&Page::AgentsMcp),
        "the MCP key path, found by its description although TLS is off: {hits:?}"
    );
    assert!(drawn(cx, window, "set-popup-row-4"));
    // The Radar block's controls are found by name, as the terminal UI lists them.
    press(cx, window, "escape");
    click(cx, window, "settings-search");
    type_text(
        cx,
        window,
        gitpoulpi_i18n::msg::radar_settings::REVIEW_REQUESTS.get(),
    );
    let radar = read(cx, |v| {
        v.popup()
            .is_some_and(|p| p.hits.iter().any(|h| h.page == Page::Integrations))
    });
    assert!(radar, "the Radar's Review requests is found");
}

#[gpui_kit::test]
fn app_theme_opens_settings_on_the_theme_row(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    // The palette row, run as Enter on it runs it.
    press(cx, window, "ctrl-p");
    type_text(cx, window, "App: Theme...");
    let row = cx
        .update(|cx| picker::current(cx))
        .and_then(|p| cx.read(|cx| p.read(cx).selected_label()));
    assert_eq!(
        row.as_deref(),
        Some(gitpoulpi_i18n::msg::palette::APP_THEME.get())
    );
    press(cx, window, "enter");
    settle(cx, window);
    let list = cx
        .update(|cx| picker::current(cx))
        .is_some_and(|p| cx.read(|cx| p.read(cx).segment().is_some()));
    assert!(!list, "no theme list");
    assert_eq!(read(cx, |v| v.page()), Page::Appearance);
    assert_eq!(read(cx, |v| v.zone()), Zone::Rows);
    assert_eq!(
        read(cx, |v| v.selected_key()),
        Some("desktop.ui.theme".to_string())
    );
}

#[gpui_kit::test]
fn the_theme_list_has_system_the_filters_the_chips_and_the_key_line(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    press(cx, window, "ctrl-p");
    type_text(cx, window, "Change Theme");
    press(cx, window, "enter");
    settle(cx, window);
    let p = cx.update(|cx| picker::current(cx)).expect("the theme list");
    let terminal = gitpoulpi_config::theme::preset("terminal")
        .expect("the terminal preset")
        .name;
    let (first, title, segment, footer, has_terminal) = cx.read(|cx| {
        let p = p.read(cx);
        (
            p.rows().first().map(|r| r.label.to_string()),
            p.title_text(),
            p.segment(),
            p.footer_text().map(|t| t.to_string()),
            p.rows()
                .iter()
                .any(|r| r.label.as_ref() == terminal.as_str()),
        )
    });
    // The 16-colour `terminal` preset is not offered by the desktop (the terminal UI keeps it).
    assert!(
        !has_terminal,
        "the palette's theme list leaves out {terminal}"
    );
    let n = gitpoulpi_config::theme::desktop_presets().len() + 1;
    assert_eq!(
        first.as_deref(),
        Some(gitpoulpi_i18n::msg::desktop::THEME_SYSTEM.get())
    );
    assert_eq!(
        title,
        gitpoulpi_i18n::msg::overlays::change_theme_title(n as u64, n as u64)
    );
    assert_eq!(segment, Some(0), "All");
    assert!(footer.unwrap_or_default().contains("Alt+1-4"));
    assert!(drawn(cx, window, "picker-segments"));
    assert!(drawn(cx, window, "pick-seg-3"), "All, Dark, Light, Colored");
    assert!(
        drawn(cx, window, "pick-chips-1"),
        "a preset shows its colours"
    );
    // Tab: Dark; System is only under All.
    press(cx, window, "tab");
    let (segment, has_system, shown) = cx.read(|cx| {
        let p = p.read(cx);
        (
            p.segment(),
            p.rows()
                .iter()
                .any(|r| r.label.as_ref() == gitpoulpi_i18n::msg::desktop::THEME_SYSTEM.get()),
            p.rows().len(),
        )
    });
    assert_eq!(segment, Some(1));
    assert!(!has_system);
    assert!(shown < n);
    // Alt+3: Light; a click on the first button: All again.
    press(cx, window, "alt-3");
    assert_eq!(cx.read(|cx| p.read(cx).segment()), Some(2));
    click(cx, window, "pick-seg-0");
    assert_eq!(cx.read(|cx| p.read(cx).segment()), Some(0));
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn the_sparse_page_shows_its_start_button_greyed_until_a_folder_is_typed(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    press(cx, window, "ctrl-,");
    let entry = page_entry(cx, Page::SparseCheckout);
    click(cx, window, &entry);
    settle(cx, window);
    let ix = read(cx, |v| {
        let p = v
            .pages()
            .iter()
            .position(|p| *p == Page::SparseCheckout)
            .unwrap();
        let rows = v.page_rows(Page::SparseCheckout);
        let i = rows
            .iter()
            .position(|i| matches!(i.row.control, Control::Buttons(_)) && i.row.coming.is_some())?;
        v.visible()
            .iter()
            .position(|x| *x == settings::Vis::Item(p, i))
    })
    .expect("the greyed Start row");
    assert!(
        drawn(cx, window, &format!("set-btn-{ix}-0")),
        "the button is drawn, disabled, beside the reason"
    );
}

#[gpui_kit::test]
fn connect_opens_the_form_in_the_detail_pane_and_esc_closes_it(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::form_dialog;
    use gpui_kit::component::WindowExt as _;
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    press(cx, window, "ctrl-,");
    let entry = page_entry(cx, Page::Integrations);
    click(cx, window, &entry);
    settle(cx, window);
    // The Connect button of the product shown (GitHub, no profile yet).
    let ix = read(cx, |v| {
        let p = v
            .pages()
            .iter()
            .position(|p| *p == Page::Integrations)
            .unwrap();
        let rows = v.page_rows(Page::Integrations);
        let i = rows.iter().position(|i| {
            matches!(&i.row.control, Control::Buttons(b)
                if b[0].label == gitpoulpi_i18n::msg::integrations::CONNECT.get())
        })?;
        v.visible()
            .iter()
            .position(|x| *x == settings::Vis::Item(p, i))
    })
    .expect("the Connect button");
    click(cx, window, &format!("set-btn-{ix}-0"));
    settle(cx, window);
    let dialog = cx
        .update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap();
    assert!(!dialog, "no modal: the form is in the page");
    assert!(
        drawn(cx, window, "int-inline-form"),
        "the form is in the detail pane"
    );
    assert!(
        drawn(cx, window, "settings-integrations"),
        "the page stays around it"
    );
    let inline = cx
        .update(|cx| form_dialog::current(cx))
        .is_some_and(|f| cx.read(|cx| f.read(cx).is_inline()));
    assert!(inline);
    // The empty state's Connect button carries the strip's action too: it goes with the other rows, and
    // the form is not drawn a second time under it (falsified: a click on Connect showed the form twice,
    // the button between them).
    assert!(
        !drawn(cx, window, &format!("set-btn-{ix}-0")),
        "one form, no Connect button under it"
    );
    // The form has no title of its own: its first label starts at the form's padding, the one blank
    // line the terminal UI leaves under "+ Add profile" (falsified: the empty title row and its gap
    // pushed it 50 px down).
    let form = bounds(cx, window, "int-inline-form");
    let label = bounds(cx, window, "form-label-0");
    assert!(
        label.top() - form.top() <= gpui_kit::px(16.0),
        "no blank title row: {form:?} {label:?}"
    );
    // The terminal UI's form: the scopes line in the warning colour under the fields, the "Generate a
    // token" button under it (GitHub needs no host: it opens on github.com), then Connect before Cancel at
    // the left, Connect greyed while there is no token and no reason line until a try.
    let f = cx.update(|cx| form_dialog::current(cx)).expect("the form");
    let scopes = cx.read(|cx| f.read(cx).message_line(cx));
    assert!(
        scopes.as_ref().is_some_and(
            |(t, warn)| *warn && t.starts_with(gitpoulpi_i18n::msg::integrations::SCOPES.get())
        ),
        "{scopes:?}"
    );
    let link = cx.read(|cx| f.read(cx).link_button(cx));
    assert!(
        link.as_ref()
            .is_some_and(|(l, on)| *on && l.contains("github.com")),
        "{link:?}"
    );
    assert!(drawn(cx, window, "form-link"));
    let buttons = cx.read(|cx| f.read(cx).footer_buttons());
    assert_eq!(
        buttons.first().map(String::as_str),
        Some(gitpoulpi_i18n::msg::integrations::CONNECT.get()),
        "Connect first: {buttons:?}"
    );
    let submit = bounds(cx, window, "form-submit");
    assert!(
        submit.left() < form.left() + gpui_kit::px(40.0),
        "the buttons start at the left: {submit:?} in {form:?}"
    );
    assert!(!cx.read(|cx| f.read(cx).can_submit()), "no token yet");
    assert!(
        !drawn(cx, window, "form-error"),
        "no reason line before a try"
    );
    crate::gesture_common::reveal_in(cx, window, "settings-rows", "form-submit");
    click(cx, window, "form-submit");
    assert!(drawn(cx, window, "form-error"), "a refused try says why");
    // Esc cancels the form; Settings stays open.
    press(cx, window, "escape");
    assert!(!drawn(cx, window, "int-inline-form"));
    assert!(cx.update(|cx| settings::current(cx)).is_some());
}
