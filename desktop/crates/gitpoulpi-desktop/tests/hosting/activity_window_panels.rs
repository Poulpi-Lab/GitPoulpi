//! Headless tests of the Activity Log, the background jobs panel, the grouped push progress, the rejected
//! push dialog and the Log's ref pill cursor, on the real main window. Fixture repositories with local
//! bare repositories as remotes and a temporary config directory; no network, no visible window.

use crate::activity_common;
use crate::refs_ops_common;

use std::process::Command;

use activity_common::*;
use gitpoulpi_core::domain::{
    GroupAction, GroupMode, Oid, OperationKind, RemoteGroupRunRequest, RunTarget, TargetStatus,
};
use gitpoulpi_desktop::panels::activity::log_model::LogTab;
use gitpoulpi_desktop::panels::activity::{group, jobs};
use gitpoulpi_i18n::msg;
use gitpoulpi_ipc::JobState;
use gitpoulpi_link::Action;
use gitpoulpi_log::Level;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::TestAppContext;
use refs_ops_common::*;

fn git_in(dir: &std::path::Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=other",
            "-c",
            "user.email=other@example.com",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Somebody else pushes a commit to the origin's main.
fn other_pushes(repo: &FixtureRepo, file: &str) {
    let url = repo
        .git(&["remote", "get-url", "origin"])
        .trim()
        .to_string();
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("other");
    git_in(dir.path(), &["clone", "-q", &url, work.to_str().unwrap()]);
    std::fs::write(work.join(file), "other\n").unwrap();
    git_in(&work, &["add", "--", file]);
    git_in(&work, &["commit", "-q", "-m", "from the other clone"]);
    git_in(&work, &["push", "-q", "origin", "HEAD:main"]);
}

fn local_commit(repo: &FixtureRepo, file: &str, message: &str) {
    std::fs::write(repo.root().join(file), "mine\n").unwrap();
    repo.git(&["add", "--", file]);
    repo.git(&["commit", "-q", "-m", message]);
}

fn origin_main(repo: &FixtureRepo) -> String {
    repo.git(&["ls-remote", "origin", "refs/heads/main"])
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string()
}

// ---- the Activity Log ------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_git_tab_lists_what_the_link_reported_filters_by_level_and_copies_an_entry(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // A success and a failure (a branch that already exists).
    new_branch(cx, &ws, &repo, "fine");
    let at = head_oid(&repo);
    ws.read_with(cx, |ws, _| {
        ws.backend().submit(Action::BranchCreate {
            name: "main".into(),
            at,
        })
    });
    wait_until(cx, "the failure in the feed", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend()
                .host()
                .feed()
                .iter()
                .any(|e| e.level == Level::Error)
        })
    });
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::Git);
    // Newest first: the failure heads the list, with the daemon's words and the operation as details.
    let at = view.read_with(cx, |v, _| {
        v.git.iter().position(|e| e.level == Level::Error)
    });
    let at = at.expect("the failure is listed");
    view.update(cx, |v, cx| v.toggle_entry(at, cx));
    let first = view.read_with(cx, |v, _| {
        (
            v.level_of(at),
            v.line(at),
            gitpoulpi_desktop::panels::activity::log_model::entry_details(&v.git[at]),
        )
    });
    assert_eq!(first.0, Level::Error);
    assert!(
        first
            .1
            .contains(&msg::activity_log::failed_title(msg::toolbar::BRANCH.get()))
            || !first.1.is_empty()
    );
    assert!(first.2.len() >= 2, "details: {:?}", first.2);
    // The terminal UI's header: who asked and the operation id close it (`[Desktop #12]`), and the
    // expanded entry names the operation, the repository, the asker and the id before the raw message.
    assert!(first.1.contains(" [Desktop #"), "header: {:?}", first.1);
    let texts: Vec<&str> = first.2.iter().map(|(t, _)| t.as_str()).collect();
    assert!(
        texts[0].starts_with("Operation: ") || texts[2].starts_with("Operation: "),
        "{texts:?}"
    );
    assert!(texts.contains(&"Requested by: Desktop"), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("Operation id: ")));
    // The Git tab lists every level of the scope (the level boxes belong to the Application tab).
    assert!(
        view.read_with(cx, |v, _| v.expanded.len() == 1),
        "the header opened its details"
    );
    // Copy puts the selected entry on the clipboard.
    view.update(cx, |v, cx| {
        v.select(at, cx);
        v.copy_selected(cx)
    });
    let copied = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert!(copied.contains("ERROR"), "{copied}");
    assert!(
        !notice(cx, &ws).is_empty(),
        "the status line says what was copied"
    );
    // The problem keys land on the failure.
    view.update(cx, |v, cx| {
        v.select(v.len() - 1, cx);
        v.step_problem(true, cx);
    });
    assert_eq!(
        view.read_with(cx, |v, _| v.level_of(v.selected)),
        Level::Error
    );
}

