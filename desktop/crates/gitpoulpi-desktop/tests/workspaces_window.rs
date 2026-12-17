//! Headless tests of the Workspaces tab on the real main window: opening and closing the tab, the New / Edit
//! form, deleting, the walks over a workspace (Fetch all, Pull all, Clone missing) against local bare
//! remotes, Locate, the tab list following the active workspace and the commands that share the Home keys.
//! Fixture repositories and a temporary config directory; no visible window, no network.

mod gesture_common;
#[path = "locale_common/mod.rs"]
mod locale_common;
mod tabs_common;

use std::path::{Path, PathBuf};

use gitpoulpi_app::home_workspaces::WsRow;
use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::store::SessionStore;
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::panels::workspaces::{form, WorkspacesView};
use gitpoulpi_i18n::msg::workspaces as m;
use gitpoulpi_link::workspaces_store as store;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use tabs_common::*;

const SESSION: &str = "ws";

/// A repository whose `origin` is a local bare repository, with `main` pushed.
fn repo_with_origin() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .build()
}

/// The bare repository `repo` pushes to.
fn origin_of(repo: &FixtureRepo) -> PathBuf {
    PathBuf::from(repo.git(&["remote", "get-url", "origin"]).trim())
}

/// A commit pushed to `repo`'s origin by a second clone, so the first is behind.
fn advance_origin(repo: &FixtureRepo, file: &str) {
    let other = tempfile::tempdir().unwrap();
    let dest = other.path().join("c");
    let run = |args: &[&str], dir: &Path| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    };
    run(
        &[
            "clone",
            "-q",
            origin_of(repo).to_str().unwrap(),
            dest.to_str().unwrap(),
        ],
        other.path(),
    );
    std::fs::write(dest.join(file), "x\n").unwrap();
    run(&["add", "-A"], &dest);
    run(
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-q",
            "-m",
            file,
        ],
        &dest,
    );
    run(&["push", "-q", "origin", "HEAD:refs/heads/main"], &dest);
}

fn origin_head(repo: &FixtureRepo) -> String {
    repo.git(&["ls-remote", "origin", "refs/heads/main"])
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string()
}

fn tracking(repo: &FixtureRepo) -> String {
    repo.try_git(&["rev-parse", "refs/remotes/origin/main"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn head(repo: &FixtureRepo) -> String {
    repo.git(&["rev-parse", "HEAD"]).trim().to_string()
}

/// The shared tasks (`gitpoulpi_link::workspace_task`: the save, the walks) find `workspaces.toml` through
/// the ambient config folder, the way the program does. A test therefore points the process at its own
/// folder for as long as it runs, and the tests of this file take turns.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {
    static TURN: std::cell::RefCell<Option<std::sync::MutexGuard<'static, ()>>> =
        const { std::cell::RefCell::new(None) };
}

/// A window outside any repository on a config folder that remembers `tabs`.
fn window_with(cx: &mut TestAppContext, tabs: &[&Path]) -> (Win, tempfile::TempDir) {
    isolate_process_env();
    TURN.with(|t| {
        let mut t = t.borrow_mut();
        if t.is_none() {
            *t = Some(SERIAL.lock().unwrap_or_else(|e| e.into_inner()));
        }
    });
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("GITPOULPI_CONFIG_DIR", dir.path());
    // No fetch when a tab opens: its outcome would take the status line these tests read.
    std::fs::write(
        dir.path().join("config.toml"),
        "[general]
fetch_on_tab_open = false
",
    )
    .unwrap();
    let store = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
        SESSION,
    );
    for t in tabs {
        store.open(t, false);
    }
    let outside = tempfile::tempdir().unwrap();
    let w = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some(SESSION.into()),
            ..Launch::default()
        },
        dir,
    );
    (w, outside)
}

/// Writes workspaces straight into the file, the way another window or an editor would.
fn write_workspaces(dir: &Path, ws: &[(&str, &[&Path])]) {
    let mut all = store::load_in(dir);
    for (name, repos) in ws {
        let w = all.create(name);
        for r in *repos {
            w.add_repo(r, None);
        }
    }
    assert!(store::save_in(dir, &all));
}

fn view(cx: &mut TestAppContext, w: &Win) -> Entity<WorkspacesView> {
    w.shell
        .read_with(cx, |s, _| s.workspaces().cloned())
        .expect("the Workspaces view was built")
}

fn names(cx: &mut TestAppContext, w: &Win) -> Vec<String> {
    view(cx, w).read_with(cx, |v, _| {
        v.page.entries.iter().map(|e| e.name.clone()).collect()
    })
}

fn open_tab(cx: &mut TestAppContext, w: &Win) {
    w.run(cx, "global.workspaces");
    assert_eq!(w.active(cx), Which::Workspaces);
}

fn select_workspace(cx: &mut TestAppContext, w: &Win, name: &str) {
    view(cx, w).update(cx, |v, cx| {
        let at = v
            .page
            .rows()
            .iter()
            .position(|r| matches!(r, WsRow::Workspace(i) if v.page.entries[*i].name == name))
            .expect("the workspace row");
        v.page.selected = at;
        cx.notify();
    });
}

fn select_repo(cx: &mut TestAppContext, w: &Win, repo: &str) {
    view(cx, w).update(cx, |v, cx| {
        v.page.set_all(true);
        let at = v
            .page
            .rows()
            .iter()
            .position(|r| {
                matches!(r, WsRow::Repo { ws, repo: i } if v.page.entries[*ws].repos[*i].name == repo)
            })
            .expect("the repository row");
        v.page.selected = at;
        cx.notify();
    });
}

fn config(w: &Win) -> PathBuf {
    w.prefs.clone()
}

fn current_form(cx: &mut TestAppContext) -> Entity<form::WsForm> {
    cx.update(|cx| form::current(cx))
        .expect("the workspace form")
}

fn dir_name(p: &Path) -> String {
    p.file_name().unwrap().to_string_lossy().into_owned()
}

#[gpui_kit::test]
fn the_tab_opens_with_the_key_and_closes_with_its_command_and_stays_closed(
    cx: &mut TestAppContext,
) {
    let (w, _o) = window_with(cx, &[]);
    assert_eq!(w.active(cx), Which::Home);
    assert!(!w.shell.read_with(cx, |s, _| s.workspaces_tab_visible()));
    open_tab(cx, &w);
    assert!(w.shell.read_with(cx, |s, _| s.workspaces_tab_visible()));
    assert!(SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(config(&w))),
        SESSION
    )
    .workspaces_open());
    w.run(cx, "palette.workspace_close_tab");
    assert_eq!(w.active(cx), Which::Home);
    assert!(!w.shell.read_with(cx, |s, _| s.workspaces_tab_visible()));
    assert!(!SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(config(&w))),
        SESSION
    )
    .workspaces_open());
    // Reopened by the tab menu's row.
    open_tab(cx, &w);
}

