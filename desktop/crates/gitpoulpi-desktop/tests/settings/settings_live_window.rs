//! Settings applied at once, with real gestures: one click on a combo entry picks and applies it (the
//! long lists included, their scrollbar always drawn), the theme previewed while the highlight moves (the
//! Settings combo and the palette's picker, Esc puts the stored one back), the language and the git
//! vocabulary switched without a restart, the last section kept for the next opening, the row tint
//! painted on the Log's rows, and no terminal-only row on the Launcher page.
//!
//! The language and the git vocabulary are process-wide: each test holds the process lock and puts them
//! back to English and off before it ends.

use crate::commit_ops_common::{dialog_open, open, press, repo_with_side, wait_until};
use crate::gesture_common::{bounds, click_at, drawn, left_of, reveal, settle};
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::{ConfigPaths, DesktopConfig};
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_desktop::theme::{self, Skin};
use gitpoulpi_i18n::{msg, Lang};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};

type Opened = (
    AnyWindowHandle,
    Entity<Workspace>,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
);

/// A window on a small repository with a temp config folder; the Log has its rows.
fn window(cx: &mut TestAppContext) -> Opened {
    let repo = repo_with_side();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    (window, ws, prefs, repo)
}

fn open_settings(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, w, cx| {
        settings::open(None, w, cx);
    })
    .unwrap();
    settle(cx, window);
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

/// The line of the page in front that writes `key`.
fn line_of(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) -> usize {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().position(|l| match l {
            Vis::Item(p, i) => v.item(*p, *i).and_then(|it| it.key.as_deref()) == Some(key),
            _ => false,
        })
    })
    .unwrap_or_else(|| panic!("no line writes {key}"))
}

/// Shows `page` and opens the dropdown of the row that writes `key` with a click on its band.
fn open_combo(cx: &mut TestAppContext, window: AnyWindowHandle, page: Page, key: &str) {
    on_view(cx, window, |v, w, cx| v.set_page(page, w, cx));
    let sel = format!("set-pick-{}", line_of(cx, window, key));
    reveal(cx, window, &sel);
    click(cx, window, &sel);
    assert!(
        on_view(cx, window, |v, _, _| v.dropdown().map(|d| d.key.clone())).as_deref() == Some(key),
        "the click opened the list of {key}"
    );
}

/// The entry of the open dropdown whose label is `label`.
fn entry(cx: &mut TestAppContext, window: AnyWindowHandle, label: &str) -> usize {
    on_view(cx, window, |v, _, _| {
        v.dropdown()
            .and_then(|d| d.entries.iter().position(|e| e.label == label))
    })
    .unwrap_or_else(|| panic!("no entry {label}"))
}

fn skin_bg(cx: &mut TestAppContext) -> (u8, u8, u8) {
    cx.update(|cx| theme::rgb_of(cx.global::<Skin>().bg))
}

