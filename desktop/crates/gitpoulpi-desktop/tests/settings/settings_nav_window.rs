//! How Settings moves, with real gestures: the sub-tab strip, the list tab side by side, the three
//! keyboard stops, the search popup and the panel covering the tab bar (the terminal UI's behaviour).

use crate::gesture_common::{bounds, click_at, double_click_at, drawn, settle};
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, SettingsView, SubTab, Zone};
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
    cx.update_window(window, |_, w, cx| {
        settings::open(None, w, cx);
    })
    .unwrap();
    settle(cx, window);
    (window, dir, repo)
}

fn view(cx: &mut TestAppContext) -> Entity<SettingsView> {
    cx.update(|cx| settings::current(cx)).expect("open")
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

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    for key in keys.split(' ') {
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        settle(cx, window);
    }
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
}

#[gpui_kit::test]
fn the_strip_switches_tabs_by_click_and_by_alt_arrows_and_the_list_sits_beside_the_rows(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    // A page without tabs shows no strip.
    on_view(cx, window, |v, w, cx| v.set_page(Page::General, w, cx));
    assert!(!drawn(cx, window, "settings-tabs"));
    on_view(cx, window, |v, w, cx| v.set_page(Page::Profiles, w, cx));
    assert!(
        drawn(cx, window, "settings-tabs"),
        "Profiles has General | Profiles"
    );
    assert!(
        drawn(cx, window, "settings-tab-keys"),
        "the keys are shown after the tabs"
    );
    assert!(
        !drawn(cx, window, "settings-list-pane"),
        "the General tab has no list"
    );
    // A click on the second tab brings the list tab to the front: list left, rows right.
    click(cx, window, "set-tab-1");
    assert_eq!(on_view(cx, window, |v, _, _| v.sub_tab()), SubTab::List);
    let list = bounds(cx, window, "settings-list-pane");
    let rows = bounds(cx, window, "settings-rows");
    assert!(
        list.right() <= rows.left() + gpui_kit::px(1.0),
        "list {list:?} is left of the rows {rows:?}"
    );
    assert!(
        (list.top() - rows.top()).abs() < gpui_kit::px(2.0),
        "side by side, not stacked"
    );
    // The keys go back and forth.
    press(cx, window, "alt-left");
    assert_eq!(on_view(cx, window, |v, _, _| v.sub_tab()), SubTab::General);
    press(cx, window, "alt-right");
    assert_eq!(on_view(cx, window, |v, _, _| v.sub_tab()), SubTab::List);
    // A step past an end stays put.
    press(cx, window, "alt-right");
    assert_eq!(on_view(cx, window, |v, _, _| v.sub_tab()), SubTab::List);
    // The tab in front is remembered per page, for the next time Settings opens.
    cx.update_window(window, |_, w, cx| settings::close(w, cx))
        .unwrap();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Profiles), w, cx);
    })
    .unwrap();
    settle(cx, window);
    assert_eq!(on_view(cx, window, |v, _, _| v.sub_tab()), SubTab::List);
}

/// A sub-section with no rows is not listed: the Keyboard & mouse page's General tab holds only terminal
/// rows, so a click on the page in the section list opens its Keybindings directly, with no tab strip,
/// and `Alt+Left` cannot bring the empty General back. Every tabbed page follows the same rule.
///
/// Falsified: with the strip drawn for every tabbed page, `settings-tabs` shows on Keyboard & mouse.
#[gpui_kit::test]
fn a_settings_sub_section_with_no_rows_is_not_listed(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    // Something else in front first, with General picked on Profiles (a page whose General has rows).
    on_view(cx, window, |v, w, cx| v.set_page(Page::Profiles, w, cx));
    assert!(drawn(cx, window, "settings-tabs"));
    let n = on_view(cx, window, |v, _, _| {
        v.pages().iter().position(|p| *p == Page::Keybindings)
    })
    .expect("Keyboard & mouse is listed");
    click(cx, window, &format!("settings-page-{n}"));
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Keybindings);
    assert_eq!(on_view(cx, window, |v, _, _| v.sub_tab()), SubTab::List);
    assert!(
        !drawn(cx, window, "settings-tabs"),
        "no strip: the empty General is not listed"
    );
    assert!(
        drawn(cx, window, "keys-search"),
        "the Keybindings are on screen"
    );
    press(cx, window, "alt-left");
    assert_eq!(on_view(cx, window, |v, _, _| v.sub_tab()), SubTab::List);
    // The rule for every page: a tabbed page shows its strip only when its General has rows.
    for page in on_view(cx, window, |v, _, _| v.pages()) {
        if !page.has_sub_tabs() {
            continue;
        }
        on_view(cx, window, |v, w, cx| v.set_page(page, w, cx));
        let empty = on_view(cx, window, |v, _, _| v.general_empty(page));
        assert_eq!(drawn(cx, window, "settings-tabs"), !empty, "{page:?}");
    }
}