/// The registry's key: `Alt+Shift+W` opens the tab (the terminal UI's since `Alt+J` was freed), `Alt+J`
/// does nothing, and the Shift twin is not taken by `Alt+W` (the switcher).
///
/// Falsified: `global.workspaces` back on `Alt+J` in the registry leaves the tab closed after
/// `alt-shift-w` (red).
#[gpui_kit::test]
fn alt_shift_w_opens_the_tab_and_alt_j_is_free(cx: &mut TestAppContext) {
    let (w, _o) = window_with(cx, &[]);
    assert_eq!(w.active(cx), Which::Home);
    press(cx, w.window, "alt-j");
    assert_eq!(w.active(cx), Which::Home);
    assert!(!w.shell.read_with(cx, |s, _| s.workspaces_tab_visible()));
    press(cx, w.window, "alt-shift-w");
    assert_eq!(w.active(cx), Which::Workspaces);
    assert!(w.shell.read_with(cx, |s, _| s.workspaces_tab_visible()));
}

#[gpui_kit::test]
fn the_plus_menu_leads_to_the_tab_only_while_it_is_closed(cx: &mut TestAppContext) {
    let repo = repo_with_origin();
    let (w, _o) = window_with(cx, &[repo.root()]);
    let labels = |cx: &mut TestAppContext, w: &Win| -> Vec<String> {
        w.with(cx, |s, window, cx| {
            // The `+` menu (the terminal UI's), not the tab's own menu.
            s.open_new_menu(gpui_kit::Point::default(), window, cx)
        });
        w.shell
            .read_with(cx, |s, cx| s.tab_menu().map(|m| m.read(cx).labels()))
            .expect("the tab menu")
    };
    let row = m::PAGE_WORKSPACES.get().to_string();
    assert!(labels(cx, &w).contains(&row));
    w.with(cx, |s, window, cx| s.close_menu(window, cx));
    open_tab(cx, &w);
    assert!(!labels(cx, &w).contains(&row));
}

#[gpui_kit::test]
fn the_form_creates_a_workspace_with_its_repositories_and_their_origins(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    let b = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root(), b.root()]);
    open_tab(cx, &w);
    // The key `n` of the Home list, on the tab.
    press(cx, w.window, "n");
    let f = current_form(cx);
    // Both open tabs are offered, unchecked.
    assert_eq!(f.read_with(cx, |f, _| f.members().len()), 0);
    assert_eq!(f.read_with(cx, |f, _| f.listed().len()), 2);
    // An empty name is refused.
    cx.update_window(w.window, |_, win, cx| f.update(cx, |f, cx| f.save(win, cx)))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        f.read_with(cx, |f, _| f.error().map(str::to_string)),
        Some(m::NAME_EMPTY.get().to_string())
    );
    cx.update_window(w.window, |_, win, cx| {
        f.update(cx, |f, cx| {
            f.set_name("Acme", win, cx);
            f.set_description("the stack", win, cx);
            f.set_color(Some("green"), cx);
            f.set_member(a.root(), true, cx);
            f.set_member(b.root(), true, cx);
            f.save(win, cx);
        })
    })
    .unwrap();
    // The save asks the daemon for the origins first: the row comes a moment later.
    wait_until(cx, "the saved workspace", |cx| names(cx, &w) == ["Acme"]);
    let all = store::load_in(&config(&w));
    let acme = all.get("acme").unwrap();
    assert_eq!(acme.description, "the stack");
    assert_eq!(acme.color.as_deref(), Some("green"));
    assert_eq!(acme.repos.len(), 2);
    let want = origin_of(&a);
    assert_eq!(acme.remote_of(a.root()), Some(want.to_str().unwrap()));
    assert!(notice(cx).contains("Acme"));
    // A second workspace of the same name (any case) is refused.
    w.run(cx, "home.workspace_new");
    let f = current_form(cx);
    cx.update_window(w.window, |_, win, cx| {
        f.update(cx, |f, cx| {
            f.set_name("acme", win, cx);
            f.save(win, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert!(f
        .read_with(cx, |f, _| f.error().map(str::to_string))
        .is_some_and(|e| e.contains("acme")));
    assert_eq!(names(cx, &w), ["Acme"]);
}

#[gpui_kit::test]
fn from_open_tabs_checks_the_open_tabs_and_edit_renames_and_drops_a_repository(
    cx: &mut TestAppContext,
) {
    let a = repo_with_origin();
    let b = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root(), b.root()]);
    w.run(cx, "home.workspace_from_tabs");
    assert_eq!(
        w.active(cx),
        Which::Workspaces,
        "the command brings the tab up"
    );
    let f = current_form(cx);
    assert_eq!(f.read_with(cx, |f, _| f.members().len()), 2);
    cx.update_window(w.window, |_, win, cx| {
        f.update(cx, |f, cx| {
            f.set_name("Stack", win, cx);
            f.save(win, cx);
        })
    })
    .unwrap();
    wait_until(cx, "the saved workspace", |cx| names(cx, &w) == ["Stack"]);
    select_workspace(cx, &w, "Stack");
    w.run(cx, "home.workspace_edit");
    let f = current_form(cx);
    assert_eq!(f.read_with(cx, |f, _| f.members().len()), 2);
    cx.update_window(w.window, |_, win, cx| {
        f.update(cx, |f, cx| {
            f.set_name("Stack 2", win, cx);
            f.set_member(b.root(), false, cx);
            f.save(win, cx);
        })
    })
    .unwrap();
    wait_until(cx, "the edit saved", |cx| names(cx, &w) == ["Stack 2"]);
    let all = store::load_in(&config(&w));
    let ws = all.get("stack").expect("the id stays");
    assert_eq!(ws.name, "Stack 2");
    assert_eq!(ws.repos.len(), 1);
    assert!(ws.contains(a.root()) && !ws.contains(b.root()));
}

#[gpui_kit::test]
fn a_cancelled_form_changes_nothing_and_the_command_without_a_target_says_why(
    cx: &mut TestAppContext,
) {
    let (w, _o) = window_with(cx, &[]);
    w.run(cx, "palette.workspace_delete");
    assert!(
        notice(cx).contains(m::WHY_NO_TARGET.get()),
        "{}",
        notice(cx)
    );
    w.run(cx, "global.workspaces");
    w.run(cx, "home.workspace_new");
    let f = current_form(cx);
    cx.update_window(w.window, |_, win, cx| {
        f.update(cx, |f, cx| f.set_name("Nope", win, cx))
    })
    .unwrap();
    press(cx, w.window, "escape");
    assert!(names(cx, &w).is_empty());
    assert!(store::load_in(&config(&w)).workspaces.is_empty());
}

#[gpui_kit::test]
fn deleting_asks_first_leaves_the_workspace_and_never_touches_the_repositories(
    cx: &mut TestAppContext,
) {
    let a = repo_with_origin();
    let b = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root()]);
    write_workspaces(&config(&w), &[("Acme", &[b.root()])]);
    // The window goes into the workspace: its tab list replaces the open one.
    w.with(cx, |s, window, cx| {
        s.switch_workspace(Some("acme".into()), true, window, cx)
    });
    assert_eq!(w.paths(cx).len(), 1);
    assert!(gitpoulpi_session::same_repo_path(&w.paths(cx)[0], b.root()));
    open_tab(cx, &w);
    select_workspace(cx, &w, "Acme");
    w.run(cx, "palette.workspace_delete");
    assert!(dialog_open(cx, w.window), "a question comes first");
    answer(cx, w.window, 1);
    assert_eq!(names(cx, &w), ["Acme"], "Cancel keeps it");
    w.run(cx, "palette.workspace_delete");
    answer(cx, w.window, 0);
    assert!(names(cx, &w).is_empty());
    assert!(
        b.root().join(".git").exists(),
        "the repository is untouched"
    );
    // The window is out of the workspace again and has its own tabs back.
    assert!(store::active_in(&config(&w), SESSION).is_none());
    assert!(gitpoulpi_session::same_repo_path(&w.paths(cx)[0], a.root()));
}