fn back_to_english(cx: &mut TestAppContext) {
    gitpoulpi_i18n::set(Lang::En);
    gitpoulpi_i18n::set_translate_git_terms(false);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn one_click_on_a_combo_entry_picks_it_and_a_long_list_keeps_its_scrollbar(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _ws, prefs, _repo) = window(cx);
    open_settings(cx, window);
    // The Theme list is longer than the list shows: its scrollbar is drawn without a scroll or a hover.
    open_combo(cx, window, Page::Appearance, "desktop.ui.theme");
    assert!(
        drawn(cx, window, "set-dd-scrollbar"),
        "the long list shows its scrollbar"
    );
    let (label, slug) = on_view(cx, window, |v, _, _| {
        let d = v.dropdown().unwrap();
        let e = &d.entries[4];
        (e.label.clone(), e.value.clone().unwrap())
    });
    // One click on an entry of the long list picks it and applies it.
    click(cx, window, "set-dd-entry-4");
    assert!(
        on_view(cx, window, |v, _, _| v.dropdown().is_none()),
        "one click closed the list"
    );
    let stored = cx.update(|cx| PrefsStore::get(cx).theme_slug());
    assert_eq!(stored, slug, "one click on {label} applied it");
    assert_eq!(
        cx.update(|cx| cx.global::<theme::CurrentTheme>().0.clone()),
        slug,
        "the window is in the theme"
    );
    // A short list has no scrollbar, and one click picks there too.
    open_combo(
        cx,
        window,
        Page::Appearance,
        "desktop.ui.graph_lane_background",
    );
    assert!(
        !drawn(cx, window, "set-dd-scrollbar"),
        "a list that fits has no scrollbar"
    );
    let row_tint = entry(cx, window, msg::settings_value::ROW_TINT.get());
    click(cx, window, &format!("set-dd-entry-{row_tint}"));
    let file = DesktopConfig::load(&ConfigPaths::for_dir(prefs.path())).unwrap();
    assert_eq!(
        file.get("ui.graph_lane_background").unwrap(),
        serde_json::json!("row_tint")
    );
    // The keyboard: Down moves the highlight (the theme is previewed), Enter keeps it.
    open_combo(cx, window, Page::Appearance, "desktop.ui.theme");
    let before = skin_bg(cx);
    let mut moved = 0;
    while skin_bg(cx) == before && moved < 10 {
        press(cx, window, "down");
        moved += 1;
    }
    assert_ne!(skin_bg(cx), before, "Down previews the highlighted theme");
    let want = on_view(cx, window, |v, _, _| {
        let d = v.dropdown().unwrap();
        d.entries[d.highlight].value.clone().unwrap()
    });
    press(cx, window, "enter");
    assert_eq!(cx.update(|cx| PrefsStore::get(cx).theme_slug()), want);
}

#[gpui_kit::test]
fn the_theme_is_previewed_while_browsing_and_esc_puts_the_stored_one_back(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, ws, _prefs, _repo) = window(cx);
    let stored = cx.update(|cx| cx.global::<theme::CurrentTheme>().0.clone());
    let stored_bg = skin_bg(cx);
    // ---- The palette's theme picker: the highlight starts on the theme in force; a move repaints the
    // whole window (the workspace behind the picker draws again) in the highlighted theme.
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open_theme_picker(w, cx)
    })
    .unwrap();
    settle(cx, window);
    let renders = ws.read_with(cx, |ws, _| ws.renders());
    let mut moved = 0;
    while skin_bg(cx) == stored_bg && moved < 10 {
        press(cx, window, "down");
        moved += 1;
    }
    settle(cx, window);
    assert_ne!(skin_bg(cx), stored_bg, "the highlighted theme is shown");
    assert_ne!(
        cx.update(|cx| cx.global::<theme::CurrentTheme>().0.clone()),
        stored
    );
    assert!(
        ws.read_with(cx, |ws, _| ws.renders()) > renders,
        "the window behind the picker repainted"
    );
    assert_eq!(
        cx.update(|cx| PrefsStore::get(cx).theme_slug()),
        stored,
        "a preview writes nothing"
    );
    // Esc closes the picker and puts the stored theme back.
    press(cx, window, "escape");
    settle(cx, window);
    assert_eq!(skin_bg(cx), stored_bg, "Esc restored the colours");
    assert_eq!(
        cx.update(|cx| cx.global::<theme::CurrentTheme>().0.clone()),
        stored
    );
    // Enter keeps the highlighted theme.
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open_theme_picker(w, cx)
    })
    .unwrap();
    settle(cx, window);
    press(cx, window, "down");
    let shown = cx.update(|cx| cx.global::<theme::CurrentTheme>().0.clone());
    press(cx, window, "enter");
    settle(cx, window);
    assert_eq!(cx.update(|cx| PrefsStore::get(cx).theme_slug()), shown);

    // ---- The Settings combo: the pointer over an entry previews it; Esc goes back.
    open_settings(cx, window);
    let kept_bg = skin_bg(cx);
    open_combo(cx, window, Page::Appearance, "desktop.ui.theme");
    let mut over = 0;
    while skin_bg(cx) == kept_bg && over < 10 {
        over += 1;
        let at = bounds(cx, window, &format!("set-dd-entry-{over}")).center();
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(at, None, Modifiers::default());
        settle(cx, window);
    }
    assert_ne!(skin_bg(cx), kept_bg, "the hovered theme is shown");
    press(cx, window, "escape");
    assert_eq!(skin_bg(cx), kept_bg, "Esc restored the colours");
}

