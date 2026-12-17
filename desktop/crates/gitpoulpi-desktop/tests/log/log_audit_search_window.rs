//! Real-gesture audit of the Log's find bar: typing in it, what it lights, stepping with Enter and the
//! arrows, and leaving it.

use crate::commit_ops_common;
use crate::log_audit_common;

use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;
use log_audit_common::*;

/// Ten commits ("commit 0" .. "commit 9") on main, `release` on "commit 3".
fn repo() -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for i in 0..10 {
        b = b
            .commit_file(
                &format!("f{i}.txt"),
                &format!("{i}\n"),
                &format!("commit {i}\n\nbody about topic{}", i % 3),
            )
            .unwrap();
    }
    let repo = b.build();
    repo.git(&["branch", "release", "HEAD~6"]);
    repo
}

fn find(cx: &mut TestAppContext, win: &mut Win, text: &'static str) {
    commit_ops_common::run(cx, win.window, "global.find_in_log");
    redraw(cx, win);
    win.v.simulate_input(text);
    redraw(cx, win);
}

fn hits(cx: &mut TestAppContext, win: &Win) -> Vec<usize> {
    win.ws.read_with(cx, |ws, cx| ws.log.read(cx).search_hits())
}

#[gpui_kit::test]
fn typing_in_the_find_bar_lights_the_terminal_uis_hits(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 11);
    // The message body, not only its first line.
    find(cx, &mut win, "topic1");
    let by_body = hits(cx, &win);
    assert_eq!(by_body.len(), 3, "commits 1, 4, 7: {by_body:?}");
}

#[gpui_kit::test]
fn the_find_bar_takes_j_k_and_a_space_as_text(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 11);
    find(cx, &mut win, "jk a");
    let q = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).search_query().to_string());
    assert_eq!(
        q, "jk a",
        "the letters bound to the Log are text in the bar"
    );
    assert_eq!(selected(cx, &win), 0, "no row was moved or marked");
    assert_eq!(marked(cx, &win), 0);
}

#[gpui_kit::test]
fn the_find_bar_reads_ref_names_and_the_email_and_ignores_a_blank_query(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 11);
    find(cx, &mut win, "release");
    assert_eq!(hits(cx, &win).len(), 1, "the commit `release` points at");
    // Back to nothing, then the author's email.
    for _ in 0.."release".len() {
        press_key(cx, &mut win, "backspace");
    }
    assert!(hits(cx, &win).is_empty());
    win.v.simulate_input("testkit@");
    redraw(cx, &mut win);
    assert_eq!(hits(cx, &win).len(), 11, "every commit has that author");
    for _ in 0.."testkit@".len() {
        press_key(cx, &mut win, "backspace");
    }
    win.v.simulate_input("   ");
    redraw(cx, &mut win);
    assert!(hits(cx, &win).is_empty(), "a blank query lights nothing");
}

#[gpui_kit::test]
fn enter_and_the_arrows_go_from_hit_to_hit_and_escape_leaves(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 11);
    find(cx, &mut win, "topic1");
    let lit = hits(cx, &win);
    assert_eq!(lit.len(), 3);
    // Typing lands on the first hit; Enter and Down go to the next, Up to the previous, wrapping.
    assert_eq!(selected(cx, &win), lit[0]);
    press_key(cx, &mut win, "enter");
    assert_eq!(selected(cx, &win), lit[1]);
    press_key(cx, &mut win, "down");
    assert_eq!(selected(cx, &win), lit[2]);
    press_key(cx, &mut win, "down");
    assert_eq!(selected(cx, &win), lit[0], "wraps after the last hit");
    press_key(cx, &mut win, "up");
    assert_eq!(selected(cx, &win), lit[2], "wraps before the first hit");
    press_key(cx, &mut win, "shift-enter");
    assert_eq!(selected(cx, &win), lit[1]);
    // Escape closes the bar and lights nothing.
    press_key(cx, &mut win, "escape");
    assert!(hits(cx, &win).is_empty());
}

/// The find bar floats over the top of the Log, right-aligned, as the terminal UI paints it over the table's
/// top border: opening it moves neither the header nor the rows, and it is on top of the header it covers
/// (its own buttons take the click).
#[gpui_kit::test]
fn the_find_bar_floats_over_the_top_of_the_log_and_takes_no_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 11);
    let head = bounds(&mut win, "log-head-0");
    let row = bounds(&mut win, "log-row-0");
    press_key(cx, &mut win, "f");
    let open = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).search_is_open());
    assert!(open, "`f` opens the find bar");
    assert_eq!(
        bounds(&mut win, "log-head-0"),
        head,
        "the header stays where it was"
    );
    assert_eq!(
        bounds(&mut win, "log-row-0"),
        row,
        "the rows stay where they were"
    );
    let bar = bounds(&mut win, "log-search-bar");
    let log = bounds(&mut win, "log-head-5");
    assert!(
        bar.top() < head.bottom() && bar.bottom() > head.top(),
        "over the header row: {bar:?} {head:?}"
    );
    assert!(
        bar.right() <= log.right() && bar.right() > log.left(),
        "at the right end: {bar:?} {log:?}"
    );
    let close = bounds(&mut win, "log-search-close").center();
    click_at(cx, &mut win, close, NO_MODS);
    let open = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).search_is_open());
    assert!(!open, "the bar's own cross took the click");
}