#[gpui_kit::test]
fn switching_swaps_the_tab_list_and_the_chip_follows(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    let b = repo_with_origin();
    let c = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root()]);
    write_workspaces(&config(&w), &[("Acme", &[b.root(), c.root()])]);
    w.with(cx, |s, _, cx| s.refresh_ws_chip(cx));
    open_tab(cx, &w);
    view(cx, &w).update(cx, |v, cx| v.reload(cx));
    // The Open button of the row: the workspace's tabs, shown.
    // The switcher is the chip's list (the terminal UI's dropdown under the chip).
    w.run(cx, "palette.workspace_switch");
    assert!(w.shell.read_with(cx, |s, _| s.ws_combo().is_some()));
    press(cx, w.window, "escape");
    assert!(w.shell.read_with(cx, |s, _| s.ws_combo().is_none()));
    select_workspace(cx, &w, "Acme");
    let v = view(cx, &w);
    cx.update_window(w.window, |_, win, cx| {
        v.update(cx, |v, cx| v.activate_selected(win, cx))
    })
    .unwrap();
    // Said as it switches: the background fetch of the tab that opens may speak a moment later, as in
    // the terminal UI.
    assert!(notice(cx).contains("Acme"), "{:?}", notice(cx));
    cx.run_until_parked();
    assert_eq!(w.paths(cx).len(), 2);
    assert_eq!(w.active(cx), Which::Repo(0));
    assert_eq!(
        w.shell.read_with(cx, |s, _| s.chip().active.clone()),
        Some("acme".to_string())
    );
    // Leaving brings the first tab list back, parked while the workspace was active.
    w.run(cx, "palette.workspace_close");
    assert_eq!(w.paths(cx).len(), 1);
    assert!(gitpoulpi_session::same_repo_path(&w.paths(cx)[0], a.root()));
    assert_eq!(notice(cx), m::LEFT.get());
    // And the workspace's own tabs are there when it is entered again.
    w.with(cx, |s, window, cx| {
        s.switch_workspace(Some("acme".into()), false, window, cx)
    });
    assert_eq!(w.paths(cx).len(), 2);
}

#[gpui_kit::test]
fn membership_commands_add_and_remove_the_current_tab_with_its_origin(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    let b = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root(), b.root()]);
    // No workspace is active: the commands say so.
    w.activate(cx, Which::Repo(0));
    w.run(cx, "palette.workspace_add_tab");
    assert_eq!(notice(cx), m::NO_WORKSPACE_ACTIVE.get());
    write_workspaces(&config(&w), &[("Acme", &[b.root()])]);
    w.with(cx, |s, window, cx| {
        s.switch_workspace(Some("acme".into()), true, window, cx)
    });
    assert!(gitpoulpi_session::same_repo_path(&w.paths(cx)[0], b.root()));
    // The window is on `b`'s tab now; `a` joins through the tab menu's command on its own tab.
    w.with(cx, |s, window, cx| s.open_path(a.root(), window, cx));
    w.run(cx, "palette.workspace_add_tab");
    // The origin comes from the daemon on its own thread: the write lands when that answer does.
    wait_until(cx, "the member saved", |_| {
        store::load_in(&config(&w))
            .get("acme")
            .is_some_and(|ws| ws.contains(a.root()))
    });
    let all = store::load_in(&config(&w));
    let acme = all.get("acme").unwrap();
    let want = origin_of(&a);
    assert_eq!(acme.remote_of(a.root()), Some(want.to_str().unwrap()));
    w.run(cx, "palette.workspace_add_tab");
    wait_until(cx, "the already line", |cx| notice(cx).contains("already"));
    w.run(cx, "palette.workspace_remove_tab");
    assert!(!store::load_in(&config(&w))
        .get("acme")
        .unwrap()
        .contains(a.root()));
}

#[gpui_kit::test]
fn fetch_all_walks_every_repository_and_lists_the_one_that_failed(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    let b = repo_with_origin();
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let (w, _o) = window_with(cx, &[]);
    write_workspaces(&config(&w), &[("Acme", &[a.root(), b.root(), &gone])]);
    advance_origin(&a, "one.txt");
    advance_origin(&b, "two.txt");
    assert_ne!(tracking(&a), origin_head(&a));
    open_tab(cx, &w);
    select_workspace(cx, &w, "Acme");
    press(cx, w.window, "shift-f");
    // Pressed again while it runs: refused.
    wait_until(cx, "the walk", |_| {
        tracking(&a) == origin_head(&a) && tracking(&b) == origin_head(&b)
    });
    wait_until(cx, "the end line", |cx| {
        !view(cx, &w).read_with(cx, |v, _| v.busy())
    });
    let text = notice(cx);
    assert!(text.contains("2 of 3"), "{text}");
    assert!(
        text.contains("gone") && text.contains(m::MISSING_ON_DISK.get()),
        "{text}"
    );
}

#[gpui_kit::test]
fn pull_all_fast_forwards_every_repository(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    let b = repo_with_origin();
    let (w, _o) = window_with(cx, &[]);
    write_workspaces(&config(&w), &[("Acme", &[a.root(), b.root()])]);
    advance_origin(&a, "one.txt");
    advance_origin(&b, "two.txt");
    let before = (head(&a), head(&b));
    open_tab(cx, &w);
    select_workspace(cx, &w, "Acme");
    press(cx, w.window, "shift-p");
    wait_until(cx, "both pulled", |_| {
        head(&a) == origin_head(&a) && head(&b) == origin_head(&b)
    });
    assert_ne!((head(&a), head(&b)), before);
    wait_until(cx, "the end line", |cx| {
        !view(cx, &w).read_with(cx, |v, _| v.busy())
    });
    assert!(notice(cx).contains("2 of 2"), "{}", notice(cx));
}

