//! Git in WSL is never looked at behind the user's back. With `git_backend.main = "libgit2"`, the window
//! losing and regaining the focus, settings files changing on disk (the watcher re-reads them and rebuilds
//! every Settings row for the palette's values), previews, the command palette, other Settings pages and
//! minutes passing never run `wsl.exe`. The Git backend page on screen runs `wsl.exe --list` once per
//! opening of Settings, and nothing ever runs a command inside a distribution: that starts the WSL virtual
//! machine, whose WSLg window took the keyboard focus several times an hour from users who never chose git
//! in WSL (the rows used to probe `git --version` in the distribution whenever their answer was a minute
//! old).
//!
//! Falsified: with `DesktopFacts::wsl_status` starting a look (`self.2.check(distro)`) before it reads,
//! the test fails at "nothing ran before the Git backend page"; with `detect::list_check` also running
//! `git --version` in the distribution, at "never a command inside a distribution".

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gitpoulpi_app::settings::Page;
use gitpoulpi_cli_backend::wsl::check::WslChecker;
use gitpoulpi_cli_backend::wsl::detect::{self, WslRun};
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::settings;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

struct Counts {
    lists: Arc<AtomicUsize>,
    inside: Arc<AtomicUsize>,
}

fn counting_checker() -> (Arc<WslChecker>, Counts) {
    let lists = Arc::new(AtomicUsize::new(0));
    let inside = Arc::new(AtomicUsize::new(0));
    let (l, i) = (Arc::clone(&lists), Arc::clone(&inside));
    let run: Arc<WslRun> = Arc::new(move |args: &[&str]| {
        if detect::runs_in_distro(args) {
            i.fetch_add(1, Ordering::SeqCst);
            return Ok((true, "git version 2.43.0\n".into()));
        }
        l.fetch_add(1, Ordering::SeqCst);
        Ok((true, "* Ubuntu  Stopped  2\n".into()))
    });
    (
        Arc::new(WslChecker::with_runner(run)),
        Counts { lists, inside },
    )
}

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(Duration::from_millis(30));
        cx.executor().advance_clock(Duration::from_millis(800));
        cx.run_until_parked();
    }
}

/// What happens around the window while the user works elsewhere and comes back: the focus leaves and
/// returns, the settings files change on disk, a preview repaints every row, the palette opens, time passes.
fn life_goes_on(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    paths: &ConfigPaths,
    round: usize,
) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.deactivate_window();
    cx.update_window(window, |_, w, _| w.activate_window())
        .unwrap();
    // An outside edit of the settings: the watcher reads the files again and rebuilds the rows.
    let text = std::fs::read_to_string(paths.config_file()).unwrap_or_default();
    std::fs::write(
        paths.config_file(),
        format!("{text}\n# outside edit {round}\n"),
    )
    .unwrap();
    settle(cx, 3);
    cx.update(PrefsStore::touch);
    cx.update(|cx| settings::values::refresh(PrefsStore::get(cx)));
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::palette::open(w, cx)
    })
    .unwrap();
    settle(cx, 2);
    // Minutes pass (the old probe re-ran after one).
    cx.executor().advance_clock(Duration::from_secs(120));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn with_libgit2_nothing_runs_wsl_and_the_backend_page_only_lists(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(paths.config_file(), "[git_backend]\nmain = \"libgit2\"\n").unwrap();
    let (checker, counts) = counting_checker();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap();
        PrefsStore::set_wsl_checker(cx, Arc::clone(&checker));
    });
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    for round in 0..3 {
        life_goes_on(cx, window, &paths, round);
    }
    // Settings open on other pages: their rows are built, nothing is looked at.
    for page in [Page::General, Page::Appearance, Page::LogGraph] {
        cx.update_window(window, |_, w, cx| settings::open(Some(page), w, cx))
            .unwrap();
        settle(cx, 2);
    }
    settle(cx, 3);
    assert_eq!(
        counts.lists.load(Ordering::SeqCst),
        0,
        "nothing ran before the Git backend page"
    );
    assert_eq!(
        counts.inside.load(Ordering::SeqCst),
        0,
        "never a command inside a distribution"
    );

    // The Git backend page on screen: one list, and never a command inside the distribution.
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::GitBackend), w, cx)
    })
    .unwrap();
    settle(cx, 5);
    for round in 3..5 {
        life_goes_on(cx, window, &paths, round);
    }
    settle(cx, 3);
    assert_eq!(counts.lists.load(Ordering::SeqCst), 1, "one list");
    assert_eq!(
        counts.inside.load(Ordering::SeqCst),
        0,
        "never a command inside a distribution"
    );
}
