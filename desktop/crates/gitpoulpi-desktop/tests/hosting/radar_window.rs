//! Headless tests of the Radar tab on the real main window: opening and closing the tab, the groups the
//! shared model builds from the (fake) hosting answers, the keys, the row menu, pin and snooze, the
//! filters, opening a repository, and the host writes with their confirmations. A fake hosting factory and
//! a fixed preparation stand in for the network and the repositories' own state, a recorder for the
//! programs a click would start; a temporary config folder and fixture repositories, no socket, no token,
//! no visible window.

use crate::tabs_common;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gitpoulpi_app::features;
use gitpoulpi_config::{ConfigPaths, ConnectedUser, Integration, IntegrationKind};
use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::store::SessionStore;
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::commands::file_ops;
use gitpoulpi_desktop::panels::radar::acts::{HostAct, HostCall};
use gitpoulpi_desktop::panels::radar::state::Wiring;
use gitpoulpi_desktop::panels::radar::{HostRunner, Pick, RadarView, TestWiring};
use gitpoulpi_hosting::{IssueSummary, PullRequestState, ResolveRemote};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::fake::{issue, pr, FakeFactory};
use gitpoulpi_link::hosting_task::{unix_now, HostingRequest, IssueView, PrView};
use gitpoulpi_link::radar::model::{Heading, Row, View};
use gitpoulpi_link::radar::worker::{Prepare, Prepared};
use gitpoulpi_session::{IssuesSource, RadarState};
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use tabs_common::*;

/// The program launcher is one per process: the tests that record it run one at a time.
static LAUNCHER: Mutex<()> = Mutex::new(());

struct Fixed(HashMap<PathBuf, Prepared>);

impl Prepare for Fixed {
    fn prepare(&self, repo: &Path) -> Prepared {
        self.0.get(repo).cloned().expect("a prepared repository")
    }
}

fn profile() -> Integration {
    let mut i = Integration::new(
        "corp",
        IntegrationKind::GitlabSelfManaged,
        "https://gitlab.example.com",
    );
    i.user = Some(ConnectedUser {
        login: "me".into(),
        name: String::new(),
        id: String::new(),
    });
    i
}

fn prepared(name: &str) -> Prepared {
    let source = IssuesSource {
        integration: "corp".into(),
        project: format!("g/{name}"),
        filter: None,
    };
    Prepared {
        request: HostingRequest {
            remotes: vec![ResolveRemote::new(
                "origin",
                format!("https://gitlab.example.com/g/{name}.git"),
            )],
            integrations: vec![profile()],
            override_id: None,
            head_branch: None,
            pr_view: PrView::Open,
            issue_view: IssueView::Open,
            issues_source: Some(source.clone()),
            pulls_source: Some(source),
            repo_root: PathBuf::new(),
        },
        cache: None,
    }
}

/// The window with the Radar wired to fakes, over two fixture repositories (`alpha`, `beta`): each lists
/// request 1 (someone else's, asking for the user's review), request 2 (the user's own), request 3 (a
/// draft) and issue 9 (assigned to the user).
struct Fix {
    w: Win,
    repos: Vec<FixtureRepo>,
    calls: Arc<Mutex<Vec<HostCall>>>,
    opened: Arc<Mutex<Vec<Vec<String>>>>,
    dir: PathBuf,
    _serial: std::sync::MutexGuard<'static, ()>,
}

