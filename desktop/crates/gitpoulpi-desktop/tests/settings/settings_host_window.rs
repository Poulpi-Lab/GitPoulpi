//! The machine's rows of Settings > Launcher and Agents & MCP through the real window: the installation's
//! logo colorway, one state and Create / Remove per shortcut place, the command alias and PATH rows, the
//! primary handover, and the MCP access token (masked, copied, rotated, never drawn). Every directory is a
//! temp one (shortcuts, the alias folder, the user PATH in memory); the token file is the isolated config
//! folder's. No socket and no real terminal.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

// Unix only: the machine it simulates is a Linux one, whose command alias is a symlink
// (`~/.local/bin/gitpoulpi`), and the product makes that symlink only on Unix.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::desktop::alias;
use gitpoulpi_config::desktop::path::{self as user_path, UserPath, UserPathValues};
use gitpoulpi_config::desktop::{Dirs, InstallCtx, Place, State};
use gitpoulpi_config::open_in::Os;
use gitpoulpi_config::Config;
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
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
        registry: Arc::new(gitpoulpi_config::desktop::registry::MemoryRegistry::new()),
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

fn state_of(cx: &mut TestAppContext, window: AnyWindowHandle, place: Place) -> Option<State> {
    on_view(cx, window, |v, _, cx| {
        v.host_facts(cx)
            .places
            .iter()
            .find(|(p, _)| *p == place)
            .and_then(|(_, s)| *s)
    })
}

fn row_labels(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).map(|it| it.row.label.clone()),
                _ => None,
            })
            .collect()
    })
}

