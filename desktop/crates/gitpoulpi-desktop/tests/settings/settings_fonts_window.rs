//! The per-area fonts (`desktop.ui.font_<area>_family|size|weight`), through the real window: the Log's
//! rows are drawn in the lighter built-in look by default (13 px, regular weight, in the 22 px rows), a
//! font setting applies at once and to its own area only, the values round-trip through `desktop.toml`
//! (read at start, written by Settings), a value that cannot be read is the area's default, and every font
//! row is a Settings row and a palette row.

use crate::commit_ops_common::{open, repo_with_side, wait_until};
use crate::gesture_common::settle;
use gitpoulpi_config::{ConfigPaths, DesktopConfig, FontArea, FontWeightPref};
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::weight::{drawn_text, forget, DrawnText};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

type Opened = (
    AnyWindowHandle,
    Entity<Workspace>,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
);

/// A window on a small repository, its config folder holding `desktop_toml` first when given.
fn window(cx: &mut TestAppContext, desktop_toml: Option<&str>) -> Opened {
    let repo = repo_with_side();
    let prefs = tempfile::tempdir().unwrap();
    if let Some(text) = desktop_toml {
        std::fs::write(prefs.path().join("desktop.toml"), text).unwrap();
    }
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    (window, ws, prefs, repo)
}

/// The text styles the next frame draws: the selected Log row's Message and SHA cells, and the base
/// text of the window, the Refs pane and the details pane.
struct Frame {
    message: DrawnText,
    sha: DrawnText,
    ui: DrawnText,
    sidebar: DrawnText,
    details: DrawnText,
}

fn frame(cx: &mut TestAppContext, window: AnyWindowHandle) -> Frame {
    forget();
    settle(cx, window);
    let get = |sel: &str| drawn_text(sel).unwrap_or_else(|| panic!("`{sel}` was not drawn"));
    Frame {
        message: get("log-message-text"),
        sha: get("log-sha-text"),
        ui: get("font-area-ui"),
        sidebar: get("font-area-sidebar"),
        details: get("font-area-details"),
    }
}

fn set(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str, value: &str) {
    cx.update(|cx| PrefsStore::set_setting(cx, key, value))
        .unwrap();
    settle(cx, window);
}

#[gpui_kit::test]
fn the_log_rows_are_drawn_smaller_and_regular_by_default(cx: &mut TestAppContext) {
    let (window, _ws, _prefs, _repo) = window(cx, None);
    let f = frame(cx, window);
    for (what, t) in [("Message", &f.message), ("SHA", &f.sha)] {
        assert_eq!(t.size, 13.0, "{what} is 13 px");
        assert_eq!(t.weight, 400.0, "{what} is regular, not bold");
        assert_eq!(t.family.as_ref(), gitpoulpi_desktop::fonts::UI_FAMILY);
        assert!(!t.italic);
        assert!(
            t.glyph_height <= gitpoulpi_desktop::graph::ch(),
            "{what}'s glyphs ({}) fit the {} px row",
            t.glyph_height,
            gitpoulpi_desktop::graph::ch()
        );
    }
    // The rest of the window keeps its look: the base text is the 16 px rem.
    assert_eq!(f.ui.size, 16.0);
    assert_eq!(f.sidebar.size, 16.0);
}