fn fixture(cx: &mut TestAppContext) -> Fix {
    let serial = LAUNCHER.lock().unwrap_or_else(|e| e.into_inner());
    let cfg = tempfile::tempdir().unwrap();
    let dir = cfg.path().to_path_buf();
    gitpoulpi_config::set_list_in_file(&dir.join("config.toml"), "integrations", &[profile()])
        .unwrap();
    let repos = vec![repo_with(2), repo_with(2)];
    let names = ["alpha", "beta"];
    let store = SessionStore::new(Some(ConfigPaths::for_dir(&dir)), "radar");
    for r in &repos {
        store.open(r.root(), false);
    }
    let outside = gitpoulpi_testkit::process_tempdir().unwrap();
    let w = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some("radar".into()),
            ..Launch::default()
        },
        cfg,
    );
    std::mem::forget(outside);
    let mut factory = FakeFactory::new();
    let mut one = pr(1, "feature", PullRequestState::Open);
    one.review_requested = true;
    let mut two = pr(2, "mine", PullRequestState::Open);
    two.author = "me".into();
    let mut three = pr(3, "wip", PullRequestState::Draft);
    three.title = "Draft change".into();
    factory.prs = vec![one, two, three];
    let mut nine: IssueSummary = issue(9);
    nine.assignees = vec!["me".into()];
    factory.issues = vec![nine];
    let prepare = Fixed(
        repos
            .iter()
            .zip(names)
            .map(|(r, n)| (r.root().to_path_buf(), prepared(n)))
            .collect(),
    );
    let calls = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&calls);
    let runner: HostRunner = Arc::new(move |call| {
        recorded.lock().unwrap().push(call.clone());
        Ok(())
    });
    let opened = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&opened);
    file_ops::set_spawner(move |argv, _| {
        seen.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    cx.update(|cx| {
        cx.set_global(TestWiring {
            wiring: Some(Wiring {
                factory: Arc::new(factory),
                prepare: Some(Arc::new(prepare)),
                now: unix_now,
            }),
            runner: Some(runner),
        })
    });
    Fix {
        w,
        repos,
        calls,
        opened,
        dir,
        _serial: serial,
    }
}

/// Opens the Radar and waits for the hosts' answers.
fn open_radar(cx: &mut TestAppContext, f: &Fix) -> Entity<RadarView> {
    f.w.run(cx, "global.radar");
    assert_eq!(f.w.active(cx), Which::Radar);
    let view = radar(cx, f);
    wait_items(cx, &view, 8);
    view
}

fn radar(cx: &mut TestAppContext, f: &Fix) -> Entity<RadarView> {
    f.w.shell
        .read_with(cx, |s, _| s.radar().cloned())
        .expect("the Radar view")
}

/// Polls the worker until the board has `n` items and nothing is running: a folder scan that lands late
/// clears the answers and asks again, so the round alone being over is not enough.
fn wait_items(cx: &mut TestAppContext, view: &Entity<RadarView>, n: usize) {
    wait_until(cx, "the Radar's items", |cx| {
        view.update(cx, |v, _| {
            v.tick();
            v.model.board.items.len() == n && !v.model.busy()
        })
    });
}

fn headings(cx: &mut TestAppContext, view: &Entity<RadarView>) -> Vec<String> {
    view.read_with(cx, |v, _| {
        v.model
            .rows
            .iter()
            .filter_map(|r| match r {
                Row::Heading(h, n) => Some(format!(
                    "{}:{n}",
                    gitpoulpi_desktop::panels::radar::labels::heading_title(*h)
                )),
                _ => None,
            })
            .collect()
    })
}

/// The labels (`!1`, `#9`) and repositories of the item rows, in order.
fn items(cx: &mut TestAppContext, view: &Entity<RadarView>) -> Vec<String> {
    view.read_with(cx, |v, _| {
        v.model
            .rows
            .iter()
            .filter_map(|r| match r {
                Row::Item(i) => {
                    v.model.board.items.get(*i).map(|it| {
                        format!("{} {}", it.host_project.trim_start_matches("g/"), it.label)
                    })
                }
                _ => None,
            })
            .collect()
    })
}

/// Selects the row of the item `repo label` (`alpha !1`).
fn select(cx: &mut TestAppContext, view: &Entity<RadarView>, what: &str) {
    let ix = view.read_with(cx, |v, _| {
        v.model.rows.iter().position(|r| match r {
            Row::Item(i) => v.model.board.items.get(*i).is_some_and(|it| {
                format!("{} {}", it.host_project.trim_start_matches("g/"), it.label) == what
            }),
            _ => false,
        })
    });
    let ix = ix.unwrap_or_else(|| panic!("{what} is listed"));
    view.update(cx, |v, cx| {
        v.model.selected = ix;
        cx.notify();
    });
}

fn dialog_open(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) -> bool {
    use gpui_kit::component::WindowExt as _;
    cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
}

fn question_title(cx: &mut TestAppContext) -> String {
    cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("a question")
        .read_with(cx, |q, _| q.spec().title.clone())
}

fn state(f: &Fix) -> RadarState {
    RadarState::load(&RadarState::file_in(&f.dir))
}

#[gpui_kit::test]
fn alt_r_opens_the_radar_with_its_groups_and_the_tab_closes_and_reopens(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    assert!(f.w.shell.read_with(cx, |s, _| s.radar_tab_visible()));
    let view = open_radar(cx, &f);
    let heads = headings(cx, &view);
    assert_eq!(
        heads,
        [
            format!("{}:2", msg::radar::HEADING_REVIEW.get()),
            format!("{}:2", msg::radar::HEADING_MINE.get()),
            format!("{}:2", msg::radar::HEADING_OTHER.get()),
            format!("{}:2", msg::radar::HEADING_ISSUES_ASSIGNED.get()),
        ],
        "the groups, in the model's order, with their counts"
    );
    let notes = view.read_with(cx, |v, _| v.model.notes.len());
    assert_eq!(notes, 0, "linked repositories say nothing about themselves");
    // Esc is Back: the Home. The tab stays.
    press(cx, f.w.window, "escape");
    assert_eq!(f.w.active(cx), Which::Home);
    assert!(f.w.shell.read_with(cx, |s, _| s.radar_tab_visible()));
    // Closing the tab drops the view and the closed mark persists for the session.
    f.w.run(cx, "global.radar");
    f.w.run(cx, "palette.radar_close_tab");
    assert_eq!(f.w.active(cx), Which::Home);
    assert!(f.w.shell.read_with(cx, |s, _| s.radar().is_none()));
    assert!(!f.w.shell.read_with(cx, |s, _| s.radar_tab_visible()));
    let store = SessionStore::new(Some(ConfigPaths::for_dir(&f.dir)), "radar");
    assert!(store.radar_closed(), "kept across restarts");
    // Opening it again reopens the tab.
    f.w.run(cx, "global.radar");
    assert_eq!(f.w.active(cx), Which::Radar);
    assert!(!store.radar_closed());
}

#[gpui_kit::test]
fn the_radar_is_gated_by_the_feature_setting(cx: &mut TestAppContext) {
    let f = fixture(cx);
    features::install_radar_enabled_local(false);
    assert!(!f.w.shell.read_with(cx, |s, _| s.radar_tab_visible()));
    f.w.run(cx, "global.radar");
    assert_eq!(f.w.active(cx), Which::Home, "off: no tab, nothing fetched");
    assert!(f.w.shell.read_with(cx, |s, _| s.radar().is_none()));
    features::install_radar_enabled_local(true);
    f.w.run(cx, "global.radar");
    assert_eq!(f.w.active(cx), Which::Radar);
}

/// Down in the filter puts the keyboard on the list's first row; Up on that first row goes back to the
/// filter with its text selected, so what is typed replaces it (here pasted: a headless window takes no
/// typed text into this field, so it is fed as the paste test below feeds it). Real keys on the window.
///
/// Falsified: with Down handing the keyboard over without moving the selection, it stays on the last row;
/// without the Up arm Up stays in the list; without its `select_all` the pasted `draft` is added to
/// `draft change`.
#[gpui_kit::test]
fn down_and_up_cross_between_the_filter_and_the_list(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    let focused = |cx: &mut TestAppContext| {
        w.update(cx, |_, win, cx| view.read(cx).filter_focused(win, cx))
            .unwrap()
    };
    let paste = |cx: &mut TestAppContext, text: &str| {
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.into())));
        press(cx, w, "ctrl-v");
        g::settle(cx, w);
    };
    let query = |cx: &mut TestAppContext| view.read_with(cx, |v, _| v.model.query.clone());
    // `/` focuses the filter. A title, as the filter is fuzzy on the (random) folder names too.
    press(cx, w, "/");
    g::settle(cx, w);
    // Nothing listed: Down keeps the keyboard in the filter.
    paste(cx, "qqqzzzxxx");
    press(cx, w, "down");
    assert!(focused(cx), "no row to land on");
    press(cx, w, "ctrl-a");
    paste(cx, "draft change");
    let mut got = items(cx, &view);
    got.sort();
    assert_eq!(got, ["alpha !3", "beta !3"]);
    // The selection far from the top: Down must bring it to the first row.
    view.update(cx, |v, _| v.model.selected = v.model.rows.len() - 1);
    press(cx, w, "down");
    assert!(!focused(cx), "Down leaves the filter");
    let (selected, first) = view.read_with(cx, |v, _| (v.model.selected, v.model.first_stop()));
    assert_eq!(Some(selected), first, "on the first row");
    press(cx, w, "up");
    assert!(focused(cx), "Up on the first row goes back to the filter");
    paste(cx, "draft");
    assert_eq!(query(cx), "draft", "the text was replaced");
}

#[gpui_kit::test]
fn the_keys_move_fold_open_and_pin(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    view.update(cx, |v, _| v.model.selected = 0);
    press(cx, f.w.window, "down");
    assert_eq!(view.read_with(cx, |v, _| v.model.selected), 1);
    press(cx, f.w.window, "up");
    assert_eq!(view.read_with(cx, |v, _| v.model.selected), 0);
    // Space folds the group of the selected row and unfolds it again.
    let all = items(cx, &view).len();
    press(cx, f.w.window, "space");
    assert_eq!(items(cx, &view).len(), all - 2, "the group is folded");
    assert!(
        view.read_with(cx, |v, _| v.model.folded.contains(&Heading::Group(
            gitpoulpi_link::radar::model::Group::NeedsReview
        )))
    );
    press(cx, f.w.window, "space");
    assert_eq!(items(cx, &view).len(), all);

    // `o` opens the page on the host.
    select(cx, &view, "alpha !1");
    press(cx, f.w.window, "o");
    {
        let opened = f.opened.lock().unwrap();
        let last = opened.last().expect("the browser was asked");
        assert!(
            last.iter().any(|a| a.contains("merge_requests/1")),
            "{last:?}"
        );
    }
    // `p` pins and unpins; the pin is kept in radar.toml.
    press(cx, f.w.window, "p");
    assert_eq!(
        headings(cx, &view)[0].split(':').next().unwrap(),
        msg::radar::HEADING_PINNED.get()
    );
    assert_eq!(state(&f).pins.len(), 1);
    press(cx, f.w.window, "p");
    assert_eq!(state(&f).pins.len(), 0);

    // Enter on a cloned row opens its repository in a tab.
    select(cx, &view, "beta !2");
    press(cx, f.w.window, "enter");
    wait_until(cx, "the repository tab", |cx| {
        f.w.shell.read_with(cx, |s, _| s.tab_count()) >= 1
            && matches!(f.w.active(cx), Which::Repo(_))
    });
    let names = f.w.names(cx);
    assert!(names.iter().any(|n| {
        f.repos[1]
            .root()
            .file_name()
            .is_some_and(|b| b.to_string_lossy() == *n)
    }));
}

#[gpui_kit::test]
fn snoozing_hides_the_item_until_it_is_unsnoozed(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    select(cx, &view, "alpha !2");
    press(cx, f.w.window, "z");
    assert_eq!(
        view.read_with(cx, |v, _| v.combo.as_ref().map(|c| c.rows.len())),
        Some(gitpoulpi_session::SnoozeFor::ALL.len()),
        "the durations are listed"
    );
    press(cx, f.w.window, "enter");
    assert!(view.read_with(cx, |v, _| v.combo.is_none()));
    assert!(!items(cx, &view).contains(&"alpha !2".to_string()));
    assert_eq!(view.read_with(cx, |v, _| v.model.board.snoozed.len()), 1);
    assert_eq!(state(&f).snoozes.len(), 1, "kept in radar.toml");
    // The Snoozed view lists it; `u` brings it back.
    view.update(cx, |v, _| v.model.set_view(View::Snoozed));
    select(cx, &view, "alpha !2");
    press(cx, f.w.window, "u");
    assert_eq!(state(&f).snoozes.len(), 0);
    view.update(cx, |v, _| v.model.set_view(View::All));
    assert!(items(cx, &view).contains(&"alpha !2".to_string()));
}

