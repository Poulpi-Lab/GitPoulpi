//! A single start opens exactly one window, in every start mode (plain, `--launcher`, a remembered
//! session, a folder argument while a window is already open). Headless: windows are counted on the
//! application after the start, through the same `app::start` the binary runs.

use gitpoulpi_desktop::app::{self, Launch};
use gpui_kit::TestAppContext;

use crate::tabs_common::*;

fn windows(cx: &mut TestAppContext) -> usize {
    cx.run_until_parked();
    cx.update(|cx| cx.windows().len())
}

#[gpui_kit::test]
fn a_plain_start_opens_one_window(cx: &mut TestAppContext) {
    let outside = tempfile::tempdir().unwrap();
    let launch = Launch {
        repo: outside.path().to_path_buf(),
        ..Launch::default()
    };
    let _w = launch_in(cx, launch, tempfile::tempdir().unwrap());
    assert_eq!(windows(cx), 1);
}

#[gpui_kit::test]
fn a_launcher_start_opens_one_window(cx: &mut TestAppContext) {
    let outside = tempfile::tempdir().unwrap();
    let launch = Launch {
        repo: outside.path().to_path_buf(),
        launcher: true,
        session: Some("x".into()),
        ..Launch::default()
    };
    let _w = launch_in(cx, launch, tempfile::tempdir().unwrap());
    assert_eq!(windows(cx), 1);
}

#[gpui_kit::test]
fn a_start_with_a_remembered_session_opens_one_window(cx: &mut TestAppContext) {
    let (a, b) = (repo_with(2), repo_with(2));
    let dir = tempfile::tempdir().unwrap();
    // The session's file already holds two tabs (a previous run).
    let store = app::tabs::store::SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
        "x",
    );
    store.open(a.root(), false);
    store.open(b.root(), false);
    let outside = tempfile::tempdir().unwrap();
    let launch = Launch {
        repo: outside.path().to_path_buf(),
        session: Some("x".into()),
        ..Launch::default()
    };
    let w = launch_in(cx, launch, dir);
    assert_eq!(windows(cx), 1);
    assert_eq!(
        w.names(cx).len(),
        2,
        "the remembered tabs came back in that one window"
    );
}

#[gpui_kit::test]
fn a_start_with_a_folder_while_a_window_is_open_opens_no_second_window(cx: &mut TestAppContext) {
    let (a, b) = (repo_with(2), repo_with(2));
    let first = Launch {
        repo: a.root().to_path_buf(),
        explicit_repo: true,
        ..Launch::default()
    };
    let w = launch_in(cx, first, tempfile::tempdir().unwrap());
    assert_eq!(windows(cx), 1);
    let again = Launch {
        repo: b.root().to_path_buf(),
        explicit_repo: true,
        ..Launch::default()
    };
    let (handle, shell) = cx.update(|cx| app::start(&again, cx).unwrap());
    assert_eq!(windows(cx), 1, "the start reused the open window");
    assert_eq!(handle, w.window);
    assert_eq!(shell, w.shell);
}
