//! The command palette is the terminal UI's: as tall (72% of the window, 62% wide), counting the same
//! commands, showing the same shortcut and setting-value columns.

use std::path::Path;

use gitpoulpi_app::palette::{entry_shortcut, PALETTE_COMMANDS};
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::commands::picker;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::AppContext as _;
use gpui_kit::{AnyWindowHandle, Keystroke, TestAppContext, VisualTestContext};

fn open(cx: &mut TestAppContext, repo: &Path, dir: &Path) -> AnyWindowHandle {
    let backend = Backend::start(repo).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(dir)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let (window, _) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    window
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn setup(cx: &mut TestAppContext) -> (AnyWindowHandle, tempfile::TempDir, FixtureRepo) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let window = open(cx, repo.root(), dir.path());
    (window, dir, repo)
}

#[gpui_kit::test]
fn the_palette_takes_the_terminal_uis_share_of_the_window(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "ctrl-p");
    draw(cx, window);
    let popup = VisualTestContext::from_window(window, cx)
        .debug_bounds("picker-popup")
        .expect("the palette is drawn");
    let viewport = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    let w = f32::from(popup.size.width) / f32::from(viewport.width);
    let h = f32::from(popup.size.height) / f32::from(viewport.height);
    assert!((w - 0.62).abs() < 0.02, "width ratio {w}");
    assert!((h - 0.72).abs() < 0.02, "height ratio {h}");
    // Centred, as the terminal UI's `centered_rect`.
    let left = f32::from(popup.origin.x);
    let right = f32::from(viewport.width) - f32::from(popup.origin.x + popup.size.width);
    assert!((left - right).abs() < 4.0, "centred: {left} / {right}");
}

/// The terminal UI's palette field is empty: the key hint is the band under the list only, never the
/// field's placeholder.
#[gpui_kit::test]
fn the_palette_field_is_empty_and_the_hint_is_the_band_under_the_list(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "ctrl-p");
    draw(cx, window);
    let (placeholder, footer) = cx.update(|cx| {
        let p = picker::current(cx).expect("the palette is open");
        let p = p.read(cx);
        (
            p.placeholder().to_string(),
            p.footer_text().map(|t| t.to_string()),
        )
    });
    assert_eq!(placeholder, "", "no hint in the field");
    assert!(
        footer.is_some_and(|f| !f.is_empty()),
        "the band under the list keeps the hint"
    );
    // The list has its scrollbar on the right edge, as the terminal UI's.
    let mut v = VisualTestContext::from_window(window, cx);
    let bar = v
        .debug_bounds("picker-scrollbar")
        .expect("the list's scrollbar");
    let popup = v.debug_bounds("picker-popup").expect("the palette");
    assert!(
        (popup.origin.x + popup.size.width - (bar.origin.x + bar.size.width)).abs()
            < gpui_kit::px(16.0),
        "on the right edge: {bar:?} in {popup:?}"
    );
}

/// The title counts what the list can show: with nothing typed the shown count never exceeds the total
/// (it read "Command Palette (1027/990)" when the total was the terminal UI's catalogue while the list
/// held the desktop's own rows), and with nothing hidden (AI on) the two are equal.
#[gpui_kit::test]
fn the_count_is_every_row_an_empty_query_can_list(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "ctrl-p");
    let title = cx.update(|cx| picker::current(cx).unwrap().read(cx).title_text());
    let (shown, total) = title
        .rsplit_once('(')
        .and_then(|(_, n)| n.trim_end_matches(')').split_once('/'))
        .map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap()))
        .unwrap_or_else(|| panic!("no count in {title}"));
    assert!(shown <= total, "{title}");
    let ai_on = gitpoulpi_app::palette::PaletteContext {
        ai_enabled: true,
        ..Default::default()
    };
    let all = cx.update(|_| gitpoulpi_desktop::commands::palette::rows("", ai_on).len());
    assert_eq!(all, total, "{title}");
    assert!(total > 900, "{total}");
}

#[gpui_kit::test]
fn the_shortcut_column_is_the_catalogues_text_values_and_badge_included(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "ctrl-p");
    let rows = cx.update(|cx| picker::current(cx).unwrap().read(cx).rows().to_vec());
    let km = gitpoulpi_app::keymap::current();
    let shown: Vec<String> = rows.iter().map(|r| r.shortcut.to_string()).collect();
    assert!(
        shown.iter().any(|s| s.ends_with(" <badge>")),
        "a Ctrl+N <badge> row keeps its placeholder"
    );
    assert!(
        shown.iter().any(|s| s == "[x]" || s == "[ ]"),
        "a toggle setting shows its box"
    );
    // The same text the terminal UI paints, row for row (the desktop's own Zoom rows aside).
    for entry in PALETTE_COMMANDS.iter().take(40) {
        let want = entry_shortcut(&km, entry);
        if let Some(row) = rows
            .iter()
            .find(|r| r.label == entry.display_label().as_ref())
        {
            assert_eq!(row.shortcut.as_ref(), want, "{}", row.label);
        }
    }
}

