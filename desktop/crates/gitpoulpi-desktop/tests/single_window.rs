//! The desktop's own namespace: the running desktop is a headless window of this test process, registered
//! with its session daemon as a viewer, as the real one is.
//!
//! A binary of its own: it moves the whole process into the desktop's environment
//! (`namespace::enter`, `GITPOULPI_ENV`), as `main` does.

mod agent_common;
mod tabs_common;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use gpui_kit::TestAppContext;

use agent_common::*;
use tabs_common::*;

/// The terminal UI's sessions folder (the installation's environment, read before the move).
static TUI_SESSIONS: OnceLock<PathBuf> = OnceLock::new();

/// This process as the desktop program: an isolated config folder, the desktop's viewer ids and its own
/// environment. First thing in every test (once for the process).
fn as_desktop() -> &'static Path {
    TUI_SESSIONS.get_or_init(|| {
        gitpoulpi_testkit::isolate_process_env();
        gitpoulpi_link::ui_viewer::set_frontend("desktop");
        let before = gitpoulpi_config::ConfigPaths::discover()
            .unwrap()
            .sessions_dir();
        gitpoulpi_desktop::namespace::enter();
        before
    })
}

fn desktop_sessions() -> PathBuf {
    gitpoulpi_config::ConfigPaths::discover()
        .unwrap()
        .sessions_dir()
}

#[gpui_kit::test]
fn the_terminal_ui_never_sees_the_desktop(cx: &mut TestAppContext) {
    let tui_sessions = as_desktop().to_path_buf();
    gitpoulpi_desktop::process_lock::exclusive();
    let a = repo_with(2);
    let _w = open_session(cx, a.root());
    wait_registered(cx, a.root());

    // What `gitpoulpi launch`, `gitpoulpi --add` and the folder menu of the terminal UI read: the port files
    // of the installation's environment. The desktop's daemon is not there, so its window is never raised
    // in place of starting the terminal UI, and no build of the terminal UI takes its daemon over.
    let session = session_of(a.root());
    let in_desktop = gitpoulpi_config::list_session_port_files(&desktop_sessions());
    assert!(
        in_desktop.iter().any(|(n, _)| *n == session),
        "{in_desktop:?}"
    );
    let in_tui = gitpoulpi_config::list_session_port_files(&tui_sessions);
    assert!(in_tui.is_empty(), "the terminal UI sees {in_tui:?}");
}
