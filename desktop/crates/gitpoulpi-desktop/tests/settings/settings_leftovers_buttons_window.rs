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

fn open(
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
    (window, paths, dir, repo)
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
fn open_in_and_images_keep_restore_in_general_and_test_in_the_entries_tab(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, paths, _dir, _repo) = open(cx);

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
    assert_eq!(
        config(&paths).ui.image_editors.as_ref().map(|l| l.len()),
        Some(1)
    );
    click(cx, window, &format!("set-btn-{ix}-0"));
    assert!(config(&paths).ui.image_editors.is_none());
    on_view(cx, window, |v, w, cx| v.set_sub_tab(SubTab::List, w, cx));
    let (label, _) = last_row(cx, window);
    assert_eq!(
        label,
        images_t::TEST.get(),
        "Test with a sample image closes the Entries tab"
    );
}

/// The save bar of the Workflow page, pressed by real clicks: it says "No changes" with Discard dimmed,
/// then (a rule added) "Unsaved changes" with Discard lit; `Save to the shared file` writes the workflow
/// file, `Discard changes` drops the draft.
#[gpui_kit::test]
fn the_workflow_save_bar_saves_to_the_shared_file_and_discards_by_click(cx: &mut TestAppContext) {
    use gitpoulpi_app::settings::lists::ListOp;
    use gitpoulpi_i18n::msg::settings_workflow as wf;
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, paths, _dir, _repo) = open(cx);
    let config = config(&paths);
    go(cx, window, Page::Workflow);
    let root = on_view(cx, window, |v, _, _| {
        v.repo_snapshot().map(|s| s.root.clone())
    })
    .expect("a repository is open");
    let shared = gitpoulpi_session::workflow_path_for(&root, &config.session.per_repo_state_dir);
    on_view(cx, window, |v, w, cx| v.set_sub_tab(SubTab::List, w, cx));

    // The bar's row: its buttons in the terminal's order (the shared bar).
    let bar = |cx: &mut TestAppContext| -> (usize, Vec<(String, bool)>, String) {
        on_view(cx, window, |v, _, _| {
            v.visible()
                .iter()
                .enumerate()
                .find_map(|(n, l)| match l {
                    Vis::Item(p, i) => v.item(*p, *i).and_then(|it| match &it.row.control {
                        Control::Buttons(b)
                            if b.iter().any(|b| b.label == wf::SAVE_SHARED.get()) =>
                        {
                            Some((
                                n,
                                b.iter().map(|b| (b.label.clone(), b.enabled)).collect(),
                                it.row.label.clone(),
                            ))
                        }
                        _ => None,
                    }),
                    _ => None,
                })
                .expect("the save bar")
        })
    };
    let (_, buttons, said) = bar(cx);
    assert_eq!(said, wf::NO_CHANGES.get());
    assert_eq!(
        buttons,
        vec![
            (wf::SAVE_SHARED.get().to_string(), true),
            (wf::SAVE_MINE.get().to_string(), true),
            (wf::DISCARD.get().to_string(), false),
        ]
    );

    // A rule makes the draft dirty: Discard lights up; a click on it drops the draft.
    on_view(cx, window, |v, w, cx| {
        v.list_op(ListOp::Add(Some(0)), w, cx)
    });
    let (ix, buttons, said) = bar(cx);
    assert_eq!(said, wf::UNSAVED.get());
    assert!(buttons[2].1, "Discard is lit");
    click(cx, window, &format!("set-btn-{ix}-2"));
    let (_, buttons, said) = bar(cx);
    assert_eq!(said, wf::NO_CHANGES.get(), "Discard dropped the draft");
    assert!(!buttons[2].1);
    assert!(!shared.exists());

    // Save to the shared file writes the workflow file.
    on_view(cx, window, |v, w, cx| {
        v.list_op(ListOp::Add(Some(0)), w, cx)
    });
    let (ix, _, _) = bar(cx);
    click(cx, window, &format!("set-btn-{ix}-0"));
    assert!(
        shared.exists(),
        "the click on Save to the shared file wrote {shared:?}"
    );
}
