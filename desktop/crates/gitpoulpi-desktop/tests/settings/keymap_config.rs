//! The keymap installed from `desktop.toml` is process-wide: this test has a binary of its own so no
//! other window re-installs the defaults while it runs.

use std::path::Path;

use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

fn fixture() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a", "second")
        .unwrap()
        .build()
}

fn open(
    cx: &mut TestAppContext,
    repo: &Path,
    config_dir: &Path,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let backend = Backend::start(repo).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(config_dir)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let opened = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    opened
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn dialog_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
}

#[gpui_kit::test]
fn a_remapped_key_follows_desktop_toml(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    // The terminal UI's bindings (`config.toml`) are not the desktop's: only `desktop.toml` counts.
    std::fs::write(
        dir.path().join("config.toml"),
        "[keybindings.global]\npalette = \"Ctrl+J\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("desktop.toml"),
        "[keybindings.global]\npalette = \"Ctrl+K\"\n",
    )
    .unwrap();
    let (window, _ws) = open(cx, repo.root(), dir.path());
    press(cx, window, "ctrl-p");
    assert!(!dialog_open(cx, window), "the old key no longer opens it");
    press(cx, window, "ctrl-j");
    assert!(
        !dialog_open(cx, window),
        "the terminal UI's binding is not the desktop's"
    );
    press(cx, window, "ctrl-k");
    assert!(dialog_open(cx, window), "the configured key does");
}

/// The folder picker's keys are the registry's `folder_picker.*`: rebound in `desktop.toml`, the new
/// chords act and the defaults no longer do.
#[gpui_kit::test]
fn the_folder_pickers_keys_follow_desktop_toml(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::folder_picker::{self, FolderPicker};
    use std::cell::RefCell;
    use std::rc::Rc;
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = fixture();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("desktop.toml"),
        "[keybindings.folder_picker]\n\
         choose = \"Alt+U\"\n\
         new_folder = \"Alt+K\"\n\
         filter = \"Alt+Y\"\n\
         toggle_siblings = \"Alt+B\"\n\
         toggle_hidden = \"Alt+J\"\n",
    )
    .unwrap();
    let (window, _ws) = open(cx, repo.root(), dir.path());
    let tree = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tree.path().join("alpha")).unwrap();
    let chosen: Rc<RefCell<Option<std::path::PathBuf>>> = Rc::new(RefCell::new(None));
    let browse = |cx: &mut TestAppContext, chosen: &Rc<RefCell<Option<std::path::PathBuf>>>| {
        let into = chosen.clone();
        let start = tree.path().display().to_string();
        cx.update_window(window, |_, w, cx| {
            folder_picker::open(
                w,
                cx,
                folder_picker::Spec::select_folder("Pick"),
                &start,
                move |path, _, _| *into.borrow_mut() = Some(path),
            )
        })
        .unwrap();
        let p = cx.update(|cx| folder_picker::current(cx)).unwrap();
        for _ in 0..400 {
            cx.run_until_parked();
            if p.read_with(cx, |p, _| p.loaded()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(p.read_with(cx, |p, _| p.loaded()), "the listing");
        p
    };
    let in_list = |cx: &mut TestAppContext, p: &gpui_kit::Entity<FolderPicker>| {
        cx.update_window(window, |_, w, cx| p.read(cx).list_has_keyboard(w))
            .unwrap()
    };
    let p = browse(cx, &chosen);
    press(cx, window, "alt-h");
    assert!(!p.read_with(cx, |p, _| p.hidden_shown()), "Alt+H is free");
    press(cx, window, "alt-j");
    assert!(p.read_with(cx, |p, _| p.hidden_shown()), "Alt+J toggles");
    press(cx, window, "alt-s");
    assert!(!p.read_with(cx, |p, _| p.siblings_shown()), "Alt+S is free");
    press(cx, window, "alt-b");
    assert!(p.read_with(cx, |p, _| p.siblings_shown()), "Alt+B toggles");
    press(cx, window, "alt-n");
    assert!(in_list(cx, &p), "Alt+N is free");
    press(cx, window, "ctrl-f");
    assert!(in_list(cx, &p), "Ctrl+F is free");
    press(cx, window, "alt-y");
    assert!(!in_list(cx, &p), "Alt+Y goes to the filter");
    press(cx, window, "ctrl-s");
    assert!(chosen.borrow().is_none(), "Ctrl+S is free");
    press(cx, window, "alt-u");
    assert_eq!(chosen.borrow().clone(), Some(tree.path().to_path_buf()));
    let p = browse(cx, &chosen);
    press(cx, window, "alt-k");
    assert!(!in_list(cx, &p), "Alt+K opens the name field");
}
