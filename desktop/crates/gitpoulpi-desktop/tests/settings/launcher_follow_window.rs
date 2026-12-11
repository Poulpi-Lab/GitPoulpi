//! The desktop's launcher wears the octopus the title bar draws: stale at start, after a pick in About or
//! Settings, and after the CLI of the same installation wrote a new desktop colour into `config.toml`.
//! The terminal UI's colour and launchers are independent: a desktop pick never repaints them, a terminal
//! pick never moves the desktop's. The launchers are real `.desktop` entries and icons in temp
//! directories; nothing of the machine's own is touched.

// Unix only: it simulates a Linux machine (`Os::Linux`, a `.desktop` entry and its PNG icon).
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gitpoulpi_config::desktop::{Dirs, InstallCtx, Place};
use gitpoulpi_config::open_in::Os;
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::settings::{self, installation_page, launcher_follow};
use gitpoulpi_link::launcher::{self, Env, Op};
use gitpoulpi_link::logo_colors as colors;
use gitpoulpi_testkit::isolate_process_env;
use gpui_kit::TestAppContext;

fn temp_env(root: &Path) -> Env {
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
        has: Arc::new(|p| p == "kitty"),
        which: Arc::new(|_| None),
        refresh_icon_cache: false,
        ctx: InstallCtx::legacy(),
        submenu: String::new(),
    }
    // The desktop program's own launcher, as `host_page::sync_at_start` makes it.
    .windowed(PathBuf::from("/opt/gp/gitpoulpi-desktop"))
}

/// The colourway the title bar draws now (the slug `title_icon` actually painted).
fn title_slug(cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        gitpoulpi_desktop::poulpi_paint::title_icon(&installation_page::logo_color(cx), 18).0
    })
}

/// The launcher's icon is the one colourway `slug` makes (and the entry exists).
fn launcher_wears(env: &Env, slug: &str) -> bool {
    let snap = launcher::snapshot_with(env, "", slug, false);
    snap.rows.iter().any(|r| {
        r.place == Place::Launcher
            && r.status.state != gitpoulpi_config::desktop::State::NotInstalled
            && !r.status.icon_stale
    })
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
        cx.executor().advance_clock(Duration::from_millis(250));
    }
}

#[gpui_kit::test]
fn the_desktop_launcher_icon_follows_the_colour_the_title_bar_draws(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let prefs = PathBuf::from(std::env::var("GITPOULPI_CONFIG_DIR").unwrap());
    let machine = tempfile::tempdir().unwrap();
    let env = temp_env(machine.path());
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(&prefs)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let slugs: Vec<String> = colors::ways().iter().map(|w| w.slug.clone()).collect();
    let start = title_slug(cx);
    let others: Vec<String> = slugs.iter().filter(|s| **s != start).cloned().collect();
    assert!(others.len() >= 3, "enough colourways to pick from");

    // A launcher made while the installation wore another colour (an older build, the migrated entry, a
    // pick while no desktop ran): stale.
    assert_eq!(
        launcher::run(&env, "", &others[0], Op::Install(Place::Launcher)),
        launcher::Done::Installed(Place::Launcher)
    );
    assert!(launcher_wears(&env, &others[0]));
    assert!(!launcher_wears(&env, &start));

    // Not following yet (a test, or before `main` asked): the timer leaves it alone.
    for _ in 0..8 {
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
    }
    assert!(launcher_wears(&env, &others[0]), "nothing synced unasked");

    // At start: the launcher takes the colour the title bar draws.
    let make = env.clone();
    cx.update(|cx| {
        launcher_follow::install(cx, Arc::new(move || make.clone()));
        launcher_follow::tick(cx);
    });
    until(
        cx,
        "the stale launcher to wear the title bar's colour",
        |_| launcher_wears(&env, &start),
    );
    assert_eq!(
        cx.update(|cx| launcher_follow::synced(cx)).as_deref(),
        Some(start.as_str())
    );

    // A pick in About or Settings (both save through `write_logo_color`): the title bar changes at once,
    // the launcher once the colour held still.
    let picked = others[1].clone();
    cx.update(|cx| installation_page::write_logo_color(cx, &picked))
        .unwrap();
    assert_eq!(title_slug(cx), picked);
    until(cx, "the launcher to follow the pick", |_| {
        launcher_wears(&env, &picked)
    });
    assert_eq!(title_slug(cx), picked);

    // The CLI of the same installation (`installation set desktop_logo_color`) writes the entry: the
    // title bar follows the file, and so does the launcher.
    let outside = others[2].clone();
    let file = prefs.join("config.toml");
    let id = cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::get(cx)
            .identity()
            .id
            .clone()
    });
    gitpoulpi_config::installation::set_installation_in_file(&file, |i| {
        i.settings
            .get_mut(&id)
            .expect("the entry the pick wrote")
            .desktop_logo_color = outside.clone();
    })
    .unwrap();
    until(
        cx,
        "the title bar and the launcher to take the outside colour",
        |cx| title_slug(cx) == outside && launcher_wears(&env, &outside),
    );

    // The terminal UI's colour (its About, `installation set logo_color`) is another setting: the title
    // bar and the desktop launcher stay where they are.
    let terminal_pick = others[0].clone();
    gitpoulpi_config::installation::set_installation_in_file(&file, |i| {
        i.settings.get_mut(&id).unwrap().logo_color = terminal_pick.clone();
    })
    .unwrap();
    for _ in 0..12 {
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(title_slug(cx), outside);
    assert!(launcher_wears(&env, &outside));
}

