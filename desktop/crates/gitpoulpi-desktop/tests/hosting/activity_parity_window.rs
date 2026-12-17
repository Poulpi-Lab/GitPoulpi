//! Real-gesture tests of the Activity Log and the jobs panel against the terminal UI's layout, keys and
//! texts (`activity_log::panel`, `jobs_ui::panel`): the order of the rows, the controls of each tab, the
//! Scope and Level boxes, the filter, the level toggles with their counts, the expandable entries with
//! their Copy and remedy buttons, the notice and hint rows, and the jobs panel's rows, bars, reasons, keys
//! and double click. Fixture repositories and a temporary config directory; nothing opens a socket.

use crate::activity_common;
use crate::commit_ops_common::press;
use crate::gesture_common::{
    bounds, centre, click_at, double_click_at, drawn, hover_at, windows_side_wheel,
};
use crate::refs_ops_common::*;

use activity_common::*;
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_desktop::panels::activity::jobs;
use gitpoulpi_desktop::panels::activity::log_model::{LogTab, Scope};
use gitpoulpi_i18n::msg;
use gitpoulpi_ipc::JobState;
use gitpoulpi_link::Action;
use gitpoulpi_log::Level;
use gpui_kit::{AppContext as _, Modifiers, TestAppContext};

fn y(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &str) -> f32 {
    f32::from(bounds(cx, window, sel).origin.y)
}

fn top_to_bottom(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sels: &[&str]) {
    let ys: Vec<f32> = sels.iter().map(|s| y(cx, window, s)).collect();
    assert!(
        ys.windows(2).all(|w| w[0] < w[1]),
        "{sels:?} in order: {ys:?}"
    );
}

#[gpui_kit::test]
fn the_jobs_panel_is_laid_out_like_the_terminal_ui_and_its_keys_work(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    feed_job(
        cx,
        &ws,
        job(1, OperationKind::Push, JobState::Running, "/work/tool"),
    );
    let mut sent = job(2, OperationKind::Push, JobState::Running, "/work/sent");
    sent.not_cancellable = Some(gitpoulpi_core::NotCancellableReason::Sent);
    sent.progress = Some(42);
    feed_job(cx, &ws, sent);
    feed_job(
        cx,
        &ws,
        job(3, OperationKind::Pull, JobState::Done, "/work/tool"),
    );
    run(cx, window, "nav_prefix.jobs");
    let view = cx.update(|cx| jobs::current(cx)).expect("the jobs panel");
    // The order: title, the Cancel all button, the rows, the notice row, the hint row; no Close button.
    top_to_bottom(
        cx,
        window,
        &[
            "jobs-title",
            "jobs-cancel-all",
            "job-1",
            "job-2",
            "job-3",
            "jobs-notice",
            "jobs-hint",
        ],
    );
    assert!(
        !drawn(cx, window, "jobs-close"),
        "the terminal UI has no Close button"
    );
    // The reason sits under a job that cannot be stopped, in its own row.
    assert!(drawn(cx, window, "job-reason-2"));
    assert!(!drawn(cx, window, "job-reason-1"));
    top_to_bottom(cx, window, &["job-2", "job-reason-2", "job-3"]);
    // A finished job has no Cancel button; the others do.
    assert!(drawn(cx, window, "job-cancel-1") && drawn(cx, window, "job-cancel-2"));
    assert!(!drawn(cx, window, "job-cancel-3"));
    // The bar is the terminal UI's `bar()`.
    assert_eq!(
        jobs::bar(Some(42)),
        "\u{2588}\u{2588}\u{2588}\u{2588}\u{2591}\u{2591}\u{2591}\u{2591}  42%"
    );
    assert_eq!(jobs::bar(None).len(), 13);
    // The first job is selected before any key.
    assert_eq!(view.read_with(cx, |v, _| v.selected()), Some(1));
    // Ctrl+J / Down move the selection; `c` cancels the selected one (a refusal says why in the notice).
    press(cx, window, "down");
    assert_eq!(view.read_with(cx, |v, _| v.selected()), Some(2));
    press(cx, window, "c");
    assert_eq!(
        view.read_with(cx, |v, _| v.note.clone()),
        Some(msg::jobs::not_cancellable(msg::jobs::WHY_SENT.get()))
    );
    // A click on a disabled Cancel says why too.
    view.update(cx, |v, _| v.note = None);
    let at = centre(cx, window, "job-cancel-2");
    click_at(cx, window, at, Modifiers::default());
    assert_eq!(
        view.read_with(cx, |v, _| v.note.clone()),
        Some(msg::jobs::not_cancellable(msg::jobs::WHY_SENT.get()))
    );
    // A click on a row selects it; a double click closes the panel (a job of another repository is shown
    // there, a job of none only closes it).
    let at = centre(cx, window, "job-3");
    click_at(cx, window, at, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.selected()), Some(3));
    double_click_at(cx, window, at);
    assert!(cx.update(|cx| jobs::current(cx)).is_none() || !drawn(cx, window, "jobs-title"));
    // `q` closes, like Escape.
    run(cx, window, "nav_prefix.jobs");
    assert!(drawn(cx, window, "jobs-title"));
    press(cx, window, "q");
    assert!(!drawn(cx, window, "jobs-title"));
}

