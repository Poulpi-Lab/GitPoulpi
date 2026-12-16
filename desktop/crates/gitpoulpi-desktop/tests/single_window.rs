//! Single window and the desktop's own namespace, with two processes: the running desktop is a headless
//! window of this test process (registered with its session daemon as a viewer, as the real one is), the
//! second start is the real `gitpoulpi-desktop` program. It never opens a window: with
//! `GITPOULPI_DESKTOP_PRINT_START` a start that would open one prints `{"action":"start",...}` instead (and
//! it has no display to open one on anyway).
//!
//! A binary of its own: it moves the whole process into the desktop's environment
//! (`namespace::enter`, `GITPOULPI_ENV`), as `main` does.

mod agent_common;
mod tabs_common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use gitpoulpi_core::domain::{OperationKind, RepoId};
use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_ipc::ui::{ViewerId, ViewerInfo};
use gitpoulpi_ipc::{Client, Request};
use gpui_kit::TestAppContext;

use agent_common::*;
use tabs_common::*;

const EXE: &str = env!("CARGO_BIN_EXE_gitpoulpi-desktop");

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

/// What the second start did: its exit code, standard output and error.
struct Started {
    code: Option<i32>,
    out: String,
    err: String,
}

/// Starts the real program in `cwd` with `args` (and `env`), the window of this process still ticking
/// meanwhile (it answers the second start through its daemon).
fn second_start(
    cx: &mut TestAppContext,
    cwd: &Path,
    args: &[&str],
    env: &[(&str, &str)],
) -> Started {
    let mut cmd = Command::new(EXE);
    cmd.current_dir(cwd)
        .args(args)
        .env(gitpoulpi_desktop::launch::PRINT_START_ENV, "1")
        // Never a real window, even if the hook were gone.
        .env("WAYLAND_DISPLAY", "")
        .env("DISPLAY", "");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = remote(cx, "the second start", move || async move {
        cmd.output().expect("the program runs")
    });
    Started {
        code: out.status.code(),
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// The `{"action":"start",...}` line of a start that opened (would have opened) a window of its own.
fn start_line(s: &Started) -> Option<serde_json::Value> {
    s.out
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|v| v["action"] == "start")
}

fn root(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[gpui_kit::test]
fn a_second_start_adds_its_folder_as_a_tab_of_the_open_window_and_exits(cx: &mut TestAppContext) {
    as_desktop();
    gitpoulpi_desktop::process_lock::exclusive();
    let (a, b) = (repo_with(2), repo_with(2));
    let w = open_session(cx, a.root());
    wait_registered(cx, a.root());
    let session = session_of(a.root());

    // `gpd` in B: no option, "Reuse an existing window" on by default.
    let s = second_start(cx, b.root(), &["--session", &session], &[]);
    assert_eq!(s.code, Some(0), "{}{}", s.out, s.err);
    assert!(start_line(&s).is_none(), "it opened a window: {}", s.out);
    assert!(s.out.contains("as a new tab"), "{}", s.out);
    wait_until(cx, "the second tab", |cx| w.names(cx).len() == 2);
    assert_eq!(w.active(cx), Which::Repo(1));

    // A folder already open as a tab: that tab comes forward, no new one.
    w.activate(cx, Which::Repo(1));
    let s = second_start(
        cx,
        b.root(),
        &["--add", &root(a.root()), "--session", &session],
        &[],
    );
    assert_eq!(s.code, Some(0), "{}{}", s.out, s.err);
    assert!(s.out.contains("showed the open tab"), "{}", s.out);
    wait_until(cx, "the first tab shown", |cx| {
        w.active(cx) == Which::Repo(0)
    });
    assert_eq!(w.names(cx).len(), 2);
}

#[gpui_kit::test]
fn with_reuse_off_a_start_opens_its_own_window_and_add_still_joins(cx: &mut TestAppContext) {
    as_desktop();
    gitpoulpi_desktop::process_lock::exclusive();
    let (a, b) = (repo_with(2), repo_with(2));
    let w = open_session(cx, a.root());
    wait_registered(cx, a.root());
    let session = session_of(a.root());
    let off = [("GITPOULPI_DESKTOP_UI_REUSE_WINDOW", "false")];

    let s = second_start(cx, b.root(), &["--session", &session], &off);
    assert_eq!(s.code, Some(0), "{}{}", s.out, s.err);
    let start = start_line(&s).unwrap_or_else(|| panic!("it joined: {}", s.out));
    assert_eq!(start["explicit_repo"], false);
    assert_eq!(w.names(cx).len(), 1, "the open window got nothing");

    // `--new-window` is the one-off of the same.
    let s = second_start(cx, b.root(), &["--new-window", "--session", &session], &[]);
    assert!(start_line(&s).is_some(), "{}{}", s.out, s.err);
    assert_eq!(w.names(cx).len(), 1);

    // `--add` targets the open window whatever the setting says.
    let s = second_start(cx, b.root(), &["--add", "--session", &session], &off);
    assert_eq!(s.code, Some(0), "{}{}", s.out, s.err);
    assert!(start_line(&s).is_none(), "{}", s.out);
    wait_until(cx, "the added tab", |cx| w.names(cx).len() == 2);
}

#[gpui_kit::test]
fn add_with_no_open_window_starts_one_on_that_folder(cx: &mut TestAppContext) {
    as_desktop();
    gitpoulpi_desktop::process_lock::exclusive();
    let b = repo_with(2);
    let elsewhere = tempfile::tempdir().unwrap();
    let s = second_start(
        cx,
        elsewhere.path(),
        &["--add", &root(b.root()), "--session", "nobody-open-here"],
        &[],
    );
    assert_eq!(s.code, Some(0), "{}{}", s.out, s.err);
    let start = start_line(&s).unwrap_or_else(|| panic!("{}{}", s.out, s.err));
    assert_eq!(start["repo"], root(b.root()));
    assert_eq!(start["explicit_repo"], true);
}

#[gpui_kit::test]
fn an_unknown_option_is_refused_before_anything_starts(cx: &mut TestAppContext) {
    as_desktop();
    let here = tempfile::tempdir().unwrap();
    let s = second_start(cx, here.path(), &["--add", "--frobnicate"], &[]);
    assert_eq!(s.code, Some(2), "{}{}", s.out, s.err);
    assert!(s.err.contains("unknown option: --frobnicate"), "{}", s.err);
    assert!(start_line(&s).is_none());
}

#[gpui_kit::test]
fn the_terminal_ui_never_sees_the_desktop_and_the_desktop_never_joins_a_terminal_window(
    cx: &mut TestAppContext,
) {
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

    // The reverse, even in one daemon: a session whose only window is a terminal UI's is never joined.
    let tui_only = format!("tui-only-{}", std::process::id());
    let _daemon = Backend::start_in(tui_only.clone(), a.root()).unwrap();
    let port = {
        let mut found = None;
        wait_until(cx, "the second daemon", |_| {
            found = gitpoulpi_config::list_session_port_files(&desktop_sessions())
                .into_iter()
                .find(|(n, _)| *n == tui_only)
                .map(|(_, p)| p);
            found.is_some()
        });
        found.unwrap()
    };
    let endpoint = gitpoulpi_daemon::join::session_endpoint(&tui_only, port);
    let repo = RepoId::from_path(a.root());
    let args = vec![
        "--add".to_string(),
        root(a.root()),
        "--session".to_string(),
        tui_only.clone(),
    ];
    let cwd = a.root().to_path_buf();
    let session_name = tui_only.clone();
    let out = remote(
        cx,
        "a terminal window, then the second start",
        move || async move {
            // The terminal UI's window: a viewer named `tui-...`, as `ui_viewer::viewer_id` names it there.
            let mut client = Client::connect(&endpoint).await.unwrap();
            let info = ViewerInfo {
                id: ViewerId(format!("tui-{}-1", std::process::id())),
                pid: std::process::id(),
                active_repo: Some(repo.clone()),
                tabs: vec![repo],
                focused: Some(true),
                agent_control: true,
                last_focus_at: None,
            };
            let attach = Request {
                id: 1,
                session: session_name,
                repo: None,
                command: OperationKind::UiAttach,
                args: serde_json::to_value(info).unwrap(),
            };
            client.call(&attach).await.unwrap().result.unwrap();
            let out = Command::new(EXE)
                .current_dir(cwd)
                .args(args)
                .env(gitpoulpi_desktop::launch::PRINT_START_ENV, "1")
                .env("WAYLAND_DISPLAY", "")
                .env("DISPLAY", "")
                .output()
                .unwrap();
            drop(client);
            out
        },
    );
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let started = Started {
        code: out.status.code(),
        out: stdout.clone(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    };
    assert_eq!(started.code, Some(0), "{}{}", started.out, started.err);
    assert!(
        start_line(&started).is_some(),
        "it joined the terminal UI's window: {stdout}"
    );
}