#[gpui_kit::test]
fn the_launcher_alias_token_colour_and_primary_rows_act_on_a_temp_machine(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let prefs = PathBuf::from(std::env::var("GITPOULPI_CONFIG_DIR").unwrap());
    std::fs::write(prefs.join("config.toml"), "").unwrap();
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
    {
        let (env_root, machine_root) = (root.clone(), root.clone());
        on_view(cx, window, move |v, _, cx| {
            v.set_host_machine(
                move || temp_env(&env_root),
                move || temp_machine(&machine_root),
                cx,
            )
        });
    }

    // ---- The page lists the machine's rows: a state and a button per place, the alias and PATH lines.
    until(cx, "the shortcuts to be read", |cx| {
        state_of(cx, window, Place::Launcher) == Some(State::NotInstalled)
    });
    let labels = row_labels(cx, window);
    for wanted in ["Octopus colour", "Command alias", "Become the primary"] {
        assert!(
            labels.iter().any(|l| l.contains(wanted)),
            "{wanted} in {labels:?}"
        );
    }
    // One colour row: the desktop's own (the terminal UI's colour is the terminal UI's to pick).
    assert_eq!(
        labels.iter().filter(|l| *l == "Octopus colour").count(),
        1,
        "{labels:?}"
    );
    assert_eq!(
        on_view(cx, window, |v, _, _| v.item_of("installation.logo_color")),
        None,
        "no terminal colour row in {labels:?}"
    );
    // The terminal the terminal UI's launcher opens means nothing to a desktop window: no row for it.
    assert!(
        on_view(cx, window, |v, _, _| v.item_of("ui.launch_terminal")).is_none(),
        "no terminal row in {labels:?}"
    );

    // ---- Create and Remove a shortcut: files in the temp applications folder, never the real one.
    // The palette row does what the page's button does.
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::run_id("palette.launcher_create", w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    until(cx, "the shortcut", |cx| {
        state_of(cx, window, Place::Launcher) == Some(State::Installed)
    });
    // The desktop build's own entry: it starts this program itself (no terminal), under its own name,
    // class and icon, never the terminal launcher's `gitpoulpi.desktop`. `--launcher` gives the start the
    // "Start tab from the launcher" (`general.startup_tab_launcher`), as the terminal entries do.
    let desktop_file = root.join("data/applications/gitpoulpi-desktop.desktop");
    let text = std::fs::read_to_string(&desktop_file).unwrap();
    let exe = gitpoulpi_desktop::settings::host_page::window_exe();
    assert!(
        text.contains(&format!("\nExec={} --launcher\n", exe.display())),
        "{text}"
    );
    assert!(
        text.contains("\nStartupWMClass=gitpoulpi-desktop\n"),
        "{text}"
    );
    assert!(
        text.contains(" Desktop\n"),
        "the name says which program: {text}"
    );
    assert!(text.contains("\nIcon=gitpoulpi-desktop-"), "{text}");
    assert!(!root.join("data/applications/gitpoulpi.desktop").exists());
    // The icon is the octopus in the installation's colour.
    assert!(root.join("data/icons/hicolor").exists());
    on_view(cx, window, |v, w, cx| {
        v.press_host("launcher.remove.launcher", w, cx)
    });
    until(cx, "the removal", |cx| {
        state_of(cx, window, Place::Launcher) == Some(State::NotInstalled)
    });
    assert!(!desktop_file.exists());

    // ---- The colourways: the desktop's colour row writes the desktop colour (a compiled one; another word
    // is refused), never the terminal UI's.
    let slugs: Vec<String> = gitpoulpi_link::logo_colors::ways()
        .iter()
        .map(|w| w.slug.clone())
        .collect();
    let other = slugs
        .iter()
        .find(|s| s.as_str() != "ocean")
        .unwrap()
        .clone();
    let id = cx.update(|cx| PrefsStore::get(cx).identity().id.clone());
    let terminal_before = Config::load(&prefs.join("config.toml"))
        .ok()
        .and_then(|c| {
            c.installation
                .settings
                .get(&id)
                .map(|e| e.logo_color.clone())
        })
        .unwrap_or_default();
    let key = gitpoulpi_app::settings::desktop_only::DESKTOP_COLOR_KEY;
    on_view(cx, window, |v, _, cx| {
        let field = key.strip_prefix("installation.").unwrap();
        v.write_installation(field, &other, cx).unwrap();
        assert!(v.write_installation(field, "no-such-colour", cx).is_err());
    });
    let config = Config::load(&prefs.join("config.toml")).unwrap();
    assert_eq!(config.installation.settings[&id].desktop_logo_color, other);
    assert_eq!(
        config.installation.settings[&id].logo_color, terminal_before,
        "the terminal colour is the terminal UI's"
    );

    // ---- The command alias: a name, Create writes the file in the temp bin folder, Remove takes it away.
    on_view(cx, window, |v, _, cx| {
        v.write_installation("command_alias", "gpt", cx).unwrap();
        assert!(v
            .write_installation("command_alias", "bad name", cx)
            .is_err());
    });
    until(cx, "the alias to be read", |cx| {
        on_view(cx, window, |v, _, cx| v.host_facts(cx).tools_read)
    });
    on_view(cx, window, |v, w, cx| v.press_host("alias.create", w, cx));
    let alias_file = root.join("home/.local/bin/gpt");
    // A link to the (absent) program: look at the link itself.
    let there = |p: &Path| p.symlink_metadata().is_ok();
    until(cx, "the alias file", |_| there(&alias_file));
    on_view(cx, window, |v, w, cx| v.press_host("alias.remove", w, cx));
    until(cx, "the alias removal", |_| !there(&alias_file));
    // PATH: added in memory, never the real profile.
    on_view(cx, window, |v, w, cx| v.press_host("path.add", w, cx));
    until(cx, "PATH to be added", |cx| {
        on_view(cx, window, |v, _, cx| {
            v.host_facts(cx).path_state == Some(user_path::State::Added)
        })
    });

    // ---- The MCP token: made, masked, copied (never shown) and rotated.
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::AgentsMcp, w, cx);
        v.press_host("mcp.create", w, cx);
    });
    let first = on_view(cx, window, |v, _, _| v.host_token()).expect("a token was made");
    let shown = on_view(cx, window, |v, _, _| {
        let mut all = Vec::new();
        for p in 0..v.pages().len() {
            for i in 0..64 {
                if let Some(it) = v.item(p, i) {
                    all.push(format!("{:?}", it.row.control));
                    all.push(it.row.label.clone());
                }
            }
        }
        all.join("\n")
    });
    assert!(!shown.contains(&first), "the token is never a row's text");
    on_view(cx, window, |v, w, cx| v.press_host("mcp.copy", w, cx));
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some(first.as_str()));
    let message = on_view(cx, window, |v, _, _| {
        v.message().map(|m| m.text.clone()).unwrap_or_default()
    });
    assert!(!message.contains(&first), "{message}");
    on_view(cx, window, |v, w, cx| v.press_host("mcp.rotate", w, cx));
    let second = on_view(cx, window, |v, _, _| v.host_token()).unwrap();
    assert_ne!(first, second, "rotating replaces the token");

    // ---- The primary handover: this installation becomes the primary, then resigns.
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::Launcher, w, cx);
        v.edit(
            "installation.primary",
            gitpoulpi_desktop::settings::edit::Edit::Toggle(true),
            w,
            cx,
        );
    });
    until(cx, "the handover", |cx| {
        cx.update(|cx| {
            let store = PrefsStore::get(cx);
            store.common().installation.primary.as_deref() == Some(id.as_str())
        })
    });
    on_view(cx, window, |v, w, cx| {
        v.edit(
            "installation.primary",
            gitpoulpi_desktop::settings::edit::Edit::Toggle(false),
            w,
            cx,
        );
    });
    until(cx, "the resignation", |cx| {
        cx.update(|cx| PrefsStore::get(cx).common().installation.primary.is_none())
    });
    // Whatever the page offers, a Control::Toggle row exists for the role.
    let has_toggle = on_view(cx, window, |v, _, _| {
        v.item_of("installation.primary")
            .and_then(|(p, i)| v.item(p, i))
            .is_some_and(|it| matches!(it.row.control, Control::Toggle(_)))
    });
    assert!(has_toggle);
}