#[gpui_kit::test]
fn the_activity_log_is_laid_out_like_the_terminal_ui_on_both_tabs(cx: &mut TestAppContext) {
    let repo = repo();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let logger = gitpoulpi_log::init(gitpoulpi_log::Options {
        dir: Some(dir.path().to_path_buf()),
        level: Level::Trace,
        retention_days: 3,
        max_file_bytes: 1 << 20,
        process: "desktop",
    });
    // The first logger of the process wins and the temporary folder must outlive the test binary's run.
    std::mem::forget(dir);
    logger.set_level(Level::Trace);
    let (window, ws) = open(cx, &repo);
    let at = head_oid(&repo);
    ws.read_with(cx, |ws, _| {
        ws.backend().submit(Action::BranchCreate {
            name: "main".into(),
            at,
        })
    });
    wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().host().unread_errors() > 0)
    });
    // The status line's Activity button counts the errors not looked at.
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    cx.run_until_parked();
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.backend().host().unread_errors()),
        0
    );

    // Git operations tab: title, tabs, Scope row, the Copy diagnostics button, the list, notice, hint.
    top_to_bottom(
        cx,
        window,
        &[
            "log-title",
            "log-tab-git",
            "log-scope",
            "log-diagnostics",
            "activity-header-0",
            "log-notice",
            "log-hint",
        ],
    );
    assert!(
        !drawn(cx, window, "log-filter"),
        "the filter belongs to the Application tab"
    );
    assert!(!drawn(cx, window, "log-clear"));
    assert_eq!(
        view.read_with(cx, |v, _| v.scope_text()),
        msg::activity_log::scope_this(
            repo.root()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        )
    );
    // A click on the header opens its details with the Copy button (and the failure's remedies). The
    // failure is found by its id each time: the window's refreshes keep landing on top of the list (one
    // every few seconds), which moves it down a row.
    let failure = view
        .read_with(cx, |v, _| {
            v.git.iter().find(|e| e.level == Level::Error).map(|e| e.id)
        })
        .expect("the failure is listed");
    // A refresh can land between reading where the header is and the click: the click then opens the
    // entry that took its place, which is closed again before the next try.
    let mut tries = 0;
    loop {
        let header_sel = format!("activity-header-{}", git_ix(cx, &view, failure));
        let header = centre(cx, window, &header_sel);
        click_at(cx, window, header, Modifiers::default());
        let open = view.read_with(cx, |v, _| v.expanded.clone());
        if open == vec![failure] {
            break;
        }
        tries += 1;
        assert!(tries < 5, "the click kept missing the failure: {open:?}");
        view.update(cx, |v, cx| {
            v.expanded.clear();
            cx.notify();
        });
    }
    // The buttons close the details; a long error pushes them below the fold, so scroll to them (again
    // whenever a refresh moved them).
    let mut copy_sel = String::new();
    wait_until(cx, "the Copy button", |cx| {
        let at = git_ix(cx, &view, failure);
        view.update(cx, |v, cx| v.reveal_buttons(at, cx));
        copy_sel = format!("activity-copy-{at}");
        drawn(cx, window, &copy_sel)
    });
    let copy = centre(cx, window, &copy_sel);
    click_at(cx, window, copy, Modifiers::default());
    let copied = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert!(copied.contains("ERROR"), "{copied}");
    // Back to the header (a long error leaves only one of the two on screen); the selection stays on it
    // when a refresh lands.
    let at = git_ix(cx, &view, failure);
    view.update(cx, |v, cx| v.select(at, cx));
    // A second click on the header closes them; Enter and Space do the same. The header sits where the
    // scroll left it (an entry with its context lines is taller than the list).
    press(cx, window, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.expanded.len()), 0);
    press(cx, window, "enter");
    assert_eq!(view.read_with(cx, |v, _| v.expanded.len()), 1);
    press(cx, window, "space");
    assert_eq!(view.read_with(cx, |v, _| v.expanded.len()), 0);

    // The Scope box opens a list on a click (never cycles); a row picks.
    let scope = centre(cx, window, "log-scope");
    click_at(cx, window, scope, Modifiers::default());
    assert!(drawn(cx, window, "log-popup"));
    crate::gesture_common::assert_opaque_on_top(cx, window, "log-popup");
    assert_eq!(view.read_with(cx, |v, _| v.scope.clone()), Scope::ThisRepo);
    let all = centre(cx, window, "log-popup-row-1");
    click_at(cx, window, all, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.scope.clone()), Scope::All);
    assert!(!drawn(cx, window, "log-popup"));
    // `s` opens it from the keyboard; Escape closes it without a change and keeps the window.
    press(cx, window, "s");
    assert!(drawn(cx, window, "log-popup"));
    press(cx, window, "escape");
    assert!(!drawn(cx, window, "log-popup"));
    assert!(drawn(cx, window, "log-title"));

    // Application tab: Level box and filter, the toggles, the buttons, the list, the hint rows.
    logger.emit(Level::Warn, "test", "a line the log tab must show");
    logger.emit(Level::Debug, "test", "a debug line");
    logger.flush();
    // The writer thread may still hold them (its flush gives up after a while): wait until the log has them.
    wait_until(cx, "the lines in the application log", |_| {
        gitpoulpi_desktop::daemon::activity::app_records(
            gitpoulpi_desktop::daemon::activity::APP_RECORDS,
        )
        .0
        .iter()
        .any(|r| r.to_line().contains("a debug line"))
    });
    // `p` is the terminal UI's letter for the Application tab (`g` goes back to Git operations).
    press(cx, window, "p");
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::App);
    // Tab and Shift+Tab switch between the two tabs, as in the terminal UI (`KeyCode::Tab | BackTab`).
    press(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::Git);
    press(cx, window, "shift-tab");
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::App);
    press(cx, window, "tab");
    press(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::App);
    wait_until(cx, "the lines", |cx| {
        view.read_with(cx, |v, _| {
            (0..v.len()).any(|i| v.line(i).contains("a debug line"))
        })
    });
    top_to_bottom(
        cx,
        window,
        &[
            "log-title",
            "log-tab-app",
            "log-scope",
            "log-level-box",
            "log-level-0",
            "log-copy-all",
            "activity-list",
            "log-notice",
            "log-hint",
        ],
    );
    assert!(drawn(cx, window, "log-filter") && drawn(cx, window, "log-folder"));
    assert!(drawn(cx, window, "log-diagnostics") && drawn(cx, window, "log-clear"));
    // The notice row explains the toggles' keys until something else is said.
    assert_eq!(view.read_with(cx, |v, _| v.note.clone()), None);
    // The counts sit in the toggles.
    let counts = view.read_with(cx, |v, _| v.counts());
    assert!(counts[Level::Warn as usize] >= 1 && counts[Level::Debug as usize] >= 1);
    // Unticking Debug hides its lines (`4`); a level above the Level box only explains itself.
    press(cx, window, "4");
    assert!(view.read_with(cx, |v, _| !v.levels.shows(Level::Debug)));
    assert!(view.read_with(cx, |v, _| !(0..v.len())
        .any(|i| v.line(i).contains("a debug line"))));
    press(cx, window, "a");
    assert!(view.read_with(cx, |v, _| v.levels.shows(Level::Debug)));
    // The Level box opens its list with `l`; picking Info grays Debug and Trace.
    press(cx, window, "l");
    assert!(drawn(cx, window, "log-popup"));
    view.update(cx, |v, cx| v.pick(2, cx));
    assert_eq!(view.read_with(cx, |v, _| v.view_level), Level::Info);
    press(cx, window, "4");
    assert_eq!(
        view.read_with(cx, |v, _| v.note.clone()),
        Some(msg::activity_log::why_level_off(
            msg::activity_log::LEVEL_INFO.get()
        ))
    );
    // `/` types in the filter; Escape leaves it (the window stays); the list follows the text.
    press(cx, window, "/");
    cx.simulate_input(window, "must show");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.filter_cache.clone()),
        "must show"
    );
    assert!(view.read_with(cx, |v, _| !v.is_empty()
        && (0..v.len()).all(|i| v.line(i).contains("must show"))));
    press(cx, window, "escape");
    assert!(
        drawn(cx, window, "log-title"),
        "Escape in the filter only leaves the filter"
    );
    // `q` closes.
    press(cx, window, "q");
    assert!(!drawn(cx, window, "log-title"));
}