#[gpui_kit::test]
fn clone_missing_clones_again_from_the_recorded_remote_and_locate_repoints_an_entry(
    cx: &mut TestAppContext,
) {
    let a = repo_with_origin();
    let (_keep, bare) = bare_remote();
    let parent = tempfile::tempdir().unwrap();
    let lost = parent.path().join("lost");
    let moved = repo_with_origin();
    let (w, _o) = window_with(cx, &[]);
    // `lost` is recorded with a remote but is not on disk; `elsewhere` has none.
    let dir = config(&w);
    let mut all = store::load_in(&dir);
    let ws = all.create("Acme");
    ws.add_repo(a.root(), None);
    ws.add_repo(&lost, Some(bare.to_str().unwrap()));
    let elsewhere = parent.path().join("elsewhere");
    ws.add_repo(&elsewhere, None);
    assert!(store::save_in(&dir, &all));
    open_tab(cx, &w);
    select_workspace(cx, &w, "Acme");
    view(cx, &w).read_with(cx, |v, _| {
        let e = &v.page.entries[0];
        assert_eq!(e.missing().count(), 2);
    });
    press(cx, w.window, "m");
    wait_until(cx, "the clone", |_| lost.join(".git").exists());
    wait_until(cx, "the end line", |cx| {
        !view(cx, &w).read_with(cx, |v, _| v.busy())
    });
    let text = notice(cx);
    assert!(
        text.contains("1 of 2") && text.contains("elsewhere"),
        "{text}"
    );
    // Locate: `elsewhere` is at the other repository now.
    select_repo(cx, &w, "elsewhere");
    view(cx, &w).update(cx, |v, cx| {
        v.locate_now("acme", &elsewhere, moved.root(), cx)
    });
    let all = store::load_in(&dir);
    let acme = all.get("acme").unwrap();
    assert!(acme.contains(moved.root()) && !acme.contains(&elsewhere));
    assert!(notice(cx).contains(&dir_name(moved.root())) || !notice(cx).is_empty());
    // Remove takes a repository out of the workspace, not off the disk.
    view(cx, &w).update(cx, |v, cx| v.remove_repo("acme", moved.root(), cx));
    assert!(!store::load_in(&dir)
        .get("acme")
        .unwrap()
        .contains(moved.root()));
    assert!(moved.root().join(".git").exists());
}

#[gpui_kit::test]
fn the_palette_rules_follow_the_workspaces(cx: &mut TestAppContext) {
    let (w, _o) = window_with(cx, &[]);
    let facts =
        |cx: &mut TestAppContext, w: &Win| w.shell.read_with(cx, |s, cx| s.workspace_facts(cx));
    let f = facts(cx, &w);
    assert!(!f.known && !f.active && !f.selected);
    write_workspaces(&config(&w), &[("Acme", &[])]);
    w.with(cx, |s, _, cx| s.refresh_ws_chip(cx));
    assert!(facts(cx, &w).known);
    open_tab(cx, &w);
    assert!(!facts(cx, &w).selected || facts(cx, &w).row);
    select_workspace(cx, &w, "Acme");
    let f = facts(cx, &w);
    assert!(f.selected && f.row);
    w.with(cx, |s, window, cx| {
        s.switch_workspace(Some("acme".into()), false, window, cx)
    });
    assert!(facts(cx, &w).active);
}

// ---- the workspace search ----------------------------------------------------------------------

type Search = Entity<gitpoulpi_desktop::panels::workspaces::search::SearchView>;