#[gpui_kit::test]
fn a_font_setting_applies_at_once_to_its_own_area_only(cx: &mut TestAppContext) {
    let (window, _ws, _prefs, _repo) = window(cx, None);
    let before = frame(cx, window);
    set(cx, window, "desktop.ui.font_log_size", "15");
    set(cx, window, "desktop.ui.font_log_weight", "semibold");
    set(
        cx,
        window,
        "desktop.ui.font_log_family",
        gitpoulpi_desktop::fonts::MONO_FAMILY,
    );
    let log = frame(cx, window);
    assert_eq!(
        (
            log.message.size,
            log.message.weight,
            log.message.family.as_ref()
        ),
        (15.0, 600.0, gitpoulpi_desktop::fonts::MONO_FAMILY),
        "the Log's Message follows its font at once"
    );
    assert_eq!(log.sha.size, 15.0, "and so do the other cells");
    assert_eq!(log.ui, before.ui, "the window's base text is left alone");
    assert_eq!(log.sidebar, before.sidebar, "the Refs pane is left alone");
    assert_eq!(
        log.details, before.details,
        "the details pane is left alone"
    );

    set(cx, window, "desktop.ui.font_sidebar_size", "20");
    set(cx, window, "desktop.ui.font_sidebar_weight", "light");
    let side = frame(cx, window);
    assert_eq!((side.sidebar.size, side.sidebar.weight), (20.0, 300.0));
    assert_eq!(side.message, log.message, "the Log is left alone");
    assert_eq!(side.ui, before.ui);
    assert_eq!(side.details, before.details);

    set(cx, window, "desktop.ui.font_details_size", "16");
    let details = frame(cx, window);
    assert_eq!(details.details.size, 16.0 * 16.0 / 13.0);
    assert_eq!(details.sidebar, side.sidebar);
    assert_eq!(details.message, log.message);

    set(cx, window, "desktop.ui.font_ui_size", "18");
    set(cx, window, "desktop.ui.font_ui_weight", "medium");
    let ui = frame(cx, window);
    assert_eq!((ui.ui.size, ui.ui.weight), (18.0, 500.0));
    assert_eq!(ui.message, log.message, "the Log keeps its own size");
    assert_eq!(ui.sidebar, side.sidebar, "the Refs pane keeps its own size");

    set(cx, window, "desktop.ui.font_code_size", "14");
    set(cx, window, "desktop.ui.font_code_weight", "bold");
    let code = cx.update(|_| gitpoulpi_desktop::fonts::area(FontArea::Code));
    assert_eq!((code.size, code.weight.0), (14.0, 700.0));
    assert_eq!(frame(cx, window).message, log.message);
}

#[gpui_kit::test]
fn the_fonts_round_trip_through_desktop_toml(cx: &mut TestAppContext) {
    let (window, _ws, prefs, _repo) = window(
        cx,
        Some("[ui]\nfont_log_size = 11\nfont_log_weight = \"light\"\nfont_sidebar_size = 14\n"),
    );
    let f = frame(cx, window);
    assert_eq!(
        (f.message.size, f.message.weight),
        (11.0, 300.0),
        "read at start"
    );
    assert_eq!(f.sidebar.size, 14.0);
    set(cx, window, "desktop.ui.font_code_family", "JetBrains Mono");
    set(cx, window, "desktop.ui.font_details_weight", "bold");
    let back = DesktopConfig::load(&ConfigPaths::for_dir(prefs.path())).unwrap();
    assert_eq!(back.ui.area_font(FontArea::Log).size, 11);
    assert_eq!(
        back.ui.area_font(FontArea::Log).weight,
        FontWeightPref::Light
    );
    assert_eq!(back.ui.area_font(FontArea::Code).family, "JetBrains Mono");
    assert_eq!(
        back.ui.area_font(FontArea::Details).weight,
        FontWeightPref::Bold
    );
    let raw = std::fs::read_to_string(prefs.path().join("desktop.toml")).unwrap();
    assert!(raw.contains("font_details_weight = \"bold\""), "{raw}");
    assert!(
        !raw.contains("font_ui_size"),
        "an untouched area is not written: {raw}"
    );
    // The Settings rows show what the file holds.
    let shown = cx.update(|cx| {
        gitpoulpi_desktop::settings::model::pages(PrefsStore::get(cx))
            .into_iter()
            .flat_map(|p| p.items)
            .filter_map(|i| Some((i.key.clone()?, i.row.value_text(|t| t.to_string()))))
            .collect::<Vec<_>>()
    });
    let value = |key: &str| {
        shown
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("no Settings row writes {key}"))
    };
    assert_eq!(value("desktop.ui.font_log_size"), "11");
    assert_eq!(value("desktop.ui.font_details_weight"), "Bold");
    assert_eq!(value("desktop.ui.font_code_family"), "JetBrains Mono");
}

