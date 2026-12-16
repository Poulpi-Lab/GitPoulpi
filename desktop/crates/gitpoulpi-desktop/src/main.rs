//! `gitpoulpi-desktop`: the desktop frontend. See `desktop/README.md`.
//!
//! Built for the Windows GUI subsystem, so a start from a shortcut opens no console window; `console::settle`
//! gives it back the terminal it was started from, or a hidden console for the programs it starts.
#![cfg_attr(windows, windows_subsystem = "windows")]

use gitpoulpi_desktop::{app, cli};

fn main() {
    // Before any thread: the allocator keeps two arenas, so the resident size stays flat over a long session.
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
    let args = match cli::parse(std::env::args().skip(1), cwd) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("gitpoulpi-desktop: {e}");
            std::process::exit(2);
        }
    };
    // Before any thread and any daemon or session path: the desktop's daemons, port files and tab lists live
    // apart from the terminal UI's, so neither program finds, raises or stops the other's.
    gitpoulpi_desktop::namespace::enter();
    // A second start with a folder joins the window that is already open, unless `ui.reuse_window` is off.
    if args.explicit_repo {
        let reuse = gitpoulpi_desktop::prefs::PrefsStore::open(
            gitpoulpi_config::ConfigPaths::discover(),
            args.overrides.clone(),
        )
        .ui()
        .reuse_window;
        if let Some(code) = gitpoulpi_desktop::launch::join_open_window(
            &args.repo,
            args.session.as_deref(),
            reuse,
            false,
        ) {
            std::process::exit(code);
        }
    }
    let launch = app::Launch {
        repo: args.repo,
        explicit_repo: args.explicit_repo,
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