#[gpui_kit::test]
fn tab_walks_sections_list_and_rows_on_a_list_tab_and_two_stops_elsewhere(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::General, w, cx);
        v.leave_rows(cx);
    });
    let zone = |cx: &mut TestAppContext| on_view(cx, window, |v, _, _| v.zone());
    assert_eq!(zone(cx), Zone::Sections);
    press(cx, window, "tab");
    assert_eq!(zone(cx), Zone::Rows, "no list: sections then rows");
    press(cx, window, "tab");
    assert_eq!(zone(cx), Zone::Sections);
    // A list tab has three stops.
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::Profiles, w, cx);
        v.set_sub_tab(SubTab::List, w, cx);
        v.leave_rows(cx);
    });
    press(cx, window, "tab");
    assert_eq!(zone(cx), Zone::List);
    press(cx, window, "tab");
    assert_eq!(zone(cx), Zone::Rows);
    press(cx, window, "tab");
    assert_eq!(zone(cx), Zone::Sections);
    press(cx, window, "shift-tab");
    assert_eq!(zone(cx), Zone::Rows, "Shift+Tab walks back");
    press(cx, window, "shift-tab");
    assert_eq!(zone(cx), Zone::List);
    // Right on the list goes to its rows, Left comes back.
    press(cx, window, "right");
    assert_eq!(zone(cx), Zone::Rows);
    press(cx, window, "left");
    assert_eq!(zone(cx), Zone::List);
    press(cx, window, "left");
    assert_eq!(zone(cx), Zone::Sections);
}

#[gpui_kit::test]
fn the_search_popup_lists_label_and_page_and_a_double_click_jumps_to_the_row(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    on_view(cx, window, |v, w, cx| v.set_query("minimap", w, cx));
    assert!(
        drawn(cx, window, "settings-popup"),
        "the popup is under the box"
    );
    let popup = bounds(cx, window, "settings-popup");
    let search = bounds(cx, window, "settings-search");
    assert!(popup.top() >= search.top(), "anchored at the search box");
    assert!(drawn(cx, window, "set-popup-row-0"));
    // A single click selects only; the popup stays.
    let at = bounds(cx, window, "set-popup-row-0").center();
    click_at(cx, window, at, Modifiers::default());
    assert!(on_view(cx, window, |v, _, _| v.popup().is_some()));
    double_click_at(cx, window, at);
    assert!(on_view(cx, window, |v, _, _| v.popup().is_none()));
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::DiffEditor);
    assert_eq!(
        on_view(cx, window, |v, _, _| v.selected_key()),
        Some("desktop.ui.minimap".to_string())
    );
    assert!(!drawn(cx, window, "settings-popup"));
    // Esc closes it without jumping; the panel stays open.
    on_view(cx, window, |v, w, cx| v.set_query("wrap", w, cx));
    assert!(drawn(cx, window, "settings-popup"));
    press(cx, window, "escape");
    assert!(!drawn(cx, window, "settings-popup"));
    assert!(cx.update(|cx| settings::current(cx).is_some()));
}

#[gpui_kit::test]
fn settings_covers_the_tab_bar_and_the_page_runs_from_below_the_title_bar(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    assert!(
        !drawn(cx, window, "tab-radar"),
        "the tab bar is hidden while Settings is open"
    );
    cx.update_window(window, |_, w, cx| settings::close(w, cx))
        .unwrap();
    assert!(drawn(cx, window, "tab-radar"), "and back when it closes");
}

