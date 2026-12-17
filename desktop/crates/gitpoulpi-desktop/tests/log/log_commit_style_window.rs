//! The look of the commits without an avatar (`desktop.ui.log_commit_style`), through the real window:
//! with the avatars not in the graph, the commits that are neither merges nor ref tips are the small
//! hollow ring (default), a small filled dot as wide as the ring, or a small ringed dot. Picked from the
//! command palette it applies at once and round-trips through `desktop.toml`; it is the Settings row
//! of Log & Graph right after the merge commit look; the merges and the ref tips keep their own look;
//! with the avatars in the graph the commits hold their pictures whatever it says.

use crate::log_audit_common::*;
use crate::log_node_style_window::{
    assert_avatars_on_commits, avatar_rows, nodes, open_with, outer, set, MERGE_ROW,
};
use gitpoulpi_desktop::graph::Mark;
use gpui_kit::{AppContext as _, Hsla, TestAppContext};

/// Runs the palette row labelled `label`, as a click on it does.
fn run_palette(cx: &mut TestAppContext, win: &mut Win, label: &str) {
    cx.update_window(win.window, |_, w, cx| {
        let state = gitpoulpi_desktop::commands::context::window_state(w, cx);
        let rows =
            gitpoulpi_desktop::commands::palette::rows("commit look", state.palette_context());
        let row = rows
            .into_iter()
            .find(|r| r.label.as_ref() == label)
            .unwrap_or_else(|| panic!("the palette lists {label}"));
        (row.run)(w, cx);
    })
    .unwrap();
    redraw(cx, win);
}

/// The rows drawn as the plain small ring: the commits this setting draws (neither the merge nor a
/// ref tip), as the default look shows them.
fn plain_rows(drawn: &[(usize, Vec<Mark>, Hsla)]) -> Vec<usize> {
    drawn
        .iter()
        .filter(|(_, marks, _)| matches!(marks[..], [Mark::Ring { .. }]))
        .map(|(row, _, _)| *row)
        .collect()
}

/// The marks of the rows the setting must leave alone (the merge and the ref tips).
fn others(drawn: &[(usize, Vec<Mark>, Hsla)], plain: &[usize]) -> Vec<(usize, Vec<Mark>)> {
    drawn
        .iter()
        .filter(|(row, _, _)| !plain.contains(row))
        .map(|(row, marks, _)| (*row, marks.clone()))
        .collect()
}

fn plain_marks(drawn: &[(usize, Vec<Mark>, Hsla)], plain: &[usize]) -> Vec<Vec<Mark>> {
    drawn
        .iter()
        .filter(|(row, _, _)| plain.contains(row))
        .map(|(_, marks, _)| marks.clone())
        .collect()
}

fn saved(win: &Win) -> String {
    std::fs::read_to_string(win.prefs.join("desktop.toml")).unwrap_or_default()
}

/// Avatars off: each commit look, picked from the palette, redraws the plain commits at once, at the
/// ring's size, and leaves the merge and the ref tips as they were.
#[gpui_kit::test]
fn each_commit_look_draws_the_commits_without_an_avatar(cx: &mut TestAppContext) {
    let mut win = open_with(cx, "[ui]\navatars = \"off\"\n");
    let first = nodes(cx, &mut win);
    let plain = plain_rows(&first);
    assert!(
        plain.len() >= 3 && !plain.contains(&MERGE_ROW),
        "the default draws the plain commits as hollow rings: {first:?}"
    );
    let ring = match plain_marks(&first, &plain)[0][..] {
        [Mark::Ring { r, half_w }] => (r, half_w),
        ref m => panic!("a ring: {m:?}"),
    };
    let size = ring.0 + ring.1;
    assert!(size < 4.5, "a small ring ({size} px)");
    let kept = others(&first, &plain);
    assert!(
        kept.iter().any(|(row, _)| *row == MERGE_ROW),
        "the merge is drawn: {kept:?}"
    );

    // Filled dot: one disc as wide as the ring.
    run_palette(cx, &mut win, "Settings: Commit look: Filled dot");
    assert!(
        saved(&win).contains("log_commit_style = \"dot\""),
        "{}",
        saved(&win)
    );
    let drawn = nodes(cx, &mut win);
    for marks in plain_marks(&drawn, &plain) {
        match marks[..] {
            [Mark::Disc { r }] => assert!((r - size).abs() < 0.01, "as wide as the ring: {r}"),
            ref m => panic!("a filled dot: {m:?}"),
        }
    }
    assert_eq!(
        others(&drawn, &plain),
        kept,
        "the merge and the refs keep theirs"
    );
    assert_eq!(avatar_rows(&mut win), Vec::<usize>::new(), "no picture");

    // Ringed dot: the same ring around a centre dot that leaves air inside it.
    run_palette(cx, &mut win, "Settings: Commit look: Ringed dot");
    assert!(saved(&win).contains("log_commit_style = \"ringed\""));
    let drawn = nodes(cx, &mut win);
    for marks in plain_marks(&drawn, &plain) {
        match marks[..] {
            [Mark::Ring { r, half_w }, Mark::Disc { r: inner }] => {
                assert_eq!((r, half_w), ring, "the ring of the default look");
                assert!(inner < r - half_w, "the centre dot leaves air: {inner}");
            }
            ref m => panic!("a ring and a centre dot: {m:?}"),
        }
    }
    assert_eq!(others(&drawn, &plain), kept);

    // Ring: back to the hollow ring.
    run_palette(cx, &mut win, "Settings: Commit look: Ring");
    assert!(saved(&win).contains("log_commit_style = \"ring\""));
    let drawn = nodes(cx, &mut win);
    assert_eq!(plain_rows(&drawn), plain);
    assert_eq!(
        plain_marks(&drawn, &plain),
        plain_marks(&first, &plain),
        "the default ring again"
    );
    assert_eq!(others(&drawn, &plain), kept);
}

