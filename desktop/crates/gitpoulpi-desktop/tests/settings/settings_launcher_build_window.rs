//! The Launcher page's "Build" row (`ui.launcher_build`, current / newest build), as the terminal UI's
//! (`preferences/launcher_page.rs`): in developer mode, a choice of its two builds, and picking one is
//! written to `config.toml`.

use gitpoulpi_app::settings::pages::Page;
use gitpoulpi_app::settings::Control;
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView};
use gitpoulpi_i18n::msg::launcher as t;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, TestAppContext};

#[gpui_kit::test]
fn the_build_row_is_offered_in_developer_mode_only(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(
        paths.config_file(),
        "[updates]\nmode = \"off\"\n\n[general]\ndev_mode = true\n",
    )
    .unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| settings::open(None, w, cx))
        .unwrap();
    cx.run_until_parked();

    let build_row = |cx: &mut TestAppContext| {
        let pages = cx.update(|cx| settings::model::pages(PrefsStore::get(cx)));
        pages
            .into_iter()
            .find(|p| p.page == Page::Launcher)
            .expect("the Launcher page")
            .items
            .into_iter()
            .find(|i| i.key.as_deref() == Some("ui.launcher_build"))
    };
    let row = build_row(cx).expect("developer mode: the Build row is on the Launcher page");
    assert_eq!(row.row.label, t::BUILD.get());
    let Control::Combo { options, value, .. } = &row.row.control else {
        panic!("a choice: {:?}", row.row.control);
    };
    let words: Vec<&str> = options.iter().map(|(w, _)| w.as_str()).collect();
    assert_eq!(words, [t::BUILD_CURRENT.get(), t::BUILD_NEWEST.get()]);
    assert_eq!(value, "current");

    // Picking the newest build is written to config.toml.
    let view = cx
        .update(|cx| settings::current(cx))
        .expect("Settings are open");
    cx.update_window(window, |_, w, cx| {
        view.update(cx, |v: &mut SettingsView, cx| {
            v.edit("ui.launcher_build", Edit::Text("newest".into()), w, cx)
        });
    })
    .unwrap();
    cx.run_until_parked();
    let stored = Config::load(&paths.config_file()).unwrap();
    assert_eq!(
        stored.get("ui.launcher_build").unwrap(),
        serde_json::json!("newest")
    );
}