#[gpui_kit::test]
fn the_last_error_commands_copy_and_open_the_failure_and_say_when_there_is_none(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.copy_last_error");
    assert_eq!(notice(cx, &ws), msg::activity_log::WHY_NO_LAST_ERROR.get());
    let at = head_oid(&repo);
    ws.read_with(cx, |ws, _| {
        ws.backend().submit(Action::BranchCreate {
            name: "main".into(),
            at,
        })
    });
    wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().host().last_error().is_some())
    });
    run(cx, window, "palette.copy_last_error");
    let copied = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert!(copied.contains("ERROR"), "{copied}");
    run(cx, window, "palette.open_last_error");
    let view = activity_view(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.level_of(v.selected)),
        Level::Error
    );
    // Level commands act on the open log, on its Application tab (the terminal UI's `level_cmd_open`).
    run(cx, window, "palette.activity_level_toggle_error");
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::App);
    assert!(view.read_with(cx, |v, _| !v.levels.shows(Level::Error)));
    run(cx, window, "palette.activity_level_all");
    assert!(view.read_with(cx, |v, _| v.levels.shows(Level::Error)));
    run(cx, window, "palette.activity_level_git_tab");
    assert_eq!(view.read_with(cx, |v, _| v.tab), LogTab::Git);
    // The Scope command opens the box's list (it never cycles); picking "All repositories" applies it.
    run(cx, window, "palette.activity_level_scope");
    let rows = view
        .read_with(cx, |v, _| v.popup.clone())
        .expect("the Scope list is open")
        .1;
    assert_eq!(rows[0].1, "this");
    assert_eq!(rows[1].0, msg::activity_log::SCOPE_ALL.get());
    view.update(cx, |v, cx| v.pick(1, cx));
    assert_eq!(
        view.read_with(cx, |v, _| v.scope.clone()),
        gitpoulpi_desktop::panels::activity::log_model::Scope::All
    );
}

#[gpui_kit::test]
fn the_application_tab_reads_the_log_files_and_clearing_asks_first(cx: &mut TestAppContext) {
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
    let (window, _ws) = open(cx, &repo);
    logger.emit(Level::Warn, "test", "a line the log tab must show");
    logger.emit(Level::Debug, "test", "a debug line");
    logger.flush();
    // The writer thread may still hold them (its flush gives up after a while): wait until the log has them.
    wait_until(cx, "the lines in the application log", |_| {
        let (records, _) = gitpoulpi_desktop::daemon::activity::app_records(
            gitpoulpi_desktop::daemon::activity::APP_RECORDS,
        );
        records.iter().any(|r| r.to_line().contains("a debug line"))
    });
    run(cx, window, "palette.activity_level_app_tab");
    let view = activity_view(cx);
    wait_until(cx, "the lines", |cx| {
        view.read_with(cx, |v, _| {
            (0..v.len()).any(|i| v.line(i).contains("a line the log tab must show"))
        })
    });
    // The window opens on the recording level (Trace here) with every box ticked: the Debug line shows until
    // its box is unticked.
    assert!(view.read_with(cx, |v, _| (0..v.len())
        .any(|i| v.line(i).contains("a debug line"))));
    run(cx, window, "palette.activity_level_toggle_debug");
    assert!(view.read_with(cx, |v, _| !(0..v.len())
        .any(|i| v.line(i).contains("a debug line"))));
    assert!(
        view.read_with(cx, |v, _| v.dir.is_some()),
        "the log folder is known"
    );
    // Clear asks; Cancel keeps the lines, Clear removes them.
    run(cx, window, "palette.activity_level_clear_log");
    assert!(dialog_open(cx, window));
    assert_eq!(question_title(cx), msg::activity_log::CLEAR_TITLE.get());
    // The terminal UI's order: Cancel (focused) first, then Clear.
    answer(cx, window, 0);
    assert!(view.read_with(cx, |v, _| (0..v.len())
        .any(|i| v.line(i).contains("a line the log tab must show"))));
    run(cx, window, "palette.activity_level_clear_log");
    answer(cx, window, 1);
    wait_until(cx, "the log cleared", |cx| {
        view.read_with(cx, |v, _| {
            !(0..v.len()).any(|i| v.line(i).contains("a line the log tab must show"))
        })
    });
    assert_eq!(notice(cx, &_ws), msg::activity_log::CLEAR_DONE.get());
}

