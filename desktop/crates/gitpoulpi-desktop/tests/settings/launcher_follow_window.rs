//! The desktop's launcher wears the octopus the title bar draws: stale at start, after a pick in About or
//! Settings, and after another frontend of the same installation wrote a new colour into `config.toml`.
//! The launcher is a real `.desktop` entry and icon in temp directories; nothing of the machine's own is
//! touched.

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

    // Another frontend of the same installation (the terminal UI, the CLI) writes the entry: the title
    // bar follows the file, and so does the launcher.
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
            .logo_color = outside.clone();
    })
    .unwrap();
    until(
        cx,
        "the title bar and the launcher to take the outside colour",
        |cx| title_slug(cx) == outside && launcher_wears(&env, &outside),
    );
}