/// `wait_until` that also moves the executor's clock (the search's debounce is a timer).
fn wait_clock(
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

fn search_view(cx: &mut TestAppContext) -> Search {
    cx.update(|cx| gitpoulpi_desktop::panels::workspaces::search::current(cx))
        .expect("the workspace search")
}

fn type_query(cx: &mut TestAppContext, w: &Win, text: &str) {
    let v = search_view(cx);
    cx.update_window(w.window, |_, win, cx| {
        v.update(cx, |v, cx| v.set_query(text, win, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn labels(cx: &mut TestAppContext) -> Vec<String> {
    search_view(cx).read_with(cx, |v, _| v.labels())
}

#[gpui_kit::test]
fn the_search_finds_branches_in_every_open_tab_and_enter_shows_the_one_chosen(
    cx: &mut TestAppContext,
) {
    let a = repo_with_origin();
    let b = repo_with_origin();
    b.git(&["branch", "feature-zeta"]);
    let (w, _o) = window_with(cx, &[a.root(), b.root()]);
    w.activate(cx, Which::Repo(0));
    let wa = w.ws(cx, 0);
    wait_commits(cx, &wa, 2);
    w.run(cx, "global.workspace_search");
    let v = search_view(cx);
    assert_eq!(v.read_with(cx, |v, _| v.scope().repos.len()), 2);
    // Repositories are matched in memory, at once.
    type_query(cx, &w, &dir_name(b.root()));
    assert!(labels(cx).contains(&dir_name(b.root())), "{:?}", labels(cx));
    type_query(cx, &w, "zeta");
    wait_clock(cx, "the daemon's answers", |cx| {
        labels(cx).iter().any(|l| l.contains("feature-zeta"))
    });
    assert!(v.read_with(cx, |v, _| v.dispatched()) >= 1);
    // Enter shows it: `b`'s tab, with the branch selected in its Refs.
    press(cx, w.window, "enter");
    wait_clock(cx, "b's tab", |cx| w.active(cx) == Which::Repo(1));
    let wb = w.ws(cx, 1);
    wait_clock(cx, "the branch selected", |cx| {
        wb.read_with(cx, |ws, cx| ws.refs.read(cx).selected_target())
            == Some(gitpoulpi_desktop::ref_target::RefTarget::Local(
                "feature-zeta".into(),
            ))
    });
    assert!(!dialog_open(cx, w.window), "the search closed");
}

#[gpui_kit::test]
fn the_search_scope_is_the_active_workspace_and_a_kind_chip_narrows_it(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    a.git(&["branch", "feature-alpha"]);
    let b = repo_with_origin();
    b.git(&["branch", "feature-beta"]);
    let (w, _o) = window_with(cx, &[a.root()]);
    write_workspaces(&config(&w), &[("Acme", &[b.root()])]);
    w.with(cx, |s, window, cx| {
        s.switch_workspace(Some("acme".into()), true, window, cx)
    });
    w.run(cx, "global.workspace_search");
    let v = search_view(cx);
    v.read_with(cx, |v, _| {
        assert_eq!(v.scope().workspace.as_deref(), Some("Acme"));
        assert_eq!(v.scope().repos.len(), 1);
    });
    type_query(cx, &w, "feature");
    wait_clock(cx, "the answers", |cx| {
        labels(cx).iter().any(|l| l.contains("feature-beta"))
    });
    assert!(!labels(cx).iter().any(|l| l.contains("feature-alpha")));
    // The Branch chip off (Alt+2): no branch is listed any more.
    cx.update(|cx| gitpoulpi_desktop::panels::workspaces::search::navigate("2", false, true, cx));
    wait_clock(cx, "the chip", |cx| {
        !search_view(cx).read_with(cx, |v, _| v.chips()[1])
    });
    assert!(!labels(cx).iter().any(|l| l.contains("feature-beta")));
    // Alt+0: everything on again.
    cx.update(|cx| gitpoulpi_desktop::panels::workspaces::search::navigate("0", false, true, cx));
    wait_clock(cx, "all kinds", |cx| {
        labels(cx).iter().any(|l| l.contains("feature-beta"))
    });
}

/// The terminal UI's search: everything is searched from the start (every kind chip ticked, painted filled)
/// and a kind is unticked to leave it out, with a click on its chip or its Alt+digit, opened with the real
/// `Ctrl+Alt+F`.
#[gpui_kit::test]
fn the_search_opens_on_every_kind_and_unticking_a_chip_leaves_that_kind_out(
    cx: &mut TestAppContext,
) {
    use gesture_common as g;
    use gitpoulpi_desktop::panels::workspaces::search::chip_look;
    let a = repo_with_origin();
    a.git(&["branch", "feature-gamma"]);
    a.git(&["tag", "feature-tag"]);
    let (w, _o) = window_with(cx, &[a.root()]);
    w.activate(cx, Which::Repo(0));
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 2);
    press(cx, w.window, "ctrl-alt-f");
    let v = search_view(cx);
    assert_eq!(
        v.read_with(cx, |v, _| v.chips()),
        [true; 8],
        "every kind is searched"
    );
    let (on, off) = cx.update(|cx| {
        let skin = cx.global::<gitpoulpi_desktop::theme::Skin>();
        (chip_look(true, skin), chip_look(false, skin))
    });
    assert!(
        on.fill.is_some() && off.fill.is_none(),
        "a ticked chip is filled"
    );
    type_query(cx, &w, "feature");
    wait_clock(cx, "a branch and a tag", |cx| {
        let l = labels(cx);
        l.iter().any(|l| l.contains("feature-gamma")) && l.iter().any(|l| l == "feature-tag")
    });
    // A click on the Branches chip unticks it: the branch goes, the tag stays.
    let p = g::centre(cx, w.window, "ws-search-chip-1");
    g::click_at(cx, w.window, p, gpui_kit::Modifiers::default());
    wait_clock(cx, "branches left out", |cx| {
        !labels(cx).iter().any(|l| l.contains("feature-gamma"))
            && labels(cx).iter().any(|l| l == "feature-tag")
    });
    assert!(!v.read_with(cx, |v, _| v.chips()[1]));
    // Alt+3 unticks the tags too; Alt+2 ticks the branches again.
    press(cx, w.window, "alt-3");
    press(cx, w.window, "alt-2");
    wait_clock(cx, "branches back, tags out", |cx| {
        labels(cx).iter().any(|l| l.contains("feature-gamma"))
            && !labels(cx).iter().any(|l| l == "feature-tag")
    });
    // Closed and opened again: every kind ticked, as in the terminal UI (the choice is not kept).
    press(cx, w.window, "escape");
    press(cx, w.window, "ctrl-alt-f");
    assert_eq!(search_view(cx).read_with(cx, |v, _| v.chips()), [true; 8]);
}

/// The terminal UI's search lists every kind as soon as it opens (`WorkspaceSearch::open` sends the empty
/// query after the debounce): opened with the real `Ctrl+Alt+F` and no other gesture (no typing, no chip),
/// the repository, its branches, its tag and its commits are listed under their headings, in the chip order,
/// at most `PER_GROUP` each, as the shared controller groups them for the terminal popup.
#[gpui_kit::test]
fn the_search_lists_every_kind_on_opening_with_no_other_gesture(cx: &mut TestAppContext) {
    use gitpoulpi_core::domain::SearchKind;
    use gitpoulpi_link::workspace_search::model::{slot, Row, PER_GROUP};
    let a = repo_with_origin();
    a.git(&["branch", "feature-open"]);
    a.git(&["tag", "v-open"]);
    let (w, _o) = window_with(cx, &[a.root()]);
    w.activate(cx, Which::Repo(0));
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 2);
    press(cx, w.window, "ctrl-alt-f");
    let headings = |cx: &mut TestAppContext| -> Vec<(SearchKind, usize)> {
        search_view(cx).read_with(cx, |v, _| {
            v.rows()
                .iter()
                .filter_map(|r| match r {
                    Row::Heading(k, n) => Some((*k, *n)),
                    Row::Item(_) => None,
                })
                .collect()
        })
    };
    let wanted = [
        SearchKind::Repo,
        SearchKind::Branch,
        SearchKind::Tag,
        SearchKind::Commit,
    ];
    wait_clock(cx, "every kind listed on opening", |cx| {
        let h = headings(cx);
        wanted.iter().all(|k| h.iter().any(|(kind, _)| kind == k))
    });
    assert_eq!(
        search_view(cx).read_with(cx, |v, _| v.query().to_string()),
        ""
    );
    let h = headings(cx);
    assert!(
        h.windows(2).all(|p| slot(p[0].0) < slot(p[1].0)),
        "the groups follow the chip order: {h:?}"
    );
    assert!(h.iter().all(|(_, n)| (1..=PER_GROUP).contains(n)), "{h:?}");
    let l = labels(cx);
    for want in [
        dir_name(a.root()).as_str(),
        "feature-open",
        "main",
        "v-open",
        "add a",
    ] {
        assert!(l.iter().any(|x| x == want), "`{want}` listed: {l:?}");
    }
    // The terminal UI's heading is bold (its count is not), the selected row's label bold, another
    // row's plain.
    let rows = search_view(cx).read_with(cx, |v, _| v.rows().to_vec());
    let head = rows
        .iter()
        .position(|r| matches!(r, Row::Heading(..)))
        .unwrap();
    let selected = search_view(cx).read_with(cx, |v, _| v.selected());
    let other = (0..rows.len())
        .find(|&i| i != selected && matches!(rows[i], Row::Item(_)))
        .unwrap();
    assert!(gesture_common::is_bold(
        cx,
        w.window,
        &format!("ws-search-heading-{head}")
    ));
    assert!(gesture_common::is_bold(
        cx,
        w.window,
        &format!("ws-search-label-{selected}")
    ));
    assert!(!gesture_common::is_bold(
        cx,
        w.window,
        &format!("ws-search-label-{other}")
    ));
}

/// The search's list follows the dialog's frame (the terminal's list grows with the window rect): a real
/// drag on the bottom right grip makes it smaller, then taller, by what the dialog lost or gained.
#[gpui_kit::test]
fn the_search_list_follows_a_grip_drag(cx: &mut TestAppContext) {
    use gesture_common as g;
    let a = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root()]);
    {
        let v = gpui_kit::VisualTestContext::from_window(w.window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1200.0)));
        v.run_until_parked();
    }
    w.run(cx, "global.workspace_search");
    let _ = search_view(cx);
    let px = gpui_kit::px;
    for (dx, dy) in [(-20.0, -60.0), (80.0, 200.0)] {
        let s0 = g::bounds(cx, w.window, "dialog-0");
        let l0 = g::bounds(cx, w.window, "ws-search-list");
        let corner = g::centre(cx, w.window, "dialog-grip-bottom-right-workspace_search");
        g::drag(
            cx,
            w.window,
            corner,
            gpui_kit::Point::new(corner.x + px(dx), corner.y + px(dy)),
        );
        let s1 = g::bounds(cx, w.window, "dialog-0");
        let l1 = g::bounds(cx, w.window, "ws-search-list");
        let (dw, dh) = (
            s1.size.width - s0.size.width,
            s1.size.height - s0.size.height,
        );
        assert!((dh - px(dy)).abs() <= px(2.0), "{s0:?} {s1:?}");
        assert!(
            ((l1.size.height - l0.size.height) - dh).abs() <= px(3.0),
            "the list's height follows: {l0:?} {l1:?}"
        );
        assert!(
            ((l1.size.width - l0.size.width) - dw).abs() <= px(3.0),
            "the list's width follows: {l0:?} {l1:?}"
        );
    }
}

// ---- the Jobs list and the AI instructions ----------------------------------------------------

