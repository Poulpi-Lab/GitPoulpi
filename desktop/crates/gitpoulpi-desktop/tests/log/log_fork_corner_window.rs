//! The corner of a graph edge that leaves a commit for another lane (the fork where a branch starts,
//! the merge where it comes back) is a quarter circle as wide as the lane spacing (two 9 px cells), so an
//! edge starting at a commit sweeps plainly away from it while a lane that only passes through stays
//! straight. Through the real window: the Log of a repository with one branch merged back draws exactly
//! two corners (the merge and the fork), each running on into the next row, every other row none, and
//! the radius follows the zoom.

use crate::commit_ops_common::git_commit;
use crate::log_audit_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

/// main: initial, a, then `side` (two commits) forked from a, one more commit on main, and `side`
/// merged back with a merge commit.
fn merged_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(&repo, "s1.txt", "one\n", "side one");
    git_commit(&repo, "s2.txt", "two\n", "side two");
    repo.git(&["checkout", "-q", &main]);
    git_commit(&repo, "m.txt", "m\n", "main more");
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    repo
}

/// The corners the next frame draws, as (row, radius), sorted by row.
fn corners(cx: &mut TestAppContext, win: &mut Win) -> Vec<(usize, f32)> {
    gitpoulpi_desktop::graph::take_drawn_corners();
    redraw(cx, win);
    let mut out = gitpoulpi_desktop::graph::take_drawn_corners();
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    out.dedup_by(|a, b| a.0 == b.0 && (a.1 - b.1).abs() < 1e-3);
    out
}

#[gpui_kit::test]
fn the_fork_and_merge_curves_span_a_lane_and_passing_lanes_have_none(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, merged_repo(), 6);
    let n = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
    assert_eq!(n, 6, "merge, main more, side two, side one, add a, initial");
    let drawn = corners(cx, &mut win);
    // One lane spacing at 100 %: two 9 px cells. The fork's curve meets the side's first commit right
    // above it, so it stops short of that circle: still past the row's middle (11 px), into the next row.
    let spacing = 2.0 * 9.0f32;
    let half_row = 22.0f32 / 2.0;
    let rows: Vec<usize> = drawn.iter().map(|(r, _)| *r).collect();
    assert_eq!(
        rows,
        vec![0, 4],
        "a corner on the merge row and on the fork row only, the side's own rows and main's \
         row between them pass straight through: {drawn:?}"
    );
    assert!(
        (drawn[0].1 - spacing).abs() < 0.01,
        "the merge's curve is one lane spacing wide: {drawn:?}"
    );
    assert!(
        drawn[1].1 > half_row + 2.0 && drawn[1].1 <= spacing,
        "the fork's curve runs on into the row above, short of the node there: {drawn:?}"
    );
    // The radius scales with the zoom.
    cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::set_setting(cx, "desktop.ui.zoom_percent", "200")
    })
    .unwrap();
    let zoomed = corners(cx, &mut win);
    assert_eq!(zoomed.len(), 2, "{zoomed:?}");
    for ((row, r), (_, one)) in zoomed.iter().zip(&drawn) {
        assert!(
            (r - 2.0 * one).abs() < 0.2,
            "row {row}: at 200 % the curve is twice as wide ({r} vs {one})"
        );
    }
}
