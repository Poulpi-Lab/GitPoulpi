//! Dropping a branch on another starts a pull request, like the terminal UI (1.4.0): a remote branch on another
//! branch of its remote, a local branch on a remote branch (and "Push X and start a pull request", which
//! pushes first and opens the form only when the push worked), grayed with the same reasons, the keyboard route
//! (mark, then drop the mark). Real drags between Refs rows, a fake host, no socket.

use crate::hosting_common;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_i18n::msg::{menu_drop, pull_request};
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use hosting_common::refs::select;
use hosting_common::*;

fn remote(name: &str) -> RefTarget {
    RefTarget::Remote(name.into())
}

/// `repo()` with the remote on a host the app can address (`github.com`), still pushing to the local bare
/// repository (`push_to`: where pushes really go, a missing path for a push that must fail).
fn hosted(push_to: Option<&str>) -> FixtureRepo {
    let repo = repo();
    let bare = repo
        .git(&["remote", "get-url", "origin"])
        .trim()
        .to_string();
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "https://github.com/acme/app.git",
    ]);
    repo.git(&[
        "remote",
        "set-url",
        "--push",
        "origin",
        push_to.unwrap_or(&bare),
    ]);
    repo
}

/// A real drag of the row of `from` onto the row of `to` in the Refs sidebar (press on the label, move in
/// steps, release): the pane's drop opens the drop menu.
fn drag_rows(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    from: RefTarget,
    to: RefTarget,
) {
    use gitpoulpi_desktop::panels::refs::SectionKind;
    let row = |cx: &mut TestAppContext, t: &RefTarget| match t {
        RefTarget::Local(n) => {
            crate::gesture_common::refs_row_centre(cx, window, ws, SectionKind::Local, n)
        }
        RefTarget::Remote(full) => {
            let label = full.split_once('/').map_or(full.as_str(), |(_, b)| b);
            crate::gesture_common::refs_row_centre(cx, window, ws, SectionKind::Remote, label)
        }
        other => panic!("not a branch row: {other:?}"),
    };
    let (a, b) = (row(cx, &from), row(cx, &to));
    crate::gesture_common::drag(cx, window, a, b);
    cx.run_until_parked();
}

fn menu_labels_now(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the drop menu opened");
    menu.read_with(cx, |m, _| m.labels())
}