/// Typing puts the highlight on the first match, Enter would run it; `Home` and `End` move the list, not the
/// field's caret (the terminal UI's `popup_list::nav`).
#[gpui_kit::test]
fn home_and_end_move_the_palettes_list_and_typing_goes_to_the_first_match(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "ctrl-p");
    let p = cx.update(|cx| picker::current(cx).unwrap());
    let selected = |cx: &mut TestAppContext| p.read_with(cx, |p, _| p.selected());
    let count = p.read_with(cx, |p, _| p.rows().len());
    assert!(count > 3);
    press(cx, window, "down");
    press(cx, window, "down");
    assert_eq!(selected(cx), 2);
    press(cx, window, "end");
    assert_eq!(selected(cx), count - 1, "End: the last row");
    press(cx, window, "home");
    assert_eq!(selected(cx), 0, "Home: the first row");
    press(cx, window, "down");
    cx.simulate_input(window, "fetch");
    assert_eq!(selected(cx), 0, "a typed query highlights its first match");
    assert_eq!(
        p.read_with(cx, |p, cx| p.query_text(cx)),
        "fetch",
        "Home and End left the text alone"
    );
}

fn dialog_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    use gpui_kit::component::WindowExt as _;
    cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
}

fn status_text(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| gitpoulpi_desktop::commands::status::current(cx).map(|s| s.to_string()))
}

/// Enter with nothing matching closes the palette and says "no matching command" in the status line (the
/// terminal UI's palette); the theme picker says "no matching theme" the same way (its `commit`).
#[gpui_kit::test]
fn enter_with_no_match_closes_the_palette_with_a_message(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    press(cx, window, "ctrl-p");
    assert!(dialog_open(cx, window));
    cx.simulate_input(window, "qqqzzzxxx");
    let p = cx.update(|cx| picker::current(cx).unwrap());
    assert_eq!(p.read_with(cx, |p, _| p.rows().len()), 0);
    press(cx, window, "enter");
    assert!(!dialog_open(cx, window), "the palette closed");
    assert_eq!(
        status_text(cx).as_deref(),
        Some(gitpoulpi_i18n::msg::palette::NO_MATCH_STATUS.get())
    );

    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open_theme_picker(w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert!(dialog_open(cx, window));
    cx.simulate_input(window, "qqqzzzxxx");
    press(cx, window, "enter");
    assert!(!dialog_open(cx, window), "the theme picker closed");
    assert_eq!(
        status_text(cx).as_deref(),
        Some(gitpoulpi_i18n::msg::input::NO_MATCHING_THEME.get())
    );
}

/// In a narrow window (800 px) the labels keep the room the keys of the rows in view leave them: the
/// shortcut column is as wide as the longest key on screen (the terminal UI's `shortcut_w`), not the
/// longest key of the whole catalogue, which cut every label to "Navig...".
#[gpui_kit::test]
fn a_narrow_palette_sizes_its_key_column_from_the_rows_in_view(cx: &mut TestAppContext) {
    let (window, _dir, _repo) = setup(cx);
    VisualTestContext::from_window(window, cx)
        .simulate_resize(gpui_kit::size(gpui_kit::px(800.0), gpui_kit::px(600.0)));
    draw(cx, window);
    press(cx, window, "ctrl-p");
    draw(cx, window);
    let mut v = VisualTestContext::from_window(window, cx);
    let popup = v
        .debug_bounds("picker-popup")
        .expect("the palette is drawn");
    let label = v
        .debug_bounds("pick-label-0")
        .expect("the first row's label");
    let rows = v.update(|_, cx| picker::current(cx).expect("open").read(cx).rows().to_vec());
    let longest = rows
        .iter()
        .map(|r| r.shortcut.chars().count())
        .max()
        .unwrap_or(0);
    let in_view = rows
        .iter()
        .take(12)
        .map(|r| r.shortcut.chars().count())
        .max()
        .unwrap_or(0);
    assert!(
        longest > in_view,
        "a longer key further down: {longest} / {in_view}"
    );
    assert!(
        f32::from(label.size.width) > f32::from(popup.size.width) * 0.45,
        "the label keeps most of the row: {label:?} in {popup:?}"
    );
}
