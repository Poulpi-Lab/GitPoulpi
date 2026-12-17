//! The list pages of Settings through the real window: Profiles, Open in and the Images editors. Add,
//! duplicate, remove (asks first), reorder and the typed rows write the whole array to `config.toml`;
//! `tui.toml` is never opened.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use std::path::Path;

use gitpoulpi_app::settings::lists::ListOp;
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, ListCmd, SettingsView};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

static SPAWNED: std::sync::Mutex<Vec<Vec<String>>> = std::sync::Mutex::new(Vec::new());

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    for key in keys.split(' ') {
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn setup(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    ConfigPaths,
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
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    (window, paths, dir, repo)
}

fn open(cx: &mut TestAppContext, window: AnyWindowHandle, page: Page) {
    cx.update_window(window, |_, w, cx| {
        let view = settings::open(Some(page), w, cx);
        view.update(cx, |v, cx| v.set_sub_tab(settings::SubTab::List, w, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_list_pages_edit_and_write_their_arrays(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, paths, _dir, _repo) = setup(cx);
    open(cx, window, Page::Profiles);
    assert!(on_view(cx, window, |v, _, _| v
        .pages()
        .contains(&Page::Profiles)));
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Profiles);

    // ---- Add makes a profile, selected, and writes `[[profiles]]`.
    on_view(cx, window, |v, w, cx| v.list_command(ListCmd::Add, w, cx));
    on_view(cx, window, |v, w, cx| v.list_command(ListCmd::Add, w, cx));
    let c = config(&paths);
    assert_eq!(c.profiles.len(), 2);
    assert_eq!(
        on_view(cx, window, |v, _, _| v.list_pane().unwrap().selected),
        1
    );

    // ---- A typed row writes into the selected profile only.
    let key = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                settings::Vis::Item(p, i) => v.item(*p, *i).and_then(|it| it.key.clone()),
                _ => None,
            })
            .find(|k| k.contains("Profile(1, AuthorEmail)"))
    })
    .expect("the email row of the second profile");
    on_view(cx, window, |v, w, cx| {
        v.type_in(&key, " me@example.com ", w, cx)
    });
    let c = config(&paths);
    assert_eq!(c.profiles[1].author_email, "me@example.com");
    assert_eq!(c.profiles[0].author_email, "");

    // ---- Duplicate, then reorder with the keys (Alt+Up moves the selected item up).
    on_view(cx, window, |v, w, cx| {
        v.list_command(ListCmd::Duplicate, w, cx)
    });
    assert_eq!(config(&paths).profiles.len(), 3);
    let order = |paths: &ConfigPaths| {
        config(paths)
            .profiles
            .iter()
            .map(|p| p.id.clone())
            .collect::<Vec<_>>()
    };
    let before = order(&paths);
    on_view(cx, window, |v, _, cx| v.focus_list_line(cx));
    press(cx, window, "alt-up");
    let after = order(&paths);
    assert_eq!(
        after[1], before[2],
        "the duplicate moved up: {before:?} {after:?}"
    );
    assert_eq!(after[2], before[1]);
    assert_eq!(
        on_view(cx, window, |v, _, _| v.list_pane().unwrap().selected),
        1
    );

    // ---- Remove asks first for an item that was edited; Cancel keeps it.
    on_view(cx, window, |v, w, cx| {
        v.list_command(ListCmd::Remove, w, cx)
    });
    assert!(cx
        .update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap());
    press(cx, window, "enter");
    assert_eq!(config(&paths).profiles.len(), 3, "Cancel keeps it");
    on_view(cx, window, |v, w, cx| {
        v.list_command(ListCmd::Remove, w, cx)
    });
    press(cx, window, "right enter");
    assert_eq!(config(&paths).profiles.len(), 2, "the answer removes it");

    // ---- The list keys themselves (`preferences.list_*`), as the terminal UI's: Insert adds, Ctrl+D
    // duplicates, Alt+Down moves down, Delete removes an untouched item at once.
    on_view(cx, window, |v, _, cx| v.focus_list_line(cx));
    press(cx, window, "insert");
    assert_eq!(config(&paths).profiles.len(), 3, "Insert");
    press(cx, window, "ctrl-d");
    assert_eq!(config(&paths).profiles.len(), 4, "Ctrl+D");
    let before = order(&paths);
    press(cx, window, "alt-up");
    press(cx, window, "alt-down");
    assert_eq!(order(&paths), before, "Alt+Up then Alt+Down");
    press(cx, window, "delete");
    if cx
        .update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
    {
        press(cx, window, "right enter");
    }
    assert_eq!(config(&paths).profiles.len(), 3, "Delete");

    // ---- The active profile choice writes the id, not the label.
    let active_key = "general.active_profile".to_string();
    on_view(cx, window, |v, w, cx| {
        v.edit(
            &active_key,
            gitpoulpi_desktop::settings::edit::Edit::Index(2),
            w,
            cx,
        )
    });
    assert_eq!(
        config(&paths).general.active_profile,
        config(&paths).profiles[1].id
    );
    assert!(!paths.tui_file().exists(), "tui.toml is never created");

    // ---- Open in: Add a custom entry, rename it, reorder it; the array lands in config.toml.
    open(cx, window, Page::OpenIn);
    // The Add menu ends with "Custom": an index past the presets adds a blank entry.
    let menu_len = on_view(cx, window, |v, _, _| {
        match &v.list_pane().unwrap().spec.add {
            gitpoulpi_app::settings::lists::AddKind::Menu(m) => m.len(),
            _ => 0,
        }
    });
    assert!(menu_len >= 1);
    on_view(cx, window, |v, w, cx| {
        v.list_op(ListOp::Add(Some(menu_len - 1)), w, cx)
    });
    let list = config(&paths).ui.open_in.expect("the array is written");
    let n = list.len();
    assert!(
        list.last().unwrap().command.is_empty(),
        "a custom entry is blank"
    );
    let label_key = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                settings::Vis::Item(p, i) => v.item(*p, *i).and_then(|it| it.key.clone()),
                _ => None,
            })
            .find(|k| k.contains("Label"))
    })
    .expect("the label row");
    on_view(cx, window, |v, w, cx| v.type_in(&label_key, "Mine", w, cx));
    assert_eq!(
        config(&paths).ui.open_in.unwrap().last().unwrap().label,
        "Mine"
    );
    // A label already taken is refused with the reason and nothing is written.
    let first = config(&paths).ui.open_in.unwrap()[0].label.clone();
    let before = read(&paths.config_file());
    on_view(cx, window, |v, w, cx| v.type_in(&label_key, &first, w, cx));
    assert!(on_view(cx, window, |v, _, _| v.message().is_some()));
    assert_eq!(read(&paths.config_file()), before);
    // Move the last entry to the top: the order persists.
    on_view(cx, window, |v, w, cx| v.move_list_item(n - 1, 0, w, cx));
    assert_eq!(config(&paths).ui.open_in.unwrap()[0].label, "Mine");

    // ---- Images: the same list over its own array.
    open(cx, window, Page::Images);
    assert!(on_view(cx, window, |v, _, _| v.list_pane().is_some()));
    on_view(cx, window, |v, w, cx| v.list_command(ListCmd::Add, w, cx));
    let images_menu = on_view(cx, window, |v, _, _| {
        match &v.list_pane().unwrap().spec.add {
            gitpoulpi_app::settings::lists::AddKind::Menu(m) => m.len(),
            _ => 0,
        }
    });
    assert!(images_menu >= 1);
    assert!(!paths.tui_file().exists());

    // ---- Images: "Test with a sample image" opens a read-only sample copy with the selected editor.
    gitpoulpi_desktop::commands::file_ops::set_spawner(|argv, _| {
        SPAWNED.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    on_view(cx, window, |v, w, cx| {
        v.list_op(ListOp::Add(Some(images_menu - 1)), w, cx)
    });
    let command_key = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                settings::Vis::Item(p, i) => v.item(*p, *i).and_then(|it| it.key.clone()),
                _ => None,
            })
            .find(|k| k.contains("Command"))
    })
    .expect("the command row");
    on_view(cx, window, |v, w, cx| {
        v.type_in(&command_key, "sample-viewer ${file}", w, cx)
    });
    use gitpoulpi_app::settings::lists::editors::{EditorButton, EditorsPage};
    on_view(cx, window, |v, w, cx| {
        v.press_action(
            gitpoulpi_app::settings::Action::Editor(EditorsPage::Images, EditorButton::Test),
            w,
            cx,
        )
    });
    let spawned = SPAWNED.lock().unwrap().clone();
    // The sample copy goes with the test (the application removes it when it quits).
    let _gone = spawned
        .iter()
        .flatten()
        .find(|x| x.contains("gitpoulpi-sample"))
        .map(|s| gitpoulpi_link::image_editor::CopyGuard(s.into()));
    assert!(
        spawned
            .iter()
            .any(|a| a[0] == "sample-viewer" && a.iter().any(|x| x.contains("gitpoulpi-sample"))),
        "{spawned:?}"
    );
    assert!(on_view(cx, window, |v, _, _| v
        .message()
        .is_some_and(|m| !m.error)));
}