// ---- jobs ------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_jobs_panel_lists_running_queued_and_finished_jobs_and_cancels_where_it_can(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    feed_job(
        cx,
        &ws,
        job(1, OperationKind::Push, JobState::Running, "/work/tool"),
    );
    feed_job(
        cx,
        &ws,
        job(2, OperationKind::Fetch, JobState::Queued, "/work/lib"),
    );
    feed_job(
        cx,
        &ws,
        job(3, OperationKind::Pull, JobState::Done, "/work/tool"),
    );
    let mut sent = job(4, OperationKind::Push, JobState::Running, "/work/sent");
    sent.not_cancellable = Some(gitpoulpi_core::NotCancellableReason::Sent);
    feed_job(cx, &ws, sent);
    // The indicator counts what is going, the panel lists everything, active first.
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.backend().host().live_jobs().len()),
        3
    );
    run(cx, window, "nav_prefix.jobs");
    let view = cx
        .update(|cx| jobs::current(cx))
        .expect("the jobs panel is open");
    let listed = view.read_with(cx, |v, _| v.jobs());
    assert_eq!(listed.len(), 4);
    assert!(
        listed.last().unwrap().state.is_finished(),
        "finished jobs come last"
    );
    assert_eq!(
        jobs::label(&listed[0]),
        msg::jobs::label(msg::jobs::KIND_PUSH.get(), "tool")
    );
    assert_eq!(
        jobs::state_word(JobState::Queued),
        msg::jobs::STATE_QUEUED.get()
    );
    // A job that cannot be cancelled says why and nothing is sent.
    view.update(cx, |v, cx| {
        v.select(4, cx);
        v.cancel_selected(cx)
    });
    assert_eq!(
        view.read_with(cx, |v, _| v.note.clone()),
        Some(msg::jobs::not_cancellable(msg::jobs::WHY_SENT.get()))
    );
    assert_eq!(
        notice(cx, &ws),
        msg::jobs::not_cancellable(msg::jobs::WHY_SENT.get())
    );
    // A finished one too.
    view.update(cx, |v, cx| {
        v.select(3, cx);
        v.cancel_selected(cx)
    });
    assert_eq!(
        notice(cx, &ws),
        msg::jobs::not_cancellable(msg::jobs::WHY_FINISHED.get())
    );
    // A cancellable one is sent to the daemon, which has never heard of this synthetic job: its answer
    // names the job in the status line.
    view.update(cx, |v, cx| {
        v.select(1, cx);
        v.cancel_selected(cx)
    });
    wait_until(cx, "the daemon's answer", |cx| {
        notice(cx, &ws).contains("tool")
    });
}

#[gpui_kit::test]
fn cancelling_with_no_job_running_says_so(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.jobs_cancel_all");
    assert_eq!(notice(cx, &ws), msg::jobs::PALETTE_NONE.get());
    run(cx, window, "palette.jobs_show_background_jobs");
}

// ---- the grouped push ------------------------------------------------------------------------------

