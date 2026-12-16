//! Headless tests of what the tabs hold out of sight (`app::tabs::warm`): cycling through more tabs than
//! the warm set keeps the data of the last ones shown only, a tab that gave its data back is shown again
//! with its Log loaded and its selection where it was, and a closed tab frees its workspace.

use crate::tabs_common;

use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::warm::{THAW_POLL, WARM_TABS};
use gpui_kit::TestAppContext;
use tabs_common::*;

/// Shows tab `i` and waits until it is on screen (a cold tab reads its Log first). Once it is, its Log
/// holds its commits: it is never shown loading.
fn show(cx: &mut TestAppContext, w: &Win, i: usize) {
    // Read in the update that asks for the tab: a tab on screen at once must hold its Log already.
    let shown_cold = w.with(cx, move |s, window, cx| {
        s.activate(Which::Repo(i), window, cx);
        s.active_tab() == Which::Repo(i)
            && s.workspace_at(i).is_some_and(|ws| ws.read(cx).is_cold(cx))
    });
    assert!(!shown_cold, "tab {i} was shown while its Log was out");
    wait_until(cx, "the tab on screen", |cx| {
        cx.executor().advance_clock(THAW_POLL);
        w.active(cx) == Which::Repo(i)
    });
    let ws = w.ws(cx, i);
    assert!(
        !ws.read_with(cx, |ws, cx| ws.is_cold(cx)),
        "tab {i} was shown before its Log was back"
    );
}

/// The tabs whose Log holds commits.
fn held(cx: &mut TestAppContext, w: &Win, tabs: usize) -> Vec<usize> {
    let mut warm = Vec::new();
    for i in 0..tabs {
        let ws = w.ws(cx, i);
        if commits(cx, &ws) > 0 {
            warm.push(i);
        }
    }
    warm
}

#[gpui_kit::test]
fn cycling_through_many_tabs_keeps_the_data_of_the_last_ones_shown_only(cx: &mut TestAppContext) {
    const TABS: usize = WARM_TABS + 2;
    let repos: Vec<_> = (0..TABS).map(|k| repo_with(3 + k)).collect();
    let mut w = open_on(cx, repos[0].root());
    let first = w.ws(cx, 0);
    wait_commits(cx, &first, 3);
    // The first tab's second row is selected before it goes out of sight.
    let log = first.read_with(cx, |ws, _| ws.log.clone());
    log.update(cx, |l, cx| l.select(1, cx));
    let chosen = log.read_with(cx, |l, _| l.selected_commit()).unwrap();
    for (k, repo) in repos.iter().enumerate().skip(1) {
        w.open_path(cx, repo.root());
        let ws = w.ws(cx, k);
        wait_commits(cx, &ws, 3 + k);
    }
    cx.run_until_parked();

    // Only the tabs shown last keep their commits; the others gave them back.
    let warm = held(cx, &w, TABS);
    assert_eq!(warm, (TABS - WARM_TABS..TABS).collect::<Vec<_>>());
    for i in 0..TABS - WARM_TABS {
        let ws = w.ws(cx, i);
        assert!(ws.read_with(cx, |ws, cx| ws.is_cold(cx)), "tab {i}");
    }
    assert_eq!(w.shell.read_with(cx, |s, _| s.warm_tabs().len()), WARM_TABS);

    // Round after round, every tab comes back whole and the held data stays bounded.
    for round in 0..3 {
        for i in 0..TABS {
            show(cx, &w, i);
            let ws = w.ws(cx, i);
            assert_eq!(commits(cx, &ws), 3 + i, "round {round}, tab {i}");
            let warm = held(cx, &w, TABS);
            assert!(
                warm.len() <= WARM_TABS,
                "round {round}, tab {i}: {warm:?} hold their commits"
            );
            assert!(warm.contains(&i));
        }
    }

    // The first tab, out of the warm set, comes back with its selection on the same commit, even though a
    // commit landed above it meanwhile.
    let first = w.ws(cx, 0);
    assert!(first.read_with(cx, |ws, cx| ws.is_cold(cx)));
    plain_commit(repos[0].root(), "lands while away");
    show(cx, &w, 0);
    wait_commits(cx, &first, 4);
    let back = first.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit());
    assert_eq!(back, Some(chosen));
    w._repos.extend(repos);
}

#[gpui_kit::test]
fn a_closed_tab_frees_its_workspace_and_its_place_in_the_warm_set(cx: &mut TestAppContext) {
    let (a, b) = (repo_with(2), repo_with(3));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    let ws_b = w.ws(cx, 1);
    wait_commits(cx, &ws_b, 3);
    let gone = ws_b.downgrade();
    let log_gone = ws_b.read_with(cx, |ws, _| ws.log.downgrade());
    drop(ws_b);

    w.with(cx, |s, window, cx| s.close_now(vec![1], window, cx));
    cx.run_until_parked();
    assert_eq!(w.paths(cx).len(), 1);
    assert!(
        gone.upgrade().is_none(),
        "the closed tab's workspace is still alive"
    );
    assert!(
        log_gone.upgrade().is_none(),
        "the closed tab's Log is still alive"
    );
    let warm = w.shell.read_with(cx, |s, _| s.warm_tabs().to_vec());
    assert_eq!(warm.len(), 1, "{warm:?}");
    assert!(gitpoulpi_session::same_repo_path(&warm[0], a.root()));
    let _keep = (a, b);
}
