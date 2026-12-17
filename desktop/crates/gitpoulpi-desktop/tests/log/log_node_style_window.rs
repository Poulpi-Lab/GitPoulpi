//! The commit nodes, through the real window. `ui.avatars` alone decides whether the commits hold their
//! authors' pictures (`graph`), else they are the small circles; the merge commit look
//! (`desktop.ui.log_node_style`) only changes the merge commits: a ringed dot, the filled dot (default),
//! or the author's avatar (with the avatars in the graph only, else the filled dot). Picked from the
//! command palette it applies at once, it round-trips through `desktop.toml`, is a Settings row of
//! Log & Graph, and the words of the earlier commit node style still read (`dots` and `large_dots` as
//! the filled dot, `avatars` as the avatar).

use crate::log_audit_common::*;
use crate::log_fork_corner_window::merged_repo;
use gitpoulpi_desktop::graph::Mark;
use gpui_kit::{AppContext as _, Hsla, TestAppContext};

/// The merge commit's row in [`merged_repo`]: merge, main more, side two, side one, add a, initial.
pub(crate) const MERGE_ROW: usize = 0;
pub(crate) const ROWS: usize = 6;

pub(crate) fn set(cx: &mut TestAppContext, win: &mut Win, key: &str, value: &str) {
    cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::set_setting(cx, key, value))
        .unwrap();
    redraw(cx, win);
}

/// Runs the palette row labelled `label`, as a click on it does.
fn run_palette(cx: &mut TestAppContext, win: &mut Win, label: &str) {
    cx.update_window(win.window, |_, w, cx| {
        let state = gitpoulpi_desktop::commands::context::window_state(w, cx);
        let rows = gitpoulpi_desktop::commands::palette::rows(
            "merge commit look",
            state.palette_context(),
        );
        let row = rows
            .into_iter()
            .find(|r| r.label.as_ref() == label)
            .unwrap_or_else(|| panic!("the palette lists {label}"));
        (row.run)(w, cx);
    })
    .unwrap();
    redraw(cx, win);
}

/// The commit nodes the next frame draws: per row, its circles and their colour.
pub(crate) fn nodes(cx: &mut TestAppContext, win: &mut Win) -> Vec<(usize, Vec<Mark>, Hsla)> {
    gitpoulpi_desktop::graph::take_drawn_nodes();
    redraw(cx, win);
    let mut out = gitpoulpi_desktop::graph::take_drawn_nodes();
    out.sort_by_key(|(row, _, _)| *row);
    out.dedup_by_key(|(row, _, _)| *row);
    assert_eq!(out.len(), ROWS, "every commit's node is drawn: {out:?}");
    out
}

/// The rows whose graph circle holds an avatar (the picture or its fallback).
pub(crate) fn avatar_rows(win: &mut Win) -> Vec<usize> {
    (0..ROWS)
        .filter(|ix| on_screen(win, &format!("log-avatar-graph-{ix}")))
        .collect()
}

pub(crate) fn outer(marks: &[Mark]) -> f32 {
    marks
        .iter()
        .map(|m| match *m {
            Mark::Ring { r, half_w } => r + half_w,
            Mark::Disc { r } => r,
        })
        .fold(0.0f32, f32::max)
}

fn merge_marks(drawn: &[(usize, Vec<Mark>, Hsla)]) -> Vec<Mark> {
    drawn
        .iter()
        .find(|n| n.0 == MERGE_ROW)
        .expect("the merge row")
        .1
        .clone()
}

/// Every commit but the merge holds its avatar in a large ring.
pub(crate) fn assert_avatars_on_commits(cx: &mut TestAppContext, win: &mut Win, why: &str) {
    let commits: Vec<usize> = (0..ROWS).filter(|r| *r != MERGE_ROW).collect();
    let shown = avatar_rows(win);
    for row in &commits {
        assert!(
            shown.contains(row),
            "{why}: row {row} holds an avatar ({shown:?})"
        );
    }
    for (row, marks, _) in nodes(cx, win).iter().filter(|n| n.0 != MERGE_ROW) {
        match marks[..] {
            [Mark::Ring { r, half_w }] => {
                assert!(
                    r + half_w > 8.0,
                    "{why}: row {row} is a large ring: {marks:?}"
                )
            }
            _ => panic!("{why}: row {row} is a ring around the picture: {marks:?}"),
        }
    }
}

