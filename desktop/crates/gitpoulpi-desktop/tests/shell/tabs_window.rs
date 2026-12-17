//! Headless tests of the window's tabs on the real main window: two repositories open at once with live
//! updates in both, state kept across switches, an inactive tab that does no work, closing with work running,
//! the tab commands and their keys, the tab menu, the order and the session, a worktree in its own tab and
//! the tab bar's positions. Fixture repositories and a temporary config directory; no visible window.

use crate::tabs_common;

use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::startup::plan;
use gitpoulpi_desktop::app::tabs::store::{name_for, SessionStore};
use gitpoulpi_desktop::app::{Launch, Shell};
use gitpoulpi_desktop::dialogs;
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, TestAppContext};
use tabs_common::*;

fn conflicting_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "base\n", "add a")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    plain_commit_file(&repo, "a.txt", "side\n", "side edits a");
    repo.git(&["checkout", "-q", &main]);
    plain_commit_file(&repo, "a.txt", "main\n", "main edits a");
    repo
}

fn plain_commit_file(repo: &FixtureRepo, file: &str, content: &str, message: &str) {
    std::fs::write(repo.root().join(file), content).unwrap();
    repo.git(&["add", file]);
    repo.git(&[
        "-c",
        "user.name=T",
        "-c",
        "user.email=t@example.org",
        "commit",
        "-q",
        "-m",
        message,
    ]);
}

#[gpui_kit::test]
fn two_repositories_are_open_at_once_with_live_updates_in_both_and_state_kept(
    cx: &mut TestAppContext,
) {
    let (a, b) = (repo_with(3), repo_with(2));
    let w = open_on(cx, a.root());
    let ws_a = w.ws(cx, 0);
    wait_commits(cx, &ws_a, 3);
    // State in A: its second commit is selected.
    let log_a = ws_a.read_with(cx, |ws, _| ws.log.clone());
    log_a.update(cx, |l, cx| l.select(1, cx));
    let chosen = log_a.read_with(cx, |l, _| l.selected_commit()).unwrap();

    // B opens in a tab of its own: A is still there, each with its own link.
    w.open_path(cx, b.root());
    assert_eq!(w.names(cx), [name_for(a.root()), name_for(b.root())]);
    assert_eq!(w.active(cx), Which::Repo(1));
    let ws_b = w.ws(cx, 1);
    wait_commits(cx, &ws_b, 2);
    assert!(!ws_a.read_with(cx, |ws, _| ws.is_active()));
    assert!(ws_b.read_with(cx, |ws, _| ws.is_active()));
    assert_ne!(
        ws_a.read_with(cx, |ws, _| ws.backend().repo_root()),
        ws_b.read_with(cx, |ws, _| ws.backend().repo_root())
    );

    // A commit lands in each repository, outside the application. B, on screen, shows it; A, away, holds
    // the news without drawing, reloading or asking anything.
    let (renders, refreshes) = ws_a.read_with(cx, |ws, _| (ws.renders(), ws.live_refreshes()));
    plain_commit(a.root(), "a moves on");
    plain_commit(b.root(), "b moves on");
    wait_commits(cx, &ws_b, 3);
    wait_until(cx, "A's news to be held", |cx| {
        ws_a.read_with(cx, |ws, _| ws.has_pending())
    });
    frames(cx, &w);
    assert_eq!(
        ws_a.read_with(cx, |ws, _| ws.renders()),
        renders,
        "never drawn while away"
    );
    assert_eq!(
        ws_a.read_with(cx, |ws, _| ws.live_refreshes()),
        refreshes,
        "not reloaded"
    );
    assert_eq!(commits(cx, &ws_a), 3, "not applied yet");
    assert!(
        ws_a.read_with(cx, |ws, _| ws.marks().pending),
        "the tab says news waits"
    );

    // Back on A: it catches up before it is drawn, and its selection is where it was.
    w.activate(cx, Which::Repo(0));
    wait_commits(cx, &ws_a, 4);
    assert!(!ws_a.read_with(cx, |ws, _| ws.has_pending()));
    assert_eq!(
        log_a.read_with(cx, |l, _| l.selected_commit()),
        Some(chosen)
    );
    // Live updates keep flowing in the tab on screen; the other is away again.
    plain_commit(a.root(), "a moves on again");
    wait_commits(cx, &ws_a, 5);
    assert_eq!(commits(cx, &ws_b), 3);
}

