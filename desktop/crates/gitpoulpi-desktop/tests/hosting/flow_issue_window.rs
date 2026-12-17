//! Headless tests of the host-driven Flow dialogs on the real main window, over a fake host (no socket):
//! "Flow: New Issue" makes the issue from the workflow's template and remembers it as watched, "Flow: Pick
//! Up" looks a branch up and takes it over (a fetch, then the daemon's `pick_up` run, one undo entry), and
//! the commands say why they cannot run.

use crate::hosting_common;

use gitpoulpi_core::workflow::{IssueFlow, Workflow, WorkflowTemplate};
use gitpoulpi_desktop::flow::issue::{self, IssueFlowDialog};
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use hosting_common::{dialog_open, head, notice, open, repo, run, wait_until, Host};

fn workflow() -> Workflow {
    let mut w = WorkflowTemplate::GitFlow.workflow();
    w.issue_flow = Some(IssueFlow::default());
    w
}

fn write_workflow(repo: &FixtureRepo, workflow: &Workflow) {
    let exclude = repo.root().join(".git").join("info").join("exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(&exclude, "/.gitpoulpi/\n").unwrap();
    let path = gitpoulpi_session::workflow_path_for(
        repo.root(),
        gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION,
    );
    gitpoulpi_session::save_shared(&path, workflow, true).unwrap();
}

fn dialog_of(cx: &mut TestAppContext) -> Entity<IssueFlowDialog> {
    cx.update(|cx| issue::current(cx))
        .expect("an issue dialog is open")
}

fn on_dialog<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(
        &mut IssueFlowDialog,
        &mut gpui_kit::Window,
        &mut gpui_kit::Context<IssueFlowDialog>,
    ) -> R,
) -> R {
    let d = dialog_of(cx);
    let out = cx
        .update_window(window, |_, w, cx| d.update(cx, |d, cx| f(d, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

fn wait_phase(cx: &mut TestAppContext, what: &'static str) {
    wait_until(cx, what, |cx| {
        dialog_of(cx).read_with(cx, |d, _| d.phase_name()) == what
    });
}

#[gpui_kit::test]
fn new_issue_makes_the_issue_on_the_host_and_remembers_it(cx: &mut TestAppContext) {
    let repo = repo();
    write_workflow(&repo, &workflow());
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    wait_until(cx, "the report", |cx| {
        ws.read_with(cx, |ws, _| ws.flow_view().is_some_and(|v| v.configured()))
    });
    run(cx, window, "palette.flow_new_issue_any");
    assert!(dialog_open(cx, window), "the New issue dialog opens");
    // An empty title is refused, with the reason, and nothing reaches the host.
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    assert_eq!(
        dialog_of(cx).read_with(cx, |d, _| d.message().map(str::to_string)),
        Some(msg::flow::ISSUE_NEED_TITLE.get().to_string())
    );
    assert_eq!(host.saw("create_issue"), 0);
    on_dialog(cx, window, |d, w, cx| {
        d.set_title("Fix the login page", w, cx)
    });
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    wait_phase(cx, "done");
    assert_eq!(host.saw("create_issue"), 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c.contains("Fix the login page")),
        "{:?}",
        host.calls()
    );
    let state = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(repo.root()),
    )
    .unwrap();
    assert_eq!(
        state
            .watched_issues
            .iter()
            .map(|w| w.number)
            .collect::<Vec<_>>(),
        vec![12],
        "the issue is watched until its branch appears"
    );
    assert_eq!(
        notice(cx, &ws),
        msg::flow::issue_created("#12"),
        "the status line says what was made"
    );
}

#[gpui_kit::test]
fn pick_up_takes_over_a_branch_the_host_made_and_undo_takes_it_back(cx: &mut TestAppContext) {
    let repo = repo();
    write_workflow(&repo, &workflow());
    repo.git_in_remote(&["branch", "feature/9-login", "main"]);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    wait_until(cx, "the report", |cx| {
        ws.read_with(cx, |ws, _| ws.flow_view().is_some_and(|v| v.configured()))
    });
    run(cx, window, "palette.flow_pick_up");
    assert!(dialog_open(cx, window));
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    assert_eq!(
        dialog_of(cx).read_with(cx, |d, _| d.message().map(str::to_string)),
        Some(msg::flow::ISSUE_NEED_REFERENCE.get().to_string())
    );
    on_dialog(cx, window, |d, w, cx| {
        d.set_reference("feature/9-login", w, cx)
    });
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    wait_phase(cx, "found");
    assert_eq!(
        dialog_of(cx).read_with(cx, |d, _| d.found_branches()),
        vec!["feature/9-login".to_string()]
    );
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    wait_phase(cx, "done");
    assert_eq!(head(&repo), "feature/9-login", "picked up and checked out");
    run(cx, window, "global.undo");
    wait_until(cx, "the checkout undone", |_| head(&repo) == "topic");
}

#[gpui_kit::test]
fn new_issue_without_a_linked_tracker_says_so(cx: &mut TestAppContext) {
    let repo = repo();
    write_workflow(&repo, &workflow());
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, false);
    wait_until(cx, "the report", |cx| {
        ws.read_with(cx, |ws, _| ws.flow_view().is_some_and(|v| v.configured()))
    });
    run(cx, window, "palette.flow_new_issue_any");
    assert_eq!(notice(cx, &ws), msg::flow::ISSUE_WHY_NO_TRACKER.get());
    assert!(!dialog_open(cx, window));
}

/// [`wait_until`] with the clock moving (the watch looks again on a timer).
fn wait_ticking(
    cx: &mut TestAppContext,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    wait_until(cx, what, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        done(cx)
    });
}

