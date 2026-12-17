//! Headless tests of the window as a viewer of an AI agent's view intents: it registers with the daemon
//! (so `gitpoulpi launch` and `--add` find it), a second start with a folder joins it as a tab, an agent's
//! `ui show` moves the view or waits behind the chip, and Back goes back. The agent is a second client of the
//! same embedded daemon (what `gitpoulpi ui show` is); a real daemon, fixture repositories and a temporary
//! config directory, no network.

use crate::agent_common;
use crate::tabs_common;

use gitpoulpi_core::domain::{RepoId, UiControl};
use gitpoulpi_daemon::join::{self, AddArgs, AddOutcome};
use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_ipc::ui::{DeferReason, UiIntent, UiOutcome};
use gpui_kit::{AppContext as _, Focusable as _, TestAppContext};

use agent_common::*;
use tabs_common::*;

fn chip(cx: &mut TestAppContext, w: &Win) -> Option<String> {
    w.shell.read_with(cx, |s, _| s.agent_chip_text())
}

#[gpui_kit::test]
fn the_window_registers_as_a_viewer_and_a_second_start_with_a_folder_joins_it(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (a, b) = (repo_with(2), repo_with(2));
    let w = open_session(cx, a.root());
    wait_registered(cx, a.root());
    let windows = viewers(cx, &session_of(a.root()));
    assert_eq!(windows.len(), 1, "{windows:?}");
    assert!(windows[0].agent_control);
    assert_eq!(windows[0].active_repo, Some(RepoId::from_path(a.root())));

    // `gitpoulpi-desktop B` while the window is open: B becomes a tab of it, nothing else starts.
    let path = b.root().to_path_buf();
    let session = session_of(a.root());
    let outcome = remote(cx, "the join", move || async move {
        let found = session_viewers(&session).await.into_iter().collect();
        let args = AddArgs {
            path: Some(path),
            session: Some(session),
            no_raise: false,
        };
        let mut input = std::io::empty();
        let mut out = std::io::sink();
        join::add_with(
            &args,
            found,
            false,
            &mut std::io::BufReader::new(&mut input),
            &mut out,
        )
        .await
    });
    let Ok(AddOutcome::Joined(joined)) = outcome else {
        panic!("not joined: {outcome:?}");
    };
    assert!(
        matches!(joined.outcome, UiOutcome::Applied { .. }),
        "{joined:?}"
    );
    assert!(!joined.already_open);
    assert_eq!(w.names(cx).len(), 2);
    assert_eq!(w.active(cx), Which::Repo(1));
    // The daemon now lists both tabs.
    wait_until(cx, "the second tab in the presence", |cx| {
        viewers(cx, &session_of(a.root()))
            .iter()
            .any(|v| v.tabs.len() == 2)
    });
}

#[gpui_kit::test]
fn reuse_window_off_starts_a_window_of_its_own(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let a = repo_with(2);
    let w = open_session(cx, a.root());
    wait_registered(cx, a.root());
    let path = a.root().to_path_buf();
    // The setting decides before the daemon is asked: off, nothing is joined and nothing is sent.
    let off = remote(cx, "the launch decision", move || async move {
        let mut args = gitpoulpi_desktop::cli::parse(Vec::new(), path).unwrap();
        args.explicit_repo = true;
        gitpoulpi_desktop::launch::single_window(&args, false)
    });
    assert_eq!(off, None);
    assert_eq!(w.names(cx).len(), 1);
}