fn choose_row(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>, ix: usize) {
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    cx.update_window(window, |_, _, cx| {
        menu.update(cx, |m, cx| m.activate(ix, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_remote_branch_dropped_on_another_of_its_remote_opens_the_form_with_both_branches(
    cx: &mut TestAppContext,
) {
    let repo = hosted(None);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    drag_rows(
        cx,
        window,
        &ws,
        remote("origin/main"),
        remote("origin/topic"),
    );
    let row = format!(
        "\u{21F1}  {}",
        menu_drop::start_pr("origin/topic", "origin/main")
    );
    assert_eq!(menu_labels_now(cx, &ws), vec![row]);
    choose_row(cx, window, &ws, 0);
    assert!(dialog_open(cx, window), "the Create pull request form");
    // The form is the branch menu's own, both branches filled in: from main into topic.
    submit(cx, window);
    wait_until(cx, "the request", |_| host.saw("create_pr") == 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c.starts_with("create_pr") && c.contains("main->topic")),
        "{:?}",
        host.calls()
    );
}

#[gpui_kit::test]
fn an_unknown_host_grays_the_row_with_the_reason_and_the_keyboard_route_reaches_the_same_menu(
    cx: &mut TestAppContext,
) {
    // The local bare repository as `origin`: no host the app can address.
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    // m on the source, then the drop-marked key on the target (the keyboard twin of the drag).
    select(cx, &ws, remote("origin/main"));
    run(cx, window, "refs.mark_drop");
    select(cx, &ws, remote("origin/topic"));
    run(cx, window, "refs.drop_marked");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the drop menu opened from the mark");
    assert_eq!(menu.read_with(cx, |m, _| m.labels()).len(), 1);
    assert_eq!(
        menu.read_with(cx, |m, _| m.refusal(0)).as_deref(),
        Some(pull_request::HOST_UNKNOWN.get())
    );
    // Choosing it says why and keeps the menu.
    choose_row(cx, window, &ws, 0);
    assert_eq!(notice(cx, &ws), pull_request::HOST_UNKNOWN.get());
    assert!(!dialog_open(cx, window));
}

#[gpui_kit::test]
fn a_pushed_local_branch_on_a_remote_one_offers_the_request_and_push_then_request(
    cx: &mut TestAppContext,
) {
    let repo = hosted(None);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    drag_rows(
        cx,
        window,
        &ws,
        RefTarget::Local("topic".into()),
        remote("origin/main"),
    );
    let rows = menu_labels_now(cx, &ws);
    assert_eq!(
        rows,
        vec![
            format!("\u{21E7}  {}", menu_drop::push_to("topic", "origin/main")),
            String::new(),
            format!("\u{21F1}  {}", menu_drop::start_pr("origin/main", "topic")),
            format!(
                "\u{21E7}  {}",
                menu_drop::push_start_pr("topic", "origin/main")
            ),
            // Below a rule, the rows that bring topic up to origin/main (the terminal UI's 1.4.3 rows).
            String::new(),
            format!(
                "\u{21C6}  {}",
                menu_drop::merge_into("origin/main", "topic")
            ),
            format!(
                "\u{21A0}  {}",
                gitpoulpi_i18n::msg::menu_ref::fast_forward("topic", "origin/main")
            ),
        ]
    );
    // Push and start: it pushes first, the form opens once the push succeeded.
    choose_row(cx, window, &ws, 3);
    wait_until(cx, "the form after the push", |cx| {
        dialog_open_now(cx, window)
    });
    submit(cx, window);
    wait_until(cx, "the request", |_| host.saw("create_pr") == 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c.starts_with("create_pr") && c.contains("topic->main")),
        "{:?}",
        host.calls()
    );
}

fn dialog_open_now(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    dialog_open(cx, window)
}

#[gpui_kit::test]
fn a_local_branch_never_pushed_is_grayed_for_the_request_but_push_and_start_works(
    cx: &mut TestAppContext,
) {
    let repo = hosted(None);
    repo.git(&["branch", "fresh", "topic"]);
    let host = Host::new();
    let (window, ws) = open_waiting_for(cx, &repo, &host, "fresh");
    drag_rows(
        cx,
        window,
        &ws,
        RefTarget::Local("fresh".into()),
        remote("origin/main"),
    );
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    // "Start a pull request" has no upstream to take the source from: grayed with the push-first sentence.
    assert_eq!(
        menu.read_with(cx, |m, _| m.refusal(2)).as_deref(),
        Some(pull_request::push_first("fresh").as_str())
    );
    // "Push and start" is offered, and pushes the branch (setting the upstream) before the form.
    assert_eq!(menu.read_with(cx, |m, _| m.refusal(3)), None);
    choose_row(cx, window, &ws, 3);
    wait_until(cx, "the push", |_| {
        repo.try_git(&["rev-parse", "--verify", "refs/remotes/origin/fresh"])
            .is_some()
    });
    wait_until(cx, "the form", |cx| dialog_open_now(cx, window));
}

#[gpui_kit::test]
fn a_failed_push_opens_no_form(cx: &mut TestAppContext) {
    let repo = hosted(Some("/nonexistent/gitpoulpi-no-such-remote"));
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    drag_rows(
        cx,
        window,
        &ws,
        RefTarget::Local("topic".into()),
        remote("origin/main"),
    );
    choose_row(cx, window, &ws, 3);
    // Give the push the time to fail, and a form the time to (wrongly) open.
    for _ in 0..40 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(!dialog_open(cx, window), "no form after a failed push");
    assert_eq!(host.saw("create_pr"), 0);
}

/// [`open`] for a fixture whose local branch to wait for is `branch`.
fn open_waiting_for(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    host: &Host,
    branch: &str,
) -> Opened {
    let opened = open(cx, repo, host, true);
    let ws = opened.1.clone();
    wait_until(cx, branch, |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .row_labels(gitpoulpi_desktop::panels::refs::SectionKind::Local)
                .iter()
                .any(|l| l == branch)
        })
    });
    opened
}
