//! A conflict stops a Flow run: the dialog shows the failed step with Continue and Abort, the stopped action
//! outlives the dialog (`Flow: Continue or Abort Stopped Action` reopens it), Abort goes back to where the
//! run started and Continue finishes after the conflict was resolved.
//!
//! The stopped action is remembered process-wide (the daemon keeps one), so this binary holds one test.

use gitpoulpi_core::workflow::WorkflowTemplate;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::flow::dialog::{self, FlowDialog};
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

use crate::refs_ops_common as refs;
use refs::{dialog_open, head, notice, run, wait_until};

/// `feature/c` and `develop` both edited line two of a.txt; HEAD on `feature/c`.
fn conflict_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\ntwo\nthree\n", "init")
        .unwrap()
        .branch("develop")
        .unwrap()
        .branch("feature/c")
        .unwrap()
        .commit_file("a.txt", "one\nFEATURE\nthree\n", "feature edit")
        .unwrap()
        .checkout("develop")
        .unwrap()
        .commit_file("a.txt", "one\nDEVELOP\nthree\n", "develop edit")
        .unwrap()
        .checkout("feature/c")
        .unwrap()
        .build();
    let exclude = repo.root().join(".git").join("info").join("exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(&exclude, "/.gitpoulpi/\n").unwrap();
    let path = gitpoulpi_session::workflow_path_for(
        repo.root(),
        gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION,
    );
    gitpoulpi_session::save_shared(&path, &WorkflowTemplate::GitFlow.workflow(), true).unwrap();
    repo
}

fn dialog_of(cx: &mut TestAppContext) -> Entity<FlowDialog> {
    cx.update(|cx| dialog::current(cx))
        .expect("a Flow dialog is open")
}

fn on_dialog(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut FlowDialog, &mut gpui_kit::Window, &mut gpui_kit::Context<FlowDialog>),
) {
    let d = dialog_of(cx);
    cx.update_window(window, |_, w, cx| d.update(cx, |d, cx| f(d, w, cx)))
        .unwrap();
    cx.run_until_parked();
}

fn wait_phase(cx: &mut TestAppContext, what: &'static str) {
    wait_until(cx, what, |cx| {
        dialog_of(cx).read_with(cx, |d, _| d.phase_name()) == what
    });
}

fn finish_until_conflict(cx: &mut TestAppContext, window: AnyWindowHandle) {
    run(cx, window, "palette.flow_finish");
    wait_phase(cx, "preview");
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    wait_phase(cx, "stopped");
}

#[gpui_kit::test]
fn a_conflict_stops_the_run_and_continue_or_abort_answers(cx: &mut TestAppContext) {
    let repo = conflict_repo();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(prefs.path())),
            &Overrides::default(),
        )
        .unwrap()
    });
    std::mem::forget(prefs);
    let (window, ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    wait_until(cx, "the report", |cx| {
        ws.read_with(cx, |ws, _| ws.flow_view().is_some_and(|v| v.configured()))
    });

    // Nothing is stopped yet.
    run(cx, window, "palette.flow_resume");
    assert_eq!(notice(cx, &ws), msg::flow::WHY_NOTHING_STOPPED.get());

    // Finish merges into develop and hits the conflict: Continue and Abort are offered.
    finish_until_conflict(cx, window);
    assert!(dialog_of(cx).read_with(cx, |d, _| d.is_conflict()));
    assert_eq!(head(&repo), "develop", "the merge is waiting in develop");
    assert!(repo
        .try_git(&["rev-parse", "--verify", "-q", "MERGE_HEAD"])
        .is_some());

    // Abort goes back to where the run started.
    on_dialog(cx, window, |d, w, cx| d.abort(w, cx));
    wait_phase(cx, "done");
    assert_eq!(head(&repo), "feature/c", "back on the starting branch");
    assert!(repo
        .try_git(&["rev-parse", "--verify", "-q", "MERGE_HEAD"])
        .is_none());
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    assert!(!dialog_open(cx, window));

    // Again: close the dialog on the conflict. The stopped action stays reachable.
    finish_until_conflict(cx, window);
    on_dialog(cx, window, |d, w, cx| d.secondary(w, cx));
    assert!(!dialog_open(cx, window));
    run(cx, window, "palette.flow_resume");
    assert!(
        dialog_open(cx, window),
        "Continue or Abort reopens the stopped action"
    );
    assert_eq!(
        dialog_of(cx).read_with(cx, |d, _| d.phase_name()),
        "stopped"
    );
    assert!(dialog_of(cx).read_with(cx, |d, _| d.is_conflict()));
    // Continuing before the conflict is resolved says what is left and stays stopped.
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    wait_phase(cx, "stopped");
    // Resolve it, then Continue finishes the merge and deletes the branch.
    std::fs::write(repo.root().join("a.txt"), "one\nBOTH\nthree\n").unwrap();
    repo.git(&["add", "a.txt"]);
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    wait_phase(cx, "done");
    assert_eq!(head(&repo), "develop");
    assert!(repo
        .git(&["branch", "--list", "feature/c"])
        .trim()
        .is_empty());
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "one\nBOTH\nthree\n"
    );
}