#[gpui_kit::test]
fn the_language_switches_every_text_at_once_without_a_restart(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _ws, prefs, _repo) = window(cx);
    back_to_english(cx);
    // ---- The palette's language picker previews the highlighted language; Esc puts English back.
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open_language_picker(w, cx)
    })
    .unwrap();
    settle(cx, window);
    press(cx, window, "down");
    assert_ne!(
        gitpoulpi_i18n::current(),
        Lang::En,
        "the highlight is shown"
    );
    press(cx, window, "escape");
    settle(cx, window);
    assert_eq!(gitpoulpi_i18n::current(), Lang::En, "Esc restored English");

    // ---- The Settings combo: one click on French switches the open screen's texts.
    open_settings(cx, window);
    let label = |cx: &mut TestAppContext| {
        on_view(cx, window, |v, _, _| {
            v.item_of("desktop.ui.translate_git_terms")
                .and_then(|(p, i)| v.item(p, i))
                .map(|it| it.row.label.clone())
        })
        .unwrap()
    };
    assert_eq!(
        label(cx),
        msg::settings::TRANSLATE_GIT_TERMS.get_in(Lang::En)
    );
    open_combo(cx, window, Page::General, "desktop.ui.language");
    let fr = entry(cx, window, Lang::Fr.native_name());
    click(cx, window, &format!("set-dd-entry-{fr}"));
    assert_eq!(gitpoulpi_i18n::current(), Lang::Fr);
    assert_eq!(
        label(cx),
        msg::settings::TRANSLATE_GIT_TERMS.get_in(Lang::Fr),
        "the rows are in French at once"
    );
    let file = DesktopConfig::load(&ConfigPaths::for_dir(prefs.path())).unwrap();
    assert_eq!(file.get("ui.language").unwrap(), serde_json::json!("fr"));
    back_to_english(cx);
}

#[gpui_kit::test]
fn translate_git_terms_is_a_checkbox_that_switches_the_words_at_once(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _ws, prefs, _repo) = window(cx);
    back_to_english(cx);
    // French, as stored (every write reads the files again and installs the language they name).
    cx.update(|cx| PrefsStore::set_setting(cx, "desktop.ui.language", "fr"))
        .unwrap();
    assert_eq!(gitpoulpi_i18n::current(), Lang::Fr);
    open_settings(cx, window);
    on_view(cx, window, |v, w, cx| v.set_page(Page::General, w, cx));
    let key = "desktop.ui.translate_git_terms";
    let sel = format!("set-toggle-{}", line_of(cx, window, key));
    reveal(cx, window, &sel);
    let size = bounds(cx, window, &sel).size;
    assert!(
        size.width > gpui_kit::px(8.0) && size.height > gpui_kit::px(8.0),
        "the row has a checkbox: {size:?}"
    );
    // Off, its edge shows on the panel in every theme (the kit's box, in the input colour, did not).
    for spec in theme::all_presets() {
        cx.update(|cx| theme::apply(&spec, cx));
        let (edge, bg) = cx.update(|cx| {
            let skin = cx.global::<Skin>();
            (settings::toggle_colors(false, skin).0, skin.bg)
        });
        let seen = gitpoulpi_desktop::theme::syntax::contrast(edge, bg);
        assert!(
            seen >= 1.8,
            "{}: the edge of an unchecked box is visible ({seen:.2})",
            spec.slug
        );
    }
    cx.update(gitpoulpi_desktop::app::restore_theme);
    let labels = |cx: &mut TestAppContext| {
        on_view(cx, window, |v, _, _| {
            v.pages()
                .into_iter()
                .flat_map(|p| v.page_rows(p))
                .map(|it| it.row.label.clone())
                .collect::<Vec<_>>()
        })
    };
    let english_words = labels(cx);
    let at = left_of(cx, window, &sel, 6.0);
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
    let file = DesktopConfig::load(&ConfigPaths::for_dir(prefs.path())).unwrap();
    assert_eq!(
        file.get("ui.translate_git_terms").unwrap(),
        serde_json::json!(true)
    );
    assert!(gitpoulpi_i18n::git_terms_translated(), "applied at once");
    assert_eq!(
        msg::common::files_staged(2),
        "2 fichiers indexés",
        "the git words are translated"
    );
    let translated = labels(cx);
    assert!(
        english_words.iter().zip(&translated).any(|(a, b)| a != b),
        "a Settings label switched to the translated words"
    );
    // Clicked again, it is off and the English git words are back.
    let at = left_of(cx, window, &sel, 6.0);
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
    assert!(!gitpoulpi_i18n::git_terms_translated());
    assert_eq!(labels(cx), english_words);
    back_to_english(cx);
}