#[gpui_kit::test]
fn font_values_that_cannot_be_read_are_the_default(cx: &mut TestAppContext) {
    let (window, _ws, _prefs, _repo) = window(
        cx,
        Some(
            "[ui]\nfont_log_size = 99\nfont_log_weight = \"heavy\"\nfont_log_family = \"  \"\n\
             font_sidebar_size = \"big\"\nfont_ui_weight = 3\n",
        ),
    );
    let f = frame(cx, window);
    assert_eq!(f.message.size, 13.0);
    assert_eq!(f.message.weight, 400.0);
    assert_eq!(
        f.message.family.as_ref(),
        gitpoulpi_desktop::fonts::UI_FAMILY
    );
    assert_eq!(f.sidebar.size, 16.0);
    assert_eq!(f.ui.weight, 400.0);
    // The writer refuses them, and the window keeps drawing what it drew.
    for (key, value) in [
        ("desktop.ui.font_log_size", "99"),
        ("desktop.ui.font_log_weight", "heavy"),
    ] {
        assert!(
            cx.update(|cx| PrefsStore::set_setting(cx, key, value))
                .is_err(),
            "{key} = {value} is refused"
        );
    }
    assert_eq!(frame(cx, window).message, f.message);
}

#[gpui_kit::test]
fn every_font_setting_is_a_settings_row_and_a_palette_row(cx: &mut TestAppContext) {
    let (window, _ws, _prefs, _repo) = window(cx, None);
    let keys: Vec<String> = cx.update(|cx| {
        gitpoulpi_desktop::settings::model::pages(PrefsStore::get(cx))
            .into_iter()
            .filter(|p| p.page == gitpoulpi_app::settings::Page::Appearance)
            .flat_map(|p| p.items)
            .filter_map(|i| i.key)
            .collect()
    });
    let rows: Vec<String> = cx
        .update_window(window, |_, w, cx| {
            let state = gitpoulpi_desktop::commands::context::window_state(w, cx);
            gitpoulpi_desktop::commands::palette::rows("font", state.palette_context())
                .into_iter()
                .map(|r| r.label.to_string())
                .collect()
        })
        .unwrap();
    for area in FontArea::ALL {
        for key in gitpoulpi_app::settings::desktop_only::font_keys(area) {
            assert!(keys.iter().any(|k| k == key), "{key} is on Appearance");
        }
    }
    for label in [
        "Settings: Log font...",
        "Settings: Log font size...",
        "Settings: Log font weight: Light",
        "Settings: Code font weight: Bold",
        "Settings: Interface font...",
        "Settings: Details pane font size...",
        "Settings: Side panels font weight: Semibold",
    ] {
        assert!(
            rows.iter().any(|r| r == label),
            "palette lists {label}: {rows:?}"
        );
    }
}

/// A font family's list opens inside the window. The family field fills the row, so its arrow sits at
/// the window's right edge: a list hung from the arrow's left edge ran out of the window.
#[gpui_kit::test]
fn a_font_family_list_opens_inside_the_window(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, click_at, reveal};
    use gitpoulpi_desktop::settings::{self, Vis};
    let (window, _ws, _prefs, _repo) = window(cx, None);
    cx.update_window(window, |_, w, cx| {
        settings::open(None, w, cx);
    })
    .unwrap();
    settle(cx, window);
    let view = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    let key = "desktop.ui.font_log_family";
    let line = cx
        .update_window(window, |_, w, cx| {
            view.update(cx, |v, cx| {
                v.set_page(gitpoulpi_app::settings::Page::Appearance, w, cx);
                v.visible().iter().position(|l| match l {
                    Vis::Item(p, i) => v.item(*p, *i).and_then(|it| it.key.as_deref()) == Some(key),
                    _ => false,
                })
            })
        })
        .unwrap()
        .expect("a line writes the Log's family");
    settle(cx, window);
    let sel = format!("set-pick-{line}");
    reveal(cx, window, &sel);
    let arrow = bounds(cx, window, &sel);
    click_at(cx, window, arrow.center(), gpui_kit::Modifiers::default());
    settle(cx, window);
    let open = cx.read(|cx| view.read(cx).dropdown().map(|d| d.key.clone()));
    assert_eq!(open.as_deref(), Some(key), "the click opened the list");
    let list = bounds(cx, window, "set-dropdown");
    let width = cx
        .update_window(window, |_, w, _| w.viewport_size().width)
        .unwrap();
    assert!(
        list.right() <= width && list.left() >= gpui_kit::px(0.0),
        "the list ({:?}..{:?}) stays in the window (width {width:?})",
        list.left(),
        list.right()
    );
}