#[gpui_kit::test]
fn an_automatic_show_moves_the_view_and_back_returns_to_where_it_was(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (a, b) = (repo_with(3), repo_with(2));
    let w = open_session(cx, a.root());
    let ws_a = w.ws(cx, 0);
    wait_commits(cx, &ws_a, 3);
    wait_registered(cx, a.root());
    w.open_path(cx, b.root());
    assert_eq!(w.active(cx), Which::Repo(1));
    wait_registered_in(cx, a.root(), b.root());

    // The agent shows tab A: the window moves, tells the user who did it and answers Applied.
    let repo = RepoId::from_path(a.root());
    let out = show(
        cx,
        a.root(),
        UiIntent::ShowTab { repo },
        origin(UiControl::Auto),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    assert_eq!(w.active(cx), Which::Repo(0));
    assert!(notice(cx).contains("claude-code"), "{}", notice(cx));
    assert!(w.shell.read_with(cx, |s, _| s.agent_can_back()));

    // Back: to B, where the user was.
    w.run(cx, "nav_prefix.agent_back");
    assert_eq!(w.active(cx), Which::Repo(1));
    assert!(!w.shell.read_with(cx, |s, _| s.agent_can_back()));
}

#[gpui_kit::test]
fn a_commit_the_log_has_not_loaded_is_paged_in_and_selected(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let a = repo_with(4);
    let w = open_session(cx, a.root());
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 4);
    wait_registered(cx, a.root());
    let log = ws.read_with(cx, |ws, _| ws.log.clone());
    // The oldest commit: the first row selected is the newest.
    let oldest = log
        .read_with(cx, |l, _| l.graph().nodes.last().map(|n| n.id))
        .unwrap();
    let out = show(
        cx,
        a.root(),
        UiIntent::ShowCommit {
            repo: RepoId::from_path(a.root()),
            commit: oldest,
            also: vec![],
            files: false,
            focus: None,
        },
        origin(UiControl::Auto),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    assert_eq!(log.read_with(cx, |l, _| l.selected_commit()), Some(oldest));
}

#[gpui_kit::test]
fn in_ask_mode_the_view_waits_behind_the_chip_until_the_user_shows_or_dismisses_it(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (a, b) = (repo_with(2), repo_with(2));
    let w = open_session(cx, a.root());
    w.open_path(cx, b.root());
    wait_registered_in(cx, a.root(), b.root());
    assert_eq!(chip(cx, &w), None);

    let repo = RepoId::from_path(a.root());
    let out = show(
        cx,
        a.root(),
        UiIntent::ShowTab { repo: repo.clone() },
        origin(UiControl::Ask),
    );
    assert_eq!(
        out,
        UiOutcome::Deferred {
            reason: DeferReason::Ask
        }
    );
    // Nothing moved; the chip names who asks and what, and how to accept.
    assert_eq!(w.active(cx), Which::Repo(1));
    let text = chip(cx, &w).expect("the chip");
    let name = gitpoulpi_desktop::app::tabs::store::name_for(a.root());
    assert!(
        text.contains("claude-code") && text.contains(&name),
        "{text}"
    );
    assert!(w.shell.read_with(cx, |s, _| s.agent_pending()));

    // Dismissing drops it and the view stays where it was.
    w.run(cx, "palette.agent_dismiss_pending");
    assert_eq!(chip(cx, &w), None);
    assert_eq!(w.active(cx), Which::Repo(1));

    // Offered again, the user shows it (the key's command): the window moves, and Back undoes it.
    let out = show(
        cx,
        a.root(),
        UiIntent::ShowTab { repo },
        origin(UiControl::Ask),
    );
    assert!(matches!(out, UiOutcome::Deferred { .. }), "{out:?}");
    assert!(chip(cx, &w).is_some());
    w.run(cx, "nav_prefix.agent_show");
    assert_eq!(chip(cx, &w), None);
    assert_eq!(w.active(cx), Which::Repo(0));
    w.run(cx, "palette.agent_back");
    assert_eq!(w.active(cx), Which::Repo(1));
}

#[gpui_kit::test]
fn a_proposal_for_a_commit_the_log_lacks_is_not_found_and_everything_is_refused_when_the_user_turned_control_off(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let a = repo_with(2);
    let w = open_session(cx, a.root());
    wait_registered(cx, a.root());
    let repo = RepoId::from_path(a.root());
    let out = show(
        cx,
        a.root(),
        UiIntent::Propose {
            repo: repo.clone(),
            id: "p-1".into(),
            proposal: gitpoulpi_ipc::ui::Proposal::Branch {
                name: "topic".into(),
                start_point: gitpoulpi_core::domain::Oid([1; 20]),
            },
        },
        origin(UiControl::Auto),
    );
    // The proposals have their own tests (`agent_propose_window`): a start point the Log does not have is not
    // found, and nothing opens.
    assert!(matches!(&out, UiOutcome::NotFound { .. }), "{out:?}");

    // The master switch off: the window answers, but refuses everything.
    cx.update(|cx| {
        PrefsStore::set_setting(cx, "desktop.ui.allow_agent_view_control", "false").unwrap()
    });
    w.shell.update(cx, |_, cx| cx.notify());
    let out = show(
        cx,
        a.root(),
        UiIntent::ShowTab { repo },
        origin(UiControl::Auto),
    );
    assert!(
        matches!(&out, UiOutcome::Refused { reason } if reason.contains("turned agent view control off")),
        "{out:?}"
    );
}

#[gpui_kit::test]
fn a_notify_is_a_toast_and_the_state_names_the_tabs(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let a = repo_with(2);
    let _w = open_session(cx, a.root());
    wait_registered(cx, a.root());
    let out = show(
        cx,
        a.root(),
        UiIntent::Notify {
            message: "build is green".into(),
        },
        origin(UiControl::Ask),
    );
    // A toast is never deferred, even in ask mode.
    let UiOutcome::Applied { state } = out else {
        panic!("{out:?}");
    };
    assert!(notice(cx).contains("build is green"), "{}", notice(cx));
    assert_eq!(state.tabs.len(), 1);
    assert!(state.tabs[0].active);
    assert_eq!(state.central.as_deref(), Some("log"));
}

fn show_commit(
    cx: &mut TestAppContext,
    root: &std::path::Path,
    commit: gitpoulpi_core::domain::Oid,
    files: bool,
    focus: Option<gitpoulpi_ipc::ui::PaneId>,
) -> UiOutcome {
    show(
        cx,
        root,
        UiIntent::ShowCommit {
            repo: RepoId::from_path(root),
            commit,
            also: vec![],
            files,
            focus,
        },
        origin(UiControl::Auto),
    )
}

#[gpui_kit::test]
fn show_commit_files_lists_the_whole_tree_and_focus_puts_the_keyboard_in_the_pane(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    use gitpoulpi_ipc::ui::PaneId;
    let a = repo_with(4);
    let w = open_session(cx, a.root());
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 4);
    wait_registered(cx, a.root());
    let log = ws.read_with(cx, |ws, _| ws.log.clone());
    let commit = log
        .read_with(cx, |l, _| l.graph().nodes.get(1).map(|n| n.id))
        .unwrap();
    let view_all =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).view_all_on());
    let focused = |cx: &mut TestAppContext, pane: PaneId| {
        let ws = ws.clone();
        cx.update_window(w.window, |_, window, cx| {
            let ws = ws.read(cx);
            match pane {
                PaneId::Status => ws
                    .right
                    .read(cx)
                    .focus_handle(cx)
                    .contains_focused(window, cx),
                PaneId::Refs => ws
                    .refs
                    .read(cx)
                    .focus_handle(cx)
                    .contains_focused(window, cx),
                PaneId::Log => ws
                    .log
                    .read(cx)
                    .focus_handle(cx)
                    .contains_focused(window, cx),
            }
        })
        .unwrap()
    };

    // Without the flags the selection is all that changes.
    let out = show_commit(cx, a.root(), commit, false, None);
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    assert!(!view_all(cx), "the whole tree is not listed unasked");

    // `files`: the commit's whole tree in the right pane; `focus: status`: the keyboard goes there.
    let out = show_commit(cx, a.root(), commit, true, Some(PaneId::Status));
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    assert!(view_all(cx), "the whole tree is listed");
    assert!(
        focused(cx, PaneId::Status),
        "the right pane has the keyboard"
    );

    // `focus: refs`: the Refs sidebar takes it.
    let out = show_commit(cx, a.root(), commit, false, Some(PaneId::Refs));
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    assert!(
        focused(cx, PaneId::Refs),
        "the Refs sidebar has the keyboard"
    );
}

