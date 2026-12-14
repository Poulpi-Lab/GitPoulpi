//! Headless tests of the Home tab on the real main window: its sections over the session's tabs, favorites and
//! recent list, the search, the keyboard, opening a repository from a row and from a typed path with
//! completion, cloning from a local bare repository and init. Fixture repositories and a temporary config
//! directory; no visible window and no network.

use crate::tabs_common;

use std::path::Path;

use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::store::{name_for, SessionStore};
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::panels::home::model::{Row, Section};
use gitpoulpi_desktop::panels::home::HomeOp;
use gpui_kit::{AppContext as _, TestAppContext};
use tabs_common::*;

fn fake_repo(parent: &Path, name: &str) -> std::path::PathBuf {
    let p = parent.join(name);
    std::fs::create_dir_all(p.join(".git")).unwrap();
    p
}

/// A start outside any repository on a config folder that remembers `tabs`, with `fav` starred.
fn home_with(cx: &mut TestAppContext, tabs: &[&Path], fav: &[&Path]) -> (Win, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
        "home",
    );
    for t in tabs {
        store.open(t, false);
    }
    for f in fav {
        store.toggle_favorite(f);
    }
    let outside = tempfile::tempdir().unwrap();
    let w = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some("home".into()),
            ..Launch::default()
        },
        dir,
    );
    (w, outside)
}

fn section_names(cx: &mut TestAppContext, w: &Win, s: Section) -> Vec<String> {
    let home = w.shell.read_with(cx, |sh, _| sh.home().clone());
    home.read_with(cx, |h, _| {
        h.model
            .section_repos(s)
            .iter()
            .map(|&i| h.model.repos[i].name.clone())
            .collect()
    })
}

#[gpui_kit::test]
fn the_home_lists_the_session_favorites_and_recent_and_the_keys_act_on_the_selected_row(
    cx: &mut TestAppContext,
) {
    let work = tempfile::tempdir().unwrap();
    let (a, b, c) = (
        fake_repo(work.path(), "alpha"),
        fake_repo(work.path(), "beta"),
        fake_repo(work.path(), "gamma"),
    );
    let (w, _o) = home_with(cx, &[&a, &b], &[&c]);
    assert_eq!(
        w.active(cx),
        Which::Home,
        "a start outside a repository opens the Home"
    );
    frames(cx, &w);
    assert_eq!(section_names(cx, &w, Section::Open), ["alpha", "beta"]);
    assert_eq!(section_names(cx, &w, Section::Favorites), ["gamma"]);
    assert_eq!(
        section_names(cx, &w, Section::All),
        ["alpha", "beta", "gamma"]
    );

    let home = w.shell.read_with(cx, |s, _| s.home().clone());
    // The search filters every section; Escape-free: an empty query brings everything back.
    home.update(cx, |h, cx| {
        h.model.set_query("gam");
        cx.notify();
    });
    assert_eq!(section_names(cx, &w, Section::Open), Vec::<String>::new());
    assert_eq!(
        home.read_with(cx, |h, _| h.model.selected_repo().unwrap().name.clone()),
        "gamma"
    );
    home.update(cx, |h, cx| {
        h.model.set_query("");
        cx.notify();
    });

    // Down moves through the rows; `f` stars the selected repository, `x` forgets or closes.
    let first = home.read_with(cx, |h, _| h.model.selected_repo().unwrap().name.clone());
    assert_eq!(first, "alpha");
    press(cx, w.window, "down");
    assert_eq!(
        home.read_with(cx, |h, _| h.model.selected_repo().unwrap().name.clone()),
        "beta"
    );
    press(cx, w.window, "f");
    assert_eq!(section_names(cx, &w, Section::Favorites), ["gamma", "beta"]);
    press(cx, w.window, "f");
    assert_eq!(section_names(cx, &w, Section::Favorites), ["gamma"]);
    // Folding: the section header takes the selection.
    w.run(cx, "home.collapse_all");
    assert_eq!(home.read_with(cx, |h, _| h.model.rows().len()), 4);
    w.run(cx, "home.expand_all");
}

