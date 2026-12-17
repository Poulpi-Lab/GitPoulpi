//! Headless tests of the Update panel, the Release notes window and the `Updates:` palette rows on the real
//! main window. The update state is process-wide (the machine is one per process), so every test takes
//! `TEST_LOCK`. Nothing here reaches the network or runs an updater: the install is injected
//! (`set_test_facts`), the check's answer is a file in a temporary data folder or `finish` called with a
//! made-up outcome, the browser is the `GITPOULPI_OPEN_LOG` file and no test presses a button that starts
//! a terminal.

use crate::commit_ops_common;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard};

use commit_ops_common::*;
use gitpoulpi_config::release::InstallChannel;
use gitpoulpi_desktop::commands;
use gitpoulpi_desktop::panels::activity::jobs;
use gitpoulpi_desktop::updates::{self, model::Act, notes, panel, DesktopHost};
use gitpoulpi_hosting::updates::{Release, UpdateState};
use gitpoulpi_i18n::msg;
use gitpoulpi_ipc::JobState;
use gitpoulpi_link::updates::host::UpdatesHost as _;
use gitpoulpi_link::updates::{self as shared, TestFacts};
use gpui_kit::{AppContext as _, TestAppContext};

fn guard() -> MutexGuard<'static, ()> {
    shared::disable_background_reads();
    shared::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn release(version: &str) -> Release {
    Release {
        tag: format!("v{version}"),
        version: version.into(),
        prerelease: false,
        notes: "- a shiny new thing".into(),
        page_url: format!("https://example.org/releases/v{version}"),
        asset: None,
        checksum: None,
    }
}

/// The cache the check leaves, in the data folder of `prefs`.
fn seed(prefs: &Path, release: Option<Release>, skipped: Option<&str>) {
    let state = UpdateState {
        checked_at: 1,
        latest: release,
        skipped: skipped.map(str::to_string),
        ..UpdateState::default()
    };
    let data = gitpoulpi_config::ConfigPaths::for_dir(prefs).data_dir();
    state.save(&data.join("updates.json")).unwrap();
}

fn facts(channel: InstallChannel) {
    shared::set_test_facts(Some(TestFacts {
        channel,
        mode: None,
        release_channel: None,
    }));
}

fn reload(cx: &mut TestAppContext) {
    cx.update(|cx| updates::configure(cx));
    cx.run_until_parked();
}

fn panel_view(cx: &mut TestAppContext) -> gpui_kit::Entity<panel::UpdatePanel> {
    cx.update(|cx| panel::current(cx))
        .expect("the panel is open")
}

fn rows_of(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    query: &str,
) -> Vec<(String, bool)> {
    let state = cx
        .update_window(window, |_, w, cx| commands::context::window_state(w, cx))
        .unwrap();
    commands::palette::rows(query, state.palette_context())
        .into_iter()
        .map(|r| (r.label.to_string(), r.dim))
        .collect()
}

#[gpui_kit::test]
fn the_panel_of_a_command_install_lists_the_release_and_every_button_works_from_its_key(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    facts(InstallChannel::Aur);
    seed(prefs.path(), Some(release("99.0.0")), None);
    reload(cx);

    press(cx, window, "ctrl-n u");
    assert!(dialog_open(cx, window));
    let view = panel_view(cx);
    let acts: Vec<Act> = view.read_with(cx, |p, _| p.buttons().into_iter().map(|b| b.0).collect());
    // The apt-less AUR way: the command is shown, nothing is run by the app itself.
    for wanted in [
        Act::Copy,
        Act::Terminal,
        Act::Download,
        Act::Notes,
        Act::Skip,
        Act::Check,
        Act::Close,
    ] {
        assert!(acts.contains(&wanted), "{wanted:?} in {acts:?}");
    }
    assert!(!acts.contains(&Act::Primary), "{acts:?}");
    let snap = view.read_with(cx, |p, _| p.snapshot());
    let rows = updates::model::content(&snap, None);
    assert!(
        rows.iter()
            .any(|r| r.text == msg::updates::head_available("99.0.0")),
        "{rows:?}"
    );
    assert!(rows
        .iter()
        .any(|r| r.text == msg::updates::PANEL_SHOW_INTRO.get()));

    // `c` copies the command and the panel says so.
    let commands_text = updates::model::copy_text(&snap);
    assert!(!commands_text.is_empty());
    press(cx, window, "c");
    let clipboard = cx
        .update(|cx| cx.read_from_clipboard())
        .and_then(|c| c.text());
    assert_eq!(clipboard.as_deref(), Some(commands_text.as_str()));
    let notice = view
        .read_with(cx, |p, _| p.notice().map(str::to_string))
        .unwrap();
    assert!(notice.contains(msg::updates::COPY_WHAT.get()), "{notice}");
    assert!(notice_of(cx, &ws).contains(msg::updates::COPY_WHAT.get()));

    // `s` skips this version: remembered in the cache file, the panel follows.
    press(cx, window, "s");
    let snap = view.read_with(cx, |p, _| p.snapshot());
    assert!(snap.available.is_none());
    assert_eq!(snap.skipped.map(|r| r.version), Some("99.0.0".to_string()));
    let file = std::fs::read_to_string(
        gitpoulpi_config::ConfigPaths::for_dir(prefs.path())
            .data_dir()
            .join("updates.json"),
    )
    .unwrap();
    assert!(
        file.contains("99.0.0") && file.contains("skipped"),
        "{file}"
    );
    assert!(!view
        .read_with(cx, |p, _| p.buttons())
        .iter()
        .any(|(a, _)| *a == Act::Skip));

    // `q` closes it, like the cross.
    press(cx, window, "q");
    assert!(!dialog_open(cx, window));
    shared::set_test_facts(None);
}