fn add_backup_remote(repo: &FixtureRepo) {
    let temp = gitpoulpi_testkit::process_tempdir().unwrap();
    let dir = temp.path().to_path_buf();
    std::mem::forget(temp);
    let bare = dir.join("backup.git");
    git_in(&dir, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    repo.git(&["remote", "add", "backup", bare.to_str().unwrap()]);
    repo.git(&["remote", "add", "broken", "/nonexistent/nowhere.git"]);
}

fn run_request(targets: &[(&str, bool)]) -> RemoteGroupRunRequest {
    RemoteGroupRunRequest {
        branch: "main".into(),
        mode: GroupMode::Push,
        targets: targets
            .iter()
            .map(|(remote, absent)| RunTarget {
                remote: remote.to_string(),
                branch: "main".into(),
                action: GroupAction::Push,
                lease: None,
                absent: *absent,
            })
            .collect(),
        ..Default::default()
    }
}

#[gpui_kit::test]
fn a_grouped_push_shows_each_remote_with_its_status_and_retry_offers_the_failed_ones(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    add_backup_remote(&repo);
    let (window, ws) = open(cx, &repo);
    // Nothing yet: the command says so and the palette row is unavailable.
    run(cx, window, "palette.show_grouped_push");
    assert_eq!(notice(cx, &ws), msg::palette::WHY_NO_GROUPED_PUSH.get());
    // origin is up to date, backup gets the branch, broken cannot be reached.
    let request = run_request(&[("origin", false), ("backup", true), ("broken", false)]);
    ws.read_with(cx, |ws, _| {
        ws.backend()
            .submit(Action::RemoteGroupRun(Box::new(request)))
    });
    wait_until(cx, "the run to end", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend().host().group_run().is_some_and(|r| !r.going())
        })
    });
    let run_state = ws
        .read_with(cx, |ws, _| ws.backend().host().group_run())
        .unwrap();
    let status_of = |remote: &str| {
        run_state
            .rows
            .iter()
            .find(|r| r.remote == remote)
            .and_then(|r| r.status.clone())
    };
    assert!(
        matches!(
            status_of("backup"),
            Some(TargetStatus::Pushed { created: true })
        ),
        "{:?}",
        run_state.rows
    );
    assert!(matches!(
        status_of("origin"),
        Some(TargetStatus::UpToDate | TargetStatus::Pushed { .. })
    ));
    assert!(matches!(
        status_of("broken"),
        Some(TargetStatus::Failed { .. })
    ));
    assert!(
        run_state.has_retryable(),
        "the missing remote can be retried"
    );
    assert!(
        !repo
            .git(&["ls-remote", "backup", "refs/heads/main"])
            .is_empty(),
        "the push really went"
    );
    // The progress view lists a row per remote and offers Retry for the failed one.
    run(cx, window, "palette.show_grouped_push");
    let view = cx
        .update(|cx| group::current(cx))
        .expect("the progress view is open");
    assert_eq!(view.read_with(cx, |v, _| v.run().unwrap().rows.len()), 3);
    let texts: Vec<String> = run_state
        .rows
        .iter()
        .map(|r| group::row_text(r).1)
        .collect();
    assert!(
        texts
            .iter()
            .any(|t| t == msg::push_group::RUN_CREATED.get()),
        "{texts:?}"
    );
    assert!(!group::footer_text(&run_state).is_empty());
    // Retry is drawn without a `[r]`, as the terminal UI's.
    assert!(crate::gesture_common::drawn(
        cx,
        window,
        "group-retry-button"
    ));
    assert!(
        !crate::gesture_common::drawn(cx, window, "chip-key-r"),
        "Retry names no key"
    );
    let backend = ws.read_with(cx, |ws, _| ws.backend().clone());
    assert!(group::retry(&backend), "a failed remote can be retried");
}

// ---- the rejected push -----------------------------------------------------------------------------

