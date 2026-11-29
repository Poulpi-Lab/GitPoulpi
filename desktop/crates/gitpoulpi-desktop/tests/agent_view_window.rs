//! Headless tests of the window as a viewer of an AI agent's view intents: it registers with the daemon
//! (so `gitpoulpi launch` and `--add` find it), a second start with a folder joins it as a tab, an agent's
//! `ui show` moves the view or waits behind the chip, and Back goes back. The agent is a second client of the
//! same embedded daemon (what `gitpoulpi ui show` is); a real daemon, fixture repositories and a temporary
//! config directory, no network.

mod tabs_common;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_core::domain::{OperationKind, RepoId, UiControl};
use gitpoulpi_daemon::join::{self, AddArgs, AddOutcome};
use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_ipc::ui::{
    DeferReason, UiIntent, UiOrigin, UiOutcome, UiQueryArgs, UiShowArgs, ViewerInfo,
};
use gitpoulpi_ipc::{Client, Endpoint, Request};
use gpui_kit::TestAppContext;
use tabs_common::*;

/// The agent's side: runs `work` on its own thread and runtime, so the window keeps ticking on the test's
/// executor while the request is out.
fn remote<T: Send + 'static, F: std::future::Future<Output = T>>(
    cx: &mut TestAppContext,
    what: &str,
    work: impl FnOnce() -> F + Send + 'static,
) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let _ = tx.send(rt.block_on(work()));
    });
    let mut out = None;
    wait_until(cx, what, |_| match rx.try_recv() {
        Ok(v) => {
            out = Some(v);
            true
        }
        Err(_) => false,
    });
    out.unwrap()
}

/// The session of a test's window: its own, because every test of this file runs in one process and the
/// fixture repositories are all named `repo` (the default session is named after the folder).
fn session_of(root: &Path) -> String {
    let parent = root.parent().and_then(Path::file_name).unwrap_or_default();
    let name = parent.to_string_lossy().trim_start_matches('.').to_string();
    gitpoulpi_config::sanitize_session_name(&format!("agent-{name}"))
}

/// The window on `root`, in the session `session_of` names.
fn open_session(cx: &mut TestAppContext, root: &Path) -> Win {
    let dir = tempfile::tempdir().unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        gitpoulpi_desktop::app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
            &gitpoulpi_desktop::app::Overrides::default(),
        )
        .unwrap()
    });
    let backend = Backend::start_in(session_of(root), root).unwrap();
    let (window, _ws) =
        cx.update(|cx| gitpoulpi_desktop::app::open_main_window(backend, cx).unwrap());
    let shell = cx.update(|cx| gitpoulpi_desktop::app::tabs::shell_of(cx).expect("the shell"));
    Win {
        window,
        shell,
        prefs: dir.path().to_path_buf(),
        _dir: dir,
    }
}

/// The daemon of `session` and its windows (only that one is asked: the other tests' daemons live in this
/// process too).
async fn session_viewers(session: &str) -> Option<join::SessionViewers> {
    let paths = gitpoulpi_config::ConfigPaths::discover()?;
    let (_, port) = gitpoulpi_config::list_session_port_files(&paths.sessions_dir())
        .into_iter()
        .find(|(name, _)| name == session)?;
    let endpoint = join::session_endpoint(session, port);
    let mut client = Client::connect(&endpoint).await.ok()?;
    let request = Request {
        id: 1,
        session: String::new(),
        repo: None,
        command: OperationKind::UiQuery,
        args: serde_json::to_value(UiQueryArgs::Viewers).ok()?,
    };
    let response = tokio::time::timeout(Duration::from_secs(3), client.call(&request))
        .await
        .ok()?
        .ok()?;
    Some(join::SessionViewers {
        session: session.to_string(),
        port,
        token: endpoint.token.clone(),
        viewers: serde_json::from_value(response.result.ok()?).ok()?,
    })
}