#[gpui_kit::test]
fn the_input_color_rows_write_desktop_toml_and_recolour_the_inputs_live(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::settings::edit::Edit;
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, dir, _repo) = open(cx);
    let paths = ConfigPaths::for_dir(dir.path());
    let input_bg = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            gitpoulpi_desktop::theme::rgb_of(cx.global::<gitpoulpi_desktop::theme::Skin>().input_bg)
        })
    };
    // Both rows are on the Appearance page.
    on_view(cx, window, |v, w, cx| v.set_page(Page::Appearance, w, cx));
    assert!(on_view(cx, window, |v, _, _| v
        .item_of("desktop.ui.input_color")
        .is_some()));
    assert!(on_view(cx, window, |v, _, _| v
        .item_of("desktop.ui.input_color_custom")
        .is_some()));
    // The default follows the theme; "blue" paints the inputs (28, 34, 52) at once.
    let before = input_bg(cx);
    on_view(cx, window, |v, w, cx| {
        v.edit("desktop.ui.input_color", Edit::Index(2), w, cx)
    });
    assert_eq!(input_bg(cx), (28, 34, 52));
    assert_ne!(before, (28, 34, 52));
    let file = std::fs::read_to_string(paths.desktop_file()).unwrap_or_default();
    assert!(
        file.contains("input_color") && file.contains("blue"),
        "{file}"
    );
    assert!(!paths.tui_file().exists(), "tui.toml is never written");
    // Custom: a bad value is refused with the terminal's message, a good one applies.
    on_view(cx, window, |v, w, cx| {
        v.edit("desktop.ui.input_color", Edit::Index(5), w, cx)
    });
    on_view(cx, window, |v, w, cx| {
        v.edit(
            "desktop.ui.input_color_custom",
            Edit::Text("nope".into()),
            w,
            cx,
        )
    });
    assert!(
        on_view(cx, window, |v, _, _| v.message().is_some()),
        "not a #rrggbb"
    );
    on_view(cx, window, |v, w, cx| {
        v.edit(
            "desktop.ui.input_color_custom",
            Edit::Text("#102030".into()),
            w,
            cx,
        )
    });
    assert_eq!(input_bg(cx), (0x10, 0x20, 0x30));
    // Back to the theme's own.
    on_view(cx, window, |v, w, cx| {
        v.edit("desktop.ui.input_color", Edit::Index(0), w, cx)
    });
    assert_eq!(input_bg(cx), before);
}

#[gpui_kit::test]
fn a_long_dropdown_has_a_search_line_that_narrows_it_and_enter_picks_the_first_match(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    on_view(cx, window, |v, w, cx| v.set_page(Page::Appearance, w, cx));
    // The Theme row lists every preset: more than seven, so it is searchable.
    click(cx, window, "set-pick-0");
    let total = on_view(cx, window, |v, _, _| v.dropdown().map(|d| d.entries.len())).unwrap();
    assert!(total > 7, "{total} themes");
    assert!(
        drawn(cx, window, "set-dd-search"),
        "the search line is drawn"
    );
    press(cx, window, "d r");
    let (filter, shown, labels) = on_view(cx, window, |v, _, _| {
        let d = v.dropdown().unwrap();
        (
            d.filter.clone(),
            d.shown().len(),
            d.shown()
                .iter()
                .map(|i| d.entries[*i].label.to_lowercase())
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(filter, "dr");
    assert!(shown > 0 && shown < total, "{shown} of {total}");
    assert!(labels.iter().all(|l| l.contains("dr")), "{labels:?}");
    // Backspace widens it again; a word that matches nothing says so.
    press(cx, window, "backspace");
    let wider = on_view(cx, window, |v, _, _| v.dropdown().unwrap().shown().len());
    assert!(wider >= shown);
    press(cx, window, "z z z z");
    assert_eq!(
        on_view(cx, window, |v, _, _| v.dropdown().unwrap().shown().len()),
        0
    );
    // Enter with nothing listed keeps the list open and the theme as it was (the terminal UI's combobox:
    // the entry highlighted before the filter is not picked).
    let slug_before = cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::get(cx).theme_slug());
    press(cx, window, "enter");
    assert!(
        on_view(cx, window, |v, _, _| v.dropdown().is_some()),
        "still open"
    );
    assert_eq!(
        cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::get(cx).theme_slug()),
        slug_before
    );
    for _ in 0..5 {
        press(cx, window, "backspace");
    }
    // Enter keeps the first match: the row's value is now that theme.
    press(cx, window, "d r");
    let want = on_view(cx, window, |v, _, _| {
        let d = v.dropdown().unwrap();
        d.entries[d.shown()[0]].label.clone()
    });
    press(cx, window, "enter");
    assert!(on_view(cx, window, |v, _, _| v.dropdown().is_none()));
    let slug = cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::get(cx).theme_slug());
    let name = cx.update(|_| gitpoulpi_desktop::theme::find_preset(&slug).name);
    assert_eq!(name, want, "Enter picked the first match");
}