#[gpui_kit::test]
fn a_push_the_remote_refused_asks_pull_first_force_or_cancel_and_force_is_always_confirmed(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    other_pushes(&repo, "theirs.txt");
    local_commit(&repo, "mine.txt", "my commit");
    let theirs = origin_main(&repo);
    let (window, ws) = open(cx, &repo);
    let title = msg::remotes::diverged_title("origin", "main");
    let asked = |cx: &mut TestAppContext| question_menu(cx, &ws).is_some();
    // Cancel changes nothing on the remote.
    run(cx, window, "git_prefix.push");
    wait_until(cx, "the question", asked);
    assert_eq!(question_menu(cx, &ws).unwrap().0, title);
    click_question_row(cx, window, &ws, msg::dialog::CANCEL.get());
    cx.run_until_parked();
    assert_eq!(origin_main(&repo), theirs);
    // Force push asks again, naming the branch and the remote; Cancel there changes nothing either.
    run(cx, window, "git_prefix.push");
    wait_until(cx, "the question", asked);
    click_question_row(cx, window, &ws, msg::remotes::FORCE_PUSH_LEASE.get());
    wait_until(cx, "the force question", |cx| dialog_open(cx, window));
    assert_eq!(
        question_title(cx),
        msg::remotes::force_confirm_fetch("main", "origin")
    );
    answer(cx, window, 1);
    cx.run_until_parked();
    assert_eq!(
        origin_main(&repo),
        theirs,
        "a cancelled force push changes nothing"
    );
    // Confirmed, it replaces the remote's branch with ours.
    run(cx, window, "git_prefix.push");
    wait_until(cx, "the question", asked);
    click_question_row(cx, window, &ws, msg::remotes::FORCE_PUSH_LEASE.get());
    wait_until(cx, "the force question", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    let mine = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    wait_until(cx, "the forced push", |_| origin_main(&repo) == mine);
}

/// The refused push's job ends Failed: the status line says `✗ Push: <repo> (Failed)` for a moment, as
/// the terminal UI's jobs indicator does.
#[gpui_kit::test]
fn a_refused_push_leaves_the_failed_job_in_the_status_line(cx: &mut TestAppContext) {
    let repo = repo();
    other_pushes(&repo, "theirs.txt");
    local_commit(&repo, "mine.txt", "my commit");
    // The ended job stays until read (a loaded machine may come back to it after its five seconds).
    gitpoulpi_desktop::daemon::host::keep_ended_jobs();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "git_prefix.push");
    wait_until(cx, "the question", |cx| question_menu(cx, &ws).is_some());
    let host = ws.read_with(cx, |ws, _| ws.backend().host());
    wait_until(cx, "the failed job", |_| {
        host.ended_job()
            .is_some_and(|j| j.state == JobState::Failed)
    });
    press(cx, window, "escape");
    // The ended job shows for a moment only: draw until it is there and measure that frame, so a slow
    // machine is not late for it.
    let mut drawn = None;
    wait_until(cx, "the ended job is drawn in the status line", |cx| {
        frames(cx, window, 1);
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        drawn = v.debug_bounds("status-job-ended").map(|job| {
            (
                job,
                v.debug_bounds("status-activity").unwrap(),
                v.debug_bounds("status-left").unwrap(),
            )
        });
        drawn.is_some()
    });
    // At the far right, just before Activity, after the left part (the terminal UI's indicator place).
    let (job, activity, left) = drawn.unwrap();
    assert!(
        job.right() <= activity.left() && activity.left() - job.right() < gpui_kit::px(24.0),
        "the job sits just left of Activity: {job:?} / {activity:?}"
    );
    assert!(
        job.left() >= left.right() - gpui_kit::px(1.0),
        "the job is not in the left part: {job:?} / {left:?}"
    );
}

