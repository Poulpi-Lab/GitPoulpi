//! Two looks of the terminal UI's Settings that the desktop copies, through the real window: the title of a
//! list drawn in the top border of its box (not above it), and the row a search jump lands on flashing
//! until the next key or click.

use crate::gesture_common::{bounds, click_at, double_click_at, drawn, settle};
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, SettingsView, SubTab};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{
    px, AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, TestAppContext,
};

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
        settings::open(Some(Page::Profiles), w, cx);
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

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    settle(cx, window);
}

#[gpui_kit::test]
fn a_list_title_is_drawn_in_the_top_border_of_its_box(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    on_view(cx, window, |v, w, cx| v.set_sub_tab(SubTab::List, w, cx));
    assert!(
        drawn(cx, window, "set-list-title"),
        "the list has its title"
    );
    let title = bounds(cx, window, "set-list-title");
    let list = bounds(cx, window, "set-list-box");
    // The border runs through the middle of the title: the box starts inside the title's height.
    assert!(
        title.top() < list.top() && list.top() < title.bottom(),
        "title {title:?} straddles the top edge of {list:?}"
    );
    // It starts a little right of the corner, inside the box's width.
    assert!(title.left() > list.left() && title.left() < list.left() + px(40.0));
    assert!(title.right() < list.right());
    // Nothing of the title is above the box as a line of its own: the box is the first thing of the list.
    let pane = bounds(cx, window, "settings-list-pane");
    assert!(
        pane.top() + px(24.0) > title.top(),
        "no title line of its own above the border"
    );
    // No line runs through the title: it sits in a notch of the top line.
    crate::gesture_common::assert_title_notched(cx, window, "set-list-title");
}

#[gpui_kit::test]
fn a_search_jump_flashes_its_row_until_the_next_key_or_click(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, _dir, _repo) = open(cx);
    assert_eq!(on_view(cx, window, |v, _, _| v.flashing()), None);
    on_view(cx, window, |v, w, cx| v.set_query("minimap", w, cx));
    let at = bounds(cx, window, "set-popup-row-0").center();
    double_click_at(cx, window, at);
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::DiffEditor);
    let (flash, selected) = on_view(cx, window, |v, _, _| {
        let sel = v.selected();
        (
            v.flashing(),
            v.visible().iter().position(|l| Some(l) == sel.as_ref()),
        )
    });
    let landed = flash.expect("the jump flashes the row it landed on");
    assert_eq!(
        Some(landed),
        selected,
        "the flash is on the row the jump selected"
    );
    assert!(
        drawn(cx, window, &format!("set-label-{landed}")),
        "the flashed row is drawn"
    );
    // A key puts the flash out.
    press(cx, window, "down");
    assert_eq!(on_view(cx, window, |v, _, _| v.flashing()), None);
    // So does a click anywhere on the panel.
    on_view(cx, window, |v, w, cx| v.set_query("minimap", w, cx));
    let at = bounds(cx, window, "set-popup-row-0").center();
    double_click_at(cx, window, at);
    assert!(on_view(cx, window, |v, _, _| v.flashing()).is_some());
    let title = bounds(cx, window, "settings-left").center();
    click_at(cx, window, title, Modifiers::default());
    assert_eq!(on_view(cx, window, |v, _, _| v.flashing()), None);
    // Changing the page lights nothing.
    on_view(cx, window, |v, w, cx| v.set_page(Page::General, w, cx));
    assert_eq!(on_view(cx, window, |v, _, _| v.flashing()), None);
}