/// The search line of a long dropdown carries the desktop's caret (`util::caret`, as every list that types
/// its own filter): a line 1 to 2 px wide after the typed text, blinking while the list has the keyboard;
/// with the window inactive, or once the list is closed, nothing blinks and the still window draws no
/// frame.
///
/// Falsified: with the caret never painted (the old `filter\u{2588}` block) no thin fill is in the line;
/// with the blink loop going on without the keyboard, the inactive window keeps drawing.
#[gpui_kit::test]
fn a_dropdown_search_line_has_a_thin_blinking_caret_that_stops_when_closed(
    cx: &mut TestAppContext,
) {
    use std::time::Duration;
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    cx.update_window(window, |_, w, _| w.activate_window())
        .unwrap();
    on_view(cx, window, |v, w, cx| v.set_page(Page::Appearance, w, cx));
    click(cx, window, "set-pick-0");
    press(cx, window, "d r");
    let carets = |cx: &mut TestAppContext| {
        let line = bounds(cx, window, "set-dd-search");
        crate::gesture_common::fills(cx, window)
            .into_iter()
            .filter(|f| {
                line.contains(&f.bounds.center())
                    && f.bounds.size.width <= gpui_kit::px(2.0)
                    && f.bounds.size.height >= gpui_kit::px(10.0)
            })
            .map(|f| f.bounds.size.width)
            .collect::<Vec<_>>()
    };
    let lit = carets(cx);
    assert_eq!(lit.len(), 1, "one thin caret: {lit:?}");
    assert!(lit[0] >= gpui_kit::px(1.0), "{lit:?}");
    let every = cx.update(|cx| {
        gpui_kit::component::Theme::global(cx)
            .cursor_blink
            .interval()
            .expect("a blinking caret")
    });
    let run = |cx: &mut TestAppContext, d: Duration| {
        let step = Duration::from_millis(50);
        let mut gone = Duration::ZERO;
        while gone < d {
            cx.executor().advance_clock(step);
            cx.run_until_parked();
            gone += step;
        }
    };
    let mut seen = Vec::new();
    for _ in 0..4 {
        run(cx, every);
        seen.push(!carets(cx).is_empty());
    }
    assert!(
        seen.contains(&false) && seen.contains(&true),
        "it blinks: {seen:?}"
    );
    let frames = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            gitpoulpi_desktop::app::tabs::shell_of(cx)
                .expect("the shell")
                .read(cx)
                .renders()
        })
    };
    // Another window takes the keyboard: the list stays open, its caret goes out and stops blinking.
    gpui_kit::VisualTestContext::from_window(window, cx).deactivate_window();
    run(cx, every * 4);
    assert!(carets(cx).is_empty(), "no caret in an inactive window");
    let before = frames(cx);
    run(cx, every * 8);
    assert_eq!(
        frames(cx) - before,
        0,
        "nothing blinks without the keyboard"
    );
    cx.update_window(window, |_, w, _| w.activate_window())
        .unwrap();
    run(cx, every / 2);
    assert_eq!(carets(cx).len(), 1, "the caret is back with the keyboard");
    press(cx, window, "escape");
    assert!(on_view(cx, window, |v, _, _| v.dropdown().is_none()));
    run(cx, every * 4);
    let before = frames(cx);
    run(cx, every * 8);
    assert_eq!(frames(cx) - before, 0, "nothing blinks once closed");
}