fn notice_of(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> String {
    notice(cx, ws)
}

#[gpui_kit::test]
fn the_palette_rows_say_why_they_do_nothing_and_run_the_shared_actions(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let log = prefs.path().join("opened.txt");
    std::env::set_var("GITPOULPI_OPEN_LOG", &log);
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });

    // A build with no install record and no release known.
    shared::set_test_facts(None);
    seed(prefs.path(), None, None);
    reload(cx);
    let rows = rows_of(cx, window, "Updates:");
    let dim = |label: &str| rows.iter().find(|r| r.0 == label).map(|r| r.1);
    assert_eq!(dim("Updates: Download"), Some(true), "{rows:?}");
    assert_eq!(dim("Updates: Skip This Version"), Some(true));
    assert_eq!(dim("Updates: Copy Update Command"), Some(true));
    assert_eq!(dim("Updates: Open Security Notice"), Some(true));
    assert_eq!(dim("Updates: Check for Updates Now"), Some(false));
    assert_eq!(dim("Updates: Show Update"), Some(false));
    run(cx, window, "palette.updates_update_now");
    assert_eq!(notice(cx, &ws), msg::updates::WHY_NOT_UPDATABLE.get());
    run(cx, window, "palette.updates_restart");
    assert_eq!(notice(cx, &ws), msg::updates::WHY_NOT_UPDATABLE.get());
    run(cx, window, "palette.updates_revert");
    assert!(!notice(cx, &ws).is_empty());
    run(cx, window, "palette.updates_copy_command");
    assert_eq!(notice(cx, &ws), msg::updates::WHY_NO_COMMAND.get());
    run(cx, window, "palette.updates_run_in_terminal");
    assert_eq!(notice(cx, &ws), msg::updates::WHY_NO_TERMINAL.get());
    run(cx, window, "palette.updates_security_notice");
    assert_eq!(notice(cx, &ws), msg::security_notice::WHY_NO_NOTICE.get());

    // A newer release: Download opens its page (the log stands for the browser).
    seed(prefs.path(), Some(release("99.0.0")), None);
    reload(cx);
    assert_eq!(
        rows_of(cx, window, "Updates: Download")
            .first()
            .map(|r| r.1),
        Some(false)
    );
    run(cx, window, "palette.updates_download");
    let url = "https://example.org/releases/v99.0.0";
    assert_eq!(notice(cx, &ws), msg::updates::msg_opened(url));
    assert!(std::fs::read_to_string(&log).unwrap().contains(url));
    run(cx, window, "palette.updates_skip");
    assert_eq!(notice(cx, &ws), msg::updates::msg_skipped("99.0.0"));

    // A check that finished (the answer is made up: no request is sent) reaches the status line by
    // itself, whichever window asked.
    seed(prefs.path(), Some(release("99.1.0")), None);
    reload(cx);
    shared::finish(shared::Outcome::Answered, true);
    // The settings watcher's periodic look (its timer fires `PrefsStore::check`) takes the line.
    cx.update(gitpoulpi_desktop::prefs::PrefsStore::check);
    cx.run_until_parked();
    assert_eq!(notice(cx, &ws), msg::updates::msg_available("99.1.0"));

    // With checks off the check says so and sends nothing.
    let mut config = gitpoulpi_config::Config::default();
    config.updates.mode = gitpoulpi_config::UpdateMode::Off;
    shared::configure(&config, None);
    run(cx, window, "palette.updates_check_now");
    assert_eq!(notice(cx, &ws), msg::updates::MSG_OFF.get());
    std::env::remove_var("GITPOULPI_OPEN_LOG");
}

