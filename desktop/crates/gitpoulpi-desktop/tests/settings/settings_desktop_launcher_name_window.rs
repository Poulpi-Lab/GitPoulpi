//! Settings > Launcher's launcher name and octopus colour rows through the real window (see the tests).

use std::path::Path;

use gitpoulpi_app::palette::{PaletteCommand, SettingOp};
use gitpoulpi_app::settings::{palette_rows, Control, Page};
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::{self, catalog::Command};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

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

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(std::time::Duration::from_millis(60));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
}

fn open(cx: &mut TestAppContext, window: AnyWindowHandle, page: Page) {
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(page), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, 5);
}

/// The desktop's launcher name row (Settings > Launcher): default `GitPoulpi Desktop`, a typed name
/// lands in the installation's entry as `desktop_name` (the terminal launcher's `name` is untouched), a
/// name another installation holds is refused, and an empty value goes back to the default.
#[gpui_kit::test]
fn the_desktop_launcher_name_row_writes_its_own_key_and_refuses_a_taken_name(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    // Another installation already holds a desktop name of its own.
    std::fs::write(
        paths.config_file(),
        "[installation.settings.other1]\nkind = \"portable\"\npath = \"/nowhere/other\"\nname = \"Other\"\ndesktop_name = \"Taken Desk\"\n",
    )
    .unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    open(cx, window, Page::Launcher);

    let key = "installation.desktop_name";
    let text_of = |cx: &mut TestAppContext| {
        on_view(cx, window, |v, _, _| {
            v.visible().iter().find_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).and_then(|it| {
                    (it.key.as_deref() == Some(key)).then(|| match &it.row.control {
                        Control::Text(t) => t.clone(),
                        other => panic!("not a text row: {other:?}"),
                    })
                }),
                _ => None,
            })
        })
    };
    assert_eq!(
        text_of(cx).as_deref(),
        Some("GitPoulpi Desktop"),
        "the row is there, with the default name"
    );
    // A taken name is refused and writes nothing.
    on_view(cx, window, |v, w, cx| {
        v.edit(key, Edit::Text("taken desk".into()), w, cx)
    });
    assert!(
        !read(&paths.config_file()).contains("taken desk"),
        "{}",
        read(&paths.config_file())
    );
    // A free name is written under its own key.
    on_view(cx, window, |v, w, cx| {
        v.edit(key, Edit::Text("My Desk".into()), w, cx)
    });
    settle(cx, 3);
    let config = Config::load(&paths.config_file()).unwrap();
    assert!(
        config
            .installation
            .settings
            .values()
            .any(|e| e.desktop_name == "My Desk" && e.name != "My Desk"),
        "{}",
        read(&paths.config_file())
    );
    assert_eq!(text_of(cx).as_deref(), Some("My Desk"));
    // Empty: the computed default again, nothing stored.
    on_view(cx, window, |v, w, cx| {
        v.edit(key, Edit::Text(String::new()), w, cx)
    });
    settle(cx, 3);
    assert!(!read(&paths.config_file()).contains("My Desk"));
    assert_eq!(text_of(cx).as_deref(), Some("GitPoulpi Desktop"));
}

/// The label and key of every row on show.
fn shown_rows(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<(String, Option<String>)> {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v
                    .item(*p, *i)
                    .map(|it| (it.row.label.clone(), it.key.clone())),
                _ => None,
            })
            .collect()
    })
}

