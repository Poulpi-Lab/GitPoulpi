//! More of what applies at once, through the real window: every text field's hint switches with the
//! language, the WIP row's change counts follow `ui.log_wip_counts_in_message` and the Changes column,
//! the commit composer opens its proposals as `ui.composer_files` says, the `system` theme follows the
//! desktop's light or dark appearance, and `ui.tab_dir_follow` is not a desktop row.
//!
//! The language is process-wide: each test holds the process lock and puts English back before it ends.

use crate::commit_ops_common::{open, repo_with_side, wait_until};
use crate::gesture_common::{bounds, click_at, drawn, reveal, settle};
use gitpoulpi_app::settings::Page;
use gitpoulpi_desktop::ai::compose;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_desktop::theme;
use gitpoulpi_i18n::{msg, Lang};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, TestAppContext};

type Opened = (
    AnyWindowHandle,
    Entity<Workspace>,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
);

/// A window on a small repository (with a change in the working tree when `dirty`) and a temp config.
fn window(cx: &mut TestAppContext, dirty: bool) -> Opened {
    let repo = repo_with_side();
    if dirty {
        std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
        std::fs::write(repo.root().join("new.txt"), "new\n").unwrap();
    }
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    (window, ws, prefs, repo)
}

fn view(cx: &mut TestAppContext) -> Entity<SettingsView> {
    cx.update(|cx| settings::current(cx))
        .expect("Settings is open")
}

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = view(cx);
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    settle(cx, window);
    out
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    settle(cx, window);
}

fn set(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str, value: &str) {
    cx.update(|cx| PrefsStore::set_setting(cx, key, value))
        .unwrap();
    settle(cx, window);
}

/// The hints of the refs filter, the composer's summary and description, and the Log search.
fn hints(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> [String; 4] {
    ws.read_with(cx, |ws, cx| {
        let (summary, description) = ws.right.read(cx).composer_hints(cx);
        [
            ws.refs.read(cx).filter_hint(cx),
            summary,
            description,
            ws.log.read(cx).search_hint(cx),
        ]
    })
}

fn hints_in(lang: Lang) -> [String; 4] {
    [
        msg::sidebar::DESKTOP_FILTER_HINT.get_in(lang).to_string(),
        msg::composer::SUMMARY.get_in(lang).to_string(),
        msg::composer::DESCRIPTION.get_in(lang).to_string(),
        msg::search::EMPTY_NOTHING_YET.get_in(lang).to_string(),
    ]
}

#[gpui_kit::test]
fn a_language_switch_puts_every_text_field_hint_in_the_new_language(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, ws, _prefs, _repo) = window(cx, false);
    gitpoulpi_i18n::set(Lang::En);
    set(cx, window, "desktop.ui.language", "en");
    assert_eq!(hints(cx, &ws), hints_in(Lang::En));
    // From Settings: one click on French.
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::General), w, cx);
    })
    .unwrap();
    settle(cx, window);
    let line = on_view(cx, window, |v, _, _| {
        v.visible().iter().position(|l| match l {
            Vis::Item(p, i) => {
                v.item(*p, *i).and_then(|it| it.key.as_deref()) == Some("desktop.ui.language")
            }
            _ => false,
        })
    })
    .unwrap();
    let sel = format!("set-pick-{line}");
    reveal(cx, window, &sel);
    click(cx, window, &sel);
    let fr = on_view(cx, window, |v, _, _| {
        v.dropdown().and_then(|d| {
            d.entries
                .iter()
                .position(|e| e.label == Lang::Fr.native_name())
        })
    })
    .unwrap();
    click(cx, window, &format!("set-dd-entry-{fr}"));
    assert_eq!(gitpoulpi_i18n::current(), Lang::Fr);
    assert_eq!(
        hints(cx, &ws),
        hints_in(Lang::Fr),
        "every hint is in French at once"
    );
    // The palette's language picker previews them too, and Esc puts them back.
    cx.update_window(window, |_, w, cx| settings::close(w, cx))
        .unwrap();
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open_language_picker(w, cx)
    })
    .unwrap();
    settle(cx, window);
    press(cx, window, "down");
    let shown = gitpoulpi_i18n::current();
    assert_ne!(shown, Lang::Fr);
    assert_eq!(
        hints(cx, &ws),
        hints_in(shown),
        "the preview reaches the hints"
    );
    press(cx, window, "escape");
    settle(cx, window);
    assert_eq!(hints(cx, &ws), hints_in(Lang::Fr));
    set(cx, window, "desktop.ui.language", "en");
    gitpoulpi_i18n::set(Lang::En);
}