/// `<root>` as a GitPoulpi checkout with its desktop workspace, both workspaces with a `dist` and a
/// `release` build (`dist` the newest): the dev layout a checkout's builds make. Returns the two
/// `release` builds (terminal, desktop).
fn dev_checkout(root: &Path) -> (PathBuf, PathBuf) {
    std::fs::create_dir_all(root.join("crates/gitpoulpi-tui")).unwrap();
    std::fs::create_dir_all(root.join("desktop")).unwrap();
    std::fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
    std::fs::write(root.join("desktop/Cargo.toml"), "[workspace]\n").unwrap();
    let mut release = Vec::new();
    for (ws, name) in [("", "gitpoulpi"), ("desktop", "gitpoulpi-desktop")] {
        for (profile, age) in [("release", 100), ("dist", 10)] {
            let dir = root.join(ws).join("target").join(profile);
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join(name);
            let file = std::fs::File::create(&exe).unwrap();
            file.set_modified(std::time::SystemTime::now() - Duration::from_secs(age))
                .unwrap();
            if profile == "release" {
                release.push(exe);
            }
        }
    }
    (release[0].clone(), release[1].clone())
}

/// The checkout's dev installation as a writer: not the primary, "(dev)" names.
fn dev_ctx() -> InstallCtx {
    InstallCtx {
        id: "0123456789abcdef".to_string(),
        short: "i01234567".to_string(),
        name: "GitPoulpi (dev)".to_string(),
        primary: None,
        known: Vec::new(),
        alias_claims: Vec::new(),
        app: gitpoulpi_config::desktop::App::Terminal,
        window: Some(gitpoulpi_config::desktop::WindowNames {
            name: "GitPoulpi Desktop (dev)".to_string(),
            legacy: "GitPoulpi (dev) Desktop".to_string(),
        }),
    }
}

/// Every file under `dir`, recursively.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// Both launchers `env` made (the app launcher and the Desktop copy) wear colourway `slug`.
fn both_wear(env: &Env, setting: &str, slug: &str) -> bool {
    let snap = launcher::snapshot_with(env, setting, slug, false);
    let made: Vec<_> = snap
        .rows
        .iter()
        .filter(|r| r.status.state != gitpoulpi_config::desktop::State::NotInstalled)
        .collect();
    made.len() == 2 && made.iter().all(|r| !r.status.icon_stale)
}