/// Settings > Launcher in the desktop shows ONE launcher name row and ONE octopus colour row, under the
/// terminal UI's labels, and both are the desktop's own: they edit `desktop_name` and `desktop_logo_color`
/// only (the terminal UI's `name`, `logo_color` and `ui.logo_color` stay as they were). The palette's
/// `Settings: Launcher name` / `Octopus colour` rows land on them.
#[gpui_kit::test]
fn the_launcher_page_has_one_name_and_one_colour_row_and_both_are_the_desktops(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::{desktop as d, launcher as t};
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(paths.config_file(), "[ui]\nlogo_color = \"sun\"\n").unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    open(cx, window, Page::Launcher);

    let shown = shown_rows(cx, window);
    let keys_of = |label: &str| -> Vec<Option<String>> {
        shown
            .iter()
            .filter(|(l, _)| l == label)
            .map(|(_, k)| k.clone())
            .collect()
    };
    assert_eq!(
        keys_of(t::NAME.get()),
        vec![Some("installation.desktop_name".to_string())],
        "one launcher name row, the desktop's: {shown:?}"
    );
    assert_eq!(
        keys_of(t::COLOR.get()),
        vec![Some("installation.desktop_logo_color".to_string())],
        "one octopus colour row, the desktop's: {shown:?}"
    );
    // No other row of the page edits a name or a colour of an installation.
    let named: Vec<&str> = shown
        .iter()
        .filter_map(|(_, k)| k.as_deref())
        .filter(|k| k.starts_with("installation.") && (k.contains("name") || k.contains("color")))
        .collect();
    assert_eq!(
        named,
        [
            "installation.desktop_name",
            "installation.name_with_version",
            "installation.desktop_logo_color"
        ],
        "{shown:?}"
    );
    let help_of = |cx: &mut TestAppContext, key: &str| {
        on_view(cx, window, |v, _, _| {
            v.item_of(key)
                .and_then(|(p, i)| v.item(p, i).and_then(|it| it.row.help.clone()))
        })
    };
    assert_eq!(
        help_of(cx, "installation.desktop_name").as_deref(),
        Some(d::LAUNCHER_NAME_HELP.get()),
        "the help says it names the desktop's launchers"
    );
    assert_eq!(
        help_of(cx, "installation.desktop_logo_color").as_deref(),
        Some(d::LOGO_COLOR_HELP.get()),
        "the help says it is the desktop's octopus"
    );

    // Each edit changes the desktop's key only.
    let id = cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::get(cx)
            .identity()
            .id
            .clone()
    });
    let entry = |_: &mut TestAppContext| {
        let config = Config::load(&paths.config_file()).unwrap();
        let entry = config
            .installation
            .settings
            .get(&id)
            .cloned()
            .unwrap_or_default();
        (config.ui.logo_color.clone(), entry)
    };
    let (ui_before, before) = entry(cx);
    on_view(cx, window, |v, w, cx| {
        v.edit(
            "installation.desktop_name",
            Edit::Text("Desk Name".into()),
            w,
            cx,
        )
    });
    settle(cx, 3);
    let slug = gitpoulpi_link::logo_colors::ways()
        .iter()
        .map(|w| w.slug.clone())
        .find(|s| s != "sun" && *s != before.desktop_logo_color)
        .unwrap();
    on_view(cx, window, |v, w, cx| {
        v.edit(
            "installation.desktop_logo_color",
            Edit::Text(slug.clone()),
            w,
            cx,
        )
    });
    settle(cx, 3);
    let (ui_after, after) = entry(cx);
    let file = read(&paths.config_file());
    assert_eq!(after.desktop_name, "Desk Name", "{file}");
    assert_eq!(after.desktop_logo_color, slug, "{file}");
    assert_eq!(
        after.name, before.name,
        "the terminal name is the terminal UI's: {file}"
    );
    assert_eq!(
        after.logo_color, before.logo_color,
        "the terminal colour is the terminal UI's: {file}"
    );
    assert_eq!(
        ui_after, ui_before,
        "ui.logo_color is the terminal UI's: {file}"
    );

    // The palette's rows of the shared settings land on the desktop's rows.
    for (shared, own) in [
        ("installation.name", "installation.desktop_name"),
        ("installation.logo_color", "installation.desktop_logo_color"),
    ] {
        let op = palette_rows::entries()
            .iter()
            .find_map(|e| match e.command {
                PaletteCommand::Setting(op)
                    if !matches!(op, SettingOp::Choose(..))
                        && palette_rows::row_of(op).is_some_and(|r| r.key == shared) =>
                {
                    Some(op)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("a palette row for {shared}"));
        // Start from another row, so a palette row that finds nothing cannot pass.
        assert!(on_view(cx, window, |v, w, cx| v.select_key(
            "installation.env",
            w,
            cx
        )));
        cx.update_window(window, |_, w, cx| {
            commands::run(Command::Palette(PaletteCommand::Setting(op)), w, cx)
        })
        .unwrap();
        settle(cx, 2);
        assert_eq!(
            on_view(cx, window, |v, _, _| v.selected_key()).as_deref(),
            Some(own),
            "the palette's {shared} row"
        );
        // Close what it opened (a picker or an editor) before the next one.
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(gpui_kit::Keystroke::parse("escape").unwrap(), cx);
        })
        .unwrap();
        settle(cx, 1);
        open(cx, window, Page::Launcher);
    }
    // Neither the palette nor the edits wrote a terminal key.
    let (ui_end, end) = entry(cx);
    assert_eq!((end.name, end.logo_color), (before.name, before.logo_color));
    assert_eq!(ui_end, ui_before);
}