#[gpui_kit::test]
fn the_wip_counts_follow_their_setting_and_the_changes_column(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, ws, _prefs, _repo) = window(cx, true);
    wait_until(cx, "the WIP row", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).has_wip_row())
    });
    // The Changes column is hidden by default: the counts ride in the WIP row's message.
    assert!(drawn(cx, window, "log-wip-counts-message"));
    assert!(!drawn(cx, window, "log-wip-counts-changes"));
    // Off: nowhere.
    set(cx, window, "desktop.ui.log_wip_counts_in_message", "false");
    assert!(
        !drawn(cx, window, "log-wip-counts-message"),
        "off: not in the message"
    );
    assert!(!drawn(cx, window, "log-wip-counts-changes"));
    // With the Changes column shown, the column owns them whatever the setting says.
    let order: Vec<String> = [
        "ref", "graph", "message", "author", "date", "changes", "sha",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    cx.update(|cx| PrefsStore::set_log_columns(cx, order, Vec::new()));
    ws.update(cx, |ws, cx| ws.settings_changed(cx));
    settle(cx, window);
    assert!(
        drawn(cx, window, "log-wip-counts-changes"),
        "in the Changes column"
    );
    assert!(!drawn(cx, window, "log-wip-counts-message"));
    set(cx, window, "desktop.ui.log_wip_counts_in_message", "true");
    assert!(
        !drawn(cx, window, "log-wip-counts-message"),
        "still in the column"
    );
}

#[gpui_kit::test]
fn the_composer_opens_its_proposals_as_composer_files_says(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _ws, _prefs, _repo) = window(cx, false);
    let plan = || {
        vec![
            (
                "one".to_string(),
                vec!["a.txt".to_string(), "b.txt".to_string()],
            ),
            ("two".to_string(), vec!["c.txt".to_string()]),
        ]
    };
    // Expanded (the default): every proposal lists its files.
    let view = cx
        .update_window(window, |_, w, cx| {
            compose::open(plan(), w, cx, |_, _, _| {})
        })
        .unwrap()
        .unwrap();
    settle(cx, window);
    assert!(drawn(cx, window, "compose-file-0-0") && drawn(cx, window, "compose-file-1-0"));
    cx.update_window(window, |_, w, cx| view.update(cx, |v, cx| v.cancel(w, cx)))
        .unwrap();
    settle(cx, window);
    // Collapsed: the commit rows only; the fold arrow opens one, Right / Left too.
    set(cx, window, "desktop.ui.composer_files", "collapsed");
    let view = cx
        .update_window(window, |_, w, cx| {
            compose::open(plan(), w, cx, |_, _, _| {})
        })
        .unwrap()
        .unwrap();
    settle(cx, window);
    assert!(
        !drawn(cx, window, "compose-file-0-0"),
        "folded to its commit row"
    );
    assert!(!drawn(cx, window, "compose-file-1-0"));
    click(cx, window, "compose-fold-0");
    assert!(drawn(cx, window, "compose-file-0-0"), "the arrow opens it");
    assert!(view.read_with(cx, |v, _| v.expanded(0) && !v.expanded(1)));
    click(cx, window, "compose-fold-0");
    assert!(!drawn(cx, window, "compose-file-0-0"), "and folds it again");
    cx.update_window(window, |_, w, cx| view.update(cx, |v, cx| v.cancel(w, cx)))
        .unwrap();
    settle(cx, window);
}