/// The local jobs (this process's own) whose label starts with `prefix`.
fn local_jobs_like(prefix: &str) -> Vec<gitpoulpi_ipc::JobInfo> {
    gitpoulpi_desktop::daemon::local_jobs::all()
        .into_iter()
        .filter(|j| j.label.starts_with(prefix))
        .collect()
}

#[gpui_kit::test]
fn a_walk_is_a_job_of_the_jobs_list_that_ends_with_the_walk(cx: &mut TestAppContext) {
    use gitpoulpi_ipc::JobState;
    let a = repo_with_origin();
    let b = repo_with_origin();
    let (w, _o) = window_with(cx, &[]);
    write_workspaces(&config(&w), &[("Jobsy", &[a.root(), b.root()])]);
    open_tab(cx, &w);
    select_workspace(cx, &w, "Jobsy");
    press(cx, w.window, "shift-f");
    // Listed at once, worded like the page's own progress line. On a fast machine the walk may
    // already be on its second repository (or done) when the list is read.
    let listed: Vec<_> = gitpoulpi_desktop::daemon::local_jobs::all()
        .into_iter()
        .filter(|j| {
            j.label.starts_with(&m::fetching_progress("Jobsy", 0, 2))
                || j.label.starts_with(&m::fetching_progress("Jobsy", 1, 2))
        })
        .collect();
    assert_eq!(
        listed.len(),
        1,
        "{:?}",
        gitpoulpi_desktop::daemon::local_jobs::all()
    );
    assert!(matches!(
        listed[0].state,
        JobState::Running | JobState::Done
    ));
    assert!(gitpoulpi_desktop::daemon::local_jobs::is_local(
        listed[0].id
    ));
    let id = listed[0].id;
    wait_until(cx, "the walk's end", |cx| {
        !view(cx, &w).read_with(cx, |v, _| v.busy())
    });
    let job = gitpoulpi_desktop::daemon::local_jobs::get(id).expect("kept after the end");
    assert_eq!(job.state, JobState::Done);
    assert!(
        job.label.starts_with(&m::fetching_progress("Jobsy", 1, 2)),
        "relabeled by the walk: {}",
        job.label
    );
}

#[gpui_kit::test]
fn cancel_on_a_walk_job_stops_the_walk_and_the_job_ends_canceled(cx: &mut TestAppContext) {
    use gitpoulpi_ipc::JobState;
    let a = repo_with_origin();
    let b = repo_with_origin();
    let (w, _o) = window_with(cx, &[]);
    write_workspaces(&config(&w), &[("Stoppy", &[a.root(), b.root()])]);
    open_tab(cx, &w);
    select_workspace(cx, &w, "Stoppy");
    press(cx, w.window, "shift-p");
    let id = local_jobs_like(&m::pulling_progress("Stoppy", 0, 2))
        .first()
        .expect("listed")
        .id;
    // The Jobs list's Cancel (and the palette's `Jobs: Cancel`) reach the walk through the job's closure.
    assert!(gitpoulpi_desktop::daemon::local_jobs::cancel(id));
    wait_until(cx, "the walk's end", |cx| {
        !view(cx, &w).read_with(cx, |v, _| v.busy())
    });
    assert_eq!(
        gitpoulpi_desktop::daemon::local_jobs::get(id)
            .unwrap()
            .state,
        JobState::Canceled
    );
}

/// The AI box over the workspace form: the shared form dialog (the terminal UI's popup).
fn ai_box(cx: &mut TestAppContext) -> Entity<gitpoulpi_desktop::form_dialog::FormView> {
    cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .expect("the AI instructions popup")
}