#[gpui_kit::test]
fn the_lists_and_the_filter_narrow_the_rows(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    // `v` opens the list of views under its field; the close key closes it.
    press(cx, f.w.window, "v");
    assert!(view.read_with(cx, |v, _| v.combo.is_some()));
    press(cx, f.w.window, "escape");
    assert!(
        view.read_with(cx, |v, _| v.combo.is_none()),
        "the close key closes it"
    );
    // Choosing Issues with the keys: Down to it, Enter.
    press(cx, f.w.window, "v");
    let at = View::ALL.iter().position(|v| *v == View::Issues).unwrap();
    let from = View::ALL.iter().position(|v| *v == View::All).unwrap();
    for _ in from..at {
        press(cx, f.w.window, "down");
    }
    press(cx, f.w.window, "enter");
    cx.run_until_parked();
    let mut shown = items(cx, &view);
    shown.sort();
    assert_eq!(shown, ["alpha #9", "beta #9"]);
    assert_eq!(
        view.read_with(cx, |v, _| v.current_label(Pick::View)),
        msg::radar::VIEW_ISSUES.get()
    );
    view.update(cx, |v, _| v.model.set_view(View::All));
    // The filter text: fuzzy on repository (the checkout's folder name, random in a fixture), number and
    // title, so the query is a title no random folder name can complete.
    view.update(cx, |v, _| v.model.set_query("draft change"));
    let mut got = items(cx, &view);
    got.sort();
    assert_eq!(got, ["alpha !3", "beta !3"]);
    view.update(cx, |v, _| v.model.set_query(""));
    // Show: only what is mine.
    view.update(cx, |v, _| {
        v.model.set_who(gitpoulpi_link::radar::model::Who::Mine)
    });
    let mut mine = items(cx, &view);
    mine.sort();
    assert_eq!(mine, ["alpha !2", "beta !2"]);
}

#[gpui_kit::test]
fn the_row_menu_lists_the_rows_and_runs_one(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    select(cx, &view, "alpha !1");
    press(cx, f.w.window, ".");
    let labels = view.read_with(cx, |v, _| v.menu.as_ref().map(|m| m.labels()));
    let labels = labels.expect("the menu opened");
    assert_eq!(labels[0], msg::radar::ACT_OPEN_BROWSER.get());
    assert!(labels
        .iter()
        .any(|l| l.starts_with(msg::radar::ACT_MERGE.get())));
    assert!(labels.iter().any(|l| l == msg::radar::ACT_PIN.get()));
    // The rows that need the repository's tab are there and enabled.
    let disabled = view.read_with(cx, |v, _| {
        v.menu.as_ref().unwrap().entries.iter().any(|e| {
            matches!(
                e,
                gitpoulpi_desktop::panels::radar::menu::Entry::Disabled { why, .. }
                    if why.contains("terminal app") || why.contains("not available yet")
            )
        })
    });
    assert!(
        !disabled,
        "every row of a cloned request runs on the desktop"
    );
    // Escape closes it; Enter runs the selected row (Open in Browser).
    press(cx, f.w.window, "escape");
    assert!(view.read_with(cx, |v, _| v.menu.is_none()));
    assert_eq!(
        f.w.active(cx),
        Which::Radar,
        "Esc closed the menu, not the tab"
    );
    press(cx, f.w.window, ".");
    assert!(
        view.read_with(cx, |v, _| v.menu.is_some()),
        "the menu key reopens it"
    );
    let before = f.opened.lock().unwrap().len();
    press(cx, f.w.window, "enter");
    assert!(view.read_with(cx, |v, _| v.menu.is_none()));
    assert_eq!(f.opened.lock().unwrap().len(), before + 1);
}

#[gpui_kit::test]
fn merge_close_and_ready_ask_first_and_call_the_host_once(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    select(cx, &view, "alpha !1");
    // Merge asks, naming the request; Cancel calls nothing.
    press(cx, f.w.window, "m");
    assert!(dialog_open(cx, f.w.window), "Merge asks first");
    let title = question_title(cx);
    assert!(title.contains("!1"), "{title}");
    let last = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap()
        .read_with(cx, |q, _| q.spec().choices.len());
    answer(cx, f.w.window, last - 1);
    assert!(f.calls.lock().unwrap().is_empty(), "Cancel changes nothing");
    // A method called once.
    press(cx, f.w.window, "m");
    answer(cx, f.w.window, 0);
    wait_until(cx, "the host call", |_| !f.calls.lock().unwrap().is_empty());
    {
        let calls = f.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert!(matches!(calls[0].act, HostAct::Merge(_)));
        assert_eq!((calls[0].project.as_str(), calls[0].number), ("g/alpha", 1));
        assert_eq!(calls[0].host_id, "corp");
    }
    // Close asks too (destructive answer first).
    wait_until(cx, "the lists again", |cx| {
        view.update(cx, |v, _| {
            v.tick();
            !v.model.in_flight && !v.acting
        })
    });
    select(cx, &view, "beta #9");
    press(cx, f.w.window, "x");
    assert!(dialog_open(cx, f.w.window), "Close asks first");
    answer(cx, f.w.window, 0);
    wait_until(cx, "the second call", |_| {
        f.calls.lock().unwrap().len() == 2
    });
    let calls = f.calls.lock().unwrap();
    assert_eq!(calls[1].act, HostAct::Close);
    assert!(!calls[1].pr, "an issue closes as an issue");
    drop(calls);
    // A draft cannot be merged: no question, the reason on the status line. Mark as ready asks nothing
    // (it is reversible on the host) and calls it.
    select(cx, &view, "alpha !3");
    press(cx, f.w.window, "m");
    assert!(!dialog_open(cx, f.w.window));
    assert_eq!(notice(cx), msg::radar::WHY_MERGE_DRAFT.get());
    press(cx, f.w.window, "y");
    assert!(!dialog_open(cx, f.w.window), "ready asks nothing");
    wait_until(cx, "the ready call", |_| f.calls.lock().unwrap().len() == 3);
    let calls = f.calls.lock().unwrap();
    assert_eq!((calls[2].act, calls[2].number), (HostAct::Ready, 3));
}

#[gpui_kit::test]
fn the_palette_gates_the_row_commands_and_check_out_opens_the_repositorys_tab(
    cx: &mut TestAppContext,
) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    // Closed Radar: a row command answers why.
    f.w.run(cx, "palette.radar_act_pin");
    assert!(
        notice(cx).contains(msg::palette::WHY_RADAR_CLOSED.get()),
        "{}",
        notice(cx)
    );
    let view = open_radar(cx, &f);
    select(cx, &view, "alpha !1");
    // Check out opens the repository's tab, where the request's branch is checked out once its lists are in.
    press(cx, f.w.window, "c");
    wait_until(cx, "the repository tab", |cx| {
        matches!(f.w.active(cx), Which::Repo(_))
    });
    f.w.run(cx, "global.radar");
    assert_eq!(f.w.active(cx), Which::Radar);
    // The palette's own row runs the same action as the key.
    f.w.run(cx, "palette.radar_act_pin");
    assert_eq!(state(&f).pins.len(), 1);
    // Refresh asks the hosts again.
    f.w.run(cx, "palette.radar_refresh");
    wait_items(cx, &view, 8);
}

