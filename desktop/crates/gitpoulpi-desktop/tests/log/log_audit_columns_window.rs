//! Real-gesture audit of the Log's columns beyond the header gestures: what is shown survives a restart,
//! and the graph and the header survive any pane width.

use crate::log_audit_common;

use gitpoulpi_app::palette::vocab::log_table::LogColumn as C;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, size, TestAppContext};
use log_audit_common::*;

fn repo() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    repo.git(&["checkout", "-q", "-b", "side", "HEAD~1"]);
    repo.git(&["commit", "-q", "--allow-empty", "-m", "on side"]);
    repo.git(&["checkout", "-q", "-"]);
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    repo
}

fn shown(cx: &mut TestAppContext, win: &Win) -> Vec<C> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).shown_columns())
}

#[gpui_kit::test]
fn hidden_and_added_columns_survive_a_restart(cx: &mut TestAppContext) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    let mut win = open_drawn_in(cx, repo(), 5, path.clone());
    // Right-click the Author header: hide Author, show Changes, through the chooser's rows.
    let author = bounds(&mut win, "log-head-3").center();
    right_click_at(cx, &mut win, author);
    let rows = chooser_labels(cx, &win);
    for label in ["[x] Author", "[ ] Changes"] {
        let ix = rows.iter().position(|l| l == label).unwrap();
        let at = bounds(&mut win, &format!("log-chooser-row-{ix}")).center();
        click_at(cx, &mut win, at, NO_MODS);
    }
    let before = shown(cx, &win);
    assert!(!before.contains(&C::Author) && before.contains(&C::Changes));
    // A second window on the same settings directory (a restart reads them again).
    let again = open_drawn_in(cx, repo(), 5, path);
    assert_eq!(shown(cx, &again), before, "what is shown is what was left");
}

fn chooser_labels(cx: &mut TestAppContext, win: &Win) -> Vec<String> {
    let rows = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_labels());
    assert!(!rows.is_empty(), "the column chooser is open");
    rows
}

#[gpui_kit::test]
fn the_header_and_the_graph_survive_every_pane_width(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 5);
    for width in [1400.0, 900.0, 600.0, 420.0, 300.0, 160.0, 60.0, 8.0, 1200.0] {
        win.v.simulate_resize(size(px(width), px(500.0)));
        redraw(cx, &mut win);
        let l = win
            .ws
            .read_with(cx, |ws, cx| ws.log.read(cx).column_layout());
        // Every column the layout keeps has its header cell (a column given up for room has none, as
        // the terminal UI draws it at zero width), Message always, and the Log still has its rows.
        let shown = shown(cx, &win);
        let n = shown
            .iter()
            .filter(|c| match c {
                C::Ref => l.ref_w > 0.0,
                C::Graph => l.graph_w > 0.0,
                C::Author => l.author_w > 0.0,
                C::Date => l.date_w > 0.0,
                C::Sha => l.sha_w > 0.0,
                _ => true,
            })
            .count();
        assert!(n >= 1, "Message stays at width {width}");
        for i in 0..n {
            assert!(
                on_screen(&mut win, &format!("log-head-{i}")),
                "header {i} of {n} at width {width}"
            );
        }
        assert!(
            !on_screen(&mut win, &format!("log-head-{n}")),
            "no header past the {n} drawn at width {width}"
        );
        assert!(
            win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 5,
            "at width {width}"
        );
        for w in [
            l.ref_w,
            l.graph_w,
            l.author_w,
            l.date_w,
            l.sha_w,
            l.message_w,
        ] {
            assert!(
                w.is_finite() && w >= 0.0,
                "a width of {w} at pane width {width}"
            );
        }
    }
}
