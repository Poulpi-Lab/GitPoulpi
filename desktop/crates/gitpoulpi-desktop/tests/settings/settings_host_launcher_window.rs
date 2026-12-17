//! The file-manager menu, legacy launcher and gone-installation rows of Settings > Launcher through the
//! real window and the palette rows that press them. Every directory is a temp one and the registry is in
//! memory; no real file manager, shortcut or home is touched.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

// Unix only: it simulates a Linux machine (`Os::Linux`, `.desktop` entries, Unix paths such as
// `/opt/gp/gitpoulpi`), and on Windows Create writes no such entry, so the run cannot get past it.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitpoulpi_app::settings::Page;
use gitpoulpi_config::desktop::alias;
use gitpoulpi_config::desktop::folder_menu::Env as MenuEnv;
use gitpoulpi_config::desktop::path::{self as user_path, UserPath, UserPathValues};
use gitpoulpi_config::desktop::registry::MemoryRegistry;
use gitpoulpi_config::desktop::{Dirs, InstallCtx, Place};
use gitpoulpi_config::open_in::Os;
use gitpoulpi_config::Config;
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::settings::{self, SettingsView};
use gitpoulpi_link::launcher::Env;
use gitpoulpi_link::launcher_alias::Machine;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

struct Memory(Mutex<UserPathValues>);

impl UserPath for Memory {
    fn read(&self) -> Result<UserPathValues, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn write(&self, path: &str, added: Option<&str>) -> Result<(), String> {
        *self.0.lock().unwrap() = UserPathValues {
            path: path.into(),
            added: added.map(String::from),
        };
        Ok(())
    }
}

fn temp_env(root: &Path) -> Env {
    std::fs::create_dir_all(root.join("Desktop")).unwrap();
    Env {
        icons: settings::host_page::icon_set,
        os: Os::Linux,
        dirs: Dirs {
            applications: root.join("data/applications"),
            icon_root: root.join("data/icons/hicolor"),
            desktop: Some(root.join("Desktop")),
            ..Dirs::default()
        },
        exe: PathBuf::from("/opt/gp/gitpoulpi"),
        launch_exe: None,
        newest: false,
        has: Arc::new(|p| matches!(p, "kitty" | "foot")),
        which: Arc::new(|_| None),
        refresh_icon_cache: false,
        ctx: InstallCtx::legacy(),
        submenu: String::new(),
    }
}

fn temp_machine(root: &Path) -> Machine {
    let alias = alias::Env {
        os: Os::Linux,
        bin_dir: root.join("home/.local/bin"),
        exe: PathBuf::from("/opt/gp/gitpoulpi"),
        newest: false,
        path_var: Some("/usr/bin".into()),
        pathext: None,
        ctx: InstallCtx::legacy(),
        cargo_home: None,
    };
    let path = user_path::Env {
        os: Os::Linux,
        home: root.join("home"),
        config_home: root.join("home/.config"),
        wanted: vec![PathBuf::from("/opt/gp"), alias.bin_dir.clone()],
        path_var: Some("/usr/bin".into()),
        keep: Vec::new(),
    };
    Machine {
        alias,
        path,
        user: Arc::new(Memory(Mutex::new(UserPathValues::default()))),
        registry: Arc::new(MemoryRegistry::new()),
    }
}

fn menu_env(root: &Path) -> MenuEnv {
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    MenuEnv {
        os: Os::Linux,
        data_home: root.join("data"),
        config_home: root.join("config"),
        home: root.join("home"),
        exe: bin.join("gitpoulpi-tui"),
        helper: Some(bin.join("gitpoulpi")),
        has: Arc::new(|p| p == "dolphin"),
        registry: Arc::new(MemoryRegistry::new()),
        icon_png: Some(vec![1, 2, 3]),
        refresh_hooks: false,
        ctx: InstallCtx::legacy(),
        ico: None,
        submenu: String::new(),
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

fn until(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(25));
        cx.executor().advance_clock(Duration::from_millis(100));
    }
}

fn palette(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::run_id(id, w, cx)
    })
    .unwrap();
    cx.run_until_parked();
}

fn answer(cx: &mut TestAppContext, window: AnyWindowHandle, ix: usize) {
    let done = cx
        .update_window(window, |_, w, cx| {
            gitpoulpi_desktop::dialogs::answer_open(ix, w, cx)
        })
        .unwrap();
    assert!(done, "a question is open");
    cx.run_until_parked();
}

fn message(cx: &mut TestAppContext, window: AnyWindowHandle) -> String {
    on_view(cx, window, |v, _, _| {
        v.message().map(|m| m.text.clone()).unwrap_or_default()
    })
}