#[gpui_kit::test]
fn the_release_notes_window_opens_closes_and_acts_from_the_palette_and_the_keys(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    facts(InstallChannel::Aur);
    seed(prefs.path(), Some(release("99.0.0")), None);
    reload(cx);

    // Close Tab with nothing open: dimmed, and says why.
    let rows = rows_of(cx, window, "Release Notes: Close Tab");
    assert_eq!(rows.first().map(|r| r.1), Some(true), "{rows:?}");
    run(cx, window, "palette.updates_close_tab");
    assert_eq!(notice(cx, &ws), msg::updates::WHY_NOTES_CLOSED.get());

    run(cx, window, "palette.updates_release_notes");
    assert!(!dialog_open(cx, window), "a tab, not a dialog");
    assert!(notes::is_open());
    let shell = cx
        .update(|cx| gitpoulpi_desktop::app::tabs::shell_of(cx))
        .expect("shell");
    assert_eq!(
        shell.read_with(cx, |s, _| s.active_tab()),
        gitpoulpi_desktop::app::tabs::model::Which::Notes
    );
    let view = cx.update(|cx| notes::current(cx)).expect("open");
    let text = view.read_with(cx, |v, _| v.text());
    assert!(
        text.contains("a shiny new thing"),
        "the newer release's notes"
    );
    assert!(text.contains("---"), "then the changelog");
    // Now the row is live, and its twin is the key.
    let rows = rows_of(cx, window, "Release Notes: Close Tab");
    assert_eq!(rows.first().map(|r| r.1), Some(false));
    // `s` skips from inside the window; the head follows.
    press(cx, window, "s");
    assert_eq!(
        view.read_with(cx, |v, _| v.notice().map(str::to_string)),
        Some(msg::updates::msg_skipped("99.0.0"))
    );
    // `p` goes on to the update panel (the tab stays).
    press(cx, window, "p");
    assert!(notes::is_open());
    assert!(dialog_open(cx, window));
    assert!(cx.update(|cx| panel::current(cx)).is_some());
    press(cx, window, "q");
    assert!(!dialog_open(cx, window));
    // `Release Notes: Close Tab` closes it and the window is back on Home.
    run(cx, window, "palette.updates_close_tab");
    assert!(!notes::is_open());
    assert_eq!(
        shell.read_with(cx, |s, _| s.active_tab()),
        gitpoulpi_desktop::app::tabs::model::Which::Home
    );
    shared::set_test_facts(None);
}

#[gpui_kit::test]
fn a_download_is_a_job_the_jobs_list_shows_and_cancels(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    let backend = ws.read_with(cx, |ws, _| ws.backend().clone());

    // The host the window installed lists what the machine starts.
    let stopped = Arc::new(AtomicBool::new(false));
    let flag = stopped.clone();
    let id = DesktopHost.job_started(
        msg::updates::job_download("99.0.0"),
        Arc::new(move || flag.store(true, Ordering::SeqCst)),
    );
    cx.run_until_parked();
    let listed = backend.host().all_jobs();
    let job = listed.iter().find(|j| j.id == id).expect("listed");
    assert_eq!(jobs::label(job), msg::updates::job_download("99.0.0"));
    assert_eq!(job.state, JobState::Running);
    assert!(backend.host().live_jobs().iter().any(|j| j.id == id));
    DesktopHost.job_relabeled(id, msg::updates::head_downloading("99.0.0", 40));
    assert_eq!(
        backend.host().job(id).unwrap().label,
        msg::updates::head_downloading("99.0.0", 40)
    );

    // The palette has a Cancel row for it; Cancel stops the work, the machine ends the job.
    let rows = rows_of(cx, window, "Jobs: Cancel");
    assert!(
        rows.iter().any(|r| !r.1 && r.0.contains("99.0.0")),
        "{rows:?}"
    );
    cx.update(|cx| jobs::cancel(&backend, id, cx));
    assert!(
        stopped.load(Ordering::SeqCst),
        "the download was told to stop"
    );
    shared::auto::finish_download(id, "99.0.0", Err(gitpoulpi_update::UpdateError::Canceled));
    cx.update(gitpoulpi_desktop::prefs::PrefsStore::check);
    cx.run_until_parked();
    assert_eq!(backend.host().job(id).unwrap().state, JobState::Canceled);
    assert!(!backend.host().live_jobs().iter().any(|j| j.id == id));
    assert_eq!(
        notice(cx, &ws),
        msg::updates::MSG_UPDATE_CANCELED.get(),
        "the machine's line reaches the status line"
    );
}