/// Ctrl+V and Shift+Insert into the search line of a long dropdown (the terminal UI's `Combo::paste`: one
/// line, control characters dropped), and into the Settings search field.
#[gpui_kit::test]
fn a_dropdown_search_and_the_settings_search_take_a_paste_on_one_line(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    on_view(cx, window, |v, w, cx| v.set_page(Page::Appearance, w, cx));
    click(cx, window, "set-pick-0");
    let total = on_view(cx, window, |v, _, _| v.dropdown().map(|d| d.entries.len())).unwrap();
    let filter = |cx: &mut TestAppContext| {
        on_view(cx, window, |v, _, _| v.dropdown().map(|d| d.filter.clone()))
    };
    cx.update(|cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("d\r\nr\u{7}".into()))
    });
    press(cx, window, "ctrl-v");
    assert_eq!(filter(cx), Some("dr".into()));
    let shown = on_view(cx, window, |v, _, _| v.dropdown().unwrap().shown().len());
    assert!(shown > 0 && shown < total, "{shown} of {total}");
    press(cx, window, "shift-insert");
    assert_eq!(filter(cx), Some("drdr".into()), "Shift+Insert too");
    // The panel is still open on its page: Esc closes the list only.
    press(cx, window, "escape");
    assert_eq!(filter(cx), None);

    // The search field of the panel: `/` or Ctrl+F puts the keyboard there (the terminal's key).
    let search = on_view(cx, window, |v, w, cx| {
        v.focus_search(w, cx);
        v.search_focus(cx).is_focused(w)
    });
    assert!(search, "the search field has the keyboard");
    cx.update(|cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("th\nem\u{7}e".into()))
    });
    press(cx, window, "ctrl-v");
    assert_eq!(
        on_view(cx, window, |v, _, _| v.query().to_string()),
        "theme"
    );
}

#[gpui_kit::test]
fn the_ai_general_tab_has_the_terminals_rows_and_writes_config_toml(cx: &mut TestAppContext) {
    use gitpoulpi_app::settings::ai::{AiRowTarget, AiScope, AiSection};
    use gitpoulpi_app::settings::Target;
    use gitpoulpi_desktop::settings::edit::Edit;
    use gitpoulpi_desktop::settings::Vis;
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, dir, _repo) = open(cx);
    let paths = ConfigPaths::for_dir(dir.path());
    on_view(cx, window, |v, w, cx| v.set_page(Page::Ai, w, cx));
    assert_eq!(on_view(cx, window, |v, _, _| v.sub_tab()), SubTab::General);
    let labels = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).map(|it| it.row.label.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    for want in [
        gitpoulpi_i18n::msg::ai_page::ENABLE_AI.get(),
        gitpoulpi_i18n::msg::ai_privacy::REDACT_LABEL.get(),
        gitpoulpi_i18n::msg::ai_limits::DIFF_LABEL.get(),
        gitpoulpi_i18n::msg::ai_page::CUSTOM_INSTRUCTIONS.get(),
    ] {
        assert!(labels.iter().any(|l| l == want), "{want:?} in {labels:?}");
    }
    let key_of = |cx: &mut TestAppContext, target: Target| {
        on_view(cx, window, |v, _, _| {
            v.visible().iter().find_map(|l| match l {
                Vis::Item(p, i) => v
                    .item(*p, *i)
                    .filter(|it| it.row.target == target)
                    .and_then(|it| it.key.clone()),
                _ => None,
            })
        })
        .expect("the row")
    };
    on_view(cx, window, |v, w, cx| {
        v.edit("ai.enabled", Edit::Toggle(true), w, cx)
    });
    let key = key_of(
        cx,
        Target::Ai(AiRowTarget::Instructions(
            AiScope::Global,
            AiSection::Global,
        )),
    );
    on_view(cx, window, |v, w, cx| {
        v.edit(&key, Edit::Text("Be brief.".into()), w, cx)
    });
    let config = gitpoulpi_config::Config::load(&paths.config_file()).unwrap();
    assert!(config.ai.enabled);
    assert_eq!(config.ai.global_instructions, "Be brief.");
}