/// Where the Git entry `id` is in the list now.
fn git_ix(
    cx: &mut TestAppContext,
    view: &gpui_kit::Entity<gitpoulpi_desktop::panels::activity::activity_log::ActivityView>,
    id: u64,
) -> usize {
    view.read_with(cx, |v, _| v.git.iter().position(|e| e.id == id))
        .expect("the entry is listed")
}

/// `Ctrl+N` over the Activity Log (the terminal's `activity_log::nav_targets`): the tabs, the boxes and
/// buttons, and the list's first entry only; an open entry's Copy button wears none. The Application tab's
/// badge switches to it.
#[gpui_kit::test]
fn ctrl_n_badges_the_activity_logs_tabs_and_first_entry_only(cx: &mut TestAppContext) {
    use crate::badges_common::{badge_at, badge_on, keys_in, press_char};
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let at = head_oid(&repo);
    // Two failures: two entries in the list.
    for _ in 0..2 {
        ws.read_with(cx, |ws, _| {
            ws.backend().submit(Action::BranchCreate {
                name: "main".into(),
                at,
            })
        });
    }
    wait_until(cx, "the failures", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().host().unread_errors() > 1)
    });
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    wait_until(cx, "two entries", |cx| {
        view.read_with(cx, |v, _| v.git.len() >= 2)
    });
    // Open the failure: its Copy button is drawn.
    let failure = view
        .read_with(cx, |v, _| {
            v.git.iter().position(|e| e.level == Level::Error)
        })
        .expect("the failure is listed");
    view.update(cx, |v, cx| v.toggle_entry(failure, cx));
    wait_until(cx, "the Copy button", |cx| {
        let at = view
            .read_with(cx, |v, _| {
                v.git.iter().position(|e| e.level == Level::Error)
            })
            .unwrap();
        view.update(cx, |v, cx| v.reveal_buttons(at, cx));
        drawn(cx, window, &format!("activity-copy-{at}"))
    });
    keys_in(cx, window, "ctrl-n");
    for sel in ["log-tab-git", "log-tab-app", "log-scope"] {
        assert!(badge_at(cx, window, sel).is_some(), "`{sel}` wears a badge");
    }
    // No Copy button wears a badge (found by what is drawn: a refresh can move the open entry).
    for i in 0..view.read_with(cx, |v, _| v.git.len()) {
        let sel = format!("activity-copy-{i}");
        if drawn(cx, window, &sel) {
            assert!(
                badge_at(cx, window, &sel).is_none(),
                "an entry's Copy wears no badge"
            );
        }
    }
    // One entry wears a badge: the first header shown.
    let mut headers = 0;
    for i in 0..view.read_with(cx, |v, _| v.git.len()) {
        let sel = format!("activity-header-{i}");
        if drawn(cx, window, &sel) && badge_at(cx, window, &sel).is_some() {
            headers += 1;
        }
    }
    assert_eq!(headers, 1, "one badge for the list");
    let app = badge_on(cx, window, "log-tab-app");
    press_char(cx, window, app);
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::App);
}

