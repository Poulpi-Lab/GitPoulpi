//! The Refs pane collapses by itself while the centre shows a sub-mode (a diff, the merge editor, ...)
//! and comes back when the Log returns, as the terminal UI's does: a toggle made inside the sub-mode
//! stands until it is left, the Log's own state is what comes back and what is saved.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::app::{BannerButton, Workspace};
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

const SOURCE: &str = "fn main() {\n    let total = 1;\n}\n";

fn frames(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn shown(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) -> bool {
    frames(cx, window);
    ws.read_with(cx, |ws, _| ws.left_pane_shown())
}

/// What is saved for the Refs pane (the Log's own state).
fn saved(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| PrefsStore::get(cx).layout().show_left)
}

fn toggle(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    ws.update(cx, |ws, cx| ws.toggle_left(cx));
    cx.run_until_parked();
}

fn open_diff(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged) == 1
                && ws.right.read(cx).shows_working_changes()
        })
    });
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.click_row(
                StatusSection::Unstaged,
                0,
                gpui_kit::Modifiers::default(),
                cx,
            )
        })
    });
    run(cx, window, "status.open_diff");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
}

fn open_with_change(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Workspace>, FixtureRepo) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.rs", SOURCE, "add a")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.rs"), SOURCE.replace("= 1", "= 2")).unwrap();
    let (window, ws) = open_log(cx, &repo, 2);
    (window, ws, repo)
}

#[gpui_kit::test]
fn a_diff_collapses_the_refs_pane_and_the_log_brings_it_back(cx: &mut TestAppContext) {
    let (window, ws, _repo) = open_with_change(cx);
    assert!(shown(cx, window, &ws), "the Log shows the Refs pane");
    open_diff(cx, window, &ws);
    assert!(!shown(cx, window, &ws), "the diff takes the width");
    assert!(saved(cx), "the automatic collapse is not saved");
    run(cx, window, "palette.focus_log");
    assert!(shown(cx, window, &ws), "back in the Log the pane is back");
    assert!(saved(cx));
}

#[gpui_kit::test]
fn a_toggle_inside_the_sub_mode_wins_until_it_is_left_and_the_logs_state_returns(
    cx: &mut TestAppContext,
) {
    let (window, ws, _repo) = open_with_change(cx);
    open_diff(cx, window, &ws);
    assert!(!shown(cx, window, &ws));
    // The keyboard toggle shows the pane in the diff, and it stays while the diff is open.
    toggle(cx, &ws);
    assert!(shown(cx, window, &ws), "the user's toggle wins in the diff");
    assert!(shown(cx, window, &ws), "and stays");
    assert!(saved(cx), "the Log's state is what is saved");
    // Back in the Log: its own state (shown) is back.
    run(cx, window, "palette.focus_log");
    assert!(shown(cx, window, &ws));

    // The user collapses it in the Log: a diff keeps it collapsed, the Log gives the choice back.
    toggle(cx, &ws);
    assert!(!shown(cx, window, &ws));
    assert!(!saved(cx));
    open_diff(cx, window, &ws);
    assert!(!shown(cx, window, &ws));
    toggle(cx, &ws);
    assert!(shown(cx, window, &ws), "shown by hand in the diff");
    assert!(
        !saved(cx),
        "the Log had it collapsed: that is what is saved"
    );
    run(cx, window, "palette.focus_log");
    assert!(
        !shown(cx, window, &ws),
        "the Log's own collapse comes back, whatever the diff did"
    );
}

const BASE: &str = "fn one() {}\nfn two() {}\nfn three() {}\nfn four() {}\n";

#[gpui_kit::test]
fn the_merge_editor_collapses_the_refs_pane_and_closing_it_restores_it(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("app.rs", BASE, "add app")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(
        &repo,
        "app.rs",
        &BASE.replace("two()", "two_side()"),
        "side",
    );
    repo.git(&["checkout", "-q", &main]);
    git_commit(
        &repo,
        "app.rs",
        &BASE.replace("two()", "two_main()"),
        "main",
    );
    assert!(repo.try_git(&["merge", "side"]).is_none());
    let (window, ws) = open_log(cx, &repo, 3);
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
    assert!(shown(cx, window, &ws));
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.banner_click(BannerButton::Resolve, w, cx))
    })
    .unwrap();
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    assert!(!shown(cx, window, &ws), "the merge editor takes the width");
    assert!(saved(cx));
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.close_view(w, cx))
    })
    .unwrap();
    assert!(shown(cx, window, &ws), "closing the editor restores it");
}
