//! The Log as the terminal UI draws and drives it, with real gestures: the find bar (a compact strip on the
//! top border with its counter and its previous / next / close buttons, opened empty each time, its keys
//! named by the status line), `/` from the Log into the Refs filter, the columns standing still when the
//! refs change, an in-flight status line that ends once the action is done, and `Ctrl+Space` in a working
//! file's diff.

use crate::commit_ops_common;
use crate::log_audit_common;

use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, TestAppContext};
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

fn hits(cx: &mut TestAppContext, win: &Win) -> Vec<usize> {
    win.ws.read_with(cx, |ws, cx| ws.log.read(cx).search_hits())
}

fn query(cx: &mut TestAppContext, win: &Win) -> String {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).search_query().to_string())
}

fn mode_hint(cx: &mut TestAppContext, win: &Win) -> Option<String> {
    let ws = win.ws.clone();
    cx.update_window(win.window, |_, w, cx| ws.read(cx).mode_hint(w, cx))
        .unwrap()
}

fn click_on(cx: &mut TestAppContext, win: &mut Win, sel: &str) {
    let at = bounds(win, sel).center();
    click_at(cx, win, at, NO_MODS);
}

#[gpui_kit::test]
fn the_find_bar_sits_on_the_logs_top_border_and_its_buttons_step_and_close(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, repo(), 11);
    press_key(cx, &mut win, "f");
    win.v.simulate_input("topic1");
    redraw(cx, &mut win);
    let lit = hits(cx, &win);
    assert_eq!(lit.len(), 3);
    // A compact strip over the border line, not a row that pushes the table down: it straddles the
    // header's top edge and leaves its left part to the table.
    let bar = bounds(&mut win, "log-search-bar");
    let head = bounds(&mut win, "log-head-0");
    assert!(
        bar.origin.y < head.origin.y && bar.origin.y + bar.size.height > head.origin.y,
        "the bar {bar:?} straddles the top border above the header {head:?}"
    );
    let row = bounds(&mut win, "log-row-1");
    assert!(
        bar.size.width < row.size.width * 0.9,
        "a compact bar, not a full-width row ({bar:?} vs {row:?})"
    );
    // The terminal UI's counter.
    assert_eq!(selected(cx, &win), lit[0]);
    // The arrows step through the hits like Enter / Shift+Enter, wrapping.
    click_on(cx, &mut win, "log-search-next");
    assert_eq!(selected(cx, &win), lit[1]);
    click_on(cx, &mut win, "log-search-prev");
    click_on(cx, &mut win, "log-search-prev");
    assert_eq!(selected(cx, &win), lit[2], "wraps before the first hit");
    // The cross closes it: nothing lit, no bar.
    click_on(cx, &mut win, "log-search-close");
    assert!(hits(cx, &win).is_empty());
    assert!(!on_screen(&mut win, "log-search-bar"));
}

#[gpui_kit::test]
fn the_find_bar_reopens_empty_and_the_status_line_names_its_keys(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 11);
    assert_eq!(mode_hint(cx, &win), None);
    press_key(cx, &mut win, "f");
    assert_eq!(
        mode_hint(cx, &win),
        Some(gitpoulpi_i18n::msg::footer::search_hint(
            "\u{2193}", "\u{2191}"
        )),
        "the footer names the find bar's keys while it has the keyboard"
    );
    win.v.simulate_input("topic1");
    redraw(cx, &mut win);
    assert_eq!(query(cx, &win), "topic1");
    press_key(cx, &mut win, "escape");
    assert_eq!(mode_hint(cx, &win), None);
    // Opened again: a new search, the old query is gone (field and hits).
    press_key(cx, &mut win, "f");
    assert_eq!(query(cx, &win), "", "the field opens empty");
    assert!(hits(cx, &win).is_empty());
    win.v.simulate_input("commit 7");
    redraw(cx, &mut win);
    assert_eq!(
        query(cx, &win),
        "commit 7",
        "what is typed now is the whole query"
    );
    assert_eq!(hits(cx, &win).len(), 1);
}

#[gpui_kit::test]
fn slash_in_the_log_types_into_the_refs_filter(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 11);
    let at = message_point(&mut win, 3);
    click_at(cx, &mut win, at, NO_MODS);
    let before = selected(cx, &win);
    press_key(cx, &mut win, "/");
    let ws = win.ws.clone();
    let focused = cx
        .update_window(win.window, |_, w, cx| {
            ws.read(cx).refs.read(cx).filter_focused(w, cx)
        })
        .unwrap();
    assert!(focused, "`/` puts the keyboard in the Refs filter");
    assert_eq!(
        mode_hint(cx, &win),
        Some(
            gitpoulpi_i18n::msg::footer::FILTER_REFS_HINT
                .get()
                .to_string()
        )
    );
    // The letters are the filter's, not the Log's commands (`j` would move the selection).
    win.v.simulate_input("rel");
    redraw(cx, &mut win);
    assert_eq!(
        selected(cx, &win),
        before,
        "the Log took none of the letters"
    );
    press_key(cx, &mut win, "enter");
    let applied = win
        .ws
        .read_with(cx, |ws, cx| ws.refs.read(cx).query().to_string());
    assert_eq!(applied, "rel", "Enter applies what was typed");
}

#[gpui_kit::test]
fn the_columns_stand_still_when_a_ref_appears(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let widths = |win: &mut Win| -> Vec<f32> {
        (0..6)
            .map(|i| f32::from(bounds(win, &format!("log-head-{i}")).size.width))
            .collect()
    };
    let before = widths(&mut win);
    // A branch on HEAD (which carries `main` already), then the refresh key: the Log reloads.
    win.repo.git(&["branch", "audit-br"]);
    press_key(cx, &mut win, "r");
    let ws = win.ws.clone();
    commit_ops_common::wait_until(cx, "the new branch in the Log", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .row_labels(gitpoulpi_desktop::panels::refs::SectionKind::Local)
                .iter()
                .any(|l| l == "audit-br")
        })
    });
    redraw(cx, &mut win);
    assert_eq!(
        widths(&mut win),
        before,
        "no column moved: the Date and SHA keep their fitted widths"
    );
}

#[gpui_kit::test]
fn the_in_flight_status_line_ends_once_the_checkout_is_done(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let window = win.window;
    let ws = win.ws.clone();
    let at = crate::gesture_common::refs_row_centre(
        cx,
        window,
        &ws,
        gitpoulpi_desktop::panels::refs::SectionKind::Local,
        "side",
    );
    crate::gesture_common::double_click_at(cx, window, at);
    redraw(cx, &mut win);
    let said = commit_ops_common::notice(cx, &ws);
    assert_eq!(said, gitpoulpi_i18n::msg::input::checking_out("side"));
    let repo = win.repo.root().to_path_buf();
    commit_ops_common::wait_until(cx, "the checkout", |_| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["branch", "--show-current"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "side")
    });
    // The terminal UI: the next refresh after a few seconds ends the line, the hints are back.
    // (The window's clock is the test's: it is moved on as the wait goes.)
    commit_ops_common::wait_until(cx, "the status line to clear", |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        commit_ops_common::notice(cx, &ws).is_empty()
    });
}