/// The selection follows its entry: a new operation landing on top of the list (a refresh, another
/// failure) leaves the selected entry selected instead of moving the selection to its neighbour.
#[gpui_kit::test]
fn the_selected_entry_stays_selected_when_a_new_one_lands_on_top(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let fail = |cx: &mut TestAppContext| {
        let at = head_oid(&repo);
        ws.read_with(cx, |ws, _| {
            ws.backend().submit(Action::BranchCreate {
                name: "main".into(),
                at,
            })
        });
    };
    fail(cx);
    wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().host().unread_errors() > 0)
    });
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    let (at, id) = view
        .read_with(cx, |v, _| {
            v.git
                .iter()
                .enumerate()
                .find(|(_, e)| e.level == Level::Error)
                .map(|(i, e)| (i, e.id))
        })
        .expect("the failure is listed");
    view.update(cx, |v, cx| v.select(at, cx));
    let before = view.read_with(cx, |v, _| v.git.len());
    fail(cx);
    wait_until(cx, "a new entry", |cx| {
        view.read_with(cx, |v, _| v.git.len() > before)
    });
    let selected = view.read_with(cx, |v, _| v.git.get(v.selected).map(|e| e.id));
    assert_eq!(selected, Some(id), "the selection stayed on its entry");
}

/// The background refreshes get no line of the Git operations tab unless "use extended logging" is on
/// (`log.extended`, off by default), as in the terminal UI: the polls are not operations anyone ran.
#[gpui_kit::test]
fn the_background_refreshes_are_not_listed_by_default(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let at = head_oid(&repo);
    ws.read_with(cx, |ws, _| {
        ws.backend().submit(Action::BranchCreate {
            name: "main".into(),
            at,
        })
    });
    wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().host().unread_errors() > 0)
    });
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    // The window polls the repository every few seconds: long enough for a few polls.
    for _ in 0..12 {
        std::thread::sleep(std::time::Duration::from_millis(500));
        cx.run_until_parked();
    }
    let refresh = msg::activity_log::OP_REFRESH.get();
    let titles: Vec<String> =
        view.read_with(cx, |v, _| v.git.iter().map(|e| e.title.clone()).collect());
    assert!(
        !titles.iter().any(|t| t == refresh),
        "no background refresh is listed: {titles:?}"
    );
}

