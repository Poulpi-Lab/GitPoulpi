//! Headless tests of the Script rule's editor in the history-rewrite workbench: the live check line (OK, or the
//! problems under a broken script), "Test on selection" with its result table (nothing is written), the test
//! refused while the script has problems, and Cancel. Fixture repository and a temporary config directory; no
//! network.

#![cfg(all(feature = "history-rewrite", feature = "rewrite-scripts"))]

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::history::rewrite::{CheckView, RewriteView};
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn linear() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two")
        .unwrap()
        .build()
}

fn view(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
) -> Entity<RewriteView> {
    ws.read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .expect("the workbench is open")
}

fn type_script(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    v: &Entity<RewriteView>,
    text: &str,
) {
    let text = text.to_string();
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            assert!(v.type_into(t::F_SCRIPT_TEXT.get(), &text, w, cx))
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn wait_check(
    cx: &mut TestAppContext,
    v: &Entity<RewriteView>,
    what: &str,
    ok: fn(&CheckView) -> bool,
) {
    wait_until(cx, what, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        v.read_with(cx, |v, _| ok(&v.check_view()))
    });
}

const UPPER: &str =
    "function rewrite_commit(c, ctx)\n  return { message = string.upper(c.message) }\nend\n";

#[gpui_kit::test]
fn the_check_line_follows_the_script_and_a_test_shows_what_would_change(cx: &mut TestAppContext) {
    let repo = linear();
    let head = oid_of_head(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    // The starter script compiles.
    wait_check(cx, &v, "the starter's check", |c| {
        matches!(c, CheckView::Ok(_))
    });

    // A broken script: the problems show, the test is refused and sends nothing.
    type_script(
        cx,
        window,
        &v,
        "function rewrite_commit(c, ctx)\n  return {\n  )\nend\n",
    );
    wait_check(cx, &v, "the problems", |c| {
        matches!(c, CheckView::Problems(_))
    });
    assert!(v.read_with(cx, |v, _| v.test_blocker().is_some()));
    v.update(cx, |v, cx| v.start_script_test(cx));
    cx.run_until_parked();
    assert!(v.read_with(cx, |v, _| v.test_lines().is_empty() && !v.test_running()));

    // A good one: the newest commits are tested, the table lists the changed fields, nothing is written.
    type_script(cx, window, &v, UPPER);
    wait_check(cx, &v, "the check", |c| matches!(c, CheckView::Ok(_)));
    assert!(v.read_with(cx, |v, _| v.test_blocker().is_none()));
    v.update(cx, |v, cx| v.start_script_test(cx));
    wait_until(cx, "the result table", |cx| {
        v.read_with(cx, |v, _| !v.test_lines().is_empty())
    });
    let lines = v.read_with(cx, |v, _| {
        v.test_lines()
            .into_iter()
            .map(|l| l.text)
            .collect::<Vec<_>>()
    });
    assert!(lines.iter().any(|l| l.contains("two -> TWO")), "{lines:?}");
    assert_eq!(oid_of_head(&repo), head, "a test writes nothing");

    // Editing the script keeps the table, marked out of date (the terminal UI's `SCRIPT_TEST_STALE`).
    type_script(cx, window, &v, "function rewrite_commit(c, ctx) end\n");
    assert!(v.read_with(cx, |v, _| !v.test_lines().is_empty()));
    let (status, _, _) = v.read_with(cx, |v, _| v.test_status());
    assert!(status[0].contains(t::SCRIPT_TEST_STALE.get()), "{status:?}");
}

#[gpui_kit::test]
fn a_test_on_a_selection_runs_on_those_commits_and_cancel_forgets_the_answer(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid(&repo, "HEAD~1"));
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    type_script(cx, window, &v, UPPER);
    wait_check(cx, &v, "the check", |c| matches!(c, CheckView::Ok(_)));
    assert!(v.read_with(cx, |v, _| v.test_target().contains('1')));
    v.update(cx, |v, cx| v.start_script_test(cx));
    // Cancel at once: the answer that comes is forgotten.
    assert!(v.read_with(cx, |v, _| v.test_running()));
    v.update(cx, |v, cx| v.cancel_script_test(cx));
    cx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert!(v.read_with(cx, |v, _| !v.test_running() && v.test_lines().is_empty()));
}

/// A script nobody wrote here (the shell template) is asked about as in the terminal UI: Preview opens the
/// question with nothing highlighted (Enter picks nothing), a press on "Trust it" trusts it and the preview
/// runs again.
#[gpui_kit::test]
fn a_script_nobody_trusted_is_asked_about_and_trusting_it_previews(cx: &mut TestAppContext) {
    use crate::gesture_common::{centre, click_at, drawn};
    use gitpoulpi_desktop::history::rewrite::question::{AfterTrust, Question};
    use gitpoulpi_desktop::history::rewrite::PlanState;
    if cfg!(windows) || !std::path::Path::new("/bin/sh").exists() {
        eprintln!("skipped: no sh for the shell template on this machine");
        return;
    }
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    // The shell language: its template, which nobody typed here.
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            v.edit_field(
                0,
                gitpoulpi_app::rewrite_rules::form::FieldInput::Choice(1),
                w,
                cx,
            )
        })
    })
    .unwrap();
    cx.run_until_parked();
    // The editor opened with the rule: Esc closes it, F5 is then the workbench's Preview.
    press(cx, window, "escape");
    assert!(!v.read_with(cx, |v, _| v.script_editor_open()));
    press(cx, window, "f5");
    wait_until(cx, "the trust question", |cx| {
        v.read_with(cx, |v, _| {
            matches!(
                v.question(),
                Some(Question::TrustScript {
                    then: AfterTrust::Preview,
                    cursor: None,
                    ..
                })
            )
        })
    });
    assert!(drawn(cx, window, "rewrite-question"));
    press(cx, window, "enter");
    assert!(
        v.read_with(cx, |v, _| v.question_open()),
        "Enter picks nothing"
    );
    let at = centre(cx, window, "rewrite-answer-0");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert!(!v.read_with(cx, |v, _| v.question_open()));
    wait_until(cx, "the preview", |cx| {
        v.read_with(cx, |v, _| v.plan_state() == PlanState::Current)
    });
}
