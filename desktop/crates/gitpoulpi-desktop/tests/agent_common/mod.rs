//! Helpers of the agent view window tests (`agent_view_window`, `agent_look_window`): the agent as a second
//! client of the window's embedded daemon, and a window on a session of its own.
#![allow(dead_code)]

use std::path::Path;
use std::time::Duration;

use gitpoulpi_core::domain::{OperationKind, RepoId, UiControl};
use gitpoulpi_daemon::join;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_ipc::ui::{UiIntent, UiOrigin, UiOutcome, UiQueryArgs, UiShowArgs, ViewerInfo};
use gitpoulpi_ipc::{Client, Endpoint, Request};
use gpui_kit::TestAppContext;

use crate::tabs_common::*;

/// The agent's side: runs `work` on its own thread and runtime, so the window keeps ticking on the test's
/// executor while the request is out.
pub fn remote<T: Send + 'static, F: std::future::Future<Output = T>>(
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
    wait_until(cx, what, |cx| {
        // The test clock is fake: the window's timers (a look waiting on the daemon) only fire when it moves.
        cx.executor().advance_clock(Duration::from_millis(60));
        match rx.try_recv() {
            Ok(v) => {
                out = Some(v);
                true
            }
            Err(_) => false,
        }
    });
    out.unwrap()
}

/// The session of a test's window: its own, because every test of this file runs in one process and the
/// fixture repositories are all named `repo` (the default session is named after the folder).
pub fn session_of(root: &Path) -> String {
    let parent = root.parent().and_then(Path::file_name).unwrap_or_default();
    let name = parent.to_string_lossy().trim_start_matches('.').to_string();
    gitpoulpi_config::sanitize_session_name(&format!("agent-{name}"))
}

/// The window on `root`, in the session `session_of` names.
pub fn open_session(cx: &mut TestAppContext, root: &Path) -> Win {
    open_session_with_config(cx, root, None)
}

/// [`open_session`] on a config folder that already holds `config` as its `config.toml`.
pub fn open_session_with_config(cx: &mut TestAppContext, root: &Path, config: Option<&str>) -> Win {
    let dir = tempfile::tempdir().unwrap();
    if let Some(config) = config {
        std::fs::write(dir.path().join("config.toml"), config).unwrap();
    }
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
        _repos: Vec::new(),
    }
}

/// The daemon of `session` and its windows (only that one is asked: the other tests' daemons live in this
/// process too).
pub async fn session_viewers(session: &str) -> Option<join::SessionViewers> {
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
pub fn viewers(cx: &mut TestAppContext, session: &str) -> Vec<ViewerInfo> {
    let session = session.to_string();
    remote(cx, "the daemon's windows", move || async move {
        session_viewers(&session)
            .await
            .map(|s| s.viewers)
            .unwrap_or_default()
    })
}

/// Waits until a window shows `repo` as a tab and the daemon knows it.
pub fn wait_registered(cx: &mut TestAppContext, repo: &Path) {
    wait_registered_in(cx, repo, repo)
}

/// [`wait_registered`] for `repo`, a tab of the window of `home`'s session.
pub fn wait_registered_in(cx: &mut TestAppContext, home: &Path, repo: &Path) {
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

pub fn origin(control: UiControl) -> UiOrigin {
    UiOrigin {
        client: "claude-code".into(),
        label: None,
        control,
    }
}

/// `gitpoulpi ui show`: the intent goes to the window through the daemon; the answer is the window's.
pub fn show(cx: &mut TestAppContext, root: &Path, intent: UiIntent, origin: UiOrigin) -> UiOutcome {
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

/// `gitpoulpi ui state`: what the window says about itself.
pub fn ui_state(cx: &mut TestAppContext, root: &Path) -> gitpoulpi_ipc::ui::UiState {
    let session = session_of(root);
    remote(cx, "the window's state", move || async move {
        let found = session_viewers(&session).await.expect("the session");
        let candidate = join::candidates(vec![found])
            .into_iter()
            .next()
            .expect("a window");
        let endpoint = Endpoint::new(candidate.port, candidate.token.clone());
        let args = UiQueryArgs::State {
            viewer: None,
            include_text: false,
        };
        let mut client = Client::connect(&endpoint).await.unwrap();
        let request = Request {
            id: 1,
            session: candidate.session.clone(),
            repo: None,
            command: OperationKind::UiQuery,
            args: serde_json::to_value(&args).unwrap(),
        };
        let response = client.call(&request).await.unwrap();
        serde_json::from_value(response.result.unwrap()).unwrap()
    })
}