/// A failure whose header is wider than the list: the lines have somewhere to scroll sideways to (they
/// scroll no further than the widest one's end).
fn long_entry(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    repo: &gitpoulpi_testkit::FixtureRepo,
) {
    let host = ws.read_with(cx, |ws, _| ws.backend().host());
    host.note_problem(
        "AI request failed".into(),
        "the provider answered 400 Bad Request: ".repeat(12),
        repo.root(),
    );
}

/// Left and Right scroll the Git operations list sideways (`activity_log.scroll_left` / `scroll_right`),
/// as in the terminal UI; Left stops at the start.
#[gpui_kit::test]
fn left_and_right_scroll_the_activity_log_sideways(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    long_entry(cx, &ws, &repo);
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    cx.run_until_parked();
    let h = |cx: &mut TestAppContext| view.read_with(cx, |v, _| v.hscroll);
    assert_eq!(h(cx), 0.0);
    press(cx, window, "right");
    let one = h(cx);
    assert!(one > 0.0, "Right scrolls");
    press(cx, window, "right");
    assert!(h(cx) > one);
    press(cx, window, "left");
    assert_eq!(h(cx), one);
    press(cx, window, "left");
    press(cx, window, "left");
    assert_eq!(h(cx), 0.0, "Left stops at the start");
}

/// A sideways wheel and Shift + the wheel over the lines scroll them sideways too (the terminal UI's
/// `ScrollLeft` / `ScrollRight` over the panel), with the shapes Windows sends after a key press and no
/// pointer move; never before the start. Falsified: the lines had no wheel of their own.
#[gpui_kit::test]
fn the_sideways_wheel_scrolls_the_activity_log_sideways(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    long_entry(cx, &ws, &repo);
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    cx.run_until_parked();
    // Some lines to scroll: the Application tab always has the start-up ones.
    if !drawn(cx, window, "activity-lines") {
        press(cx, window, "tab");
    }
    let h = |cx: &mut TestAppContext| view.read_with(cx, |v, _| v.hscroll);
    let over = centre(cx, window, "activity-lines");
    hover_at(cx, window, over);
    press(cx, window, "down");
    windows_side_wheel(cx, window, over, 1.0, false);
    let one = h(cx);
    assert!(one > 0.0, "the sideways wheel scrolls");
    windows_side_wheel(cx, window, over, 1.0, true);
    assert!(h(cx) > one, "Shift + the wheel scrolls on");
    windows_side_wheel(cx, window, over, -20.0, false);
    assert_eq!(h(cx), 0.0, "never before the start");
}

/// Over an entry's fold arrow the pointer is the pointing hand (it is a control); the words after it keep the
/// text I-beam (they are selectable). A click on the arrow still opens the entry.
#[gpui_kit::test]
fn the_fold_arrow_of_an_entry_shows_the_pointing_hand(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let at = head_oid(&repo);
    ws.read_with(cx, |ws, _| {
        ws.backend().submit(Action::BranchCreate {
            name: "main".into(),
            at,
        })
    });
    wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().host().unread_errors() > 0)
    });
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    // Drawn, so the header's text run is painted.
    let _ = bounds(cx, window, "activity-header-0");
    let line = gitpoulpi_desktop::util::select_text::painted("activity-text-0")
        .expect("the first header's text is painted");
    assert!(line.text.starts_with('\u{25B8}'), "{:?}", line.text);
    let arrow = line.point_at(0).unwrap();
    let words = line.point_at("\u{25B8} ".len()).unwrap();
    let pointing = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| {
            gitpoulpi_desktop::util::grab::pointing(w, cx)
        })
        .unwrap()
    };
    hover_at(cx, window, arrow);
    assert!(pointing(cx), "the fold arrow: the pointing hand");
    hover_at(cx, window, words);
    assert!(!pointing(cx), "the clock after it is text: the I-beam");
    let first = view.read_with(cx, |v, _| v.git[0].id);
    click_at(cx, window, arrow, Modifiers::default());
    assert!(
        view.read_with(cx, |v, _| v.expanded.contains(&first)),
        "a click on the arrow opens the entry"
    );
}