#[gpui_kit::test]
fn a_row_opens_a_repository_in_a_tab_and_a_second_press_switches_to_it(cx: &mut TestAppContext) {
    let (a, b) = (repo_with(2), repo_with(2));
    let (w, _o) = home_with(cx, &[], &[a.root(), b.root()]);
    let home = w.shell.read_with(cx, |s, _| s.home().clone());
    assert_eq!(w.names(cx).len(), 0);
    // Select the favorite `a` and open it with Enter.
    let target = name_for(a.root());
    let ix = home
        .read_with(cx, |h, _| {
            h.model.rows().iter().position(|r| matches!(r, Row::Repo { section: Section::Favorites, repo } if h.model.repos[*repo].name == target))
        })
        .unwrap();
    home.update(cx, |h, _| h.model.selected = ix);
    press(cx, w.window, "enter");
    wait_until(cx, "the tab", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
    assert_eq!(w.active(cx), Which::Repo(0));
    assert_eq!(w.names(cx), std::slice::from_ref(&target));
    // New tab: the Home with a clean search; Escape on the empty search returns to the tab.
    w.run(cx, "global.new_tab");
    assert_eq!(w.active(cx), Which::Home);
    press(cx, w.window, "escape");
    assert_eq!(w.active(cx), Which::Repo(0));
    // The Home row of an open repository switches instead of opening twice.
    w.run(cx, "global.home");
    home.update(cx, |h, _| h.model.selected = ix);
    w.with(cx, |s, win, cx| {
        s.home()
            .update(cx, |h, cx| h.run(HomeOp::OpenSelected, win, cx))
    });
    assert_eq!(w.names(cx).len(), 1, "no second tab");
    assert_eq!(w.active(cx), Which::Repo(0), "the open one is shown");
}

#[gpui_kit::test]
fn a_clone_the_radar_asked_for_runs_its_action_in_the_new_tab(cx: &mut TestAppContext) {
    use gitpoulpi_link::radar::pending::Pending;
    let (_keep, bare) = bare_remote();
    let (w, _o) = home_with(cx, &[], &[]);
    let dest_parent = tempfile::tempdir().unwrap();
    let url = bare.to_str().unwrap().to_string();
    cx.update_window(w.window, |_, window, cx| {
        w.shell.update(cx, |s, cx| {
            s.clone_dialog_then(
                &url,
                Pending::StartWork {
                    branch: "7-from-radar".into(),
                },
                ("", "", String::new()),
                window,
                cx,
            )
        })
    })
    .unwrap();
    cx.run_until_parked();
    let view = cx
        .update(|cx| gitpoulpi_desktop::clone_view::current(cx))
        .expect("the Clone dialog is open on the URL");
    assert_eq!(view.read_with(cx, |v, cx| v.values(cx).0), url);
    let at = dest_parent.path().to_str().unwrap().to_string();
    cx.update_window(w.window, |_, win, cx| {
        view.update(cx, |v, cx| {
            v.set_where(&at, win, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(w.window, |_, win, cx| {
        view.update(cx, |v, cx| v.submit(win, cx))
    })
    .unwrap();
    // The clone ends in a tab, and the new-branch prompt of the carried action opens on it.
    wait_until(cx, "the new-branch prompt", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1 && dialog_open(cx, w.window)
    });
    let name = form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string());
    assert_eq!(name, "7-from-radar");
}

#[gpui_kit::test]
fn browse_puts_the_chosen_folder_into_the_init_form(cx: &mut TestAppContext) {
    use std::rc::Rc;
    let (w, _o) = home_with(cx, &[], &[]);
    let chosen = tempfile::tempdir().unwrap();
    let path = chosen.path().to_path_buf();
    let wanted = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = wanted.clone();
    cx.update(|cx| {
        cx.set_global(gitpoulpi_desktop::form_dialog::Chooser(Rc::new(
            move |dirs| {
                seen.borrow_mut().push(dirs);
                Some(path.clone())
            },
        )))
    });
    // `Ctrl+B` is the registry's `dialog.browse`: the Init form's first field is its parent folder.
    w.run(cx, "palette.create_repository");
    w.run(cx, "dialog.browse");
    let at = form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string());
    assert_eq!(at, chosen.path().to_string_lossy());
    assert_eq!(*wanted.borrow(), [true], "a folder was asked for");
}

#[gpui_kit::test]
fn init_makes_a_repository_with_the_chosen_branch_and_opens_it(cx: &mut TestAppContext) {
    let (w, _o) = home_with(cx, &[], &[]);
    let parent = tempfile::tempdir().unwrap();
    w.run(cx, "palette.create_repository");
    type_into(cx, w.window, 0, parent.path().to_str().unwrap());
    type_into(cx, w.window, 1, "fresh");
    type_into(cx, w.window, 2, "trunk");
    submit(cx, w.window);
    let path = parent.path().join("fresh");
    wait_until(cx, "the new tab", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
    assert!(path.join(".git").exists());
    let head = std::fs::read_to_string(path.join(".git/HEAD")).unwrap();
    assert!(head.contains("trunk"), "{head}");
    assert_eq!(w.names(cx), ["fresh".to_string()]);
}

/// Down in the search puts the keyboard on the list's first repository; with nothing found the search keeps
/// it. Up on the list's first row goes back to the search with its text selected, so what comes next
/// replaces it (pasted: the headless window feeds this field as the paste test does). Real keys.
///
/// Falsified: without the search's Down arm the keyboard stays in the search; with Down not moving the
/// selection it stays on the last row; without the Up arm Up stays in the list; without `select_all` the
/// paste is added to `a`.
#[gpui_kit::test]
fn down_and_up_cross_between_the_search_and_the_list(cx: &mut TestAppContext) {
    let work = tempfile::tempdir().unwrap();
    let (a, b) = (
        fake_repo(work.path(), "alpha"),
        fake_repo(work.path(), "beta"),
    );
    let (w, _o) = home_with(cx, &[&a, &b], &[]);
    frames(cx, &w);
    let home = w.shell.read_with(cx, |s, _| s.home().clone());
    let searching = |cx: &mut TestAppContext| {
        cx.update_window(w.window, |_, win, cx| home.read(cx).search_focused(win, cx))
            .unwrap()
    };
    let paste = |cx: &mut TestAppContext, text: &str| {
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.into())));
        press(cx, w.window, "ctrl-v");
        cx.run_until_parked();
    };
    let query = |cx: &mut TestAppContext| home.read_with(cx, |h, _| h.model.query.clone());
    cx.update_window(w.window, |_, win, cx| {
        home.update(cx, |h, cx| h.focus_search(win, cx))
    })
    .unwrap();
    cx.run_until_parked();
    // Nothing found: Down keeps the keyboard in the search.
    paste(cx, "zzz");
    press(cx, w.window, "down");
    assert!(searching(cx), "no repository to land on");
    press(cx, w.window, "ctrl-a");
    paste(cx, "a");
    assert_eq!(query(cx), "a");
    // The selection elsewhere: Down must bring it to the first repository.
    home.update(cx, |h, _| h.model.selected = h.model.rows().len() - 1);
    press(cx, w.window, "down");
    assert!(!searching(cx), "Down leaves the search");
    let (selected, first) = home.read_with(cx, |h, _| (h.model.selected, h.model.first_repo_row()));
    assert_eq!(Some(selected), first, "on the first repository");
    // Up to the first row, then Up there: back in the search.
    while home.read_with(cx, |h, _| h.model.selected) > 0 {
        press(cx, w.window, "up");
        assert!(!searching(cx));
    }
    press(cx, w.window, "up");
    assert!(searching(cx), "Up on the first row goes back to the search");
    paste(cx, "beta");
    assert_eq!(query(cx), "beta", "the text was replaced");
}