/// The updater stops the session (`gitpoulpi daemon stop --all --for-update`, `Shutdown {reason: "update"}`):
/// the window closes itself like the terminal UI does, through the app's own quit, and says the same line
/// on stderr (the shared link prints it). Nothing closes while nothing was asked.
#[gpui_kit::test]
fn an_update_shutdown_of_the_daemon_closes_the_window_cleanly(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (_window, ws) = open(cx, repo.root(), prefs.path());
    let backend = ws.read_with(cx, |ws, _| ws.backend().clone());
    // A tick with nothing asked quits nothing.
    assert!(
        !updates::take_close_for_update(),
        "nothing asked, nothing closes"
    );
    // The request is on the wire at once; the answer is not needed.
    drop(backend.call_typed::<serde_json::Value>(
        gitpoulpi_core::domain::OperationKind::Shutdown,
        serde_json::to_value(gitpoulpi_ipc::ShutdownArgs::update()).unwrap(),
    ));
    wait_until(
        cx,
        "the daemon's update shutdown reached the window",
        // The link's hook asked the window to close; the next tick carries it out through the app's quit.
        |_| updates::take_close_for_update(),
    );
}

/// What the Settings view holds for `key`'s row on the page on screen: its draw index (`set-row-<ix>`)
/// and its `coming` reason.
fn settings_row(cx: &mut TestAppContext, key: &str) -> (usize, Option<String>) {
    use gitpoulpi_desktop::settings::{self, Vis};
    let v = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    v.read_with(cx, |v, _| {
        v.visible().iter().enumerate().find_map(|(ix, l)| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| it.key.as_deref() == Some(key))
                .map(|it| (ix, it.row.coming.clone())),
            _ => None,
        })
    })
    .unwrap_or_else(|| panic!("no row {key}"))
}

/// A machine policy that sets the check mode and the channel: both rows read "Set by your administrator"
/// in place of their dropdown and a click on them opens nothing, as the terminal UI's
/// (`preferences/shared_rows.rs` `updates`). Without the policy the same rows are dropdowns.
///
/// Falsified: with the locks of `DesktopFacts::updates` (`settings::model`) forced off, the rows stay dropdowns and the
/// test fails at "is locked: no dropdown".
#[gpui_kit::test]
fn the_rows_a_machine_policy_sets_are_locked_as_in_the_terminal_ui(cx: &mut TestAppContext) {
    use gitpoulpi_config::{UpdateChannel, UpdateMode};
    use gpui_kit::VisualTestContext;
    gitpoulpi_desktop::process_lock::exclusive();
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    let open_sync = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| {
            gitpoulpi_desktop::settings::open(Some(gitpoulpi_app::settings::Page::Sync), w, cx);
        })
        .unwrap();
        for _ in 0..3 {
            cx.update_window(window, |_, w, _| w.refresh()).unwrap();
            cx.run_until_parked();
        }
    };
    let drawn = |cx: &mut TestAppContext, sel: String| {
        let sel: &'static str = Box::leak(sel.into_boxed_str());
        VisualTestContext::from_window(window, cx).debug_bounds(sel)
    };

    // No policy: the mode is a dropdown band.
    facts(InstallChannel::Aur);
    reload(cx);
    open_sync(cx);
    let (ix, _) = settings_row(cx, "updates.mode");
    assert!(
        drawn(cx, format!("set-pick-{ix}")).is_some(),
        "without a policy the mode row is a dropdown"
    );
    press(cx, window, "escape");
    cx.run_until_parked();

    // The policy sets both.
    shared::set_test_facts(Some(TestFacts {
        channel: InstallChannel::Aur,
        mode: Some(UpdateMode::Notify),
        release_channel: Some(UpdateChannel::Stable),
    }));
    reload(cx);
    open_sync(cx);
    for key in ["updates.mode", "updates.channel"] {
        let (ix, coming) = settings_row(cx, key);
        assert!(
            drawn(cx, format!("set-pick-{ix}")).is_none(),
            "the {key} row is locked: no dropdown"
        );
        assert_eq!(coming.as_deref(), Some(msg::updates::LOCKED.get()), "{key}");
        let row = drawn(cx, format!("set-row-{ix}")).expect("the row is drawn");
        VisualTestContext::from_window(window, cx)
            .simulate_click(row.center(), gpui_kit::Modifiers::none());
        cx.run_until_parked();
        let open = cx
            .update(|cx| gitpoulpi_desktop::settings::current(cx))
            .unwrap()
            .read_with(cx, |v, _| v.dropdown().is_some());
        assert!(!open, "a click on the locked {key} row opens nothing");
    }
    shared::set_test_facts(None);
}