#[gpui_kit::test]
fn the_palette_installs_and_removes_the_folder_menu_removes_legacy_launchers_and_forgets_gone_installations(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let prefs = PathBuf::from(std::env::var("GITPOULPI_CONFIG_DIR").unwrap());
    // One other installation whose folder is not there any more.
    std::fs::write(
        prefs.join("config.toml"),
        "[installation.settings.gone1]\nkind = \"portable\"\npath = \"/nowhere/gitpoulpi-gone\"\nname = \"Elsewhere\"\n",
    )
    .unwrap();
    let machine_dir = tempfile::tempdir().unwrap();
    let root = machine_dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("home")).unwrap();

    let backend = gitpoulpi_desktop::daemon::Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(&prefs)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let (window, _ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Launcher), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    // The two colours differ: the file-manager entry is the terminal UI's, so it is only ever drawn in the
    // terminal colour, never in the desktop's.
    let ways: Vec<String> = gitpoulpi_link::logo_colors::ways()
        .iter()
        .map(|w| w.slug.clone())
        .collect();
    let (terminal_colour, desktop_colour) = (ways[1].clone(), ways[2].clone());
    on_view(cx, window, |v, _, cx| {
        v.write_installation("logo_color", &terminal_colour, cx)
            .unwrap();
        v.write_installation("desktop_logo_color", &desktop_colour, cx)
            .unwrap();
    });
    let drawn: Arc<Mutex<Vec<String>>> = Arc::default();
    {
        let (env_root, machine_root, folder_root) = (root.clone(), root.clone(), root.clone());
        let drawn = drawn.clone();
        on_view(cx, window, move |v, _, cx| {
            v.set_host_machine(
                move || temp_env(&env_root),
                move || temp_machine(&machine_root),
                cx,
            );
            v.set_host_folder(
                move |logo| {
                    drawn.lock().unwrap().push(logo.to_string());
                    menu_env(&folder_root.join("folder"))
                },
                cx,
            );
        });
    }

    // ---- The file-manager menu: Install writes the entry, Remove takes it away; nothing is faked.
    until(cx, "the file-manager menu to be read", |cx| {
        on_view(cx, window, |v, _, cx| v.host_facts(cx).folder_read)
    });
    let facts = on_view(cx, window, |v, _, cx| v.host_facts(cx));
    assert!(
        facts.folder_text.contains("Dolphin"),
        "{}",
        facts.folder_text
    );
    assert_eq!(facts.folder_install_blocked, None);
    assert!(
        facts.folder_remove_blocked.is_some(),
        "nothing to remove yet"
    );
    palette(cx, window, "palette.launcher_folder_menu_install");
    until(cx, "the entry", |cx| {
        on_view(cx, window, |v, _, cx| {
            v.host_facts(cx).folder_remove_blocked.is_none()
        })
    });
    assert!(
        message(cx, window).contains("Dolphin"),
        "{}",
        message(cx, window)
    );
    let written = walk(&root.join("folder/data"));
    assert!(
        !written.is_empty(),
        "the entry is a file under the temp data home"
    );
    palette(cx, window, "palette.launcher_folder_menu_remove");
    until(cx, "the removal", |cx| {
        on_view(cx, window, |v, _, cx| {
            v.host_facts(cx).folder_remove_blocked.is_some()
        })
    });
    assert!(walk(&root.join("folder/data")).is_empty());
    {
        let drawn = drawn.lock().unwrap();
        assert!(!drawn.is_empty(), "the menu was read and written");
        assert!(
            drawn.iter().all(|c| *c == terminal_colour),
            "the file-manager entry wears the terminal colour only: {drawn:?}"
        );
    }

    // ---- Legacy launchers: found while nobody is the primary, removed after a question. An older build
    // left one under the plain name (the legacy marker, no owner tag); Create here makes the desktop
    // build's own entry, which is not a legacy one.
    let desktop_file = root.join("data/applications/gitpoulpi.desktop");
    std::fs::create_dir_all(desktop_file.parent().unwrap()).unwrap();
    std::fs::write(
        &desktop_file,
        gitpoulpi_config::desktop::entry_text(
            &["kitty".to_string(), "/opt/gp/gitpoulpi".to_string()],
            "gitpoulpi",
            None,
        ),
    )
    .unwrap();
    palette(cx, window, "palette.launcher_create");
    until(cx, "the legacy launcher", |cx| {
        on_view(cx, window, |v, _, cx| !v.host_facts(cx).legacy.is_empty())
    });
    assert!(root
        .join("data/applications/gitpoulpi-desktop.desktop")
        .exists());
    assert!(desktop_file.exists());
    palette(cx, window, "palette.launcher_remove_legacy");
    assert!(desktop_file.exists(), "asked first");
    answer(cx, window, 1);
    assert!(desktop_file.exists(), "No keeps it");
    palette(cx, window, "palette.launcher_remove_legacy");
    answer(cx, window, 0);
    until(cx, "the legacy removal", |_| !desktop_file.exists());
    until(cx, "the row to go", |cx| {
        on_view(cx, window, |v, _, cx| v.host_facts(cx).legacy.is_empty())
    });
    assert_eq!(
        message(cx, window),
        gitpoulpi_i18n::msg::launcher::DONE_LEGACY_REMOVED.get()
    );
    let _ = Place::Launcher;

    // ---- Forget gone installations: the entry whose folder is gone leaves the config, after a question.
    let gone = on_view(cx, window, |v, _, cx| v.host_facts(cx).gone);
    assert_eq!(gone, ["Elsewhere"]);
    palette(cx, window, "palette.launcher_forget_gone");
    answer(cx, window, 1);
    assert!(Config::load(&prefs.join("config.toml"))
        .unwrap()
        .installation
        .settings
        .contains_key("gone1"));
    palette(cx, window, "palette.launcher_forget_gone");
    answer(cx, window, 0);
    until(cx, "the entry to be forgotten", |_| {
        !Config::load(&prefs.join("config.toml"))
            .unwrap()
            .installation
            .settings
            .contains_key("gone1")
    });
    until(cx, "the row to go", |cx| {
        on_view(cx, window, |v, _, cx| v.host_facts(cx).gone.is_empty())
    });
    assert_eq!(
        message(cx, window),
        gitpoulpi_i18n::msg::launcher::done_forgot("Elsewhere")
    );
    // With none left it says so, and asks nothing.
    palette(cx, window, "palette.launcher_forget_gone");
    assert_eq!(
        message(cx, window),
        gitpoulpi_i18n::msg::launcher::FORGET_NONE.get()
    );
}

/// Every file under `dir`.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}
