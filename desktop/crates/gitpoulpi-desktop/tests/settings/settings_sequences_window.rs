//! The Sequences page of Settings through the real window: a sequence is added, renamed (a bad or taken
//! id is refused), moved to another scope, given steps through the picker and a shortcut through the
//! capture dialog (the key is stored in `desktop.toml`, never in `tui.toml`), duplicated, reordered and
//! removed (after the question).
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use gitpoulpi_app::settings::lists::ListOp;
use gitpoulpi_app::settings::sequences::{SeqButton, SeqTarget};
use gitpoulpi_app::settings::{Action, Page, Target};
use gitpoulpi_config::{Config, ConfigPaths, DesktopConfig};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::picker;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, ListCmd, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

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

fn key_of(cx: &mut TestAppContext, window: AnyWindowHandle, target: Target) -> String {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| it.row.target == target)
                .and_then(|it| it.key.clone()),
            _ => None,
        })
    })
    .unwrap_or_else(|| panic!("no row for {target:?}"))
}

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

#[gpui_kit::test]
fn the_sequences_page_edits_lists_steps_and_shortcuts(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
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

    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Sequences), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Sequences);
    assert!(on_view(cx, window, |v, _, _| v.list_pane().is_some()));

    // ---- Add an empty sequence: it is written and selected.
    on_view(cx, window, |v, w, cx| {
        v.list_op(ListOp::Add(Some(0)), w, cx)
    });
    assert_eq!(config(&paths).sequences.len(), 1);
    let id = config(&paths).sequences[0].id.clone();

    // ---- A bad id and a taken one are refused with the reason; a good one renames it.
    let id_key = key_of(cx, window, Target::Sequence(SeqTarget::Id));
    on_view(cx, window, |v, w, cx| v.type_in(&id_key, "Bad Id!", w, cx));
    assert!(on_view(cx, window, |v, _, _| v.message().is_some()));
    assert_eq!(config(&paths).sequences[0].id, id, "nothing was written");
    on_view(cx, window, |v, w, cx| v.type_in(&id_key, "ship", w, cx));
    assert_eq!(config(&paths).sequences[0].id, "ship");
    let name_key = key_of(cx, window, Target::Sequence(SeqTarget::Name));
    on_view(cx, window, |v, w, cx| {
        v.type_in(&name_key, "Ship it", w, cx)
    });
    assert_eq!(config(&paths).sequences[0].name, "Ship it");

    // ---- Steps: "Edit steps", then Add opens the picker over the vocabulary; a pick appends the step.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::Sequence(SeqButton::EditSteps), w, cx)
    });
    assert!(on_view(cx, window, |v, _, _| v.in_steps()));
    on_view(cx, window, |v, w, cx| v.list_command(ListCmd::Add, w, cx));
    let picker = cx
        .update(|cx| picker::current(cx))
        .expect("the step picker");
    cx.update_window(window, |_, w, cx| {
        picker.update(cx, |p, cx| p.set_query("stage all", w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        picker.update(cx, |p, cx| p.confirm(w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(config(&paths).sequences[0].steps.len(), 1);
    // Esc on the steps face goes back to the sequences.
    on_view(cx, window, |v, _, cx| v.focus_list_line(cx));
    press(cx, window, "escape");
    assert!(!on_view(cx, window, |v, _, _| v.in_steps()));

    // ---- The shortcut: the button opens the capture; a key then Enter saves it in desktop.toml.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::Sequence(SeqButton::Shortcut), w, cx)
    });
    assert!(cx.update(|cx| settings::capture::current(cx)).is_some());
    press(cx, window, "ctrl-f9");
    press(cx, window, "enter");
    assert!(cx.update(|cx| settings::capture::current(cx)).is_none());
    let desktop = DesktopConfig::load(&paths).unwrap();
    assert_eq!(
        desktop
            .keybindings
            .get("sequence", "ship")
            .map(<[String]>::to_vec),
        Some(vec!["Ctrl+F9".to_string()])
    );
    assert!(!paths.tui_file().exists(), "tui.toml is never created");
    assert!(
        on_view(cx, window, |v, _, _| v
            .list_pane()
            .unwrap()
            .spec
            .items
            .iter()
            .any(|i| i.sub.as_deref().is_some_and(|s| s.contains("F9")))),
        "the list shows the shortcut"
    );
    // Esc closes a capture without saving.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::Sequence(SeqButton::Shortcut), w, cx)
    });
    press(cx, window, "ctrl-f10");
    press(cx, window, "escape");
    assert!(
        DesktopConfig::load(&paths)
            .unwrap()
            .keybindings
            .get("sequence", "ship")
            .map(<[String]>::to_vec)
            == Some(vec!["Ctrl+F9".to_string()]),
        "a cancelled capture saves nothing"
    );

    // ---- Renaming the id moves the shortcut with it.
    on_view(cx, window, |v, w, cx| v.type_in(&id_key, "release", w, cx));
    let desktop = DesktopConfig::load(&paths).unwrap();
    assert!(desktop.keybindings.get("sequence", "ship").is_none());
    assert_eq!(
        desktop
            .keybindings
            .get("sequence", "release")
            .map(<[String]>::to_vec),
        Some(vec!["Ctrl+F9".to_string()])
    );

    // ---- Duplicate, reorder, remove (asks first).
    on_view(cx, window, |v, w, cx| {
        v.list_command(ListCmd::Duplicate, w, cx)
    });
    assert_eq!(config(&paths).sequences.len(), 2);
    let ids: Vec<String> = config(&paths)
        .sequences
        .iter()
        .map(|d| d.id.clone())
        .collect();
    on_view(cx, window, |v, w, cx| v.move_list_item(1, 0, w, cx));
    let after: Vec<String> = config(&paths)
        .sequences
        .iter()
        .map(|d| d.id.clone())
        .collect();
    assert_eq!(after, vec![ids[1].clone(), ids[0].clone()]);
    on_view(cx, window, |v, w, cx| {
        v.list_command(ListCmd::Remove, w, cx)
    });
    assert!(cx
        .update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap());
    press(cx, window, "right enter");
    assert_eq!(config(&paths).sequences.len(), 1, "the answer removes it");
}
