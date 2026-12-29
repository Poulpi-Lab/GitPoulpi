//! Settings > Git backend and the repository tuning rows through the real window, as the terminal UI has
//! them (`pty_settings_git_backend`): the main backend and every family write `config.toml` (Inherit and
//! the resets remove the key, the older `general.default_backend` goes with a main pick), the families
//! only a git program does are dropdowns without libgit2, with their reason, git in WSL is not offered off Windows
//! and a pick of it is refused with the reason; the Git page's per-repository backend writes the
//! repository's own file; the file system monitor and untracked cache switches write git's repository
//! config through the daemon (on sets `true`, off removes the key).
//!
//! Falsified: with the page's `assemble` left out of `settings::model`, the test fails at "the reset
//! buttons"; with the `git_backend_page::owns` branch of `apply::write_all` removed, at "Inherit removes
//! the key"; with the `RepoField::GitBackend` arm of `repo_choice` removed, at "the repository's own
//! backend"; with the git toggle branch of `edit_repo` removed, at "core.untrackedCache on".

use std::path::Path;

use gitpoulpi_app::settings::git_backend::{GbButton, MAIN_KEY};
use gitpoulpi_app::settings::repo::RepoField;
use gitpoulpi_app::settings::{Action, Control, Page, Target};
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(std::time::Duration::from_millis(60));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
}

fn open(cx: &mut TestAppContext, window: AnyWindowHandle, page: Page) {
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(page), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, 5);
}

/// The rows of the current page: (label, key, target, control, coming, help).
type Line = (
    String,
    Option<String>,
    Target,
    Control,
    Option<String>,
    Option<String>,
);

fn lines(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<Line> {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).map(|it| {
                    (
                        it.row.label.clone(),
                        it.key.clone(),
                        it.row.target,
                        it.row.control.clone(),
                        it.row.coming.clone(),
                        it.row.help.clone(),
                    )
                }),
                _ => None,
            })
            .collect()
    })
}