/// Every commit but the merge is a small ring and no circle holds a picture.
fn assert_small_commits(cx: &mut TestAppContext, win: &mut Win, why: &str) {
    assert_eq!(avatar_rows(win), Vec::<usize>::new(), "{why}: no picture");
    for (row, marks, _) in nodes(cx, win).iter().filter(|n| n.0 != MERGE_ROW) {
        let o = outer(marks);
        assert!(
            o < 4.5,
            "{why}: row {row} is a small circle ({o} px): {marks:?}"
        );
    }
}

/// The merge commit is the filled dot: one disc, 1.3 x the small circle.
fn assert_filled_merge(cx: &mut TestAppContext, win: &mut Win, why: &str) {
    let marks = merge_marks(&nodes(cx, win));
    match marks[..] {
        [Mark::Disc { r }] => assert!((5.0..5.3).contains(&r), "{why}: merge dot radius {r}"),
        _ => panic!("{why}: the merge is one filled dot: {marks:?}"),
    }
    assert!(
        !avatar_rows(win).contains(&MERGE_ROW),
        "{why}: the merge holds no picture"
    );
}

pub(crate) fn open_with(cx: &mut TestAppContext, desktop_toml: &str) -> Win {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(prefs.path().join("desktop.toml"), desktop_toml).unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    open_drawn_in(cx, merged_repo(), ROWS, path)
}

fn merge_style(cx: &mut TestAppContext) -> gitpoulpi_config::MergeNodeStyle {
    cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::get(cx)
            .ui()
            .log_node_style
    })
}

/// A file with the avatars in the graph and the earlier default node style (`dots`) shows the avatars
/// on the commits again, the merge as the filled dot; the file is not rewritten.
#[gpui_kit::test]
fn avatars_in_the_graph_show_whatever_the_earlier_node_style(cx: &mut TestAppContext) {
    let file = "[ui]\navatars = \"graph\"\nlog_node_style = \"dots\"\n";
    let mut win = open_with(cx, file);
    assert_eq!(merge_style(cx), gitpoulpi_config::MergeNodeStyle::Dot);
    assert_avatars_on_commits(cx, &mut win, "avatars on graph, dots");
    assert_filled_merge(cx, &mut win, "avatars on graph, dots");
    let raw = std::fs::read_to_string(win.prefs.join("desktop.toml")).unwrap();
    assert_eq!(raw, file, "the user's file is untouched");
}

