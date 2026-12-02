//! A remote branch's pill in the Log carries its full `origin/x` name into a drag (the pill shows the bare
//! name), so dropping it on another remote pill of the same remote offers "Start a pull request" like the
//! Refs pane does (terminal UI 1.4.0). Real drag between two pills.

use crate::log_audit_common;

use gitpoulpi_i18n::msg::{menu_drop, pull_request};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, MouseButton, TestAppContext};
use log_audit_common::*;

/// Three commits: `origin/x` on the oldest, `origin/y` on the next, the checked-out `main` on the newest, so
/// each remote branch is alone in its row and shows as a pill. The remote is on a host the app can address.
fn remote_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/x")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .push("HEAD:refs/heads/y")
        .unwrap()
        .commit_file("c.txt", "c\n", "add c")
        .unwrap()
        .build();
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "https://github.com/acme/app.git",
    ]);
    repo
}

#[gpui_kit::test]
fn a_remote_pill_dropped_on_another_remote_pill_offers_the_pull_request_row(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, remote_repo(), 4);
    let from = bounds(&mut win, "log-pill-2").center();
    let to = bounds(&mut win, "log-pill-1").center();
    win.v.simulate_mouse_down(from, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, Some(MouseButton::Left), NO_MODS);
        redraw(cx, &mut win);
    }
    win.v.simulate_mouse_up(to, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    let menu = win
        .ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the drop menu opened: the pill carried `origin/x`, not `x`");
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert_eq!(
        labels,
        vec![format!(
            "\u{21F1}  {}",
            menu_drop::start_pr("origin/y", "origin/x")
        )]
    );
    // The row works (the Create form needs a linked host, which this window has not: it says so).
    assert_eq!(menu.read_with(cx, |m, _| m.refusal(0)), None);
    let _ = pull_request::HOST_UNKNOWN;
}

/// A local branch and its remote-tracking branch on one commit are one pill; a branch dropped on that pill
/// gets the rows of both halves in one menu (merge, rebase onto the local one, then a rule, then the push
/// rows of the remote one), like the terminal UI's combined drop (1.4.2).
#[gpui_kit::test]
fn a_branch_dropped_on_a_combined_pill_offers_the_rows_of_both_halves(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .build();
    repo.git(&["checkout", "-q", "-b", "feat"]);
    std::fs::write(repo.root().join("c.txt"), "c\n").unwrap();
    repo.git(&["add", "c.txt"]);
    repo.git(&["commit", "-q", "-m", "add c"]);
    repo.git(&["fetch", "-q", "origin"]);
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "https://github.com/acme/app.git",
    ]);
    let mut win = open_drawn(cx, repo, 3);
    let from = bounds(&mut win, "log-pill-0").center();
    let to = bounds(&mut win, "log-pill-1").center();
    win.v.simulate_mouse_down(from, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, Some(MouseButton::Left), NO_MODS);
        redraw(cx, &mut win);
    }
    win.v.simulate_mouse_up(to, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    let menu = win
        .ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the drop menu opened");
    let labels = menu.read_with(cx, |m, _| m.labels());
    println!("{labels:#?}");
    assert!(
        labels
            .iter()
            .any(|l| l.contains("feat") && l.contains("main") && !l.contains("origin/main")),
        "the local half's rows: {labels:?}"
    );
    assert!(
        labels.iter().any(|l| l.contains("origin/main")),
        "the remote half's rows: {labels:?}"
    );
}