#[gpui_kit::test]
fn the_review_opens_in_the_radar_not_in_the_browser_and_the_palette_closes_it(
    cx: &mut TestAppContext,
) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    // A request of an account-wide row goes the way its profile's `review_mode` says (the terminal's rule):
    // `api` reads it through the host in the Radar tab.
    mark_account_rows(cx, &view);
    gitpoulpi_link::radar::account_fs::set_review_mode(
        &f.dir,
        "corp",
        gitpoulpi_config::RemoteReviewMode::Api,
    )
    .unwrap();
    select(cx, &view, "alpha !1");
    let before = f.opened.lock().unwrap().len();
    press(cx, f.w.window, "e");
    cx.run_until_parked();
    let target = view.read_with(cx, |v, cx| v.review().map(|r| r.read(cx).target().clone()));
    let target = target.expect("the review is hosted in the Radar tab");
    assert_eq!((target.project.as_str(), target.number), ("g/alpha", 1));
    assert_eq!(target.iid_label, "!1");
    assert_eq!(f.opened.lock().unwrap().len(), before, "not the browser");
    assert_eq!(f.w.active(cx), Which::Radar);
    assert!(!notice(cx).starts_with("To do"), "{}", notice(cx));
    // The palette's review rows act on it (the fake host has no review to read: the view says so).
    f.w.run(cx, "palette.review_refresh");
    f.w.run(cx, "palette.review_close");
    assert!(view.read_with(cx, |v, _| v.review().is_none()));
    // Esc on the list closes nothing but the review; the same key opens it again.
    select(cx, &view, "alpha !1");
    f.w.run(cx, "palette.radar_act_review");
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |v, _| v.review().is_some()),
        "the palette row opens it too"
    );
}

#[gpui_kit::test]
fn the_conversation_opens_in_the_radar_and_the_palette_closes_it(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    select(cx, &view, "alpha !1");
    let before = f.opened.lock().unwrap().len();
    press(cx, f.w.window, "i");
    cx.run_until_parked();
    let target = view.read_with(cx, |v, cx| v.item().map(|i| i.read(cx).target().clone()));
    let target = target.expect("the conversation is hosted in the Radar tab");
    assert_eq!((target.project.as_str(), target.key.number), ("g/alpha", 1));
    assert_eq!(f.opened.lock().unwrap().len(), before, "not the browser");
    assert_eq!(f.w.active(cx), Which::Radar);
    f.w.run(cx, "palette.item_close");
    assert!(view.read_with(cx, |v, _| v.item().is_none()));
}

#[gpui_kit::test]
fn the_metadata_pickers_open_on_a_row_of_the_radar_and_know_what_a_row_cannot_take(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::meta::view::{self, Status};
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    select(cx, &view, "alpha !1");
    f.w.run(cx, "palette.radar_act_edit_assignees");
    let picker = cx
        .update(|cx| view::current(cx))
        .expect("the picker of the row");
    assert!(
        picker.read_with(cx, |p, _| p.caption().contains("!1")),
        "it edits the selected row"
    );
    // The fake host of this fixture has no list of people: the picker says so instead of hanging.
    // (The Radar owns the process-wide waker in this binary: the picker is drained by hand.)
    wait_until(cx, "the host's answer", |cx| {
        picker.update(cx, |p, cx| p.drain(cx));
        picker.read_with(cx, |p, _| p.status() != &Status::Loading)
    });
    assert!(matches!(
        picker.read_with(cx, |p, _| p.status().clone()),
        Status::Failed(_)
    ));
    assert!(dialog_open(cx, f.w.window));
    cx.update_window(f.w.window, |_, w, cx| {
        use gpui_kit::component::WindowExt as _;
        w.close_dialog(cx)
    })
    .unwrap();
    // Reviewers are asked of a request: on an issue the row says so.
    select(cx, &view, "alpha #9");
    f.w.run(cx, "palette.radar_act_edit_reviewers");
    assert!(!dialog_open(cx, f.w.window));
    assert_eq!(notice(cx), msg::radar::MSG_NOT_PR.get());
}

#[gpui_kit::test]
fn the_columns_are_sized_by_palette_and_keys_and_kept_in_radar_toml(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::panels::radar::columns::Col;
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    // Pick starts on the repository column; the palette row widens it by one key step.
    f.w.run(cx, "palette.radar_column_pick");
    assert_eq!(view.read_with(cx, |v, _| v.col_pick), Some(Col::Repo));
    // An automatic width is the widest entry's (the terminal's rule), so the step is counted from it.
    let auto = view.read_with(cx, |v, _| v.model.width_of(Col::Repo));
    assert!(auto > 0);
    f.w.run(cx, "palette.radar_column_wider");
    assert_eq!(state(&f).columns.repo, Some((auto + 2) as u16));
    // While a column is picked the bare keys size it, Pick moves on, `0` resets.
    press(cx, f.w.window, "]");
    assert_eq!(state(&f).columns.repo, Some((auto + 4) as u16));
    press(cx, f.w.window, "[");
    press(cx, f.w.window, "[");
    assert_eq!(state(&f).columns.repo, Some(auto as u16));
    f.w.run(cx, "palette.radar_column_pick");
    assert_eq!(view.read_with(cx, |v, _| v.col_pick), Some(Col::Branches));
    press(cx, f.w.window, "0");
    assert!(state(&f).columns.is_auto());
    // Fit all sizes only where the automatic width does not show the content.
    f.w.run(cx, "palette.radar_column_fit_all");
    let sized = state(&f).columns;
    assert!(
        sized.repo.is_none() && sized.age.is_none(),
        "short entries stay automatic: {sized:?}"
    );
    // Esc leaves the column mode first, the Radar stays.
    press(cx, f.w.window, "escape");
    assert_eq!(view.read_with(cx, |v, _| v.col_pick), None);
    assert_eq!(f.w.active(cx), Which::Radar);
}

/// Makes every row an account-wide one (its request goes by the profile's review mode).
fn mark_account_rows(cx: &mut TestAppContext, view: &Entity<RadarView>) {
    view.update(cx, |v, _| {
        for it in v.model.board.items.iter_mut() {
            it.integration = "corp".into();
        }
    });
}

// ---- the layout and the gestures, against the terminal UI's ---------------------------------------------

use crate::gesture_common as g;
use gitpoulpi_desktop::panels::radar::columns::CELL_PX;
use gpui_kit::{px, size};

fn resize(cx: &mut TestAppContext, f: &Fix, w: f32, h: f32) {
    let v = gpui_kit::VisualTestContext::from_window(f.w.window, cx);
    v.simulate_resize(size(px(w), px(h)));
    v.run_until_parked();
    g::settle(cx, f.w.window);
}

/// A real click on the middle of the element drawn with `debug_selector` `sel`.
fn click(cx: &mut TestAppContext, w: gpui_kit::AnyWindowHandle, sel: &str) {
    let at = g::centre(cx, w, sel);
    g::click_at(cx, w, at, Default::default());
}

/// The row offset of the item `repo label`.
fn row_of(cx: &mut TestAppContext, view: &Entity<RadarView>, what: &str) -> usize {
    select(cx, view, what);
    view.read_with(cx, |v, _| v.model.selected)
}