#[gpui_kit::test]
fn closing_a_tab_asks_names_running_work_and_leaves_the_repository(cx: &mut TestAppContext) {
    let (a, b) = (conflicting_repo(), repo_with(2));
    let w = open_on(cx, a.root());
    let ws_a = w.ws(cx, 0);
    wait_commits(cx, &ws_a, 4);
    w.open_path(cx, b.root());
    // A merge stops on conflicts in A while it is away.
    a.try_git(&["merge", "side"]);
    w.activate(cx, Which::Repo(0));
    wait_until(cx, "the stopped merge", |cx| {
        ws_a.read_with(cx, |ws, _| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
        })
    });
    assert!(ws_a.read_with(cx, |ws, _| ws.marks().operation));

    w.with(cx, |s, win, cx| s.request_close(vec![0], win, cx));
    let lines = cx
        .update(|cx| dialogs::current(cx))
        .expect("closing asks first")
        .read_with(cx, |q, _| q.spec().lines.clone())
        .join("\n");
    assert!(lines.contains(&name_for(a.root())), "{lines}");
    assert!(lines.contains("not touched on disk"), "{lines}");
    assert!(
        lines.contains(msg::desktop::CLOSE_BUSY.get()),
        "the stopped merge is named: {lines}"
    );
    answer(cx, w.window, 1);
    assert_eq!(w.names(cx).len(), 2, "Cancel keeps the tab");

    w.with(cx, |s, win, cx| s.request_close(vec![0], win, cx));
    answer(cx, w.window, 0);
    assert_eq!(w.names(cx), [name_for(b.root())]);
    assert_eq!(w.active(cx), Which::Repo(0), "the other tab takes over");
    assert!(
        a.root().join(".git/MERGE_HEAD").exists(),
        "the repository is untouched, its merge still stopped"
    );
    let stored = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(&w.prefs)),
        w.shell.read_with(cx, |s, _| s.session().to_string()),
    );
    assert_eq!(stored.tabs().len(), 1, "the session forgot the closed tab");
}

#[gpui_kit::test]
fn the_tab_commands_switch_move_close_and_pick_with_their_keys(cx: &mut TestAppContext) {
    let (a, b, c) = (repo_with(2), repo_with(2), repo_with(2));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    w.open_path(cx, c.root());
    let names = w.names(cx);
    assert_eq!(w.active(cx), Which::Repo(2));

    // Next wraps to the first tab, previous goes back; the keys do the same.
    w.run(cx, "global.next_tab");
    assert_eq!(w.active(cx), Which::Repo(0));
    w.run(cx, "global.prev_tab");
    assert_eq!(w.active(cx), Which::Repo(2));
    press(cx, w.window, "ctrl-pageup");
    assert_eq!(w.active(cx), Which::Repo(1));
    press(cx, w.window, "ctrl-pagedown");
    assert_eq!(w.active(cx), Which::Repo(2));

    // Move left and right: the order is the session's too.
    w.run(cx, "palette.move_repository_tab_false");
    assert_eq!(w.active(cx), Which::Repo(1));
    assert_eq!(
        w.names(cx),
        [names[0].clone(), names[2].clone(), names[1].clone()]
    );
    w.run(cx, "palette.move_repository_tab_true");
    assert_eq!(w.names(cx), names);
    w.run(cx, "palette.move_repository_tab_true");
    assert_eq!(w.names(cx), names, "already last: nothing moves");
    assert!(notice(cx).contains("last"), "{}", notice(cx));
    w.with(cx, |s, win, cx| s.move_tab(0, 2, win, cx));
    assert_eq!(
        w.names(cx),
        [names[1].clone(), names[2].clone(), names[0].clone()]
    );
    let session = w.shell.read_with(cx, |s, _| s.session().to_string());
    let stored = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(&w.prefs)),
        session,
    );
    assert_eq!(
        stored
            .tabs()
            .iter()
            .map(|t| name_for(&t.path))
            .collect::<Vec<_>>(),
        w.names(cx),
        "the order was saved"
    );

    // The tab list: every tab is in it, filtered as typed.
    let picker = w.with(cx, |s, win, cx| s.pick_tab(win, cx));
    assert_eq!(picker.read_with(cx, |p, _| p.rows().len()), 3);
    cx.update_window(w.window, |_, win, cx| {
        picker.update(cx, |p, cx| p.set_query(&names[1], win, cx))
    })
    .unwrap();
    assert_eq!(
        picker.read_with(cx, |p, _| p.rows()[0]
            .label
            .trim_start_matches(['\u{25cf}', ' '])
            .to_string()),
        names[1]
    );
    press(cx, w.window, "enter");
    assert_eq!(
        w.active(cx),
        Which::Repo(0),
        "choosing a row shows that tab"
    );

    // Close the current tab: asked first, then the neighbour takes over.
    w.run(cx, "global.close_tab");
    answer(cx, w.window, 1);
    assert_eq!(w.names(cx).len(), 3);
    w.run(cx, "global.close_tab");
    answer(cx, w.window, 0);
    assert_eq!(w.names(cx).len(), 2);
    assert_eq!(w.active(cx), Which::Repo(0));
}