/// Dev mode (the exe under the checkout's `desktop/target/<profile>/`, "newest build" launchers, "(dev)"
/// names): the checkout's desktop and terminal builds are one installation, but each program wears its
/// own colour. A pick in the desktop's About rewrites the desktop program's launchers only; the terminal
/// program's "(dev)" launchers keep the icon and the colour they had, and their colour setting too.
#[gpui_kit::test]
fn in_dev_mode_a_desktop_pick_leaves_the_terminal_launchers_alone(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let prefs = PathBuf::from(std::env::var("GITPOULPI_CONFIG_DIR").unwrap());
    let machine = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(machine.path().join("Desktop")).unwrap();
    let (tui_release, desktop_release) = dev_checkout(&machine.path().join("checkout"));
    let base = Env {
        newest: true,
        ctx: dev_ctx(),
        exe: tui_release.clone(),
        launch_exe: Some(tui_release.clone()),
        ..temp_env(machine.path())
    };
    // The windowed program runs from its `release` build; `dist` is the newest.
    let window = Env {
        icons: settings::host_page::icon_set,
        ..base.clone()
    }
    .windowed(desktop_release.clone());
    let terminal = base
        .clone()
        .terminal_beside(&desktop_release, launcher::terminal_icon_set);
    assert_eq!(terminal.exe, tui_release, "the checkout's terminal build");
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(&prefs)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let start = title_slug(cx);
    let others: Vec<String> = colors::ways()
        .iter()
        .map(|w| w.slug.clone())
        .filter(|s| *s != start)
        .collect();
    assert!(others.len() >= 2, "enough colourways to pick from");

    // Every dev launcher, made while the installation wore another colour.
    for (env, setting) in [(&window, ""), (&terminal, "kitty")] {
        for place in [Place::Launcher, Place::Desktop] {
            assert_eq!(
                launcher::run(env, setting, &others[0], Op::Install(place)),
                launcher::Done::Installed(place)
            );
        }
        assert!(both_wear(env, setting, &others[0]));
    }

    let terminal_icons = |env: &Env| -> Vec<Vec<u8>> {
        let snap = launcher::snapshot_with(env, "kitty", &others[0], false);
        assert!(snap.rows.iter().all(|r| !r.status.icon_stale));
        let mut files: Vec<_> = walk(&machine.path().join("data"))
            .into_iter()
            .chain(walk(&machine.path().join("Desktop")))
            .filter(|p| !p.to_string_lossy().contains("gitpoulpi-desktop"))
            .collect();
        files.sort();
        files.iter().map(|p| std::fs::read(p).unwrap()).collect()
    };
    let terminal_before = terminal_icons(&terminal);
    let terminal_colour = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let store = gitpoulpi_desktop::prefs::PrefsStore::get(cx);
            gitpoulpi_config::installation::effective(store.common(), store.identity()).logo_color
        })
    };
    let colour_before = terminal_colour(cx);

    let w = window.clone();
    cx.update(|cx| {
        launcher_follow::install(cx, Arc::new(move || w.clone()));
        launcher_follow::tick(cx);
    });
    until(
        cx,
        "the desktop launchers to wear the title bar's colour",
        |_| both_wear(&window, "", &start),
    );

    let picked = others[1].clone();
    cx.update(|cx| installation_page::write_logo_color(cx, &picked))
        .unwrap();
    assert_eq!(title_slug(cx), picked);
    until(cx, "the desktop launchers to follow the pick", |_| {
        both_wear(&window, "", &picked)
    });
    // A few more ticks: nothing else is coming for the terminal's.
    for _ in 0..8 {
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
    }
    assert!(
        both_wear(&terminal, "kitty", &others[0]),
        "the terminal launchers keep their colour"
    );
    assert!(!both_wear(&terminal, "kitty", &picked));
    assert_eq!(
        terminal_icons(&terminal),
        terminal_before,
        "not one terminal file rewritten"
    );
    assert_eq!(
        terminal_colour(cx),
        colour_before,
        "the terminal colour setting is untouched"
    );
    // Still the newest build and the dev names: only the icon changed.
    let entries = machine.path().join("data/applications");
    let mut names: Vec<String> = std::fs::read_dir(&entries)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 2, "{names:?}");
    for name in names {
        let text = std::fs::read_to_string(entries.join(&name)).unwrap();
        assert!(text.contains("/target/dist/"), "{name}: {text}");
        assert!(text.contains("(dev)"), "{name}: {text}");
    }
}
