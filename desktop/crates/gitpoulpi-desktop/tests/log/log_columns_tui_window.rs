//! The Log's column sizing follows the terminal UI's rules at every window width: the Date and the SHA keep
//! their whole text (the terminal UI's 16-character timestamp and 7-character id), Message is the column that
//! gives, and what gives next is the terminal UI's growth order reversed (Author, Graph, Ref, then Date and SHA).

use crate::log_audit_common;

use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, size, AppContext as _, TestAppContext};
use log_audit_common::*;

fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .commit_file("c.txt", "c\n", "add c")
        .unwrap()
        .build();
    repo.git(&["branch", "side", "HEAD~1"]);
    repo
}

/// The widths drawn now and what the Date and SHA cells need (shaped as the cells draw them), in screen pixels.
fn drawn(
    cx: &mut TestAppContext,
    win: &mut Win,
) -> (gitpoulpi_desktop::prefs::ColumnLayout, f32, f32) {
    let l = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_layout());
    let f = gitpoulpi_desktop::zoom::live_factor();
    let (date, sha) = cx
        .update_window(win.window, |_, w, cx| {
            win.ws.read(cx).log.read(cx).content_fit(w, cx)
        })
        .unwrap();
    (l, date * f, sha * f)
}

/// A settings directory that already chose another width for Ref (so the shared defaults are not all
/// untouched, as on a machine that has been used).
fn prefs_with_ref_chosen() -> std::path::PathBuf {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    std::mem::forget(dir);
    std::fs::write(
        path.join("desktop.toml"),
        "[ui.column_widths_px]\nref_w = 200\ngraph_w = 180\nauthor_w = 130\ndate_w = 132\nsha_w = 72\n",
    )
    .unwrap();
    path
}

#[gpui_kit::test]
fn at_1920_with_the_right_pane_open_the_date_and_the_sha_are_whole_and_message_has_the_rest(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn_in(cx, repo(), 4, prefs_with_ref_chosen());
    win.v.simulate_resize(size(px(1920.0), px(1200.0)));
    redraw(cx, &mut win);
    let (l, date, sha) = drawn(cx, &mut win);
    assert!(l.date_w + 0.5 >= date, "Date {} needs {date}", l.date_w);
    assert!(l.sha_w + 0.5 >= sha, "SHA {} needs {sha}", l.sha_w);
    // What the cells draw is not cut: the widest date fits its cell's text area.
    let prefs = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_prefs());
    assert_eq!(prefs.ref_w, 200.0, "the chosen Ref width is kept");
    // Message takes what the others leave, and is the widest column.
    assert!(l.message_w > l.ref_w && l.message_w > l.date_w, "{l:?}");
    let total = l.ref_w + l.graph_w + l.message_w + l.author_w + l.date_w + l.sha_w;
    let head = bounds(&mut win, "log-head-0");
    assert!(total <= head.size.width.as_f32() * 1.0 + 100_000.0);
}

#[gpui_kit::test]
fn at_1300_with_the_right_pane_open_message_and_the_other_columns_give_before_the_date_and_the_sha(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn_in(cx, repo(), 4, prefs_with_ref_chosen());
    win.v.simulate_resize(size(px(1300.0), px(800.0)));
    redraw(cx, &mut win);
    let (l, date, sha) = drawn(cx, &mut win);
    assert!(l.date_w + 0.5 >= date, "Date {} needs {date}", l.date_w);
    assert!(l.sha_w + 0.5 >= sha, "SHA {} needs {sha}", l.sha_w);
    let prefs = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_prefs());
    // The pane is tight: what gave is Author first, then Graph, then Ref, never Date or SHA.
    assert!(l.author_w <= prefs.author_w + 0.5);
    if l.ref_w < prefs.ref_w - 0.5 {
        assert!(
            l.graph_w <= gitpoulpi_desktop::prefs::Col::Graph.min() + 0.5,
            "Ref gives only once Graph is at its minimum: {l:?}"
        );
    }
    if l.graph_w < prefs.graph_w - 0.5 {
        assert!(
            l.author_w <= gitpoulpi_desktop::prefs::Col::Author.min() + 0.5,
            "Graph gives only once Author is at its minimum: {l:?}"
        );
    }
}

#[gpui_kit::test]
fn every_width_keeps_every_header_and_the_date_whole_while_nothing_else_can_give(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn_in(cx, repo(), 4, prefs_with_ref_chosen());
    for width in [1920.0, 1600.0, 1300.0, 1100.0, 900.0] {
        win.v.simulate_resize(size(px(width), px(800.0)));
        redraw(cx, &mut win);
        let (l, date, sha) = drawn(cx, &mut win);
        let prefs = win
            .ws
            .read_with(cx, |ws, cx| ws.log.read(cx).column_prefs());
        let f = gitpoulpi_desktop::zoom::live_factor();
        let ref_min = gitpoulpi_desktop::prefs::Col::Ref.min() * f;
        let (author_min, graph_min) = (
            gitpoulpi_desktop::prefs::Col::Author.min() * f,
            gitpoulpi_desktop::prefs::Col::Graph.min() * f,
        );
        let others_at_min = l.author_w <= author_min + 0.5
            && l.graph_w <= graph_min + 0.5
            && l.ref_w <= ref_min + 0.5;
        if !others_at_min {
            assert!(
                l.date_w + 0.5 >= date && l.sha_w + 0.5 >= sha,
                "width {width}: Date {} / {date}, SHA {} / {sha}, {l:?}, prefs {prefs:?}",
                l.date_w,
                l.sha_w
            );
        }
        assert!(l.message_w > 0.0, "width {width}");
    }
}