#[gpui_kit::test]
fn the_tab_menu_has_the_terminal_uis_rows_and_runs_them(cx: &mut TestAppContext) {
    let (a, b) = (repo_with(2), repo_with(2));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    w.activate(cx, Which::Repo(0));
    w.run(cx, "global.tab_menu");
    let menu = w
        .shell
        .read_with(cx, |s, _| s.tab_menu().cloned())
        .expect("the menu opened");
    let labels = menu.read_with(cx, |m, _| m.labels());
    for wanted in [
        "New tab",
        "Close tab",
        "Close other tabs...",
        "Close tabs to the right...",
        "Add to favorites",
        "Copy path",
    ] {
        assert!(labels.iter().any(|l| l == wanted), "{wanted} in {labels:?}");
    }
    assert!(labels.iter().any(|l| l.contains("Sparse")), "{labels:?}");
    // The Sparse row runs: on a repository that is not the open one it says to switch to it first.
    let sparse = labels.iter().position(|l| l.contains("Sparse")).unwrap();
    assert!(menu.read_with(cx, |m, _| m.rows()[sparse].disabled.is_none()));
    // Escape closes it; the favorite row stars the repository.
    press(cx, w.window, "escape");
    assert!(w.shell.read_with(cx, |s, _| s.tab_menu().is_none()));
    w.run(cx, "global.tab_menu");
    let menu = w.shell.read_with(cx, |s, _| s.tab_menu().cloned()).unwrap();
    let fav = menu
        .read_with(cx, |m, _| m.labels())
        .iter()
        .position(|l| l == "Add to favorites")
        .unwrap();
    cx.update(|cx| menu.update(cx, |m, cx| m.activate(fav, cx)));
    cx.run_until_parked();
    let stored = SessionStore::new(Some(gitpoulpi_config::ConfigPaths::for_dir(&w.prefs)), "x");
    assert!(stored.favorites().contains(a.root()));
    // Close others asks, then leaves the one tab.
    w.run(cx, "palette.tab_menu_close_others");
    answer(cx, w.window, 0);
    assert_eq!(w.names(cx), [name_for(a.root())]);
}

#[gpui_kit::test]
fn the_session_remembers_tabs_order_and_the_active_tab_and_a_later_start_restores_them(
    cx: &mut TestAppContext,
) {
    let (a, b, c) = (repo_with(2), repo_with(2), repo_with(2));
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    // The common config: a start outside a repository opens the last tab.
    std::fs::write(
        dir.path().join("config.toml"),
        "[general]\nstartup_tab_outside_repo = \"last\"\n",
    )
    .unwrap();
    let first = Launch {
        repo: a.root().to_path_buf(),
        explicit_repo: true,
        ..Launch::default()
    };
    let w = launch_in(cx, first, dir);
    assert_eq!(w.names(cx), [name_for(a.root())]);
    w.open_path(cx, b.root());
    w.open_path(cx, c.root());
    w.activate(cx, Which::Repo(1));
    let all = w.names(cx);

    // A later start, outside any repository, on the same config: the tabs are back, in order, on the one
    // that was last on screen. Only that tab's workspace is built; the others cost nothing until shown.
    let later = Launch {
        repo: outside.path().to_path_buf(),
        ..Launch::default()
    };
    let (window, shell) = relaunch(cx, &w.prefs, later);
    cx.run_until_parked();
    assert_eq!(shell.read_with(cx, |s, _| s.tab_names()), all);
    assert_eq!(shell.read_with(cx, |s, _| s.active_tab()), Which::Repo(1));
    assert!(shell.read_with(cx, |s, _| s.workspace_at(1).is_some()));
    assert!(shell.read_with(cx, |s, _| s.workspace_at(0).is_none()
        && s.workspace_at(2).is_none()));
    // Showing a restored tab builds it and live data flows in.
    cx.update_window(window, |_, win, cx| {
        shell.update(cx, |s, cx| s.activate(Which::Repo(2), win, cx))
    })
    .unwrap();
    let ws = shell.read_with(cx, |s, _| s.workspace_at(2)).unwrap();
    wait_commits(cx, &ws, 2);
}

