//! Helpers shared by the tab and Home window tests (`tabs_window`, `home_window`): small fixture
//! repositories, a window on a temporary config folder, and the shell's reads and commands.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::shell_of;
use gitpoulpi_desktop::app::{self, Launch, Overrides, Shell, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Context, Entity, TestAppContext, Window};

#[path = "../refs_ops_common/mod.rs"]
mod common;
#[allow(unused_imports)]
pub use common::{
    answer, dialog_open, form, form_error, press, run, submit, type_into, wait_until,
};

/// A repository with `n` commits.
pub fn repo_with(n: usize) -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for i in 1..n {
        b = b
            .commit_file(
                &format!("f{i}.txt"),
                &format!("{i}\n"),
                &format!("commit {i}"),
            )
            .unwrap();
    }
    b.build()
}

/// A bare repository holding one commit, to clone from.
pub fn bare_remote() -> (tempfile::TempDir, PathBuf) {
    let work = repo_with(2);
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("remote.git");
    work.git(&[
        "clone",
        "--bare",
        "-q",
        work.root().to_str().unwrap(),
        bare.to_str().unwrap(),
    ]);
    (dir, bare)
}

/// The window, its shell and the temporary config folder it keeps its settings and session in.
pub struct Win {
    pub window: AnyWindowHandle,
    pub shell: Entity<Shell>,
    pub prefs: PathBuf,
    pub _dir: tempfile::TempDir,
    /// Fixture repositories the window works on, removed with it ([`Win::keeping`]).
    pub _repos: Vec<gitpoulpi_testkit::FixtureRepo>,
}

fn init_app(cx: &mut TestAppContext, prefs: &Path) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(prefs)),
            &Overrides::default(),
        )
        .unwrap()
    });
}

/// The window on `repo`, as `open_main_window` builds it (one repository tab).
pub fn open_on(cx: &mut TestAppContext, repo: &Path) -> Win {
    let dir = tempfile::tempdir().unwrap();
    open_on_in(cx, repo, dir)
}

pub fn open_on_in(cx: &mut TestAppContext, repo: &Path, dir: tempfile::TempDir) -> Win {
    init_app(cx, dir.path());
    let backend = Backend::start(repo).unwrap();
    let (window, _ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    let shell = cx.update(|cx| shell_of(cx).expect("the shell"));
    Win {
        window,
        shell,
        prefs: dir.path().to_path_buf(),
        _dir: dir,
        _repos: Vec::new(),
    }
}

/// The window opened the way a start opens it, on a config folder that may already hold settings.
pub fn launch_in(cx: &mut TestAppContext, launch: Launch, dir: tempfile::TempDir) -> Win {
    init_app(cx, dir.path());
    let (window, shell) = cx.update(|cx| app::open_launch_window(&launch, cx).unwrap());
    Win {
        window,
        shell,
        prefs: dir.path().to_path_buf(),
        _dir: dir,
        _repos: Vec::new(),
    }
}

/// A second window on the same config folder (a later start of the application).
pub fn relaunch(
    cx: &mut TestAppContext,
    prefs: &Path,
    launch: Launch,
) -> (AnyWindowHandle, Entity<Shell>) {
    let _ = prefs;
    cx.update(|cx| app::open_launch_window(&launch, cx).unwrap())
}

impl Win {
    /// This window, keeping `repo` alive as long as it is.
    pub fn keeping(mut self, repo: gitpoulpi_testkit::FixtureRepo) -> Win {
        self._repos.push(repo);
        self
    }

    /// Runs `f` on the shell with the window.
    pub fn with<R>(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) -> R,
    ) -> R {
        let shell = self.shell.clone();
        let mut out = None;
        cx.update_window(self.window, |_, w, cx| {
            out = Some(shell.update(cx, |s, cx| f(s, w, cx)));
        })
        .unwrap();
        cx.run_until_parked();
        out.unwrap()
    }

    pub fn open_path(&self, cx: &mut TestAppContext, path: &Path) {
        let path = path.to_path_buf();
        self.with(cx, move |s, w, cx| s.open_path(&path, w, cx));
    }

    pub fn activate(&self, cx: &mut TestAppContext, which: Which) {
        self.with(cx, move |s, w, cx| s.activate(which, w, cx));
    }

    pub fn names(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.shell.read_with(cx, |s, _| s.tab_names())
    }

    pub fn paths(&self, cx: &mut TestAppContext) -> Vec<PathBuf> {
        self.shell.read_with(cx, |s, _| s.tab_paths())
    }

    pub fn active(&self, cx: &mut TestAppContext) -> Which {
        self.shell.read_with(cx, |s, _| s.active_tab())
    }

    pub fn ws(&self, cx: &mut TestAppContext, i: usize) -> Entity<Workspace> {
        self.shell
            .read_with(cx, |s, _| s.workspace_at(i))
            .expect("the tab's workspace was built")
    }

    pub fn run(&self, cx: &mut TestAppContext, id: &'static str) {
        run(cx, self.window, id);
    }
}

/// What the status line says.
pub fn notice(cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        gitpoulpi_desktop::commands::status::notice(cx)
            .map(|n| n.text)
            .unwrap_or_default()
    })
}

/// Draws a few frames of the window.
pub fn frames(cx: &mut TestAppContext, w: &Win) {
    common::frames(cx, w.window, 3);
}

pub fn commits(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).loaded_commits())
}

pub fn wait_commits(cx: &mut TestAppContext, ws: &Entity<Workspace>, n: usize) {
    wait_until(cx, "the Log's commits", |cx| commits(cx, ws) == n);
}

/// A commit made with plain git, outside the application.
pub fn plain_commit(repo: &Path, message: &str) {
    let file = repo.join(format!("{}.txt", message.replace(' ', "_")));
    std::fs::write(&file, message).unwrap();
    for args in [
        vec!["add", "-A"],
        vec![
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-q",
            "-m",
            message,
        ],
    ] {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(&args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
    }
}