/// A file naming each look draws it from the start (avatars off).
#[gpui_kit::test]
fn the_commit_look_reads_from_the_file(cx: &mut TestAppContext) {
    type Shape = fn(&[Mark]) -> bool;
    let ring: Shape = |m| matches!(m, [Mark::Ring { .. }]);
    let dot: Shape = |m| matches!(m, [Mark::Disc { .. }]);
    let ringed: Shape = |m| matches!(m, [Mark::Ring { .. }, Mark::Disc { .. }]);
    for (word, shape) in [("ring", ring), ("dot", dot), ("ringed", ringed)] {
        let mut win = open_with(
            cx,
            &format!("[ui]\navatars = \"off\"\nlog_commit_style = \"{word}\"\n"),
        );
        let drawn = nodes(cx, &mut win);
        let commits = drawn
            .iter()
            .filter(|(row, marks, _)| *row != MERGE_ROW && shape(marks) && outer(marks) < 4.5)
            .count();
        // The four plain commits of the fixture (the merge and the side tip aside).
        assert!(commits >= 4, "{word}: {drawn:?}");
    }
}

/// With the avatars in the graph the commits hold their pictures whatever the commit look says.
#[gpui_kit::test]
fn avatars_in_the_graph_win_over_the_commit_look(cx: &mut TestAppContext) {
    for word in ["ring", "dot", "ringed"] {
        let mut win = open_with(
            cx,
            &format!("[ui]\navatars = \"graph\"\nlog_commit_style = \"{word}\"\n"),
        );
        assert_avatars_on_commits(cx, &mut win, word);
    }
    // Switched while the avatars are on: still the pictures; off again: the chosen look.
    let mut win = open_with(cx, "[ui]\navatars = \"graph\"\n");
    set(cx, &mut win, "desktop.ui.log_commit_style", "dot");
    assert_avatars_on_commits(cx, &mut win, "dot, set live");
    set(cx, &mut win, "desktop.ui.avatars", "off");
    let drawn = nodes(cx, &mut win);
    assert!(
        drawn
            .iter()
            .filter(|(row, _, _)| *row != MERGE_ROW)
            .filter(|(_, marks, _)| matches!(marks[..], [Mark::Disc { r }] if r < 4.5))
            .count()
            >= 3,
        "avatars off: the filled dots: {drawn:?}"
    );
}

/// The Settings row sits right after the merge commit look on Log & Graph, shows the value, and the
/// key takes only its three words.
#[gpui_kit::test]
fn the_commit_look_is_the_row_after_the_merge_look(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let row = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let keys: Vec<(String, String, String)> = gitpoulpi_desktop::settings::model::pages(
                gitpoulpi_desktop::prefs::PrefsStore::get(cx),
            )
            .into_iter()
            .filter(|p| p.page == gitpoulpi_app::settings::Page::LogGraph)
            .flat_map(|p| p.items)
            .map(|i| {
                (
                    i.key.clone().unwrap_or_default(),
                    i.row.label.clone(),
                    i.row.value_text(|t| t.to_string()),
                )
            })
            .collect();
            keys
        })
    };
    let items = row(cx);
    let at = items
        .iter()
        .position(|(k, _, _)| k == "desktop.ui.log_commit_style")
        .expect("a Log & Graph row");
    assert_eq!(items[at - 1].0, "desktop.ui.log_node_style", "{items:?}");
    assert_eq!(items[at - 1].1, "Merge commit look");
    assert_eq!(
        (items[at].1.as_str(), items[at].2.as_str()),
        ("Commit look", "Ring")
    );
    set(cx, &mut win, "desktop.ui.log_commit_style", "dot");
    assert_eq!(row(cx)[at].2, "Filled dot");
    assert!(saved(&win).contains("log_commit_style = \"dot\""));
    for bad in ["squares", "dots", "avatar"] {
        assert!(
            cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::set_setting(
                cx,
                "desktop.ui.log_commit_style",
                bad
            ))
            .is_err(),
            "{bad} is not offered"
        );
    }
}
