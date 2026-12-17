//! The corner of a graph edge that leaves a commit for another lane (the fork where a branch starts,
//! the merge where it comes back) is a quarter circle of half the lane spacing (one cell), over twice the
//! small fillet, so an edge starting at a commit reads apart from a lane that only passes through.
//! Through the real window: the Log of a repository with one branch merged back draws exactly two
//! corners (the fork and the merge), both that wide, every other row none, and the radius follows the
//! zoom. The merge commit is a filled dot between the small circles and the avatar circles.

use crate::commit_ops_common::git_commit;
use crate::log_audit_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

/// main: initial, a, then `side` (two commits) forked from a, one more commit on main, and `side`
/// merged back with a merge commit.
pub(crate) fn merged_repo() -> FixtureRepo {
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
fn the_fork_and_merge_corners_are_wide_and_passing_lanes_have_none(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, merged_repo(), 6);
    let n = win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
    assert_eq!(n, 6, "merge, main more, side two, side one, add a, initial");
    let drawn = corners(cx, &mut win);
    // Half the 18 px lane spacing (one 9 px cell), under half the 22 px row, at 100 %.
    let wide = 9.0f32;
    let small = 9.0f32 / 2.0 * 0.85;
    let rows: Vec<usize> = drawn.iter().map(|(r, _)| *r).collect();
    assert_eq!(
        rows,
        vec![0, 4],
        "a corner on the merge row and on the fork row only, the side's own rows and main's \
         row between them pass straight through: {drawn:?}"
    );
    for (row, r) in &drawn {
        assert!(
            (r - wide).abs() < 0.01,
            "row {row}: the corner of an edge leaving a commit is wide ({r} vs {wide})"
        );
        assert!(*r > 2.0 * small, "row {row}: {r} is over twice {small}");
    }

    // The radius scales with the zoom.
    cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::set_setting(cx, "desktop.ui.zoom_percent", "200")
    })
    .unwrap();
    let zoomed = corners(cx, &mut win);
    assert!(!zoomed.is_empty());
    for (row, r) in &zoomed {
        assert!(
            (r - 2.0 * wide).abs() < 0.1,
            "row {row}: at 200 % the corner is twice as wide ({r})"
        );
    }
}

/// The merge commit (row 0) is one filled dot, a bit larger than the small circles of the default look
/// and smaller than an avatar circle, and twice as large at 200 %.
#[gpui_kit::test]
fn the_merge_commit_is_a_filled_dot(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::graph::Mark;
    // The avatars off the graph, so the other commits are the small circles.
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("desktop.toml"),
        "[ui]\navatars = \"off\"\n",
    )
    .unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    let mut win = open_drawn_in(cx, merged_repo(), 6, path);
    let nodes = |cx: &mut TestAppContext, win: &mut Win| {
        gitpoulpi_desktop::graph::take_drawn_nodes();
        redraw(cx, win);
        let mut out = gitpoulpi_desktop::graph::take_drawn_nodes();
        out.sort_by_key(|n| n.0);
        out.dedup_by_key(|n| n.0);
        out
    };
    let outer = |marks: &[Mark]| {
        marks
            .iter()
            .map(|m| match *m {
                Mark::Ring { r, half_w } => r + half_w,
                Mark::Disc { r } => r,
            })
            .fold(0.0f32, f32::max)
    };
    let drawn = nodes(cx, &mut win);
    let merge = &drawn.iter().find(|n| n.0 == 0).expect("the merge row").1;
    let [Mark::Disc { r: dot }] = merge.as_slice() else {
        panic!("a merge is one filled dot: {merge:?}")
    };
    let dot = *dot;
    // 1.3 x the 3.96 px plain node at 100 %.
    assert!((5.0..5.3).contains(&dot), "merge dot radius {dot}");
    // A bit larger than a commit's small circle (the avatars off), and smaller than
    // an avatar circle.
    for (row, marks, _) in drawn.iter().filter(|n| n.0 != 0) {
        let o = outer(marks);
        assert!(
            dot > o,
            "row {row}: larger than the small circle ({dot} vs {o})"
        );
    }
    assert!(dot < 0.75 * gitpoulpi_desktop::graph::AVATAR_NODE_R);
    cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::set_setting(cx, "desktop.ui.zoom_percent", "200")
    })
    .unwrap();
    let zoomed = nodes(cx, &mut win);
    let merge = &zoomed.iter().find(|n| n.0 == 0).expect("the merge row").1;
    let [Mark::Disc { r }] = merge.as_slice() else {
        panic!("{merge:?}")
    };
    assert!((r - 2.0 * dot).abs() < 0.3, "twice as large at 200 %: {r}");
}