#[gpui_kit::test]
fn the_title_line_the_comboboxes_and_the_filter_sit_where_the_terminal_puts_them(
    cx: &mut TestAppContext,
) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let _view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    let cell = CELL_PX;
    // The title line: Refresh, then Back at the right edge, one cell in; the same line.
    let back = g::bounds(cx, w, "radar-back");
    let refresh = g::bounds(cx, w, "radar-refresh");
    assert_eq!(back.origin.y, refresh.origin.y);
    assert!(refresh.right() < back.origin.x, "Refresh is left of Back");
    let cells = (1920.0 / cell).floor();
    assert!(
        (f32::from(back.right()) - (cells - 1.0) * cell).abs() < 1.5,
        "Back ends one cell before the edge: {back:?}"
    );
    // The four comboboxes in one line below the (blank) second line: Scope, View, Show, Profile.
    let fields: Vec<_> = ["radar-scope", "radar-view", "radar-who", "radar-profile"]
        .iter()
        .map(|s| g::bounds(cx, w, s))
        .collect();
    for pair in fields.windows(2) {
        assert!(pair[0].right() < pair[1].origin.x, "left to right");
        assert_eq!(pair[0].origin.y, pair[1].origin.y);
    }
    let line = f32::from(back.size.height);
    assert!(
        f32::from(fields[0].origin.y - back.origin.y) >= 2.0 * line - 1.0,
        "a blank line sits between the title line and the comboboxes"
    );
    // Wide: every field is 30 cells (the terminal's cap).
    for b in &fields {
        assert!((f32::from(b.size.width) - 30.0 * cell).abs() < 1.5, "{b:?}");
    }
    // The filter is the next line, from the third cell; the column titles after the status line.
    let filter = g::bounds(cx, w, "radar-filter");
    assert!(filter.origin.y > fields[0].origin.y);
    assert!((f32::from(filter.origin.x) - 3.0 * cell).abs() < 1.5);
    let titles = g::bounds(cx, w, "radar-columns");
    assert!(
        f32::from(titles.origin.y - filter.origin.y) >= 2.0 * line - 1.0,
        "the status line sits between the filter and the column titles"
    );
}

#[gpui_kit::test]
fn a_row_has_the_terminals_columns_in_its_order_and_a_narrow_window_drops_them_in_its_order(
    cx: &mut TestAppContext,
) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    let ix = row_of(cx, &view, "alpha !1");
    resize(cx, &f, 1920.0, 1200.0);
    let left = |cx: &mut TestAppContext, sel: String| f32::from(g::bounds(cx, w, &sel).origin.x);
    // Repository, Branches, `#` (label and marks), Title, Author, Age, Actions, then the menu button.
    let repo = left(cx, format!("radar-repo-{ix}"));
    let branches = left(cx, format!("radar-branches-{ix}"));
    let num = left(cx, format!("radar-num-{ix}"));
    let title = left(cx, format!("radar-title-{ix}"));
    let author = left(cx, format!("radar-author-{ix}"));
    let age = left(cx, format!("radar-age-{ix}"));
    let primary = left(cx, format!("radar-act-{ix}-0"));
    let menu = left(cx, format!("radar-menu-btn-{ix}"));
    assert!(
        repo < branches && branches < num && num < title && title < author && author < age,
        "{repo} {branches} {num} {title} {author} {age}"
    );
    assert!(age < primary && primary < menu, "{age} {primary} {menu}");
    // The terminal's cells: the repository starts at cell 5.
    assert!((repo - 5.0 * CELL_PX).abs() < 1.5);
    // The column titles sit over the same cells (the header's repository title and the row's repository).
    assert!((left(cx, "radar-col-0".into()) - repo).abs() < 1.5);
    assert!((left(cx, "radar-col-1".into()) - branches).abs() < 1.5);
    // Narrow: the author and the age go first (they need 60 and 40 cells of room).
    resize(cx, &f, 400.0, 900.0);
    assert!(!g::drawn(cx, w, &format!("radar-author-{ix}")), "no author");
    assert!(!g::drawn(cx, w, &format!("radar-age-{ix}")), "no age");
    assert!(
        g::drawn(cx, w, &format!("radar-title-{ix}")),
        "the title stays"
    );
    assert!(
        g::drawn(cx, w, &format!("radar-menu-btn-{ix}")),
        "the menu stays"
    );
    assert!(g::bounds(cx, w, &format!("radar-menu-btn-{ix}")).right() <= px(400.5));
    // The four comboboxes never vanish.
    for s in ["radar-scope", "radar-view", "radar-who", "radar-profile"] {
        assert!(g::drawn(cx, w, s), "{s} stays at 400 px");
    }
}

#[gpui_kit::test]
fn a_combobox_opens_under_its_field_picks_by_click_and_closes_by_a_click_away(
    cx: &mut TestAppContext,
) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    let field = g::bounds(cx, w, "radar-view");
    g::click_at(cx, w, field.center(), Default::default());
    assert!(
        view.read_with(cx, |v, _| v.combo.is_some()),
        "the click opens it"
    );
    let list = g::bounds(cx, w, "radar-combo-list");
    assert_eq!(
        list.origin.x, field.origin.x,
        "hangs from the field's left edge"
    );
    assert!(list.origin.y >= field.bottom() - px(1.0), "under the field");
    // A click on the field again closes it and does not reopen it.
    g::click_at(cx, w, field.center(), Default::default());
    assert!(view.read_with(cx, |v, _| v.combo.is_none()));
    // Open, choose "Issues" by clicking its row.
    g::click_at(cx, w, field.center(), Default::default());
    let n = View::ALL.iter().position(|v| *v == View::Issues).unwrap();
    let row = g::centre(cx, w, &format!("radar-combo-row-{n}"));
    g::click_at(cx, w, row, Default::default());
    assert!(
        view.read_with(cx, |v, _| v.combo.is_none()),
        "a pick closes it"
    );
    let mut shown = items(cx, &view);
    shown.sort();
    assert_eq!(shown, ["alpha #9", "beta #9"]);
    assert_eq!(
        view.read_with(cx, |v, _| v.current_label(Pick::View)),
        msg::radar::VIEW_ISSUES.get()
    );
    // A click away closes without a choice.
    g::click_at(cx, w, field.center(), Default::default());
    assert!(view.read_with(cx, |v, _| v.combo.is_some()));
    click(cx, w, "radar-list");
    assert!(view.read_with(cx, |v, _| v.combo.is_none()));
    assert_eq!(
        view.read_with(cx, |v, _| v.current_label(Pick::View)),
        msg::radar::VIEW_ISSUES.get(),
        "nothing was picked"
    );
    // `P` opens the Profile list from the keyboard, Esc closes it.
    press(cx, w, "P");
    assert!(view.read_with(cx, |v, _| v.combo.is_some()));
    press(cx, w, "escape");
    assert!(view.read_with(cx, |v, _| v.combo.is_none()));
}

#[gpui_kit::test]
fn the_star_menu_button_and_title_buttons_do_what_their_keys_do(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    let ix = row_of(cx, &view, "alpha !2");
    // The star: a click pins, the row moves to the Pinned group.
    click(cx, w, &format!("radar-pin-{ix}"));
    assert_eq!(state(&f).pins.len(), 1);
    assert_eq!(
        headings(cx, &view)[0].split(':').next().unwrap(),
        msg::radar::HEADING_PINNED.get()
    );
    // The menu button opens the row's menu; a grayed row names its reason in its label and is consumed.
    let ix = row_of(cx, &view, "alpha !2");
    click(cx, w, &format!("radar-menu-btn-{ix}"));
    let menu = view
        .read_with(cx, |v, _| v.menu.clone())
        .expect("the row's menu");
    assert!(
        menu.labels().iter().any(|l| l.contains(" (")),
        "a grayed host row with its reason: {:?}",
        menu.labels()
    );
    press(cx, w, "escape");
    assert!(view.read_with(cx, |v, _| v.menu.is_none()));
    // Refresh asks again (the same words as `r`).
    click(cx, w, "radar-refresh");
    assert_eq!(
        view.read_with(cx, |v, _| v.model.message.clone()),
        Some(msg::hosting_ui::REFRESHING.get().to_string())
    );
    // Back goes to the Home tab.
    click(cx, w, "radar-back");
    assert_ne!(f.w.active(cx), Which::Radar);
}

