//! Git timings (`log.git_timings`) in the desktop's Activity Log, as the terminal UI lists them: with the
//! setting on, an action gets one kept entry of its git calls ("Git calls: ...") and the refresh that shows
//! its result another ("Refresh after an action"), each with one line per call naming the backend; with the
//! setting turned off (live, from Settings' writer) nothing more is listed.
//!
//! Falsified: with `install_timings` not publishing `log.git_timings` to the link, the test fails at "the
//! action's git calls"; with the window's render not finishing the refresh trace
//! (`Workspace::finish_refresh_trace`), at "the refresh after the action".

use crate::commit_ops_common::{oid, wait_until};
use crate::log_audit_common::*;

use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_link::Action;
use gpui_kit::TestAppContext;

struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        gitpoulpi_link::set_git_timings(false);
    }
}

fn titles(cx: &mut TestAppContext, win: &Win) -> Vec<(String, Vec<String>)> {
    win.ws.read_with(cx, |ws, _| {
        ws.backend()
            .host()
            .feed()
            .into_iter()
            .map(|e| (e.title, e.details))
            .collect()
    })
}

#[gpui_kit::test]
fn git_timings_list_an_actions_calls_and_the_refresh_after_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _restore = Restore;
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    std::fs::write(path.join("config.toml"), "[log]\ngit_timings = true\n").unwrap();
    let mut win = open_drawn_in(cx, small_repo(), 3, path);
    assert!(gitpoulpi_link::git_timings_on(), "published at start-up");
    let head = oid(&win.repo, "HEAD");
    win.ws.read_with(cx, |ws, _| {
        ws.backend().run_plan_action(Action::BranchCreate {
            name: "timed".into(),
            at: head,
        })
    });
    let calls = gitpoulpi_i18n::msg::activity_log::op_git_calls("");
    let refresh = gitpoulpi_i18n::msg::activity_log::OP_REFRESH_AFTER.get();
    let mut seen = Vec::new();
    wait_until(cx, "the action's git calls", |cx| {
        redraw(cx, &mut win);
        seen = titles(cx, &win);
        seen.iter().any(|(t, d)| {
            t.starts_with(calls.trim_end()) && d.iter().any(|l| l.contains("backend"))
        })
    });
    wait_until(cx, "the refresh after the action", |cx| {
        redraw(cx, &mut win);
        seen = titles(cx, &win);
        seen.iter().any(|(t, d)| {
            t == refresh && d.len() > 1 && d[1..].iter().all(|l| l.contains("backend"))
        })
    });

    // Turned off from Settings' writer: live, nothing more is listed.
    cx.update(|cx| PrefsStore::set_setting(cx, "log.git_timings", "false").unwrap());
    assert!(!gitpoulpi_link::git_timings_on(), "turned off live");
    let before = titles(cx, &win).len();
    win.ws.read_with(cx, |ws, _| {
        ws.backend().run_plan_action(Action::BranchCreate {
            name: "untimed".into(),
            at: head,
        })
    });
    wait_until(cx, "the second branch", |_| {
        win.repo
            .git(&["branch", "--list", "untimed"])
            .contains("untimed")
    });
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        redraw(cx, &mut win);
    }
    let after = titles(cx, &win);
    assert!(
        after
            .iter()
            .skip(before)
            .all(|(t, _)| !t.starts_with(calls.trim_end()) && t != refresh),
        "{after:?}"
    );
}