#[test]
fn a_start_follows_remember_tabs_and_the_startup_settings() {
    let (a, b) = (repo_with(2), repo_with(2));
    let dir = tempfile::tempdir().unwrap();
    let paths = gitpoulpi_config::ConfigPaths::for_dir(dir.path());
    let general = gitpoulpi_config::GeneralConfig::default();
    let launch_a = Launch {
        repo: a.root().to_path_buf(),
        explicit_repo: true,
        session: Some("s".into()),
        ..Launch::default()
    };
    let p = plan(Some(paths.clone()), &general, &launch_a);
    assert_eq!(p.start.as_deref(), Some(a.root()));
    // A second repository joins the same session; the next start brings both back.
    let launch_b = Launch {
        repo: b.root().to_path_buf(),
        explicit_repo: true,
        session: Some("s".into()),
        ..Launch::default()
    };
    let p = plan(Some(paths.clone()), &general, &launch_b);
    assert_eq!(p.tabs.len(), 2);
    assert_eq!(p.start.as_deref(), Some(b.root()));
    // With remember_tabs off a start keeps only what it was asked to open.
    let forgetful = gitpoulpi_config::GeneralConfig {
        remember_tabs: false,
        ..general.clone()
    };
    let p = plan(Some(paths.clone()), &forgetful, &launch_a);
    assert_eq!(p.tabs, [a.root().to_path_buf()]);
    // Outside a repository the default is the Home tab, with the remembered tabs behind it... unless the
    // session forgets them.
    let outside = tempfile::tempdir().unwrap();
    let nowhere = Launch {
        repo: outside.path().to_path_buf(),
        session: Some("s".into()),
        ..Launch::default()
    };
    let p = plan(Some(paths.clone()), &forgetful, &nowhere);
    assert!(p.start.is_none() && p.tabs.is_empty());
}

#[gpui_kit::test]
fn a_worktree_opens_in_its_own_tab_right_behind_its_repository_unless_grouping_is_off(
    cx: &mut TestAppContext,
) {
    for grouped in [true, false] {
        let (a, b) = (repo_with(2), repo_with(2));
        let wt_dir = tempfile::tempdir().unwrap();
        let wt = wt_dir.path().join("linked");
        a.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked",
            wt.to_str().unwrap(),
        ]);
        let dir = tempfile::tempdir().unwrap();
        if !grouped {
            std::fs::write(
                dir.path().join("config.toml"),
                "[general]\ngroup_worktree_tabs = false\n",
            )
            .unwrap();
        }
        let w = open_on_in(cx, a.root(), dir);
        w.open_path(cx, b.root());
        w.open_path(cx, &wt);
        let names = w.names(cx);
        let expected = if grouped {
            vec![name_for(a.root()), "linked".to_string(), name_for(b.root())]
        } else {
            vec![name_for(a.root()), name_for(b.root()), "linked".to_string()]
        };
        assert_eq!(names, expected, "grouped: {grouped}");
        let shown = w.active(cx);
        let ix = names.iter().position(|n| n == "linked").unwrap();
        assert_eq!(shown, Which::Repo(ix), "the worktree's tab is shown");
        // Asking again for the same folder shows its tab instead of opening a second one.
        w.activate(cx, Which::Repo(0));
        w.open_path(cx, &wt);
        assert_eq!(w.names(cx).len(), 3);
        assert_eq!(w.active(cx), Which::Repo(ix));
    }
}