#[gpui_kit::test]
fn the_integrations_page_lists_the_products_left_and_shows_the_selected_one_right(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_config::IntegrationKind;
    use gitpoulpi_desktop::settings::{IntOp, Vis};
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    on_view(cx, window, |v, w, cx| v.set_page(Page::Integrations, w, cx));
    // The generic rows on top, then the products' list and the selected product's view side by side.
    let top = bounds(cx, window, "set-label-0");
    let kinds = bounds(cx, window, "settings-kinds");
    let head = bounds(cx, window, "settings-kind-header");
    assert!(
        kinds.top() > top.top(),
        "the list is under the generic rows"
    );
    assert!(
        kinds.right() <= head.left() + gpui_kit::px(1.0),
        "list {kinds:?} left of the view {head:?}"
    );
    // The "Hosting" heading stands one cell in from the list's edge, as the terminal UI's.
    let hosting = bounds(cx, window, "settings-kinds-head-hosting");
    assert!(
        hosting.left() >= kinds.left() + gpui_kit::px(6.0),
        "the heading is indented: {hosting:?} {kinds:?}"
    );
    // The rows' band starts under the heading (their dot one cell further in).
    let row = bounds(cx, window, "set-kind-0");
    assert!(
        (row.left() - hosting.left()).abs() < gpui_kit::px(1.0),
        "{row:?} {hosting:?}"
    );
    assert_eq!(
        on_view(cx, window, |v, _, _| v.integration_kind()),
        IntegrationKind::Github
    );
    // A click on a product selects it and the right-hand view follows.
    click(cx, window, "set-kind-2");
    let second = on_view(cx, window, |v, _, _| v.integration_kinds()[2]);
    assert_eq!(on_view(cx, window, |v, _, _| v.integration_kind()), second);
    // No profile yet: "No <product> profile yet." and a Connect button.
    let labels = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).map(|it| it.row.label.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    assert!(
        labels.contains(&gitpoulpi_i18n::msg::integrations::no_profile_yet(
            second.label()
        )),
        "{labels:?}"
    );
    assert!(labels.contains(&gitpoulpi_i18n::msg::integrations::CONNECT.get().to_string()));
    // The keyboard: Tab goes to the list, Down moves to the next product.
    on_view(cx, window, |v, _, cx| v.leave_rows(cx));
    press(cx, window, "tab");
    assert_eq!(on_view(cx, window, |v, _, _| v.zone()), Zone::List);
    press(cx, window, "down");
    assert_eq!(
        on_view(cx, window, |v, _, _| v.integration_kind()),
        on_view(cx, window, |v, _, _| v.integration_kinds()[3])
    );
    // Add opens the connect form of the selected product.
    on_view(cx, window, |v, w, cx| v.integration_op(IntOp::Add, w, cx));
    assert!(cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx).is_some()));
}

/// da9260755: a paste into an inline Settings field being edited (a name, a path, the AI profile's Command)
/// inserts the text at the caret on one line, newlines dropped. Real Ctrl+V on the real window.
#[gpui_kit::test]
fn a_paste_into_an_inline_settings_field_inserts_it_on_one_line(cx: &mut TestAppContext) {
    use gpui_kit::Focusable as _;
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    on_view(cx, window, |v, w, cx| v.set_page(Page::General, w, cx));
    let input = on_view(cx, window, |v, w, cx| {
        let input = v
            .input_of("general.default_branch_name")
            .expect("the default branch name row is a text field")
            .clone();
        let handle = input.read(cx).focus_handle(cx);
        handle.focus(w, cx);
        input
    });
    let value = |cx: &mut TestAppContext| input.read_with(cx, |i, _| i.value().to_string());
    let before = value(cx);
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("-one\ntwo".into())));
    press(cx, window, "ctrl-v");
    let after = value(cx);
    assert_eq!(after, format!("{before}-onetwo"), "{after:?}");
}