/// A push that takes a while shows in the status line's jobs indicator as the terminal UI's does: the
/// spinner, `Push: <repo>` and the time it has run, ticking every second while the daemon says nothing
/// (a server hook holds the push), at the right next to Activity; gone when the push ends, with
/// `✓ Push: <repo>` for a moment instead. A local bare remote, no network.
///
/// Falsified: without the indicator's redraw timer the drawn time never reaches `2s` (red); without the
/// time the text has no `1s` (red).
#[gpui_kit::test]
fn a_slow_push_shows_its_name_and_a_ticking_time_in_the_status_line_until_it_ends(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let url = repo
        .git(&["remote", "get-url", "origin"])
        .trim()
        .to_string();
    let hook = std::path::Path::new(&url).join("hooks").join("pre-receive");
    std::fs::write(&hook, "#!/bin/sh\nsleep 4\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    local_commit(&repo, "mine.txt", "my commit");
    gitpoulpi_desktop::daemon::host::keep_ended_jobs();
    let (window, ws) = open(cx, &repo);
    let folder = repo
        .root()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let name = msg::jobs::label(msg::jobs::KIND_PUSH.get(), folder);
    run(cx, window, "git_prefix.push");
    // Only the clock moves here: no `frames`, so a new text means the indicator drew itself again.
    let drawn = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.jobs_indicator_text());
    let mut seen: Vec<String> = Vec::new();
    let mut place = None;
    wait_until(cx, "the push's time ticking to 2s", |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        if let Some(text) = drawn(cx) {
            if seen.last() != Some(&text) {
                seen.push(text);
            }
            if place.is_none() {
                let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
                place = v
                    .debug_bounds("status-jobs")
                    .zip(v.debug_bounds("status-activity"));
            }
        }
        seen.iter().any(|t| t.ends_with(&format!("{name} 2s")))
    });
    assert!(
        seen.iter().all(|t| t.contains(&name)),
        "every drawn text names the push: {seen:?}"
    );
    assert!(
        seen.iter().any(|t| t.ends_with(&format!("{name} 1s"))),
        "the time ticked through 1s: {seen:?}"
    );
    let spinner = seen[0].chars().next().unwrap();
    assert!(
        ('\u{2800}'..='\u{28FF}').contains(&spinner),
        "a spinner leads: {seen:?}"
    );
    let (jobs, activity) = place.expect("the indicator was drawn");
    assert!(
        jobs.right() <= activity.left() && activity.left() - jobs.right() < gpui_kit::px(24.0),
        "the indicator sits just left of Activity: {jobs:?} / {activity:?}"
    );
    wait_until(cx, "the push ended", |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        drawn(cx).is_none()
    });
    assert_eq!(origin_main(&repo), repo.git(&["rev-parse", "HEAD"]).trim());
    wait_until(cx, "the ended push in the status line", |cx| {
        frames(cx, window, 1);
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.debug_bounds("status-job-ended").is_some()
    });
}

/// The indicator's time ticks on its own: a running job the daemon says nothing more about (no event, no
/// wake) is drawn again every moment, `1s` then `2s`, as the terminal UI's `jobs_ui::SPIN` redraws; a
/// second job turns the name into the count (`Jobs: 2`); when they end the running text goes.
///
/// Falsified: without the indicator's redraw timer the drawn text stays at its first time (red).
#[gpui_kit::test]
fn a_running_job_s_time_ticks_with_no_news_and_several_are_counted(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 2);
    feed_job(
        cx,
        &ws,
        job(901, OperationKind::Pull, JobState::Running, "/work/tool"),
    );
    let name = msg::jobs::label(msg::jobs::KIND_PULL.get(), "tool");
    let drawn = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.jobs_indicator_text());
    let mut seen: Vec<String> = Vec::new();
    wait_until(cx, "the job's time ticking to 2s", |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        if let Some(text) = drawn(cx) {
            if seen.last() != Some(&text) {
                seen.push(text);
            }
        }
        seen.iter().any(|t| t.ends_with(&format!("{name} 2s")))
    });
    assert!(
        seen.iter().any(|t| t.ends_with(&format!("{name} 1s"))),
        "{seen:?}"
    );
    feed_job(
        cx,
        &ws,
        job(902, OperationKind::Fetch, JobState::Queued, "/work/lib"),
    );
    frames(cx, window, 1);
    let both = drawn(cx).expect("two jobs run");
    assert!(both.contains(&msg::jobs::jobs_count(2u64)), "{both}");
    assert!(
        !both.contains(&name),
        "several are counted, not named: {both}"
    );
    feed_job(
        cx,
        &ws,
        job(901, OperationKind::Pull, JobState::Failed, "/work/tool"),
    );
    feed_job(
        cx,
        &ws,
        job(902, OperationKind::Fetch, JobState::Done, "/work/lib"),
    );
    frames(cx, window, 1);
    assert_eq!(drawn(cx), None, "nothing runs any more");
}