/// "refreshing..." is the message of the moment, not a state: the next key or click ends it, as the terminal
/// UI's `on_key` and `click` do (it used to stay until a row's action said something else).
///
/// Falsified: without the clearing on a key and a click, the message stays (red).
#[gpui_kit::test]
fn the_refreshing_message_ends_with_the_next_key_or_click(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    let message = |cx: &mut TestAppContext| view.read_with(cx, |v, _| v.model.message.clone());
    let refreshing = Some(msg::hosting_ui::REFRESHING.get().to_string());
    click(cx, w, "radar-refresh");
    assert_eq!(message(cx), refreshing);
    press(cx, w, "down");
    assert_eq!(message(cx), None, "a key ends it");
    press(cx, w, "r");
    assert_eq!(
        message(cx),
        refreshing,
        "the key that says it says it again"
    );
    let ix = row_of(cx, &view, "alpha !2");
    click(cx, w, &format!("radar-row-{ix}"));
    assert_eq!(message(cx), None, "a click ends it");
}

#[gpui_kit::test]
fn a_column_boundary_is_dragged_to_size_and_double_clicked_to_fit_and_a_title_right_click_offers_the_fit(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::panels::radar::columns::Col;
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    let auto = view.read_with(cx, |v, _| v.model.width_of(Col::Repo));
    let handle = g::centre(cx, w, "radar-divider-0");
    let to = gpui_kit::point(handle.x + px(3.0 * CELL_PX), handle.y);
    g::drag(cx, w, handle, to);
    assert_eq!(
        state(&f).columns.repo,
        Some((auto + 3) as u16),
        "three cells wider, kept"
    );
    // A double click on the boundary fits the column again (automatic when it already shows everything).
    g::settle(cx, w);
    let handle = g::centre(cx, w, "radar-divider-0");
    g::double_click_at(cx, w, handle);
    assert_eq!(state(&f).columns.repo, None);
    // A right click on a title opens the menu with the column's fit row and the fit of all.
    let at = g::centre(cx, w, "radar-col-0");
    g::right_click_at(cx, w, at);
    let menu = view
        .read_with(cx, |v, _| v.menu.clone())
        .expect("the header menu");
    assert_eq!(menu.title, msg::commit_column::COLUMNS_MENU_TITLE.get());
    assert_eq!(
        menu.labels(),
        [
            msg::log_draw::column_menu_fit(Col::Repo.name()),
            msg::log_draw::COLUMN_MENU_FIT_ALL.get().to_string()
        ]
    );
}

#[gpui_kit::test]
fn the_filter_line_takes_the_keyboard_on_slash_and_gives_it_back_on_escape(
    cx: &mut TestAppContext,
) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    press(cx, w, "/");
    g::settle(cx, w);
    assert!(
        view.read_with(cx, |v, _| v.input_focused),
        "`/` focuses the filter"
    );
    view.update(cx, |v, _| v.model.set_query("draft"));
    press(cx, w, "escape");
    g::settle(cx, w);
    assert!(
        !view.read_with(cx, |v, _| v.input_focused),
        "Esc leaves the field"
    );
    // j and k move like the arrows.
    view.update(cx, |v, _| {
        v.model.set_query("");
        v.model.selected = 0;
    });
    press(cx, w, "j");
    assert_eq!(view.read_with(cx, |v, _| v.model.selected), 1);
    press(cx, w, "k");
    assert_eq!(view.read_with(cx, |v, _| v.model.selected), 0);
}

#[gpui_kit::test]
fn a_review_of_an_account_row_asks_how_and_a_scope_row_opens_its_own_repository(
    cx: &mut TestAppContext,
) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    // A request of the scope's own repository: `e` opens that repository (its window reviews it).
    select(cx, &view, "alpha !1");
    press(cx, w, "e");
    wait_until(cx, "the repository tab", |cx| {
        matches!(f.w.active(cx), Which::Repo(_))
    });
    f.w.run(cx, "global.radar");
    assert_eq!(f.w.active(cx), Which::Radar);
    // An account-wide row with the default `ask` mode: the question, with the local clone and the API.
    mark_account_rows(cx, &view);
    select(cx, &view, "alpha !1");
    press(cx, w, "e");
    g::settle(cx, w);
    assert!(g::drawn(cx, w, "radar-ask"), "the question is on screen");
    let rows = view.read_with(cx, |v, _| v.asking_ways());
    assert_eq!(rows, ["l", "a"], "a clone is known: local, then the API");
    // Esc cancels; the same key asks again; the Remember checkbox is clicked, then the API row.
    press(cx, w, "escape");
    assert!(!g::drawn(cx, w, "radar-ask"));
    press(cx, w, "e");
    click(cx, w, "radar-ask-remember");
    click(cx, w, "radar-ask-row-1");
    cx.run_until_parked();
    assert!(!g::drawn(cx, w, "radar-ask"), "a pick closes it");
    assert!(
        view.read_with(cx, |v, _| v.review().is_some()),
        "the API review is hosted in the Radar"
    );
    let mode = gitpoulpi_link::radar::account_fs::integration_in(&f.dir, "corp")
        .unwrap()
        .radar_options()
        .review_mode;
    assert_eq!(
        mode,
        gitpoulpi_config::RemoteReviewMode::Api,
        "remembered for the profile"
    );
}

/// Ctrl+V and Shift+Insert into the Radar's text filter (one line, control characters dropped) and into the
/// search line of an open combobox (`Combo::paste`).
#[gpui_kit::test]
fn the_filter_and_a_searchable_combobox_take_a_paste_on_one_line(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::panels::radar::combo::{Combo, ComboRow, Target};
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    let clip = |cx: &mut TestAppContext, text: &str| {
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.into())))
    };
    // The filter line (`/` focuses it): a paste with a line break and a bell is one clean line.
    press(cx, w, "/");
    g::settle(cx, w);
    clip(cx, "alp\r\nha\u{7}");
    press(cx, w, "ctrl-v");
    g::settle(cx, w);
    assert_eq!(view.read_with(cx, |v, _| v.model.query.clone()), "alpha");
    press(cx, w, "ctrl-a");
    clip(cx, "beta");
    press(cx, w, "shift-insert");
    g::settle(cx, w);
    assert_eq!(view.read_with(cx, |v, _| v.model.query.clone()), "beta");
    press(cx, w, "escape");
    view.update(cx, |v, _| v.model.set_query(""));

    // A combobox with a search line (more than seven rows): the paste narrows it; one without takes none.
    let rows = |n: usize| -> Vec<ComboRow> {
        (0..n)
            .map(|i| ComboRow {
                label: format!("name{i}"),
                value: format!("v{i}"),
                current: false,
                greyed: false,
            })
            .collect()
    };
    view.update(cx, |v, cx| {
        v.combo = Some(Combo::new(Target::Scope, rows(12)));
        cx.notify();
    });
    cx.update_window(w, |_, win, cx| {
        view.update(cx, |v, cx| v.focus_list(win, cx));
    })
    .unwrap();
    g::settle(cx, w);
    clip(cx, "name\n1\u{7}");
    press(cx, w, "ctrl-v");
    assert_eq!(
        view.read_with(cx, |v, _| v.combo.as_ref().unwrap().filter.clone()),
        "name1"
    );
    g::settle(cx, w);
    assert!(g::drawn(cx, w, "radar-combo-search"));
    press(cx, w, "shift-insert");
    assert_eq!(
        view.read_with(cx, |v, _| v.combo.as_ref().unwrap().filter.clone()),
        "name1name1"
    );
    view.update(cx, |v, cx| {
        v.combo = Some(Combo::new(Target::Scope, rows(3)));
        cx.notify();
    });
    press(cx, w, "ctrl-v");
    assert_eq!(
        view.read_with(cx, |v, _| v.combo.as_ref().unwrap().filter.clone()),
        "",
        "a short list has no search line"
    );
}

// ---- parity with the terminal UI's Radar: hints, headings, columns, the host questions, the conversation --

/// A hint row and an account job are named as the terminal UI names them: the host's name, not the
/// profile's id (`GitLab: list the requests...`, `GitLab: review requests turned on`).
#[test]
fn a_hint_row_names_the_host_as_the_terminal_does() {
    let plan = gitpoulpi_desktop::panels::radar::prepare::plan_of(vec![profile()], None);
    assert_eq!(
        plan.offers.len(),
        1,
        "the GitLab profile has no list on yet"
    );
    assert_eq!(plan.offers[0].label, "GitLab");
}