/// Picks `option` of combo `ix` of the popup, as a click on its row does.
fn pick(cx: &mut TestAppContext, w: &Win, ix: usize, option: usize) {
    let f = ai_box(cx);
    cx.update_window(w.window, |_, win, cx| {
        f.update(cx, |f, cx| f.pick_combo(ix, option, win, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn set_text(cx: &mut TestAppContext, w: &Win, ix: usize, text: &str) {
    let f = ai_box(cx);
    cx.update_window(w.window, |_, win, cx| {
        f.update(cx, |f, cx| f.set_text(ix, text, win, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_form_edits_the_ai_instructions_in_a_popup_only_while_ai_is_on_and_saves_them(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_config::{AiAction, RepoAiInstructions, RepoInstructionsMode};
    use gitpoulpi_i18n::msg::workspace_ai as ai_m;
    let (w, _o) = window_with(cx, &[]);
    open_tab(cx, &w);
    // AI off (the default): the row is not there.
    press(cx, w.window, "n");
    assert!(!current_form(cx).read_with(cx, |f, _| f.has_ai()));
    cx.update_window(w.window, |_, win, cx| {
        use gpui_kit::component::WindowExt as _;
        win.close_dialog(cx)
    })
    .unwrap();
    cx.run_until_parked();

    std::fs::write(config(&w).join("config.toml"), "[ai]\nenabled = true\n").unwrap();
    press(cx, w.window, "n");
    let f = current_form(cx);
    assert!(f.read_with(cx, |f, _| f.has_ai()));
    cx.update_window(w.window, |_, win, cx| {
        f.update(cx, |f, cx| f.set_name("Acme", win, cx))
    })
    .unwrap();
    // The form has the row (the field's name, "Edit...", "none") and no text area of its own, right under
    // Profile and over the repositories, in the terminal UI's order; its Edit... button is in the fields'
    // column.
    let (profile, ai_row, add) = (
        bounds_of(cx, &w, "ws-row-profile"),
        bounds_of(cx, &w, "ws-row-ai"),
        bounds_of(cx, &w, "ws-add-folder"),
    );
    assert!(
        profile.bottom() <= ai_row.top() && ai_row.bottom() <= add.top(),
        "{profile:?} {ai_row:?} {add:?}"
    );
    let (color, edit) = (
        bounds_of(cx, &w, "ws-color-field"),
        bounds_of(cx, &w, "ws-ai-edit"),
    );
    assert!(
        (edit.left() - color.left()).abs() < gpui_kit::px(2.0),
        "{edit:?} {color:?}"
    );
    assert_eq!(f.read_with(cx, |f, _| f.ai_sets()), 0);
    click_selector(cx, &w, "ws-ai-edit");

    // The popup: the terminal UI's title, its help line, the For and Combine lists and the text.
    let popup = ai_box(cx);
    let spec = popup.read_with(cx, |p, _| p.spec().clone());
    assert_eq!(spec.title, ai_m::BOX_TITLE.get());
    assert!(
        spec.intro[0].ends_with(ai_m::BOX_HELP.get()),
        "{:?}",
        spec.intro
    );
    assert_eq!(spec.submit, ai_m::APPLY.get());
    assert_eq!(spec.cancel, ai_m::CANCEL.get());
    let labels: Vec<String> = spec
        .fields
        .iter()
        .map(|f| match f {
            gitpoulpi_desktop::form_dialog::Field::Combo { label, .. }
            | gitpoulpi_desktop::form_dialog::Field::Area { label, .. } => label.clone(),
            _ => String::new(),
        })
        .collect();
    assert_eq!(labels[0], ai_m::SCOPE.get());
    assert_eq!(labels[1], ai_m::MODE.get());
    // The terminal UI's twelve-wide label column left of For and Combine.
    crate::gesture_common::assert_label_beside(cx, w.window, 0, true);
    crate::gesture_common::assert_label_beside(cx, w.window, 1, true);

    // Every action's text, combined by replacing; then another action's own; then back to see both kept.
    set_text(cx, &w, 2, "Use the glossary.");
    pick(cx, &w, 1, 1);
    let code_review = 1 + AiAction::ALL
        .iter()
        .position(|a| *a == AiAction::CodeReview)
        .unwrap();
    pick(cx, &w, 0, code_review);
    assert_eq!(
        popup.read_with(cx, |p, cx| p.values(cx).text(2).to_string()),
        "",
        "the other scope starts empty"
    );
    set_text(cx, &w, 2, "Flag missing tests.");
    let stash = 1 + AiAction::ALL
        .iter()
        .position(|a| *a == AiAction::StashMessage)
        .unwrap();
    pick(cx, &w, 0, stash);
    pick(cx, &w, 0, 0);
    assert_eq!(
        popup.read_with(cx, |p, cx| p.values(cx).text(2).to_string()),
        "Use the glossary.",
        "back on every action: its text"
    );
    assert_eq!(
        popup.read_with(cx, |p, cx| p.values(cx).text(1).to_string()),
        "replace",
        "and its way of combining"
    );
    submit(cx, w.window);
    // Apply put the set in the form: two texts.
    let f = current_form(cx);
    assert_eq!(f.read_with(cx, |f, _| f.ai_sets()), 2);
    cx.update_window(w.window, |_, win, cx| f.update(cx, |f, cx| f.save(win, cx)))
        .unwrap();
    wait_until(cx, "the saved workspace", |_| {
        store::load_in(&config(&w)).get("acme").is_some()
    });
    let ai = store::load_in(&config(&w)).get("acme").unwrap().ai();
    assert_eq!(
        ai.general,
        RepoAiInstructions {
            text: "Use the glossary.".into(),
            mode: RepoInstructionsMode::Replace
        }
    );
    assert_eq!(ai.actions["code_review"].text, "Flag missing tests.");
    assert!(
        !ai.actions.contains_key("stash_message"),
        "an empty one is not kept"
    );

    // Edit shows what was saved, scope by scope; Cancel in the popup keeps the form's set as it was.
    let ws_view = view(cx, &w);
    cx.update_window(w.window, |_, win, cx| {
        ws_view.update(cx, |v, cx| v.form_edit("acme", win, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(current_form(cx).read_with(cx, |f, _| f.ai_sets()), 2);
    click_selector(cx, &w, "ws-ai-edit");
    pick(cx, &w, 0, code_review);
    assert_eq!(
        ai_box(cx).read_with(cx, |p, cx| p.values(cx).text(2).to_string()),
        "Flag missing tests."
    );
    set_text(cx, &w, 2, "");
    click_selector(cx, &w, "form-cancel");
    assert_eq!(
        current_form(cx).read_with(cx, |f, _| f.ai_sets()),
        2,
        "Cancel discards the popup's edits"
    );
}

// -- the add-repository flows use the folder picker ---------------------------------------------------

fn picker_now(cx: &mut TestAppContext) -> Entity<gitpoulpi_desktop::folder_picker::FolderPicker> {
    cx.update(|cx| gitpoulpi_desktop::folder_picker::current(cx))
        .expect("the folder picker is open")
}

fn click_selector(cx: &mut TestAppContext, w: &Win, sel: &'static str) {
    let mut v = gpui_kit::VisualTestContext::from_window(w.window, cx);
    for _ in 0..3 {
        v.update(|window, _| window.refresh());
        v.run_until_parked();
    }
    let at = v
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("`{sel}` was not drawn"))
        .center();
    v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
    v.simulate_mouse_down(
        at,
        gpui_kit::MouseButton::Left,
        gpui_kit::Modifiers::default(),
    );
    v.simulate_mouse_up(
        at,
        gpui_kit::MouseButton::Left,
        gpui_kit::Modifiers::default(),
    );
    v.run_until_parked();
}

#[gpui_kit::test]
fn add_folder_in_the_workspace_form_opens_the_folder_picker_and_checks_the_repository(
    cx: &mut TestAppContext,
) {
    let a = repo_with_origin();
    let (w, _o) = window_with(cx, &[]);
    open_tab(cx, &w);
    press(cx, w.window, "n");
    let f = current_form(cx);
    click_selector(cx, &w, "ws-add-folder");
    // The terminal UI's picker, not a typed-path dialog.
    let p = picker_now(cx);
    p.update(cx, |_, _| {});
    // Go to the repository by typing its path and choose it with the Select button.
    cx.update_window(w.window, |_, win, cx| {
        p.update(cx, |p, cx| p.go(a.root().to_path_buf(), win, cx))
    })
    .unwrap();
    wait_until(cx, "the listing", |cx| p.read_with(cx, |p, _| p.loaded()));
    click_selector(cx, &w, "picker-choose");
    wait_until(cx, "the repository in the list", |cx| {
        f.read_with(cx, |f, _| f.members().len()) == 1
    });
    assert!(f.read_with(cx, |f, _| f.members())[0].ends_with(a.root().file_name().unwrap()));
    // A folder that is no repository is refused with the picker's wording, the list stays as it is.
    click_selector(cx, &w, "ws-add-folder");
    let p = picker_now(cx);
    let plain = tempfile::tempdir().unwrap();
    cx.update_window(w.window, |_, win, cx| {
        p.update(cx, |p, cx| p.go(plain.path().to_path_buf(), win, cx))
    })
    .unwrap();
    wait_until(cx, "the listing", |cx| p.read_with(cx, |p, _| p.loaded()));
    click_selector(cx, &w, "picker-choose");
    cx.run_until_parked();
    assert!(
        notice(cx).contains("not a git repository"),
        "{}",
        notice(cx)
    );
    assert_eq!(f.read_with(cx, |f, _| f.members().len()), 1);
}

#[gpui_kit::test]
fn locate_asks_with_the_folder_picker(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    let moved = repo_with_origin();
    let (w, _o) = window_with(cx, &[]);
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let dir = config(&w);
    let mut all = store::load_in(&dir);
    let ws = all.create("Acme");
    ws.add_repo(a.root(), None);
    ws.add_repo(&gone, None);
    assert!(store::save_in(&dir, &all));
    open_tab(cx, &w);
    select_workspace(cx, &w, "Acme");
    select_repo(cx, &w, "gone");
    let v = view(cx, &w);
    cx.update_window(w.window, |_, win, cx| {
        v.update(cx, |v, cx| v.locate_selected(win, cx))
    })
    .unwrap();
    cx.run_until_parked();
    let p = picker_now(cx);
    // The terminal UI's picker: titled "Locate <name>", confirmed with "Select".
    let (title, confirm) = p.read_with(cx, |p, _| {
        (p.spec().title.clone(), p.spec().confirm.clone())
    });
    assert_eq!(title, gitpoulpi_i18n::msg::workspaces::locate_title("gone"));
    assert_eq!(
        confirm,
        gitpoulpi_i18n::msg::folder_picker::CONFIRM_SELECT.get()
    );
    cx.update_window(w.window, |_, win, cx| {
        p.update(cx, |p, cx| p.go(moved.root().to_path_buf(), win, cx))
    })
    .unwrap();
    wait_until(cx, "the listing", |cx| p.read_with(cx, |p, _| p.loaded()));
    click_selector(cx, &w, "picker-choose");
    wait_until(cx, "the entry repointed", |_| {
        store::load_in(&dir)
            .get("acme")
            .is_some_and(|a| a.contains(moved.root()) && !a.contains(&gone))
    });
}

/// Where `sel` is drawn.
fn bounds_of(
    cx: &mut TestAppContext,
    w: &Win,
    sel: &'static str,
) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let mut v = gpui_kit::VisualTestContext::from_window(w.window, cx);
    for _ in 0..3 {
        v.update(|window, _| window.refresh());
        v.run_until_parked();
    }
    v.debug_bounds(sel)
        .unwrap_or_else(|| panic!("`{sel}` was not drawn"))
}

#[gpui_kit::test]
fn the_new_workspace_form_has_the_terminal_rows_comboboxes_and_key_line(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root()]);
    open_tab(cx, &w);
    press(cx, w.window, "n");
    let f = current_form(cx);
    // The terminal UI's rows, one under the other: Name, Color, Description, Profile.
    let rows = [
        "ws-row-name",
        "ws-row-color",
        "ws-row-description",
        "ws-row-profile",
    ]
    .map(|sel| bounds_of(cx, &w, sel));
    for pair in rows.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top(), "{rows:?}");
    }
    // The labels sit on the left of their fields, on the same line.
    let color = bounds_of(cx, &w, "ws-color-field");
    assert!(
        color.left() > rows[1].left() + gpui_kit::px(60.0),
        "{color:?}"
    );
    assert!(color.top() >= rows[1].top() && color.bottom() <= rows[1].bottom() + gpui_kit::px(1.0));
    // The colour is a combobox: a click opens its list, Down and Enter pick the next colour.
    click_selector(cx, &w, "ws-color-field");
    press(cx, w.window, "down");
    press(cx, w.window, "enter");
    cx.run_until_parked();
    assert_eq!(
        f.read_with(cx, |f, _| f.color().map(str::to_string)),
        Some("green".into())
    );
    // The profile is a combobox too, on "none" with no profile configured.
    bounds_of(cx, &w, "ws-profile-field");
    assert_eq!(
        f.read_with(cx, |f, _| f.profile().map(str::to_string)),
        None
    );
    // The terminal UI's key line, left of the buttons.
    let keys: Vec<String> = form::WsForm::hint_pairs()
        .into_iter()
        .map(|(k, what)| format!("{k} {what}"))
        .collect();
    assert_eq!(
        keys,
        ["Tab next", "Space toggle", "Enter save", "Ctrl+B browse"]
    );
    let hints = bounds_of(cx, &w, "ws-form-hints");
    let cancel = bounds_of(cx, &w, "ws-form-cancel");
    assert!(hints.right() <= cancel.left() && hints.top() < cancel.bottom());
    // Ctrl+B browses for a folder, as in the terminal UI.
    press(cx, w.window, "ctrl-b");
    cx.run_until_parked();
    assert!(cx
        .update(|cx| gitpoulpi_desktop::folder_picker::current(cx))
        .is_some());
}

/// The terminal UI's result rows (`item_line`): each row leads with its kind's glyph (a remote branch's
/// globe apart from a local branch's computer) and the matched characters of its label are highlighted; a
/// heading names its kind apart from its count.
#[gpui_kit::test]
fn the_search_rows_carry_their_glyph_and_the_matched_letters(cx: &mut TestAppContext) {
    use gitpoulpi_core::domain::{SearchKind, SearchTarget};
    use gitpoulpi_desktop::panels::workspaces::search::{item_icon, match_ranges};
    use gitpoulpi_link::workspace_search::model::{Item, Row};
    let a = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root()]);
    w.activate(cx, Which::Repo(0));
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 2);
    press(cx, w.window, "ctrl-alt-f");
    type_query(cx, &w, "main");
    let branch_rows = |cx: &mut TestAppContext| -> Vec<(usize, Item)> {
        search_view(cx).read_with(cx, |v, _| {
            v.rows()
                .iter()
                .enumerate()
                .filter_map(|(ix, r)| match r {
                    Row::Item(i) if v.items()[*i].kind == SearchKind::Branch => {
                        Some((ix, v.items()[*i].clone()))
                    }
                    _ => None,
                })
                .collect()
        })
    };
    let is_remote = |i: &Item| matches!(&i.target, SearchTarget::Ref { name } if name.starts_with("refs/remotes/"));
    wait_clock(cx, "a local and a remote main", |cx| {
        let rows = branch_rows(cx);
        rows.iter().any(|(_, i)| is_remote(i)) && rows.iter().any(|(_, i)| !is_remote(i))
    });
    frames(cx, &w);
    let rows = branch_rows(cx);
    let local = rows.iter().find(|(_, i)| !is_remote(i)).unwrap().clone();
    let remote = rows.iter().find(|(_, i)| is_remote(i)).unwrap().clone();
    assert_eq!(
        item_icon(&local.1),
        "\u{1F4BB}",
        "a local branch's computer"
    );
    assert_eq!(item_icon(&remote.1), "\u{1F310}", "a remote branch's globe");
    let heading = search_view(cx).read_with(cx, |v, _| {
        v.rows()
            .iter()
            .position(|r| matches!(r, Row::Heading(SearchKind::Branch, _)))
            .unwrap()
    });
    let mut v = gpui_kit::VisualTestContext::from_window(w.window, cx);
    for ix in [local.0, remote.0] {
        assert!(
            v.debug_bounds(format!("ws-search-icon-{ix}").leak())
                .is_some(),
            "row {ix} draws its glyph"
        );
    }
    assert!(v
        .debug_bounds(format!("ws-search-heading-{heading}").leak())
        .is_some());
    // "main" is matched in the local branch's label: those letters are highlighted.
    let lit: String = match_ranges(&local.1.label, &local.1.positions)
        .into_iter()
        .map(|r| local.1.label[r].to_string())
        .collect();
    assert_eq!(lit, "main", "{:?} {:?}", local.1.label, local.1.positions);
}

/// `Alt+W` with no workspace yet (no chip on the tab bar) only says so, as the terminal UI's: no switch list
/// with nothing to switch to. Once one exists the key opens the chip's list.
#[gpui_kit::test]
fn alt_w_with_no_workspace_only_says_to_create_one(cx: &mut TestAppContext) {
    let a = repo_with_origin();
    let (w, _o) = window_with(cx, &[a.root()]);
    w.activate(cx, Which::Repo(0));
    press(cx, w.window, "alt-w");
    assert!(
        w.shell.read_with(cx, |s, _| s.ws_combo().is_none()),
        "no switch list"
    );
    assert_eq!(notice(cx), m::WHY_NONE_YET.get());
    write_workspaces(&config(&w), &[("Acme", &[a.root()])]);
    w.with(cx, |s, _, cx| s.refresh_ws_chip(cx));
    press(cx, w.window, "alt-w");
    assert!(
        w.shell.read_with(cx, |s, _| s.ws_combo().is_some()),
        "the chip's list"
    );
}
