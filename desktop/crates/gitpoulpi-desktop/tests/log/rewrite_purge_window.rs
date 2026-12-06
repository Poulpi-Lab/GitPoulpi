//! Headless tests of the purge screen and the host's branch-protection how-to of the history-rewrite
//! workbench, on the real main window: a real rewrite of a repository whose branch was pushed to a local
//! bare remote, the purge that deletes the old history for good (asked first, nothing highlighted), what
//! still holds it with its fix, the palette's way in, and the how-to of a repository on a known host (no
//! request is made: the repository is not linked, so only the settings links built from its remote's URL).

#![cfg(feature = "history-rewrite")]

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_core::domain::rewrite::{PurgeBlockerKind, PurgeStatus};
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::history::rewrite::{PlanState, RewriteView, Run};
use gitpoulpi_i18n::msg::{rewrite_host as h, rewrite_view as t};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

type Ws = Entity<gitpoulpi_desktop::app::Workspace>;

fn linear() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two")
        .unwrap()
        .build()
}

fn view(cx: &mut TestAppContext, ws: &Ws) -> Entity<RewriteView> {
    ws.read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .expect("the workbench is open")
}

fn dialog_up(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| dialogs::current(cx).is_some())
}

/// Rewrites `one` to `uno` in a repository whose `feature` branch is pushed to a local bare remote, and
/// leaves the workbench open on the result. Returns the old head.
fn rewritten(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    remote: &str,
) -> (AnyWindowHandle, Ws, String) {
    repo.git(&["init", "-q", "--bare", remote]);
    repo.git(&["remote", "add", "origin", remote]);
    // Not `main`: the default branches are protected.
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.git(&["push", "-q", "-u", "origin", "feature"]);
    let old = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let (window, ws) = open_log(cx, repo, 3);
    run(cx, window, "palette.rewrite_rule_message_replace");
    let v = view(cx, &ws);
    for (label, text) in [(t::F_FIND.get(), "one"), (t::F_WITH.get(), "uno")] {
        let (label, text) = (label.to_string(), text.to_string());
        cx.update_window(window, |_, w, cx| {
            assert!(v.update(cx, |v, cx| v.type_into(&label, &text, w, cx)));
        })
        .unwrap();
    }
    cx.run_until_parked();
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.plan_state()) == PlanState::Current
    });
    press(cx, window, "ctrl-s");
    // The pushed-history question is drawn inside the workbench: "1" answers "Rewrite anyway".
    wait_until(cx, "the question", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.question_open())
    });
    press(cx, window, "1");
    wait_until(cx, "the result", |cx| {
        view(cx, &ws).read_with(cx, |v, _| matches!(v.run_state(), Run::Done(_)))
    });
    (window, ws, old)
}