/// A heading's count is drawn after its title, never over it (a bold capital is wider than a cell); the
/// column titles are separated by a visible line at every boundary that can be dragged, as the terminal's `│`.
#[gpui_kit::test]
fn a_heading_count_follows_its_title_and_the_column_boundaries_are_drawn(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    let ix = view.read_with(cx, |v, _| {
        v.model
            .rows
            .iter()
            .position(|r| matches!(r, Row::Heading(..)))
            .expect("a heading")
    });
    let name = g::bounds(cx, w, &format!("radar-heading-name-{ix}"));
    let count = g::bounds(cx, w, &format!("radar-heading-count-{ix}"));
    assert!(
        count.origin.x >= name.right(),
        "the count starts after the title's end: {name:?} {count:?}"
    );
    let fills = g::fills(cx, w);
    for n in 0..5 {
        let line = g::bounds(cx, w, &format!("radar-divider-{n}-line"));
        assert!(
            fills
                .iter()
                .any(|p| g::within(&p.bounds, &line) || p.bounds == line),
            "the boundary {n} is drawn at rest: {line:?}"
        );
    }
}

/// On a tab with no repository the requests are "pull requests", as in the terminal UI, whatever the
/// repository shown before was linked to.
#[gpui_kit::test]
fn the_radar_says_pull_request_after_a_gitlab_repository(cx: &mut TestAppContext) {
    use gitpoulpi_link::radar::model::Group;
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    cx.update(|_| gitpoulpi_desktop::terminology::set_host(true));
    assert!(
        gitpoulpi_desktop::terminology::is_merge(),
        "a GitLab repository says merge"
    );
    let _view = open_radar(cx, &f);
    g::settle(cx, f.w.window);
    assert!(!gitpoulpi_desktop::terminology::is_merge());
    let mine = gitpoulpi_desktop::panels::radar::labels::heading_title(Heading::Group(Group::Mine));
    assert!(mine.to_lowercase().contains("pull"), "{mine}");
}

/// Merge asks with its methods as a column of answers, the first one focused (the terminal's stacked
/// `Confirm`); the click on the request's merge button opens it.
#[gpui_kit::test]
fn the_merge_question_is_a_column_of_answers_the_first_focused(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    select(cx, &view, "alpha !1");
    press(cx, w, "m");
    assert!(dialog_open(cx, w), "Merge asks first");
    g::settle(cx, w);
    let q = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("the question");
    assert_eq!(q.read_with(cx, |q, _| q.highlighted()), Some(0));
    let first = g::bounds(cx, w, "choice-0");
    let second = g::bounds(cx, w, "choice-1");
    assert!(second.origin.y > first.origin.y, "one under the other");
    assert_eq!(first.origin.x, second.origin.x);
}

/// The review question has the dialog's closing cross: a click on it closes the question.
#[gpui_kit::test]
fn the_review_question_closes_by_its_cross(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    mark_account_rows(cx, &view);
    select(cx, &view, "alpha !1");
    press(cx, w, "e");
    g::settle(cx, w);
    assert!(g::drawn(cx, w, "radar-ask"));
    click(cx, w, "radar-ask-close");
    g::settle(cx, w);
    assert!(!g::drawn(cx, w, "radar-ask"), "the cross closes it");
}

/// The conversation of a row is hosted inside the Radar, as the terminal UI does: the Radar's title line
/// (Refresh, Back) stays above it, its footer under it, the conversation in a frame between them.
#[gpui_kit::test]
fn the_conversation_of_a_row_is_framed_between_the_radars_title_and_footer(
    cx: &mut TestAppContext,
) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    select(cx, &view, "alpha !1");
    press(cx, w, "i");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.item().is_some()));
    g::settle(cx, w);
    let back = g::bounds(cx, w, "radar-back");
    let frame = g::bounds(cx, w, "radar-item-frame");
    let title = g::bounds(cx, w, "item-title");
    let footer = g::bounds(cx, w, "radar-activity");
    assert!(frame.origin.y >= back.bottom(), "under the title line");
    assert!(footer.origin.y >= frame.bottom(), "the footer under it");
    assert!(
        g::within(&title, &frame),
        "the conversation is inside the frame"
    );
}

/// `Ctrl+N` in the Radar shows the prefix's keys on the last line, in the warning colour, as the terminal
/// UI's Radar footer does; the next key ends the prefix and the keys come back.
/// Real gestures: the keystrokes on the window.
#[gpui_kit::test]
fn a_pending_key_prefix_shows_its_hint_on_the_radar_footer(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let footer = |cx: &mut TestAppContext| view.read_with(cx, |v, cx| v.footer_text(cx));
    assert_eq!(footer(cx), (msg::radar::HINT.get().to_string(), false));
    press(cx, f.w.window, "ctrl-n");
    let (text, news) = footer(cx);
    assert!(text.starts_with("Ctrl+N"), "{text}");
    assert!(news, "in the warning colour");
    press(cx, f.w.window, "escape");
    assert_eq!(footer(cx), (msg::radar::HINT.get().to_string(), false));
}

/// Ctrl+N on the Radar puts the terminal UI's lettered badges on its controls, in its order (the filter,
/// the combo fields, the check boxes, Refresh and Back, the visible headings), drawn on each control; a
/// letter then acts as a click on its control. Real gestures: the keystrokes on the window.
#[gpui_kit::test]
fn ctrl_n_letters_the_radar_controls_and_a_letter_acts(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::panels::radar::NavSpot;
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    assert!(view.read_with(cx, |v, cx| v.nav_badges(cx)).is_empty());
    press(cx, f.w.window, "ctrl-n");
    g::settle(cx, f.w.window);
    let badges = view.read_with(cx, |v, cx| v.nav_badges(cx));
    let spots: Vec<NavSpot> = badges.iter().map(|(_, s)| *s).collect();
    assert_eq!(
        &spots[..5],
        &[
            NavSpot::Filter,
            NavSpot::Scope,
            NavSpot::View,
            NavSpot::Who,
            NavSpot::Profile
        ],
        "{spots:?}"
    );
    assert!(
        spots.iter().any(|s| matches!(s, NavSpot::Heading(_))),
        "{spots:?}"
    );
    // Each badge is painted, the filter's inside the filter field.
    for (c, _) in &badges {
        assert!(
            g::drawn(cx, f.w.window, &format!("nav-badge-{c}")),
            "badge {c}"
        );
    }
    let field = g::bounds(cx, f.w.window, "radar-filter");
    let chip = g::bounds(cx, f.w.window, &format!("nav-badge-{}", badges[0].0));
    assert!(field.contains(&chip.center()), "{field:?} {chip:?}");
    // The filter's letter focuses the filter, and the badges go.
    let key: &'static str = Box::leak(badges[0].0.to_string().into_boxed_str());
    press(cx, f.w.window, key);
    g::settle(cx, f.w.window);
    assert!(f
        .w
        .window
        .update(cx, |_, w, cx| view.read(cx).filter_focused(w, cx))
        .unwrap());
    assert!(view.read_with(cx, |v, cx| v.nav_badges(cx)).is_empty());
}