#[gpui_kit::test]
fn every_tab_bar_position_is_honoured_and_a_crowded_bar_loses_no_tab(cx: &mut TestAppContext) {
    for (position, shown) in [("top", "Top"), ("bottom", "Bottom"), ("left", "Left")] {
        let a = repo_with(2);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("desktop.toml"),
            format!("[ui]\ntabs_position = \"{position}\"\n"),
        )
        .unwrap();
        // Twelve remembered repositories: more tabs than a window of the minimum size can show.
        let many: Vec<_> = (0..12)
            .map(|i| {
                let p = dir.path().join(format!("remembered-{i}"));
                std::fs::create_dir_all(p.join(".git")).unwrap();
                p
            })
            .collect();
        let store = SessionStore::new(
            Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
            "wide",
        );
        for p in &many {
            store.open(p, false);
        }
        let launch = Launch {
            repo: a.root().to_path_buf(),
            explicit_repo: true,
            session: Some("wide".into()),
            ..Launch::default()
        };
        let w = launch_in(cx, launch, dir);
        frames(cx, &w);
        let got = cx.update(|cx| format!("{:?}", Shell::tabs_position(cx)));
        assert_eq!(got, shown);
        // Thirteen tabs, none dropped: the row scrolls and the tab list has every one of them.
        assert_eq!(w.names(cx).len(), 13);
        let picker = w.with(cx, |s, win, cx| s.pick_tab(win, cx));
        assert_eq!(picker.read_with(cx, |p, _| p.rows().len()), 13);
        press(cx, w.window, "escape");
        w.activate(cx, Which::Home);
        frames(cx, &w);
        assert_eq!(w.active(cx), Which::Home);
    }
}

#[gpui_kit::test]
fn a_command_of_a_repository_on_the_home_tab_says_so(cx: &mut TestAppContext) {
    let a = repo_with(2);
    let w = open_on(cx, a.root());
    w.activate(cx, Which::Home);
    w.run(cx, "git_prefix.fetch_all");
    assert_eq!(notice(cx), msg::desktop::OPEN_A_REPOSITORY_FIRST.get());
    // The Home has no tab menu and cannot be closed.
    w.run(cx, "global.tab_menu");
    assert!(notice(cx).contains("Home"), "{}", notice(cx));
    w.run(cx, "global.close_tab");
    assert!(notice(cx).contains("Home"), "{}", notice(cx));
    assert_eq!(w.names(cx).len(), 1);
}