#[gpui_kit::test]
fn the_purge_fetches_what_holds_the_old_history_asks_first_and_deletes_it_for_good(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let remote = tempfile::tempdir().unwrap();
    let (window, ws, old) = rewritten(cx, &repo, remote.path().to_str().unwrap());
    assert!(repo.try_git(&["cat-file", "-e", &old]).is_some());

    // The result's button opens the screen (this is its method) and asks the daemon.
    view(cx, &ws).update(cx, |v, cx| v.open_purge(false, cx));
    wait_until(cx, "the check", |cx| {
        view(cx, &ws).read_with(cx, |v, _| {
            v.purge_screen().is_some_and(|s| s.check().is_some())
        })
    });
    let (entries, blockers) = view(cx, &ws).read_with(cx, |v, _| {
        let s = v.purge_screen().unwrap();
        (
            s.check().unwrap().entries.len(),
            s.blockers()
                .iter()
                .map(|b| (b.kind, b.name.clone()))
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(entries, 1);
    // The remote-tracking ref still names the old history; nothing is purged while that is so.
    assert!(
        blockers
            .iter()
            .any(|(k, n)| *k == PurgeBlockerKind::RemoteTracking && n.contains("origin/feature")),
        "{blockers:?}"
    );
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.purge_screen().unwrap().can_purge()));
    press(cx, window, "p");
    assert!(
        !dialog_up(cx),
        "Purge is unavailable while something holds the old history"
    );

    // The remote got the rewritten branch: "fetch" moves the tracking ref, and the check is asked again.
    repo.git(&["push", "-q", "--force", "origin", "feature"]);
    let at = blockers
        .iter()
        .position(|(k, _)| *k == PurgeBlockerKind::RemoteTracking)
        .unwrap();
    view(cx, &ws).update(cx, |v, cx| v.purge_fix(at, cx));
    wait_until(cx, "the fetch and the new check", |cx| {
        view(cx, &ws).read_with(cx, |v, _| {
            v.purge_screen().is_some_and(|s| {
                !s.busy()
                    && !s
                        .blockers()
                        .iter()
                        .any(|b| b.kind == PurgeBlockerKind::RemoteTracking)
            })
        })
    });
    // `main` was not rewritten (it was outside the scope): it still holds the old history. No fix can
    // change that for the person, so its row copies the name; deleting the branch is theirs to do.
    let left = view(cx, &ws).read_with(cx, |v, _| {
        v.purge_screen()
            .unwrap()
            .blockers()
            .iter()
            .map(|b| (b.kind, b.name.clone()))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        left,
        vec![(PurgeBlockerKind::Branch, "refs/heads/main".to_string())]
    );
    view(cx, &ws).update(cx, |v, cx| v.purge_fix(0, cx));
    let clip = cx
        .update(|cx| cx.read_from_clipboard())
        .and_then(|c| c.text());
    assert_eq!(clip.as_deref(), Some("refs/heads/main"));
    repo.git(&["branch", "-q", "-D", "main"]);
    press(cx, window, "r");
    wait_until(cx, "the purge to become available", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.purge_screen().is_some_and(|s| s.can_purge()))
    });

    // The question has no default answer: "p" asks, a stray Enter answers nothing, "2" says no.
    press(cx, window, "p");
    assert!(dialog_up(cx));
    press(cx, window, "enter");
    assert!(dialog_up(cx), "a stray Enter answers nothing");
    answer(cx, window, 1);
    assert!(
        repo.try_git(&["cat-file", "-e", &old]).is_some(),
        "nothing was purged"
    );
    assert!(view(cx, &ws).read_with(cx, |v, _| v.purge_screen().unwrap().outcome().is_none()));

    // Yes: the old history is gone from this clone, verified.
    press(cx, window, "p");
    answer(cx, window, 0);
    wait_until(cx, "the purge", |cx| {
        view(cx, &ws).read_with(cx, |v, _| {
            v.purge_screen().is_some_and(|s| s.outcome().is_some())
        })
    });
    let status = view(cx, &ws).read_with(cx, |v, _| {
        v.purge_screen().unwrap().outcome().unwrap().status
    });
    assert_eq!(status, PurgeStatus::Purged);
    assert!(
        repo.try_git(&["cat-file", "-e", &old]).is_none(),
        "the old head is gone"
    );
    // The new history stays.
    assert!(repo.git(&["log", "--format=%s", "HEAD"]).contains("uno"));
    // Escape closes the screen, back to the workbench (it was not opened by the palette).
    press(cx, window, "escape");
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.purge_open()));
    assert!(ws.read_with(cx, |ws, _| ws.history_open()));
}

