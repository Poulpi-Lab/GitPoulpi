//! Settings > Launcher's desktop launcher name row through the real window (see the test).

use std::path::Path;

use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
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

/// The desktop's own launcher name row (Settings > Launcher): default `GitPoulpi Desktop`, a typed name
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
    // The terminal launcher's name row is still its own.
    let labels: Vec<String> = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).map(|it| it.row.label.clone()),
                _ => None,
            })
            .collect()
    });
    assert!(
        labels
            .iter()
            .any(|l| l == gitpoulpi_i18n::msg::launcher::NAME.get()),
        "{labels:?}"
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
