//! Headless tests of "Copy Diagnostics" and "Run the Suggested Action" on the real main window: the block
//! on the clipboard carries this window's environment and the newest failure, and the suggested action of
//! a failure (here: run it again, for a network failure) runs on the link in front. A failure is reported
//! to the window's link host directly, as the link does; nothing here opens a socket.

use crate::activity_common;
use crate::refs_ops_common;

use std::path::Path;
use std::time::Duration;

use activity_common::*;
use gitpoulpi_core::{Error as CoreError, OpContext};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::host::Report;
use gitpoulpi_link::{Action, LinkContext, LinkHost as _};
use gpui_kit::{Entity, TestAppContext};
use refs_ops_common::*;

/// Reports a failed `action` to the link host of the window, as the link does when the daemon refuses.
fn fail(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
    action: &Action,
    why: &str,
    repo: &Path,
) {
    let host = ws.read_with(cx, |ws, _| ws.backend().host());
    host.report(
        &LinkContext::detached(),
        Report::Failure {
            action,
            error: &CoreError::Backend(why.to_string()),
            repo,
            elapsed: Duration::from_millis(5),
            context: OpContext::named("Create branch", "name=retried"),
        },
    );
    cx.run_until_parked();
}

fn clipboard(cx: &mut TestAppContext) -> String {
    cx.read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default()
}

const UNREACHABLE: &str = "fatal: unable to access 'https://h/r/': Could not resolve host: h";

#[gpui_kit::test]
fn copy_diagnostics_puts_the_environment_and_the_newest_failure_on_the_clipboard(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let at = head_oid(&repo);
    let action = Action::BranchCreate {
        name: "retried".into(),
        at,
    };
    fail(cx, &ws, &action, UNREACHABLE, repo.root());
    run(cx, window, "palette.copy_diagnostics");
    wait_until(cx, "the diagnostics", |cx| {
        clipboard(cx).starts_with("GitPoulpi diagnostics")
    });
    let text = clipboard(cx);
    assert!(text.contains("GitPoulpi desktop "), "{text}");
    assert!(text.contains("\nos: "), "{text}");
    assert!(
        text.contains("\nwindow: "),
        "the window size and scale: {text}"
    );
    assert!(text.contains("\ngit: git version"), "git's version: {text}");
    assert!(text.contains("latest problem:"), "{text}");
    assert!(text.contains("Could not resolve host"), "{text}");
    assert!(
        notice(cx, &ws).contains(msg::activity_log::WHAT_DIAGNOSTICS.get()),
        "the status line says what was copied"
    );
}

#[gpui_kit::test]
fn the_suggested_action_of_the_last_error_runs_on_the_link(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // No failure yet: the command says why it does nothing.
    run(cx, window, "palette.run_last_error_remedy");
    assert_eq!(notice(cx, &ws), msg::activity_log::WHY_NO_REMEDY.get());
    let at = head_oid(&repo);
    let action = Action::BranchCreate {
        name: "retried".into(),
        at,
    };
    fail(cx, &ws, &action, UNREACHABLE, repo.root());
    assert!(!branches(&repo).contains(&"retried".to_string()));
    run(cx, window, "palette.run_last_error_remedy");
    wait_until(cx, "the retried branch", |_| {
        branches(&repo).contains(&"retried".to_string())
    });
}

#[gpui_kit::test]
fn an_error_without_a_remedy_runs_nothing(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let at = head_oid(&repo);
    let action = Action::BranchCreate {
        name: "retried".into(),
        at,
    };
    fail(cx, &ws, &action, "something odd happened", repo.root());
    run(cx, window, "palette.run_last_error_remedy");
    cx.run_until_parked();
    assert_eq!(notice(cx, &ws), msg::activity_log::WHY_NO_REMEDY.get());
    assert!(!branches(&repo).contains(&"retried".to_string()));
}