#[gpui_kit::test]
fn an_editor_and_a_merge_view_belong_to_their_tab(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::app::View;
    let (a, b) = (repo_with(2), repo_with(2));
    let w = open_on(cx, a.root());
    let ws_a = w.ws(cx, 0);
    wait_commits(cx, &ws_a, 2);
    w.open_path(cx, b.root());
    let ws_b = w.ws(cx, 1);
    wait_commits(cx, &ws_b, 2);
    w.activate(cx, Which::Repo(0));
    cx.update_window(w.window, |_, win, cx| {
        ws_a.update(cx, |ws, cx| {
            ws.open_view(View::Editor("f1.txt".into()), win, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert!(ws_a.read_with(cx, |ws, _| ws.view_open()));
    // The other tab shows its Log and has no view; coming back finds the editor where it was left.
    w.activate(cx, Which::Repo(1));
    assert!(!ws_b.read_with(cx, |ws, _| ws.view_open()));
    w.activate(cx, Which::Repo(0));
    assert!(ws_a.read_with(cx, |ws, _| ws.view_open()));
    assert!(ws_a.read_with(cx, |ws, _| ws.editor_view().is_some()));
}

/// The tab picker as the terminal UI's: `t` opens "Select Tab (shown/total)" with no placeholder, the tab
/// names only, a dot on the tab on screen (the highlighted row as it opens) and the key line under the list;
/// Alt+Down moves the highlighted tab one place right (the highlight follows it), Enter shows it.
#[gpui_kit::test]
fn the_tab_picker_is_the_terminal_uis_and_alt_down_reorders(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::commands::picker;
    let (a, b, c) = (repo_with(2), repo_with(2), repo_with(2));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    w.open_path(cx, c.root());
    let names = w.names(cx);
    let paths = w.paths(cx);
    w.activate(cx, Which::Repo(1));
    frames(cx, &w);
    press(cx, w.window, "t");
    let p = cx
        .update(|cx| picker::current(cx))
        .expect("t opens the tab picker");
    let (title, rows, sel, hint) = p.read_with(cx, |p, _| {
        (
            p.title_text(),
            p.rows()
                .iter()
                .map(|r| (r.label.to_string(), r.shortcut.to_string()))
                .collect::<Vec<_>>(),
            p.selected_index(),
            p.footer_text().map(|s| s.to_string()),
        )
    });
    assert_eq!(title, msg::overlays::select_tab_title(3, 3));
    assert_eq!(
        rows,
        vec![
            (format!("  {}", names[0]), String::new()),
            (format!("\u{25cf} {}", names[1]), String::new()),
            (format!("  {}", names[2]), String::new()),
        ],
        "the names, a dot on the tab on screen, no path"
    );
    assert_eq!(sel, 1, "the tab on screen is highlighted");
    assert_eq!(
        hint.as_deref(),
        Some(msg::overlays::TAB_PICKER_HINT.get()),
        "the key line"
    );
    // Alt+Down on another row than the tab on screen: that row's tab moves right, the highlight follows.
    press(cx, w.window, "up");
    press(cx, w.window, "alt-down");
    assert_eq!(
        w.paths(cx),
        [paths[1].clone(), paths[0].clone(), paths[2].clone()],
        "the highlighted tab moved, not the one on screen"
    );
    assert_eq!(p.read_with(cx, |p, _| p.selected_index()), 1);
    press(cx, w.window, "alt-up");
    assert_eq!(w.paths(cx), paths);
    assert_eq!(p.read_with(cx, |p, _| p.selected_index()), 0);
    press(cx, w.window, "enter");
    assert_eq!(
        w.active(cx),
        Which::Repo(0),
        "Enter shows the highlighted tab"
    );
}

/// `Ctrl+W` closes the tabs that are no repository too, as their cross does (the terminal UI closes the
/// Radar, Workspaces, Release notes and New tabs with no question): each goes and the window is back on Home,
/// and the repository tab stays.
#[gpui_kit::test]
fn ctrl_w_closes_the_radar_workspaces_notes_and_new_tabs(cx: &mut TestAppContext) {
    let a = repo_with(2);
    let w = open_on(cx, a.root());
    let names = w.names(cx);

    w.with(cx, |s, win, cx| s.open_radar(win, cx));
    assert_eq!(w.active(cx), Which::Radar);
    press(cx, w.window, "ctrl-w");
    assert!(
        !dialog_open(cx, w.window),
        "the Radar tab closes with no question"
    );
    assert!(
        w.shell.read_with(cx, |s, _| !s.radar_tab_visible()),
        "the Radar tab is gone"
    );
    assert_eq!(w.active(cx), Which::Home);

    w.with(cx, |s, win, cx| s.open_workspaces(win, cx));
    assert_eq!(w.active(cx), Which::Workspaces);
    press(cx, w.window, "ctrl-w");
    assert!(!dialog_open(cx, w.window));
    assert!(
        w.shell.read_with(cx, |s, _| !s.workspaces_tab_visible()),
        "the Workspaces tab is gone"
    );
    assert_eq!(w.active(cx), Which::Home);

    w.with(cx, |s, win, cx| s.open_notes(win, cx));
    assert_eq!(w.active(cx), Which::Notes);
    press(cx, w.window, "ctrl-w");
    assert!(!dialog_open(cx, w.window));
    assert_eq!(w.active(cx), Which::Home, "the Release notes tab is gone");

    w.activate(cx, Which::Repo(0));
    w.with(cx, |s, win, cx| s.new_tab(win, cx));
    assert!(w.shell.read_with(cx, |s, _| s.new_tab_open()));
    press(cx, w.window, "ctrl-w");
    assert!(!dialog_open(cx, w.window));
    assert!(
        w.shell.read_with(cx, |s, _| !s.new_tab_open()),
        "the New tab is gone"
    );
    assert_eq!(w.active(cx), Which::Repo(0), "back on the tab before it");

    assert_eq!(w.names(cx), names, "no repository tab closed");
}