fn options_of(lines: &[Line], key: &str) -> Vec<String> {
    lines
        .iter()
        .find(|l| l.1.as_deref() == Some(key))
        .and_then(|l| match &l.3 {
            Control::Choice { options, .. } => Some(options.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no choice row {key}"))
}

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

#[gpui_kit::test]
fn the_git_backend_page_and_the_tuning_rows_write_where_the_terminal_ui_writes(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    // The older key the main backend replaces: a main pick removes it.
    std::fs::write(
        paths.config_file(),
        "[general]\ndefault_backend = \"system\"\n",
    )
    .unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    open(cx, window, Page::GitBackend);
    assert!(on_view(cx, window, |v, _, _| v.pages()).contains(&Page::GitBackend));
    let page = lines(cx, window);

    // ---- The rows, as the shared page places them.
    let main = options_of(&page, MAIN_KEY);
    // Git in WSL is a choice on Windows only, last in every list.
    let with_wsl = |mut names: Vec<&'static str>| {
        if cfg!(windows) {
            names.push("wsl");
        }
        names
    };
    assert_eq!(main, with_wsl(vec!["libgit2", "system-git"]));
    assert_eq!(
        options_of(&page, "git_backend.operations.status"),
        with_wsl(vec!["inherit", "libgit2", "system-git"])
    );
    let buttons: Vec<Action> = page
        .iter()
        .filter_map(|l| match l.2 {
            Target::Action(a @ Action::GitBackend(_)) => Some(a),
            _ => None,
        })
        .collect();
    assert_eq!(
        buttons,
        [
            Action::GitBackend(GbButton::ResetMain),
            Action::GitBackend(GbButton::ResetAll)
        ],
        "the reset buttons"
    );
    // A family only a git program does is a dropdown too, without libgit2, its reason under it.
    let nkey = "git_backend.operations.network";
    assert_eq!(
        options_of(&page, nkey),
        with_wsl(vec!["inherit", "system-git"])
    );
    let network = page
        .iter()
        .find(|l| l.1.as_deref() == Some(nkey))
        .expect("the network family is listed");
    assert!(network.4.is_none(), "not greyed: {network:?}");
    assert!(network.5.is_some(), "with its reason");

    // ---- A main pick writes the new key and removes the older one.
    let to = main.iter().position(|o| o == "libgit2").unwrap();
    on_view(cx, window, |v, w, cx| {
        v.edit(MAIN_KEY, Edit::Index(to), w, cx)
    });
    assert!(on_view(cx, window, |v, _, _| v.message().is_none()));
    let text = read(&paths.config_file());
    assert!(text.contains("main = \"libgit2\""), "{text}");
    assert!(!text.contains("default_backend"), "{text}");

    // ---- A git-program family writes its own choice and Inherit removes it.
    on_view(cx, window, |v, w, cx| v.edit(nkey, Edit::Index(1), w, cx));
    assert_eq!(
        config(&paths).git_backend.operations.network,
        gitpoulpi_config::OperationBackend::SystemGit
    );
    on_view(cx, window, |v, w, cx| v.edit(nkey, Edit::Index(0), w, cx));
    assert!(!read(&paths.config_file()).contains("network"));

    // ---- A family: a kind is written, Inherit removes the key.
    let key = "git_backend.operations.status";
    on_view(cx, window, |v, w, cx| v.edit(key, Edit::Index(2), w, cx));
    assert_eq!(
        config(&paths).git_backend.operations.status,
        gitpoulpi_config::OperationBackend::SystemGit
    );
    on_view(cx, window, |v, w, cx| v.edit(key, Edit::Index(0), w, cx));
    assert!(
        !read(&paths.config_file()).contains("status"),
        "Inherit removes the key: {}",
        read(&paths.config_file())
    );

    // ---- Reset all operations clears every family, Reset to default the main backend.
    on_view(cx, window, |v, w, cx| v.edit(key, Edit::Index(1), w, cx));
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::GitBackend(GbButton::ResetAll), w, cx)
    });
    assert_eq!(
        config(&paths).git_backend.operations,
        Default::default(),
        "{}",
        read(&paths.config_file())
    );
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::GitBackend(GbButton::ResetMain), w, cx)
    });
    assert!(config(&paths).git_backend.main.is_none());
    let said = on_view(cx, window, |v, _, _| v.message().map(|m| m.text.clone()));
    assert_eq!(said.as_deref(), Some("git_backend.main = libgit2"));

    // ---- Git in WSL off Windows: refused with the reason, nothing written.
    if !cfg!(windows) {
        let before = read(&paths.config_file());
        let refused = cx.update(|cx| settings::git_backend_page::write(MAIN_KEY, "wsl", cx));
        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(read(&paths.config_file()), before);
    }

    // ---- The Git page: this repository's own backend, and the tuning switches.
    open(cx, window, Page::GitAndEncoding);
    let page = lines(cx, window);
    let repo_key = page
        .iter()
        .find(|l| matches!(l.2, Target::Repo(RepoField::GitBackend)))
        .and_then(|l| l.1.clone())
        .expect("the repository's backend row");
    on_view(cx, window, |v, w, cx| {
        v.edit(&repo_key, Edit::Index(2), w, cx)
    });
    let state_path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let state = gitpoulpi_session::RepoState::load(&state_path).unwrap();
    assert_eq!(
        state.preferences.git_backend.main,
        Some(gitpoulpi_config::BackendKind::SystemGit),
        "the repository's own backend: {}",
        read(&state_path)
    );
    assert!(!read(&paths.config_file()).contains("system-git"));
    // The tuning facts came with the daemon's answers.
    assert!(on_view(cx, window, |v, _, _| v
        .repo()
        .is_some_and(|r| r.tuning.is_some())));
    let untracked = page
        .iter()
        .find(|l| matches!(l.2, Target::Repo(RepoField::UntrackedCache)))
        .and_then(|l| l.1.clone())
        .expect("the untracked cache row");
    on_view(cx, window, |v, w, cx| {
        v.edit(&untracked, Edit::Toggle(true), w, cx)
    });
    let local = |repo: &gitpoulpi_testkit::FixtureRepo| {
        std::process::Command::new("git")
            .args(["config", "--local", "--get", "core.untrackedCache"])
            .current_dir(repo.root())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while local(&repo) != "true" {
        assert!(
            std::time::Instant::now() < deadline,
            "core.untrackedCache on"
        );
        settle(cx, 1);
    }
    on_view(cx, window, |v, w, cx| {
        v.edit(&untracked, Edit::Toggle(false), w, cx)
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !local(&repo).is_empty() {
        assert!(
            std::time::Instant::now() < deadline,
            "off removes core.untrackedCache"
        );
        settle(cx, 1);
    }
    assert!(page
        .iter()
        .any(|l| matches!(l.2, Target::Repo(RepoField::FsMonitor))
            || l.0 == gitpoulpi_i18n::msg::settings_git::FSMONITOR.get()));
}