/// The windows the daemon of `session` lists.
fn viewers(cx: &mut TestAppContext, session: &str) -> Vec<ViewerInfo> {
    let session = session.to_string();
    remote(cx, "the daemon's windows", move || async move {
        session_viewers(&session)
            .await
            .map(|s| s.viewers)
            .unwrap_or_default()
    })
}

/// Waits until a window shows `repo` as a tab and the daemon knows it.
fn wait_registered(cx: &mut TestAppContext, repo: &Path) {
    wait_registered_in(cx, repo, repo)
}

/// [`wait_registered`] for `repo`, a tab of the window of `home`'s session.
fn wait_registered_in(cx: &mut TestAppContext, home: &Path, repo: &Path) {
    let id = RepoId::from_path(repo);
    let session = session_of(home);
    let mut tries = 0;
    loop {
        if viewers(cx, &session).iter().any(|v| v.tabs.contains(&id)) {
            return;
        }
        tries += 1;
        assert!(
            tries < 60,
            "the window never registered with the daemon: {:?} wanted {id:?} in {session}",
            viewers(cx, &session)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn origin(control: UiControl) -> UiOrigin {
    UiOrigin {
        client: "claude-code".into(),
        label: None,
        control,
    }
}

/// `gitpoulpi ui show`: the intent goes to the window through the daemon; the answer is the window's.
fn show(cx: &mut TestAppContext, root: &Path, intent: UiIntent, origin: UiOrigin) -> UiOutcome {
    let session = session_of(root);
    remote(cx, "the window's answer", move || async move {
        let found = session_viewers(&session).await.expect("the session");
        let candidate = join::candidates(vec![found])
            .into_iter()
            .next()
            .expect("a window");
        let endpoint = Endpoint::new(candidate.port, candidate.token.clone());
        let args = UiShowArgs {
            viewer: None,
            intent,
            origin,
            timeout_ms: Some(8000),
        };
        let mut client = Client::connect(&endpoint).await.unwrap();
        let request = Request {
            id: 1,
            session: candidate.session.clone(),
            repo: None,
            command: OperationKind::UiShow,
            args: serde_json::to_value(&args).unwrap(),
        };
        let response = client.call(&request).await.unwrap();
        serde_json::from_value(response.result.unwrap()).unwrap()
    })
}

fn chip(cx: &mut TestAppContext, w: &Win) -> Option<String> {
    w.shell.read_with(cx, |s, _| s.agent_chip_text())
}

#[gpui_kit::test]
fn the_window_registers_as_a_viewer_and_a_second_start_with_a_folder_joins_it(
    cx: &mut TestAppContext,
) {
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
    let a = repo_with(2);
    let w = open_session(cx, a.root());
    wait_registered(cx, a.root());
    let path = a.root().to_path_buf();
    // The setting decides before the daemon is asked: off, nothing is joined and nothing is sent.
    let off = remote(cx, "the launch decision", move || async move {
        gitpoulpi_desktop::launch::join_open_window(&path, None, false, true)
    });
    assert_eq!(off, None);
    assert_eq!(w.names(cx).len(), 1);
}

#[gpui_kit::test]
fn an_automatic_show_moves_the_view_and_back_returns_to_where_it_was(cx: &mut TestAppContext) {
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
fn what_this_window_cannot_show_is_refused_and_so_is_everything_when_the_user_turned_control_off(
    cx: &mut TestAppContext,
) {
    let a = repo_with(2);
    let w = open_session(cx, a.root());
    wait_registered(cx, a.root());
    let repo = RepoId::from_path(a.root());
    let out = show(
        cx,
        a.root(),
        UiIntent::ShowSearch {
            repo: repo.clone(),
            query: "x".into(),
        },
        origin(UiControl::Auto),
    );
    assert!(
        matches!(&out, UiOutcome::Refused { reason } if reason.contains("not supported")),
        "{out:?}"
    );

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