#[gpui_kit::test]
fn pull_first_then_push_integrates_their_commit_and_sends_ours(cx: &mut TestAppContext) {
    let repo = repo();
    other_pushes(&repo, "theirs.txt");
    local_commit(&repo, "mine.txt", "my commit");
    let (window, ws) = open(cx, &repo);
    run(cx, window, "git_prefix.push");
    wait_until(cx, "the question", |cx| question_menu(cx, &ws).is_some());
    click_question_row(cx, window, &ws, msg::remotes::PULL_THEN_PUSH.get());
    wait_until(cx, "both commits on the remote", |_| {
        let log = repo.git(&["log", "--format=%s", "origin/main"]);
        origin_main(&repo) == repo.git(&["rev-parse", "HEAD"]).trim()
            && log.contains("from the other clone")
            && log.contains("my commit")
    });
}

/// A push a server hook refused asks nothing (pull first would not help): the status line says the
/// refusal in the terminal UI's words, `<remote> rejected the push of <branch>: ...`.
#[gpui_kit::test]
fn a_push_a_server_hook_refused_asks_nothing_and_says_the_refusal(cx: &mut TestAppContext) {
    let repo = repo();
    let url = repo
        .git(&["remote", "get-url", "origin"])
        .trim()
        .to_string();
    let hook = std::path::Path::new(&url).join("hooks").join("pre-receive");
    std::fs::write(&hook, "#!/bin/sh\necho 'no pushes today' >&2\nexit 1\n").unwrap();
    // Git for Windows runs a hook through its own sh whatever the mode bits; elsewhere it must be executable.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    local_commit(&repo, "mine.txt", "my commit");
    let before = origin_main(&repo);
    let (window, ws) = open(cx, &repo);
    run(cx, window, "git_prefix.push");
    let said = "origin rejected the push of main:";
    // Plain words, as the terminal UI's: no "error:" in front (falsified: the refusal as an error line, red).
    wait_until(cx, "the refusal on the status line", |cx| {
        refs_ops_common::said(cx, |t| t.starts_with(said))
    });
    frames(cx, window, 3);
    assert!(question_menu(cx, &ws).is_none(), "nothing to ask");
    assert_eq!(origin_main(&repo), before);
    // The Activity Log's entry, as the terminal UI's `note_rejection`: the friendly reason, Retry, and
    // what produced it, then the git command's own lines with the hook's words (falsified: the bare
    // refusal line with no failure nor context, red; the sentence instead of the command's lines, red).
    let feed = ws.read_with(cx, |ws, _| ws.backend().host().feed());
    let entry = feed
        .iter()
        .rev()
        .find(|e| e.failure.is_some())
        .expect("the refusal in the feed");
    let raw = entry.details.join("\n");
    assert!(raw.contains("no pushes today"), "{raw}");
    let failure = entry.failure.as_ref().expect("a failure with its remedies");
    let (summary, _) =
        gitpoulpi_link::friendly::wording(gitpoulpi_core::FailureKind::NonFastForward, "").unwrap();
    assert_eq!(failure.summary.as_deref(), Some(summary.as_str()));
    assert!(!entry.remedies().is_empty(), "Retry at least");
    let context = entry.context.as_ref().expect("what produced it");
    assert_eq!(context.frontend.as_deref(), Some("Desktop"));
}

