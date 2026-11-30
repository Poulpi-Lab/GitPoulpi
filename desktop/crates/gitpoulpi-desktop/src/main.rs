//! `gitpoulpi-desktop`: the desktop frontend. See `desktop/README.md`.

use gitpoulpi_desktop::{app, cli};

fn main() {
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
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            if let Err(e) = app::init(cx, gitpoulpi_config::ConfigPaths::discover(), &overrides) {
                eprintln!("gitpoulpi-desktop: cannot initialise: {e}");
                cx.quit();
                return;
            }
            // The authors' pictures may be fetched (never in a test).
            gitpoulpi_desktop::panels::log::pictures::install_network(cx);
            // The once-a-day check (never in a test: it asks the network).
            gitpoulpi_link::updates::start_background_check();
            if let Err(e) = app::open_launch_window(&launch, cx) {
                eprintln!("gitpoulpi-desktop: cannot open the window: {e}");
                cx.quit();
            }
        });
    // An update that asked the window to end: the updater starts now that the files are free.
    gitpoulpi_link::updates::auto::launch_if_requested();
}
