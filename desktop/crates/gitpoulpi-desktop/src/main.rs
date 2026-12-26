//! `gitpoulpi-desktop`: the desktop frontend. See `desktop/README.md`.
//!
//! Built for the Windows GUI subsystem, so a start from a shortcut opens no console window; `console::settle`
//! gives it back the terminal it was started from, or a hidden console for the programs it starts.
#![cfg_attr(windows, windows_subsystem = "windows")]

use gitpoulpi_desktop::{app, cli};

fn main() {
    // Before any thread: the allocator keeps two arenas, so the resident size stays flat over a long session.
    gitpoulpi_desktop::open_trace::begin();
    gitpoulpi_desktop::memory::cap_arenas();
    // Dev mode, `ui.launcher_build = "newest"`: a start from a shortcut of an older build hands over to the
    // build made last (same arguments, once), before any console, window or daemon work.
    if gitpoulpi_desktop::newest_handoff::hand_over() {
        return;
    }
    // Then: what follows may print, and the first git call needs a console to hand down.
    gitpoulpi_desktop::console::settle();
    // Before anything can fail: a crash from a launcher (no terminal) still leaves its trace in the log.
    gitpoulpi_desktop::crash::install_panic_hook();
    // The viewer id this window registers with names this frontend (`ui viewers` lists `desktop-...`).
    gitpoulpi_link::ui_viewer::set_frontend("desktop");
    let cwd = std::env::current_dir().unwrap_or_else(|_| ".".into());
    let from_finder = cli::started_by_finder(&std::env::current_exe().unwrap_or_default(), &cwd);
    let mut args = match cli::parse(std::env::args().skip(1), cwd) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("gitpoulpi-desktop: {e}\n\n{}", cli::USAGE);
            std::process::exit(2);
        }
    };
    if args.help {
        println!("{}", cli::USAGE);
        return;
    }
    if args.version {
        println!("gitpoulpi-desktop {}", app::version_label());
        return;
    }
    // The installers' shortcut command: no window, no daemon.
    if let Some(request) = args.shortcut {
        std::process::exit(gitpoulpi_desktop::shortcut_cmd::run(request));
    }
    // The `.app` opened from Finder or the Dock is a start from a launcher (no folder of its own).
    if from_finder && !args.explicit_repo && args.add.is_none() {
        args.launcher = true;
    }
    // Before any thread and any daemon or session path: the desktop's daemons, port files and tab lists live
    // apart from the terminal UI's, so neither program finds, raises or stops the other's.
    gitpoulpi_desktop::namespace::enter();
    // Single window: a start while a desktop window is open becomes a tab of it ("Reuse an existing
    // window", `ui.reuse_window` of `desktop.toml`; `--add` always, `--new-window` never).
    let reuse = gitpoulpi_desktop::prefs::PrefsStore::open(
        gitpoulpi_config::ConfigPaths::discover(),
        args.overrides.clone(),
    )
    .ui()
    .reuse_window;
    if let Some(code) = gitpoulpi_desktop::launch::single_window(&args, reuse) {
        std::process::exit(code);
    }
    let (repo, explicit_repo) = gitpoulpi_desktop::launch::start_folder(&args);
    // The launch tests' hook: what would open a window says so instead (`tests/single_window.rs`).
    if std::env::var_os(gitpoulpi_desktop::launch::PRINT_START_ENV).is_some() {
        let start = serde_json::json!({
            "action": "start",
            "repo": repo.to_string_lossy(),
            "explicit_repo": explicit_repo,
        });
        println!("{start}");
        return;
    }
    let launch = app::Launch {
        repo,
        explicit_repo,
        session: args.session,
        launcher: args.launcher,
    };
    let overrides = args.overrides;
    // Windows: the AppUserModelID of the desktop's launchers, so the window groups with its pinned shortcut.
    gitpoulpi_desktop::window_icon::set_app_id();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            if let Err(e) = app::init(cx, gitpoulpi_config::ConfigPaths::discover(), &overrides) {
                eprintln!("gitpoulpi-desktop: cannot initialise: {e}");
                cx.quit();
                return;
            }
            // The read-only copies "Edit in" made for an image editor go with the application, as in the
            // terminal UI (a run that crashed leaves them to the next one's sweep).
            cx.on_app_quit(|_| async { gitpoulpi_link::image_editor::clean_temp() })
                .detach();
            // The authors' pictures may be fetched (never in a test).
            gitpoulpi_desktop::panels::log::pictures::install_network(cx);
            // The shortcuts made by an older version follow this one (never in a test: it writes them).
            gitpoulpi_desktop::settings::host_page::sync_at_start(cx);
            // The once-a-day check (never in a test: it asks the network).
            gitpoulpi_link::updates::start_background_check();
            if let Err(e) = app::start(&launch, cx) {
                eprintln!("gitpoulpi-desktop: cannot open the window: {e}");
                cx.quit();
                return;
            }
            // The window's own icon in the desktop colour (Windows), then live (never in a test).
            gitpoulpi_desktop::window_icon::install(cx);
            gitpoulpi_desktop::window_icon::tick(cx);
        });
    // Also when the event loop ends without the quit callbacks (best effort, nothing left is fine).
    gitpoulpi_link::image_editor::clean_temp();
    // An update that asked the window to end: the updater starts now that the files are free.
    gitpoulpi_link::updates::auto::launch_if_requested();
}
