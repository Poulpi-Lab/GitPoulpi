//! Tabs opened or closed from outside, as `gitpoulpi repo open|close` does it: the session file is
//! rewritten with no event to the window, and the window takes it as the terminal UI does. A tab opened
//! outside appears and the repository on screen stays; the tab on screen closed outside moves the window
//! to the session's active tab.

use std::time::Duration;

use crate::tabs_common::*;
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::store::SessionStore;
use gpui_kit::TestAppContext;

/// Lets the window's look at the session file come round until `done`.
fn until(
    cx: &mut TestAppContext,
    w: &Win,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    for _ in 0..40 {
        cx.executor().advance_clock(Duration::from_millis(600));
        frames(cx, w);
        if done(cx) {
            return;
        }
    }
    panic!("timed out waiting for {what}");
}

#[gpui_kit::test]
fn tabs_opened_and_closed_outside_show_up_in_the_window(cx: &mut TestAppContext) {
    let a = repo_with(2);
    let b = repo_with(3);
    let w = open_on(cx, a.root());
    frames(cx, &w);
    let session = w.shell.read_with(cx, |s, _| s.session().to_string());
    // Another process's view of the same session file.
    let outside = SessionStore::new(Some(ConfigPaths::for_dir(&w.prefs)), session);

    outside.open(b.root(), false);
    until(cx, &w, "the tab opened outside", |cx| {
        w.paths(cx).len() == 2
    });
    assert!(
        w.paths(cx)
            .iter()
            .any(|p| gitpoulpi_session::same_repo_path(p, b.root())),
        "the new tab is the repository opened outside: {:?}",
        w.paths(cx)
    );
    let shown = w.active(cx);
    let Which::Repo(i) = shown else {
        panic!("a repository tab stays on screen: {shown:?}");
    };
    assert!(
        gitpoulpi_session::same_repo_path(&w.paths(cx)[i], a.root()),
        "the repository on screen stays the one that was"
    );

    // The tab on screen closed outside: the window moves to the other one.
    outside.close(&[a.root().to_path_buf()]);
    until(cx, &w, "the tab closed outside", |cx| {
        w.paths(cx).len() == 1
    });
    assert_eq!(w.active(cx), Which::Repo(0), "the remaining tab is shown");
    assert!(gitpoulpi_session::same_repo_path(&w.paths(cx)[0], b.root()));
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 3);
}