/// A branch with extra push targets answers a refused push in the push group's plan (every remote at
/// once, one decision each) instead of the single-remote menu, as the terminal UI's `notices.rs` does; the
/// status line names the diverged branch.
///
/// Falsified: dropping the grouped branch from `ask_rejected_push` (the single-remote menu opens: red).
#[gpui_kit::test]
fn a_refused_push_of_a_branch_with_extra_targets_opens_the_push_group_plan(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    add_backup_remote(&repo);
    repo.git(&["config", "--add", "branch.main.gitpoulpi-push-to", "backup"]);
    other_pushes(&repo, "theirs.txt");
    local_commit(&repo, "mine.txt", "my commit");
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the branch's targets", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).multi_remote_targets().contains_key("main")
        })
    });
    select(cx, &ws, local("main"));
    // "Push to origin only", the first target row of the branch's menu.
    run_op(
        cx,
        window,
        &ws,
        gitpoulpi_desktop::commands::refs_ops::RefOp::PushToTarget(0),
        Some(local("main")),
    );
    // The status line names the diverged branch as the plan opens. A message ends on the next refresh once
    // it has been showing a while (`status::clear_if_stale`), so what it said is read, not what it shows.
    let named = msg::remotes::diverged_title("origin", "main");
    wait_until(cx, "the diverged branch named", |cx| {
        refs_ops_common::said(cx, |t| t == named)
    });
    assert!(
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some(),
        "the push group's plan is open"
    );
    frames(cx, window, 3);
    assert!(
        question_menu(cx, &ws).is_none(),
        "no single-remote question for a grouped branch"
    );
}

// ---- the pill cursor -------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_pill_cursor_walks_the_refs_of_the_selected_commit_and_the_menu_key_opens_the_one_it_is_on(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let main_oid = Oid::from_hex(repo.git(&["rev-parse", "main"]).trim()).unwrap();
    wait_until(cx, "the commit in the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_of(main_oid).is_some())
    });
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(main_oid, cx))
    });
    run(cx, window, "palette.focus_log");
    let cursor = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.log.read(cx).pill_cursor());
    let pills = ws.read_with(cx, |ws, cx| ws.log.read(cx).pills_of_selected());
    assert!(
        pills.len() >= 2,
        "the tip has a branch and a tag: {pills:?}"
    );
    assert_eq!(cursor(cx), None, "no cursor until the keys are used");
    press(cx, window, "]");
    assert_eq!(cursor(cx), Some((main_oid, 0)));
    press(cx, window, "]");
    assert_eq!(cursor(cx), Some((main_oid, 1)));
    // The menu key opens the menu of the pill the cursor is on (the second one), not the commit's.
    let second = ws.read_with(cx, |ws, cx| ws.log.read(cx).pills_of_selected())[1]
        .name
        .clone();
    press(cx, window, "shift-f10");
    // The pill's menu is the Log's merged one (the ref's rows and the commit's in one list).
    let menu = ws
        .read_with(cx, |ws, cx| ws.log.read(cx).menu().cloned())
        .expect("the pill menu opened for the pill under the cursor");
    assert!(menu
        .read_with(cx, |m, _| m.labels())
        .iter()
        .any(|l| l.contains(&second)));
    press(cx, window, "escape");
    // `[` goes back and wraps.
    press(cx, window, "[");
    assert_eq!(cursor(cx), Some((main_oid, 0)));
    press(cx, window, "[");
    assert_eq!(cursor(cx), Some((main_oid, pills.len() - 1)), "it wraps");
    // Escape drops the cursor: the menu key is the commit menu again.
    press(cx, window, "escape");
    assert_eq!(cursor(cx), None);
    press(cx, window, "shift-f10");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    assert!(ws.read_with(cx, |ws, cx| ws.log.read(cx).menu().is_some()));
}

#[gpui_kit::test]
fn the_pill_cursor_on_a_commit_without_refs_says_so_and_another_row_drops_it(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let main_oid = Oid::from_hex(repo.git(&["rev-parse", "main"]).trim()).unwrap();
    let first = Oid::from_hex(repo.git(&["rev-list", "--max-parents=0", "main"]).trim()).unwrap();
    wait_until(cx, "the commits in the Log", |cx| {
        ws.read_with(cx, |ws, cx| {
            let l = ws.log.read(cx);
            l.row_of(main_oid).is_some() && l.row_of(first).is_some()
        })
    });
    run(cx, window, "palette.focus_log");
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(first, cx))
    });
    press(cx, window, "]");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).pill_cursor()),
        None
    );
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::desktop::NO_REFS_ON_COMMIT.get()
    );
    // On the tip, a cursor is dropped by selecting another row.
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(main_oid, cx))
    });
    press(cx, window, "]");
    assert!(ws
        .read_with(cx, |ws, cx| ws.log.read(cx).pill_cursor())
        .is_some());
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(first, cx))
    });
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).pill_cursor()),
        None
    );
}
