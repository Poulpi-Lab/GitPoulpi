//! Headless tests of the Home tab on the real main window: its sections over the session's tabs, favorites and
//! recent list, the search, the keyboard, opening a repository from a row and from a typed path with
//! completion, cloning from a local bare repository and init. Fixture repositories and a temporary config
//! directory; no visible window and no network.

mod tabs_common;

use std::path::Path;

use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::path_dialog;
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
fn a_typed_path_completes_and_opens_its_repository(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let parent = repo.root().parent().unwrap().to_path_buf();
    let w = open_on(cx, repo.root());
    let other = repo_with(2);
    let prefix = format!("{}/", other.root().parent().unwrap().display());
    let _ = parent;
    let name = name_for(other.root());
    w.with(cx, |s, win, cx| s.browse(win, cx));
    let view = cx
        .update(|cx| path_dialog::current(cx))
        .expect("the dialog opened");
    // Typing a prefix lists the folders it can continue, repositories marked.
    cx.update_window(w.window, |_, win, cx| {
        view.update(cx, |v, cx| {
            v.set_text(&format!("{prefix}{}", &name[..4]), win, cx)
        })
    })
    .unwrap();
    wait_until(cx, "the completions", |cx| {
        view.read_with(cx, |v, _| v.completions().iter().any(|e| e.name == name))
    });
    assert!(view.read_with(cx, |v, _| v
        .completions()
        .iter()
        .find(|e| e.name == name)
        .unwrap()
        .is_repo));
    // Tab takes the only candidate (or what they share) into the field; Enter opens what is typed.
    press(cx, w.window, "tab");
    let text = view.read_with(cx, |v, cx| v.text(cx));
    assert!(text.ends_with(&format!("{name}/")), "{text}");
    cx.update_window(w.window, |_, win, cx| {
        view.update(cx, |v, cx| {
            v.set_text(other.root().to_str().unwrap(), win, cx);
            v.submit(win, cx)
        })
    })
    .unwrap();
    wait_until(cx, "the repository's tab", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 2
    });
    assert_eq!(w.names(cx)[1], name);
    // A folder that is no repository is refused with its reason, the dialog stays.
    let plain = tempfile::tempdir().unwrap();
    w.with(cx, |s, win, cx| s.browse(win, cx));
    let view = cx.update(|cx| path_dialog::current(cx)).unwrap();
    cx.update_window(w.window, |_, win, cx| {
        view.update(cx, |v, cx| {
            v.set_text(plain.path().to_str().unwrap(), win, cx);
            v.submit(win, cx)
        })
    })
    .unwrap();
    if gitpoulpi_desktop::daemon::find_root(plain.path()).is_none() {
        assert!(view.read_with(cx, |v, _| v.error().is_some()));
    }
}

#[gpui_kit::test]
fn a_clone_from_a_local_bare_repository_runs_as_a_job_and_opens_in_a_tab(cx: &mut TestAppContext) {
    let (_keep, bare) = bare_remote();
    let (w, _o) = home_with(cx, &[], &[]);
    let dest_parent = tempfile::tempdir().unwrap();
    w.run(cx, "global.clone");
    type_into(cx, w.window, 0, bare.to_str().unwrap());
    type_into(cx, w.window, 1, dest_parent.path().to_str().unwrap());
    // Refused until the entry is usable: a relative folder.
    type_into(cx, w.window, 1, "relative");
    submit(cx, w.window);
    assert!(form_error(cx).is_some());
    type_into(cx, w.window, 1, dest_parent.path().to_str().unwrap());
    submit(cx, w.window);
    let dest = dest_parent.path().join("remote");
    wait_until(cx, "the clone's tab", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1
    });
    assert!(dest.join(".git").exists() && dest.join("f1.txt").exists());
    assert_eq!(w.names(cx), ["remote".to_string()]);
    assert_eq!(w.active(cx), Which::Repo(0));
    assert!(notice(cx).contains("cloned") || !notice(cx).is_empty());
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 2);
    // The destination is not empty any more: a second clone there is refused before it is sent.
    w.run(cx, "global.clone");
    type_into(cx, w.window, 0, bare.to_str().unwrap());
    type_into(cx, w.window, 1, dest_parent.path().to_str().unwrap());
    submit(cx, w.window);
    assert!(form_error(cx).is_some());
}