/// Ctrl+N over the review question badges the question's own controls, as the terminal UI's
/// (`review_choice::nav_targets`): the two answer rows, Cancel and the "Remember" check box, `1` to `4`
/// in that order, each drawn inside its control; a badge acts as the click on its control (`4` ticks the
/// check box, `2` picks the API). Real keys on the window.
///
/// Falsified: with `nav_spots` returning nothing while the question is up (as before), no badge is drawn
/// and `4` leaves the check box empty (red).
#[gpui_kit::test]
fn ctrl_n_over_the_review_question_badges_its_rows_cancel_and_check_box(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::panels::radar::NavSpot;
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    mark_account_rows(cx, &view);
    select(cx, &view, "alpha !1");
    press(cx, w, "e");
    g::settle(cx, w);
    assert!(g::drawn(cx, w, "radar-ask"));
    press(cx, w, "ctrl-n");
    g::settle(cx, w);
    let badges = view.read_with(cx, |v, cx| v.nav_badges(cx));
    assert_eq!(
        badges,
        vec![
            ('1', NavSpot::Choice(0)),
            ('2', NavSpot::Choice(1)),
            ('3', NavSpot::Choice(2)),
            ('4', NavSpot::Choice(3)),
        ]
    );
    for (c, sel) in [
        ('1', "radar-ask-row-0"),
        ('2', "radar-ask-row-1"),
        ('3', "radar-ask-cancel"),
        ('4', "radar-ask-remember"),
    ] {
        let control = g::bounds(cx, w, sel);
        let chip = g::bounds(cx, w, &format!("nav-badge-{c}"));
        assert!(control.contains(&chip.center()), "{c} on {sel}");
    }
    press(cx, w, "4");
    g::settle(cx, w);
    assert!(g::drawn(cx, w, "radar-ask"), "the check box keeps it open");
    press(cx, w, "ctrl-n");
    press(cx, w, "2");
    cx.run_until_parked();
    assert!(!g::drawn(cx, w, "radar-ask"), "a pick closes it");
    assert!(
        view.read_with(cx, |v, _| v.review().is_some()),
        "the API review is hosted in the Radar"
    );
    let mode = gitpoulpi_link::radar::account_fs::integration_in(&f.dir, "corp")
        .unwrap()
        .radar_options()
        .review_mode;
    assert_eq!(
        mode,
        gitpoulpi_config::RemoteReviewMode::Api,
        "the badge ticked Remember"
    );
}

/// A column boundary under the pointer is lit down the titles and the whole list, as the terminal UI's grab
/// line; the pointer gone, only the titles' tick is left.
///
/// Falsified: with the lit line drawn in the titles' row only (no line over the list), it is not drawn.
#[gpui_kit::test]
fn a_hovered_column_boundary_is_lit_down_the_whole_list(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let _view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    let at = g::centre(cx, w, "radar-divider-0");
    let mut v = gpui_kit::VisualTestContext::from_window(w, cx);
    v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
    g::settle(cx, w);
    assert!(
        g::drawn(cx, w, "radar-divider-line-0"),
        "the hovered boundary is lit"
    );
    let line = g::bounds(cx, w, "radar-divider-line-0");
    let list = g::bounds(cx, w, "radar-list");
    assert!(
        line.bottom() >= list.bottom() - px(1.0) && line.top() < list.top(),
        "from the titles down the list: {line:?} vs {list:?}"
    );
    let away = gpui_kit::point(at.x + px(200.0), at.y + px(300.0));
    let mut v = gpui_kit::VisualTestContext::from_window(w, cx);
    v.simulate_mouse_move(away, None, gpui_kit::Modifiers::default());
    g::settle(cx, w);
    assert!(
        !g::drawn(cx, w, "radar-divider-line-0"),
        "at rest only the tick"
    );
}

/// Rests the real pointer at `at` long enough for a tooltip to come; whether one is drawn.
fn tooltip_after_rest(
    cx: &mut TestAppContext,
    w: gpui_kit::AnyWindowHandle,
    at: gpui_kit::Point<gpui_kit::Pixels>,
) -> bool {
    let mut v = gpui_kit::VisualTestContext::from_window(w, cx);
    v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(900));
        g::settle(cx, w);
    }
    g::drawn(cx, w, "gp-tooltip")
}

/// The Review button's tooltip ("Review... (e)") goes when its click opens the "how do you want to review"
/// question, and none comes while the question is open, as the terminal UI shows no tooltip under a popup.
///
/// Falsified: with the question's key context not a popup's (`GpMenu`), a tooltip is drawn under it.
#[gpui_kit::test]
fn no_tooltip_stays_over_the_review_question(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    mark_account_rows(cx, &view);
    let ix = row_of(cx, &view, "alpha !1");
    let at = g::centre(cx, w, &format!("radar-act-{ix}-0"));
    assert!(
        tooltip_after_rest(cx, w, at),
        "the Review button's tooltip shows"
    );
    // The board may have been read again while the pointer rested: the rows are account rows once more.
    mark_account_rows(cx, &view);
    g::click_at(cx, w, at, Default::default());
    g::settle(cx, w);
    assert!(g::drawn(cx, w, "radar-ask"), "the question is on screen");
    assert!(
        !g::drawn(cx, w, "gp-tooltip"),
        "the tooltip went with the click"
    );
    let beside = gpui_kit::point(at.x - px(30.0), at.y);
    assert!(
        !tooltip_after_rest(cx, w, beside),
        "no tooltip while the question is open"
    );
    // Its keys still work: Esc closes it, and tooltips come back.
    press(cx, w, "escape");
    assert!(!g::drawn(cx, w, "radar-ask"));
    assert!(
        tooltip_after_rest(cx, w, at),
        "tooltips come back once it closed"
    );
}

/// At 100 %, 125 %, 150 % and 175 % every column boundary's lines meet on one device pixel, the boundary:
/// the titles' line at rest starts there, and lit under the pointer the titles' line and the line down the
/// list both end there, over the same device pixels left of it (the Log's rule: a lit edge covers the last
/// pixels of the cell before it). The boundaries sit half a cell into a column's gap (7.5 px cells), so at
/// a fractional scale they fall between device pixels, and each line used to be rounded on its own.
///
/// Falsified: with the titles' line centred in its grab band and the list's line drawn 1 px left of the
/// boundary (the old geometry), the two lit lines start on different device pixels; with the lit lines
/// starting on the boundary (beside the cell before it), they do not end on it.
#[gpui_kit::test]
fn the_column_boundary_lines_share_one_device_pixel_at_every_scale(cx: &mut TestAppContext) {
    features::install_radar_enabled_local(true);
    let f = fixture(cx);
    let _view = open_radar(cx, &f);
    let w = f.w.window;
    resize(cx, &f, 1920.0, 1200.0);
    for s in [1.0f32, 1.25, 1.5, 1.75] {
        cx.simulate_window_scale_factor_change(w, s);
        g::settle(cx, w);
        let dev = |x: gpui_kit::Pixels, what: &str| -> i32 {
            let d = f32::from(x) * s;
            assert!(
                (d - d.round()).abs() < 0.02,
                "{s}: {what} at {d} is not on a device pixel"
            );
            d.round() as i32
        };
        for n in 0..5 {
            let rest = dev(
                g::bounds(cx, w, &format!("radar-divider-{n}-line")).left(),
                "the resting line",
            );
            let at = g::centre(cx, w, &format!("radar-divider-{n}"));
            let mut v = gpui_kit::VisualTestContext::from_window(w, cx);
            v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
            g::settle(cx, w);
            let lit = g::bounds(cx, w, &format!("radar-divider-{n}-line"));
            let down = g::bounds(cx, w, &format!("radar-divider-line-{n}"));
            let (lit_l, lit_r) = (dev(lit.left(), "the lit line"), dev(lit.right(), "its end"));
            let (down_l, down_r) = (
                dev(down.left(), "the line down the list"),
                dev(down.right(), "its end"),
            );
            assert_eq!(
                (lit_r, down_r),
                (rest, rest),
                "{s}: boundary {n}: both lit lines end on the boundary, where the resting line starts"
            );
            assert!(
                lit_l == down_l && lit_l < rest,
                "{s}: boundary {n}: the lit lines cover the same pixels left of it: {lit_l} {down_l} {rest}"
            );
            let away = gpui_kit::point(at.x, at.y + px(300.0));
            let mut v = gpui_kit::VisualTestContext::from_window(w, cx);
            v.simulate_mouse_move(away, None, gpui_kit::Modifiers::default());
            g::settle(cx, w);
        }
    }
}