/// Remembers issue `number` as watched, the way "New issue" does.
fn watch_issue(repo: &FixtureRepo, number: u64) {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    gitpoulpi_link::flow::issue::watch(
        &path,
        Some(gitpoulpi_session::WatchedIssue {
            number,
            type_id: "feature".into(),
            title: "Login".into(),
            created: 0,
        }),
        None,
    );
    assert!(watched(repo).contains(&number), "the issue is watched");
}

fn watched(repo: &FixtureRepo) -> Vec<u64> {
    gitpoulpi_session::RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(
        repo.root(),
    ))
    .unwrap()
    .watched_issues
    .iter()
    .map(|w| w.number)
    .collect()
}

#[gpui_kit::test]
fn a_fetch_that_brings_the_branch_of_a_watched_issue_offers_it_and_pick_up_takes_it(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    write_workflow(&repo, &workflow());
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    wait_until(cx, "the report", |cx| {
        ws.read_with(cx, |ws, _| ws.flow_view().is_some_and(|v| v.configured()))
    });
    // Linking the tracker rewrote the state file: the watch is written after it.
    watch_issue(&repo, 9);
    // Nothing fetched yet: no card.
    cx.run_until_parked();
    assert!(!dialog_open(cx, window));
    // The branch appears on the remote and a fetch brings it.
    repo.git_in_remote(&["branch", "feature/9-login", "main"]);
    run(cx, window, "git_prefix.fetch_all");
    wait_ticking(cx, "the card", |cx| {
        cx.update(|cx| issue::current(cx)).is_some() && dialog_open(cx, window)
    });
    let card = dialog_of(cx);
    assert_eq!(card.read_with(cx, |d, _| d.phase_name()), "found");
    assert_eq!(
        card.read_with(cx, |d, _| d.found_branches()),
        vec!["feature/9-login".to_string()]
    );
    assert_eq!(
        card.read_with(cx, |d, _| d.title_text()),
        msg::flow::issue_title_appeared(9)
    );
    // Pick up takes it over and the issue is not watched any more.
    on_dialog(cx, window, |d, w, cx| d.primary(w, cx));
    wait_phase(cx, "done");
    assert_eq!(head(&repo), "feature/9-login");
    wait_until(cx, "the issue forgotten", |_| watched(&repo).is_empty());
}

#[gpui_kit::test]
fn later_closes_the_card_and_the_same_issue_is_not_offered_again(cx: &mut TestAppContext) {
    let repo = repo();
    write_workflow(&repo, &workflow());
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    wait_until(cx, "the report", |cx| {
        ws.read_with(cx, |ws, _| ws.flow_view().is_some_and(|v| v.configured()))
    });
    // Linking the tracker rewrote the state file: the watch is written after it.
    watch_issue(&repo, 9);
    repo.git_in_remote(&["branch", "feature/9-login", "main"]);
    run(cx, window, "git_prefix.fetch_all");
    wait_ticking(cx, "the card", |cx| {
        cx.update(|cx| issue::current(cx)).is_some() && dialog_open(cx, window)
    });
    on_dialog(cx, window, |d, w, cx| d.secondary(w, cx));
    assert!(!dialog_open(cx, window), "Later closes the card");
    assert_eq!(watched(&repo), vec![9], "and the issue stays watched");
    // The refs move again (another branch): the same issue is not asked about a second time.
    repo.git_in_remote(&["branch", "other", "main"]);
    run(cx, window, "git_prefix.fetch_all");
    wait_until(cx, "the second fetch", |_| {
        repo.git(&["branch", "-r"]).contains("origin/other")
    });
    for _ in 0..20 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(!dialog_open(cx, window), "no second card for issue 9");
}