#[gpui_kit::test]
fn the_palette_row_opens_the_purge_and_closing_it_closes_the_workbench(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_purge");
    assert!(ws.read_with(cx, |ws, _| ws.history_open()));
    wait_until(cx, "the check", |cx| {
        view(cx, &ws).read_with(cx, |v, _| {
            v.purge_screen().is_some_and(|s| s.error().is_some())
        })
    });
    // No rewrite in the undo history: the daemon says so, the screen shows it and Purge is not available.
    let (error, can) = view(cx, &ws).read_with(cx, |v, _| {
        let s = v.purge_screen().unwrap();
        (s.error().map(str::to_string).unwrap(), s.can_purge())
    });
    assert!(error.contains("no history rewrite"), "{error}");
    // The terminal UI's error is the daemon's text, without a lead-in.
    assert!(error.starts_with("cannot rewrite history"), "{error}");
    assert!(!can);
    press(cx, window, "p");
    assert!(!dialog_up(cx));
    // The footer as the terminal UI's: the failure above the hint, and the screen takes the whole
    // workbench (no rules line nor Preview / Apply under it).
    use crate::gesture_common::{bounds, centre, click_at, drawn};
    let message = bounds(cx, window, "purge-message");
    let hint = bounds(cx, window, "purge-line");
    assert!(message.bottom() <= hint.top(), "{message:?} above {hint:?}");
    assert!(
        !drawn(cx, window, "rewrite-save"),
        "the workbench's own rows are hidden"
    );
    // Its last button is Close, and a click on it closes the workbench with it.
    let at = centre(cx, window, "purge-cancel");
    click_at(cx, window, at, Default::default());
    assert!(
        !ws.read_with(cx, |ws, _| ws.history_open()),
        "the workbench closed with it"
    );
}

/// Escape closes the purge screen and the workbench.
#[gpui_kit::test]
fn escape_closes_the_purge_and_the_workbench(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_purge");
    wait_until(cx, "the check", |cx| {
        view(cx, &ws).read_with(cx, |v, _| {
            v.purge_screen().is_some_and(|s| s.error().is_some())
        })
    });
    press(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
}

#[gpui_kit::test]
fn the_howto_of_a_repository_on_a_known_host_lists_the_three_ways_and_copies_and_opens_a_link(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    repo.git(&[
        "remote",
        "add",
        "origin",
        "https://github.com/acme/widgets.git",
    ]);
    let log = tempfile::tempdir().unwrap();
    let opened = log.path().join("opened.txt");
    std::env::set_var("GITPOULPI_OPEN_LOG", &opened);
    let (window, ws) = open_log(cx, &repo, 3);
    // Alt+H without a workbench says which one to open first; with one, the how-to opens.
    run(cx, window, "git_prefix.rewrite_workbench");
    wait_until(cx, "the host", |cx| {
        press(cx, window, "alt-h");
        view(cx, &ws).read_with(cx, |v, _| v.howto_open())
    });
    assert!(
        view(cx, &ws).read_with(cx, |v, _| v.howto_open()),
        "the how-to opened"
    );
    let links = view(cx, &ws).read_with(cx, |v, _| v.howto_links());
    assert!(
        links.contains(&"https://github.com/acme/widgets/settings/branches".to_string()),
        "{links:?}"
    );
    assert!(links.len() >= 3, "{links:?}");
    // Not linked to a host: the how-to says the protection was not read.
    assert!(view(cx, &ws).read_with(cx, |v, _| v.host().is_some_and(|h| !h.asked)));
    // Right picks the next link, C copies it, O opens it.
    press(cx, window, "right");
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.howto_picked()),
        Some(1)
    );
    press(cx, window, "c");
    let clip = cx
        .update(|cx| cx.read_from_clipboard())
        .and_then(|c| c.text());
    assert_eq!(clip.as_deref(), Some(links[1].as_str()));
    press(cx, window, "o");
    assert_eq!(
        view(cx, &ws)
            .read_with(cx, |v, _| v.notice().map(|n| n.text.clone()))
            .as_deref(),
        Some(h::OPENED.get())
    );
    let log_text = std::fs::read_to_string(&opened).unwrap();
    assert!(log_text.contains(&links[1]), "{log_text}");
    // Escape closes the how-to and keeps the workbench.
    press(cx, window, "escape");
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.howto_open()));
    assert!(ws.read_with(cx, |ws, _| ws.history_open()));
    std::env::remove_var("GITPOULPI_OPEN_LOG");
}

#[gpui_kit::test]
fn the_howto_of_a_repository_without_a_host_says_so(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "git_prefix.rewrite_workbench");
    press(cx, window, "alt-h");
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.howto_open()));
    assert_eq!(
        view(cx, &ws)
            .read_with(cx, |v, _| v.notice().map(|n| n.text.clone()))
            .as_deref(),
        Some(gitpoulpi_i18n::msg::desktop::HISTORY_NO_HOST.get())
    );
}
