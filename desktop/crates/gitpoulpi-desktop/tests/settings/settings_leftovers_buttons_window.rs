//! The buttons of the list pages where the terminal UI has them, pressed with real clicks: Open in and
//! Images keep "Restore detected defaults" at the end of their General tab and "Test on current tab" /
//! "Test with a sample image" at the end of the Entries tab.

use std::sync::Mutex;

use crate::gesture_common::{bounds, click_at, reveal, settle};
use gitpoulpi_app::settings::lists::editors::EditorsPage;
use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::{set_list_in_file, Config, ConfigPaths, OpenInEntry};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, SettingsView, SubTab, Vis};
use gitpoulpi_i18n::msg::{settings_images as images_t, settings_open_in as open_t};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};

static SPAWNED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, ConfigPaths, tempfile::TempDir) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(paths.config_file(), "").unwrap();
    for page in [EditorsPage::OpenIn, EditorsPage::Images] {
        let list = vec![OpenInEntry::new("Mine", "mine-tool")];
        set_list_in_file(&paths.config_file(), page.array_key(), &list).unwrap();
    }
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    gitpoulpi_desktop::commands::file_ops::set_spawner(|argv, _| {
        SPAWNED.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    std::mem::forget(repo);
    (window, paths, dir)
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

fn go(cx: &mut TestAppContext, window: AnyWindowHandle, page: Page) {
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(page), w, cx);
    })
    .unwrap();
    settle(cx, window);
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    reveal(cx, window, sel);
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
}

/// The label of the last row of the tab in front, and the index of its line.
fn last_row(cx: &mut TestAppContext, window: AnyWindowHandle) -> (String, usize) {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .enumerate()
            .rev()
            .find_map(|(n, l)| match l {
                Vis::Item(p, i) => v.item(*p, *i).and_then(|it| {
                    matches!(it.row.control, Control::Buttons(_)).then(|| (it.row.label.clone(), n))
                }),
                _ => None,
            })
            .expect("a button row")
    })
}

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

#[gpui_kit::test]
fn open_in_and_images_keep_restore_in_general_and_test_in_the_entries_tab(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, paths, _dir) = open(cx);

    // ---- Open in, Entries tab: the entry's rows end with "Test on current tab"; a click runs it on the
    // folder of the active tab.
    go(cx, window, Page::OpenIn);
    on_view(cx, window, |v, w, cx| v.set_sub_tab(SubTab::List, w, cx));
    let (label, ix) = last_row(cx, window);
    assert_eq!(label, open_t::TEST.get(), "Test closes the Entries tab");
    click(cx, window, &format!("set-btn-{ix}-0"));
    let spawned = SPAWNED.lock().unwrap().clone();
    assert!(
        spawned
            .iter()
            .any(|a| a.first().map(String::as_str) == Some("mine-tool")),
        "the click ran the entry: {spawned:?} / {:?}",
        on_view(cx, window, |v, _, _| v.message().map(|m| m.text.clone()))
    );
    assert!(on_view(cx, window, |v, _, _| v
        .message()
        .is_some_and(|m| !m.error && m.text == open_t::tested("Mine"))));

    // ---- Open in, General tab: "Restore detected defaults" is the last row, under the default entry.
    on_view(cx, window, |v, w, cx| v.set_sub_tab(SubTab::General, w, cx));
    let (label, ix) = last_row(cx, window);
    assert_eq!(label, open_t::RESTORE.get());
    let before = config(&paths).ui.open_in.clone();
    assert_eq!(before.map(|l| l.len()), Some(1));
    click(cx, window, &format!("set-btn-{ix}-0"));
    assert!(
        config(&paths).ui.open_in.is_none(),
        "Restore drops the stored list: the detected defaults come back"
    );

    // ---- Images: the same two buttons on the same two tabs.
    go(cx, window, Page::Images);
    on_view(cx, window, |v, w, cx| v.set_sub_tab(SubTab::General, w, cx));
    let (label, ix) = last_row(cx, window);
    assert_eq!(label, open_t::RESTORE.get());
    assert_eq!(config(&paths).ui.image_editors.as_ref().map(|l| l.len()), Some(1));
    click(cx, window, &format!("set-btn-{ix}-0"));
    assert!(config(&paths).ui.image_editors.is_none());
    on_view(cx, window, |v, w, cx| v.set_sub_tab(SubTab::List, w, cx));
    let (label, _) = last_row(cx, window);
    assert_eq!(label, images_t::TEST.get(), "Test with a sample image closes the Entries tab");
}
