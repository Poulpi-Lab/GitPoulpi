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
    let outside = tempfile::tempdir().unwrap();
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