#[gpui_kit::test]
fn the_clone_form_offers_sparse_checkout_and_refuses_it_without_directories(
    cx: &mut TestAppContext,
) {
    let (_keep, bare) = bare_remote();
    let (w, _o) = home_with(cx, &[], &[]);
    let dest_parent = tempfile::tempdir().unwrap();
    w.run(cx, "global.clone");
    type_into(cx, w.window, 0, bare.to_str().unwrap());
    type_into(cx, w.window, 1, dest_parent.path().to_str().unwrap());
    let f = form(cx);
    let labels: Vec<String> = f.read_with(cx, |f, _| {
        f.spec()
            .fields
            .iter()
            .map(|field| format!("{field:?}"))
            .collect()
    });
    assert!(
        labels.iter().any(|l| l.contains("Sparse checkout")),
        "the form has the Sparse checkout box: {labels:?}"
    );
    f.update(cx, |f, cx| f.set_check(4, true, cx));
    submit(cx, w.window);
    let why = form_error(cx).expect("a sparse clone without directories is refused");
    assert!(!why.is_empty(), "{why}");
    type_into(cx, w.window, 5, "f1.txt");
    submit(cx, w.window);
    assert!(
        !dialog_open(cx, w.window),
        "the directories make it valid: the form went through"
    );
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
                window,
                cx,
            )
        })
    })
    .unwrap();
    cx.run_until_parked();
    type_into(cx, w.window, 1, dest_parent.path().to_str().unwrap());
    submit(cx, w.window);
    // The clone ends in a tab, and the new-branch prompt of the carried action opens on it.
    wait_until(cx, "the new-branch prompt", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 1 && dialog_open(cx, w.window)
    });
    let name = form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string());
    assert_eq!(name, "7-from-radar");
}

#[gpui_kit::test]
fn browse_puts_the_chosen_folder_into_the_clone_and_init_forms(cx: &mut TestAppContext) {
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
    // `Ctrl+B` is the registry's `dialog.browse`: the clone form's "where to" field takes the folder.
    w.run(cx, "global.clone");
    w.run(cx, "dialog.browse");
    let at = form(cx).read_with(cx, |f, cx| f.values(cx).text(1).to_string());
    assert_eq!(at, chosen.path().to_string_lossy());
    assert_eq!(*wanted.borrow(), [true], "a folder was asked for");
    // The Init form's first field is its parent folder.
    press(cx, w.window, "escape");
    w.run(cx, "palette.create_repository");
    w.run(cx, "dialog.browse");
    let at = form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string());
    assert_eq!(at, chosen.path().to_string_lossy());
}

#[gpui_kit::test]
fn the_clone_sources_list_the_accounts_repositories_and_put_the_chosen_url_back(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_config::{ConnectedUser, Integration, IntegrationKind};
    use gitpoulpi_desktop::commands::picker;
    use gitpoulpi_link::hosting_task::fake::{project, FakeFactory};
    use std::sync::Arc;
    let (w, _o) = home_with(cx, &[], &[]);
    let mut profile = Integration::new(
        "corp",
        IntegrationKind::GitlabSelfManaged,
        "https://gitlab.example.com",
    );
    profile.user = Some(ConnectedUser {
        login: "me".into(),
        name: String::new(),
        id: String::new(),
    });
    let mut factory = FakeFactory::new();
    factory.projects = vec![project("g/alpha"), project("g/beta")];
    cx.update(|cx| {
        gitpoulpi_desktop::hosting::testing::install(
            Arc::new(factory),
            Arc::new(move || vec![profile.clone()]),
            cx,
        )
    });
    w.run(cx, "global.clone");
    type_into(cx, w.window, 0, "typed-so-far");
    // `Alt+S` (the registry's `dialog.sources`) lists the URL form and the connected account.
    w.run(cx, "dialog.sources");
    let labels = |cx: &mut TestAppContext| -> Vec<String> {
        let p = cx.update(|cx| picker::current(cx)).expect("a list is open");
        p.read_with(cx, |p, _| {
            p.rows().iter().map(|r| r.label.to_string()).collect()
        })
    };
    let sources = labels(cx);
    assert!(
        sources[0].contains("URL") && sources[1].contains("GitLab"),
        "{sources:?}"
    );
    let pick = |cx: &mut TestAppContext, text: &str| {
        let p = cx.update(|cx| picker::current(cx)).expect("a list is open");
        cx.update_window(w.window, |_, window, cx| {
            p.update(cx, |p, cx| p.set_query(text, window, cx));
            p.update(cx, |p, cx| p.confirm(window, cx))
        })
        .unwrap();
        cx.run_until_parked();
    };
    pick(cx, "GitLab");
    wait_until(cx, "the repositories", |cx| {
        labels(cx).iter().any(|l| l == "g/beta")
    });
    pick(cx, "g/beta");
    // The Clone form is back with the repository's URL.
    wait_until(cx, "the clone form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    let url = form(cx).read_with(cx, |f, cx| f.values(cx).text(0).to_string());
    assert_eq!(url, "https://gitlab.example.com/g/beta.git");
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