/// Each merge look, picked from the palette, changes the merge commit only and applies at once.
#[gpui_kit::test]
fn each_merge_look_changes_the_merge_only_and_applies_at_once(cx: &mut TestAppContext) {
    let mut win = open_with(cx, "[ui]\navatars = \"graph\"\n");
    assert_eq!(merge_style(cx), gitpoulpi_config::MergeNodeStyle::Dot);
    assert_avatars_on_commits(cx, &mut win, "default");
    assert_filled_merge(cx, &mut win, "default");

    // Ringed dot: a ring at the small size around a centre dot, in the lane's colour.
    run_palette(cx, &mut win, "Settings: Merge commit look: Ringed dot");
    let drawn = nodes(cx, &mut win);
    match merge_marks(&drawn)[..] {
        [Mark::Ring { r, half_w }, Mark::Disc { r: inner }] => {
            assert!(r + half_w < 4.5, "a small ring ({})", r + half_w);
            assert!(
                inner < r - half_w,
                "the centre dot leaves air inside the ring"
            );
        }
        ref m => panic!("a ring and a centre dot: {m:?}"),
    }
    assert!(!avatar_rows(&mut win).contains(&MERGE_ROW));
    assert_avatars_on_commits(cx, &mut win, "ringed");

    // Avatar: the merge holds its author's picture too, in a large ring.
    run_palette(cx, &mut win, "Settings: Merge commit look: Avatar");
    assert!(
        avatar_rows(&mut win).contains(&MERGE_ROW),
        "the merge holds its avatar"
    );
    match merge_marks(&nodes(cx, &mut win))[..] {
        [Mark::Ring { r, half_w }] => assert!(r + half_w > 8.0, "a large ring"),
        ref m => panic!("a ring around the picture: {m:?}"),
    }
    assert_avatars_on_commits(cx, &mut win, "merge avatar");

    // With the avatars off the graph, the merge avatar falls back to the filled dot and every other
    // commit is a small circle.
    for placement in ["off", "author"] {
        set(cx, &mut win, "desktop.ui.avatars", placement);
        assert_small_commits(cx, &mut win, placement);
        assert_filled_merge(cx, &mut win, placement);
    }

    // Back on the graph, every commit and the merge hold their pictures at once; `both` (the graph
    // and the Author column) counts as the graph.
    for placement in ["both", "graph"] {
        set(cx, &mut win, "desktop.ui.avatars", placement);
        assert_eq!(
            avatar_rows(&mut win),
            (0..ROWS).collect::<Vec<_>>(),
            "{placement}"
        );
    }
    run_palette(cx, &mut win, "Settings: Merge commit look: Filled dot");
    assert_filled_merge(cx, &mut win, "filled dot again");
    assert_avatars_on_commits(cx, &mut win, "filled dot again");
}

/// The avatars off: small circles for the commits, the filled dot for the merge (the default).
#[gpui_kit::test]
fn avatars_off_draw_small_circles_and_the_filled_merge_dot(cx: &mut TestAppContext) {
    let mut win = open_with(cx, "[ui]\navatars = \"off\"\n");
    assert_small_commits(cx, &mut win, "avatars off");
    assert_filled_merge(cx, &mut win, "avatars off");
}

#[gpui_kit::test]
fn the_merge_look_round_trips_and_is_a_log_and_graph_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    set(cx, &mut win, "desktop.ui.log_node_style", "ringed");
    let raw = std::fs::read_to_string(win.prefs.join("desktop.toml")).unwrap();
    assert!(raw.contains("log_node_style = \"ringed\""), "{raw}");
    let row = cx.update(|cx| {
        gitpoulpi_desktop::settings::model::pages(gitpoulpi_desktop::prefs::PrefsStore::get(cx))
            .into_iter()
            .filter(|p| p.page == gitpoulpi_app::settings::Page::LogGraph)
            .flat_map(|p| p.items)
            .find(|i| i.key.as_deref() == Some("desktop.ui.log_node_style"))
            .map(|i| i.row.value_text(|t| t.to_string()))
    });
    assert_eq!(
        row.as_deref(),
        Some("Ringed dot"),
        "on Log & Graph, showing the value"
    );
    for gone in ["squares", "large_dots", "dots", "avatars"] {
        assert!(
            cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::set_setting(
                cx,
                "desktop.ui.log_node_style",
                gone
            ))
            .is_err(),
            "{gone} is not offered"
        );
    }
}

/// The removed `large_dots` reads as the filled dot, the earlier `avatars` as the merge avatar, and a
/// word that cannot be read as the default.
#[gpui_kit::test]
fn the_earlier_node_style_words_still_read(cx: &mut TestAppContext) {
    use gitpoulpi_config::MergeNodeStyle;
    for (word, style) in [
        ("large_dots", MergeNodeStyle::Dot),
        ("avatars", MergeNodeStyle::Avatar),
        ("squares", MergeNodeStyle::Dot),
    ] {
        let mut win = open_with(
            cx,
            &format!("[ui]\navatars = \"graph\"\nlog_node_style = \"{word}\"\n"),
        );
        assert_eq!(merge_style(cx), style, "{word}");
        assert_avatars_on_commits(cx, &mut win, word);
        if style == MergeNodeStyle::Avatar {
            assert!(avatar_rows(&mut win).contains(&MERGE_ROW), "{word}");
        } else {
            assert_filled_merge(cx, &mut win, word);
        }
    }
}