#[gpui_kit::test]
fn reopening_settings_lands_on_the_last_section(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _ws, _prefs, _repo) = window(cx);
    press(cx, window, "ctrl-,");
    settle(cx, window);
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::General);
    let n = on_view(cx, window, |v, _, _| {
        v.pages().iter().position(|p| *p == Page::Appearance)
    })
    .unwrap();
    click(cx, window, &format!("settings-page-{n}"));
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Appearance);
    press(cx, window, "escape");
    settle(cx, window);
    assert!(cx.update(|cx| settings::current(cx).is_none()), "closed");
    press(cx, window, "ctrl-,");
    settle(cx, window);
    assert_eq!(
        on_view(cx, window, |v, _, _| v.page()),
        Page::Appearance,
        "Settings opened again on the section it was left on"
    );
    // The terminal the terminal UI's launcher opens is not a desktop row: not listed, not found.
    assert!(on_view(cx, window, |v, _, _| v
        .item_of("ui.launch_terminal")
        .is_none()));
    let label = msg::launcher::TERMINAL.get().to_string();
    let hits = on_view(cx, window, |v, w, cx| {
        v.set_query(&label, w, cx);
        v.popup()
            .map(|p| p.hits.iter().map(|h| h.label.clone()).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    assert!(
        !hits.contains(&label),
        "the search finds no {label}: {hits:?}"
    );
}

#[gpui_kit::test]
fn the_row_tint_paints_the_log_rows(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, ws, _prefs, _repo) = window(cx);
    // A row the cursor is not on (the selection paints over the band).
    let row = ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        (0..log.row_count())
            .find(|ix| *ix != log.selected_row())
            .unwrap()
    });
    let band =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.log.read(cx).row_band(row, cx));
    assert_eq!(band(cx), None, "off by default");
    open_settings(cx, window);
    open_combo(
        cx,
        window,
        Page::Appearance,
        "desktop.ui.graph_lane_background",
    );
    let row_tint = entry(cx, window, msg::settings_value::ROW_TINT.get());
    click(cx, window, &format!("set-dd-entry-{row_tint}"));
    // The strength row is no longer greyed out.
    let coming = on_view(cx, window, |v, _, _| {
        v.item_of("desktop.ui.graph_row_tint_strength")
            .and_then(|(p, i)| v.item(p, i))
            .map(|it| it.row.coming.clone())
    });
    assert_eq!(coming, Some(None), "the strength can be set now");
    press(cx, window, "escape");
    settle(cx, window);
    let tint = band(cx).expect("the row is tinted");
    let painted = tint.band;
    let lane_colours = cx.update(|cx| cx.global::<Skin>().lanes.clone());
    assert!(
        lane_colours
            .iter()
            .any(|c| c.h == painted.h && c.s == painted.s && c.l == painted.l),
        "the band is a lane colour: {painted:?}"
    );
    assert!(painted.a < 0.5, "faint: {painted:?}");
    // The edge bar is the same lane colour, at the terminal UI's alpha, which the strength never fades.
    let bar = tint.bar;
    assert!(
        (bar.h, bar.s, bar.l) == (painted.h, painted.s, painted.l) && bar.a >= 0.9,
        "the bar: {bar:?}"
    );

    // Where it is drawn (the terminal UI's raster): only inside the Graph column, from the node's centre
    // to the column's right edge; the lanes left of the node and the message, author and other columns
    // keep the plain background.
    let graph = bounds(cx, window, &format!("log-graph-{row}"));
    let band_at = bounds(cx, window, &format!("log-tint-{row}"));
    let bar_at = bounds(cx, window, &format!("log-tint-bar-{row}"));
    let near = |a: gpui_kit::Pixels, b: gpui_kit::Pixels| (f32::from(a) - f32::from(b)).abs() < 0.5;
    assert!(
        near(band_at.left(), graph.left() + gpui_kit::px(tint.from_x)),
        "the band starts at the node: {band_at:?} in {graph:?} from {}",
        tint.from_x
    );
    assert!(
        tint.from_x > 0.0,
        "the lanes left of the node keep the plain background"
    );
    assert!(
        near(band_at.right(), graph.right()),
        "{band_at:?} {graph:?}"
    );
    assert!(near(bar_at.right(), graph.right()), "{bar_at:?} {graph:?}");
    assert!(near(bar_at.size.width, gpui_kit::px(tint.bar_w)));
    let message = bounds(cx, window, &format!("log-message-tip-{row}"));
    assert!(
        band_at.right() <= message.left() + gpui_kit::px(0.5),
        "no band behind the message: {band_at:?} {message:?}"
    );
    let row_at = bounds(cx, window, &format!("log-row-{row}"));
    assert!(band_at.right() < row_at.right(), "not across the whole row");
}

