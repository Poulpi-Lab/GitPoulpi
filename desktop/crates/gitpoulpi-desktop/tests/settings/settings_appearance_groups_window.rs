//! Settings > Appearance groups the desktop-only Menu bar and Zoom (%) rows under its Layout heading (the
//! window's frame and size, with the toolbar, status bar and tab positions), not under Date and time:
//! through the real window, the search finds each one and jumps to it, and the row is drawn below the
//! Layout heading and above the Date and time heading.

use crate::gesture_common::{bounds, click_at, double_click_at, drawn, settle};
use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, SettingsView};
use gitpoulpi_i18n::msg::settings_ui as m;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};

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

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx.update(|cx| settings::current(cx)).expect("open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    settle(cx, window);
    out
}

/// The Appearance page's headings (index, label) and the index of the row writing `key`.
fn layout_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    key: &str,
) -> (Vec<(usize, String)>, usize) {
    on_view(cx, window, |v, _, _| {
        let rows = v.page_rows(Page::Appearance);
        let headings = rows
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i.row.control, Control::Heading))
            .map(|(ix, i)| (ix, i.row.label.clone()))
            .collect();
        let at = rows
            .iter()
            .position(|i| i.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("Appearance lists {key}"));
        (headings, at)
    })
}

#[gpui_kit::test]
fn the_menu_bar_and_zoom_rows_sit_under_layout_and_the_search_finds_them(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    for (query, key) in [
        (m::MENU_BAR.get(), "desktop.ui.menu_bar"),
        (m::ZOOM.get(), "desktop.ui.zoom_percent"),
    ] {
        // The search popup finds the row; a double click jumps to it on Appearance.
        on_view(cx, window, |v, w, cx| v.set_query(query, w, cx));
        assert!(drawn(cx, window, "set-popup-row-0"), "{query} is found");
        let at = bounds(cx, window, "set-popup-row-0").center();
        click_at(cx, window, at, Modifiers::default());
        double_click_at(cx, window, at);
        assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Appearance);
        assert_eq!(
            on_view(cx, window, |v, _, _| v.selected_key()),
            Some(key.to_string())
        );

        // In the page: the heading above the row is Layout.
        let (headings, row) = layout_of(cx, window, key);
        let (above, label) = headings
            .iter()
            .rev()
            .find(|(ix, _)| *ix < row)
            .expect("a heading above the row");
        assert_eq!(
            label,
            m::HEADING_LAYOUT.get(),
            "{key} is in the Layout group"
        );
        let below = headings.iter().find(|(ix, _)| *ix > row);
        assert!(
            below.is_some_and(|(_, l)| l == m::HEADING_DATE_TIME.get()),
            "Date and time follows the Layout group: {headings:?}"
        );

        // On screen: the row is drawn between the two headings.
        let drawn_row = bounds(cx, window, &format!("set-row-{row}"));
        let sel = format!("set-heading-{above}");
        if drawn(cx, window, &sel) {
            assert!(bounds(cx, window, &sel).bottom() <= drawn_row.top());
        }
        let (next, _) = below.unwrap();
        let sel = format!("set-heading-{next}");
        assert!(
            drawn(cx, window, &sel),
            "the Date and time heading is drawn"
        );
        assert!(bounds(cx, window, &sel).top() >= drawn_row.bottom());
    }
}