#[gpui_kit::test]
fn the_system_theme_follows_the_desktops_appearance(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _ws, _prefs, _repo) = window(cx, false);
    let current =
        |cx: &mut TestAppContext| cx.update(|cx| cx.global::<theme::CurrentTheme>().0.clone());
    // No theme chosen is `system`: the window opened in a light appearance (the test window's), so it is
    // GitPoulpi Light.
    assert_eq!(
        cx.update(|cx| PrefsStore::get(cx).theme_slug()),
        theme::LIGHT_THEME
    );
    assert_eq!(current(cx), theme::LIGHT_THEME);
    // The desktop turns dark: the window follows at once, nothing is written.
    cx.update(|cx| PrefsStore::set_system_dark(cx, true));
    settle(cx, window);
    assert_eq!(current(cx), theme::DEFAULT_THEME);
    cx.update(|cx| PrefsStore::set_system_dark(cx, false));
    settle(cx, window);
    assert_eq!(current(cx), theme::LIGHT_THEME);
    // A theme of its own does not move with the desktop.
    set(cx, window, "desktop.ui.theme", "nord");
    cx.update(|cx| PrefsStore::set_system_dark(cx, true));
    settle(cx, window);
    assert_eq!(current(cx), "nord");
    // Settings names the choice for the desktop, and `ui.tab_dir_follow` is not a desktop row.
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Appearance), w, cx);
    })
    .unwrap();
    settle(cx, window);
    let labels = on_view(cx, window, |v, _, _| {
        v.item_of("desktop.ui.theme")
            .and_then(|(p, i)| v.item(p, i))
            .map(|it| match &it.row.control {
                gitpoulpi_app::settings::Control::Combo { options, .. } => {
                    options.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>()
                }
                _ => Vec::new(),
            })
            .unwrap_or_default()
    });
    assert_eq!(
        labels.first().map(String::as_str),
        Some(msg::desktop::THEME_SYSTEM.get())
    );
    // Its help says what `system` follows here: the desktop's appearance, not a terminal's background.
    let help = on_view(cx, window, |v, _, _| {
        v.item_of("desktop.ui.theme")
            .and_then(|(p, i)| v.item(p, i))
            .and_then(|it| it.row.help.clone())
    });
    assert_eq!(help.as_deref(), Some(msg::desktop::THEME_HELP.get()));
    assert!(
        !help.unwrap_or_default().contains("terminal"),
        "the desktop's theme help names no terminal"
    );
    assert!(on_view(cx, window, |v, _, _| v
        .item_of("desktop.ui.tab_dir_follow")
        .is_none()));
    let label = msg::settings_general::TAB_DIR_FOLLOW.get().to_string();
    let hits = on_view(cx, window, |v, w, cx| {
        v.set_query(&label, w, cx);
        v.popup()
            .map(|p| p.hits.iter().map(|h| h.label.clone()).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    assert!(!hits.contains(&label), "{hits:?}");
}

/// Runs a command by id in the window.
fn run(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::run_id(id, w, cx)
    })
    .unwrap();
    settle(cx, window);
}

#[gpui_kit::test]
fn a_language_switch_reaches_the_hints_of_an_open_form_clone_dialog_and_folder_picker(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::{clone_view, folder_picker, form_dialog};
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _ws, prefs, _repo) = window(cx, false);
    gitpoulpi_i18n::set(Lang::En);
    set(cx, window, "desktop.ui.language", "en");

    // A form: the field hints and the footer keys.
    run(cx, window, "palette.create_repository");
    let form = cx
        .update(|cx| form_dialog::current(cx))
        .expect("the Init form is open");
    let form_texts =
        |cx: &mut TestAppContext| form.read_with(cx, |f, cx| (f.field_hints(cx), f.hint_line()));
    let (hints, footer) = form_texts(cx);
    assert_eq!(hints[1], msg::init::NAME_HINT.get_in(Lang::En));
    assert!(
        footer.contains(msg::dialog::HINT_CREATE.get_in(Lang::En)),
        "{footer}"
    );
    set(cx, window, "desktop.ui.language", "fr");
    let (hints, footer) = form_texts(cx);
    assert_eq!(
        hints[1],
        msg::init::NAME_HINT.get_in(Lang::Fr),
        "the field hint"
    );
    assert!(
        footer.contains(msg::dialog::HINT_CREATE.get_in(Lang::Fr)),
        "the footer keys: {footer}"
    );
    press(cx, window, "escape");
    set(cx, window, "desktop.ui.language", "en");

    // The clone dialog.
    run(cx, window, "global.clone");
    let clone = cx
        .update(|cx| clone_view::current(cx))
        .expect("the clone dialog is open");
    let url_hint =
        |cx: &mut TestAppContext| clone.read_with(cx, |v, cx| v.field_hints(cx)[1].clone());
    assert_eq!(url_hint(cx), msg::clone::URL_HINT.get_in(Lang::En));
    set(cx, window, "desktop.ui.language", "fr");
    assert_eq!(url_hint(cx), msg::clone::URL_HINT.get_in(Lang::Fr));
    press(cx, window, "escape");
    set(cx, window, "desktop.ui.language", "en");

    // The folder picker (in the test's own temp folder).
    let start = format!("{}/", prefs.path().display());
    cx.update_window(window, |_, w, cx| {
        folder_picker::open(
            w,
            cx,
            folder_picker::Spec::open_repository(),
            &start,
            |_, _, _| {},
        );
    })
    .unwrap();
    settle(cx, window);
    let picker = cx
        .update(|cx| folder_picker::current(cx))
        .expect("the folder picker is open");
    let filter_hint =
        |cx: &mut TestAppContext| picker.read_with(cx, |v, cx| v.field_hints(cx)[1].clone());
    assert_eq!(
        filter_hint(cx),
        msg::folder_picker::FILTER_HINT.get_in(Lang::En)
    );
    set(cx, window, "desktop.ui.language", "fr");
    assert_eq!(
        filter_hint(cx),
        msg::folder_picker::FILTER_HINT.get_in(Lang::Fr)
    );
    press(cx, window, "escape");
    set(cx, window, "desktop.ui.language", "en");
    gitpoulpi_i18n::set(Lang::En);
}