#[gpui_kit::test]
fn a_show_palette_intent_opens_the_palette_and_a_back_intent_closes_it_without_a_panic(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let a = repo_with(2);
    let w = open_session(cx, a.root());
    let ws_a = w.ws(cx, 0);
    wait_commits(cx, &ws_a, 2);
    wait_registered(cx, a.root());

    let out = show(
        cx,
        a.root(),
        UiIntent::ShowPalette {
            query: "stash".into(),
        },
        origin(UiControl::Auto),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
            .is_some(),
        "the palette is open"
    );

    let out = show(cx, a.root(), UiIntent::Back, origin(UiControl::Auto));
    assert!(
        matches!(out, UiOutcome::Applied { .. } | UiOutcome::Refused { .. }),
        "{out:?}"
    );
    // The window is still alive and answers.
    assert_eq!(w.active(cx), Which::Repo(0));
}

#[gpui_kit::test]
fn a_back_intent_returns_to_the_tab_the_user_was_on(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (a, b) = (repo_with(2), repo_with(2));
    let w = open_session(cx, a.root());
    let ws_a = w.ws(cx, 0);
    wait_commits(cx, &ws_a, 2);
    wait_registered(cx, a.root());
    w.open_path(cx, b.root());
    wait_registered_in(cx, a.root(), b.root());
    let repo = RepoId::from_path(a.root());
    let out = show(
        cx,
        a.root(),
        UiIntent::ShowTab { repo },
        origin(UiControl::Auto),
    );
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    assert_eq!(w.active(cx), Which::Repo(0));
    let out = show(cx, a.root(), UiIntent::Back, origin(UiControl::Auto));
    assert!(matches!(out, UiOutcome::Applied { .. }), "{out:?}");
    assert_eq!(w.active(cx), Which::Repo(1));
}