/// A point of the window well away from the picker: its bottom right corner, outside the picker's frame.
fn away_from_picker(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
) -> gpui_kit::Point<gpui_kit::Pixels> {
    let size = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    let at = gpui_kit::point(
        size.width - gpui_kit::px(4.0),
        size.height - gpui_kit::px(4.0),
    );
    let popup = bounds(cx, window, "picker-popup");
    assert!(
        !popup.contains(&at),
        "the point is off the picker: {at:?} {popup:?}"
    );
    at
}

fn current_picker(cx: &mut TestAppContext) -> Entity<gitpoulpi_desktop::commands::picker::Picker> {
    cx.update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
        .expect("a picker is open")
}

/// The theme and the graph colour pickers do not dim the window behind them (no backdrop), so the preview
/// is seen as it really looks; a press away still closes them and puts the stored theme back. Had they a
/// backdrop, it would take that press itself. The command palette keeps its dimmed backdrop.
#[gpui_kit::test]
fn the_theme_and_graph_colour_pickers_leave_the_window_undimmed(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _ws, _prefs, _repo) = window(cx);
    let stored_bg = skin_bg(cx);

    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open_theme_picker(w, cx)
    })
    .unwrap();
    settle(cx, window);
    assert!(
        current_picker(cx).read_with(cx, |p, _| p.is_see_through()),
        "the theme picker has no backdrop"
    );
    let mut moved = 0;
    while skin_bg(cx) == stored_bg && moved < 10 {
        press(cx, window, "down");
        moved += 1;
    }
    assert_ne!(skin_bg(cx), stored_bg, "a theme is previewed");
    let at = away_from_picker(cx, window);
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
    assert!(
        !dialog_open(cx, window),
        "a press away closed the theme picker"
    );
    assert_eq!(skin_bg(cx), stored_bg, "and put the stored theme back");

    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open_lane_picker(w, cx)
    })
    .unwrap();
    settle(cx, window);
    assert!(
        current_picker(cx).read_with(cx, |p, _| p.is_see_through()),
        "the graph colour picker has no backdrop"
    );
    let at = away_from_picker(cx, window);
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
    assert!(
        !dialog_open(cx, window),
        "a press away closed the graph colour picker"
    );

    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open(w, cx)
    })
    .unwrap();
    settle(cx, window);
    assert!(
        !current_picker(cx).read_with(cx, |p, _| p.is_see_through()),
        "the command palette keeps its backdrop"
    );
    press(cx, window, "escape");
    settle(cx, window);
}
