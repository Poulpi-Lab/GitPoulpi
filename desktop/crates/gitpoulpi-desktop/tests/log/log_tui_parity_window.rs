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
    // A compact strip floating over the top of the Log at its right end, one terminal row high (the
    // terminal UI paints it over the table's top border): it takes no row, the header stays at the top.
    let bar = bounds(&mut win, "log-search-bar");
    let head = bounds(&mut win, "log-head-0");
    assert!(
        bar.top() < head.bottom() && bar.left() > head.right(),
        "the bar {bar:?} floats over the top row, right of the first title {head:?}"
    );
    assert!(
        bar.size.height.as_f32() >= 20.0,
        "the bar is one terminal row high: {bar:?}"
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
    let typed = win
        .ws
        .read_with(cx, |ws, cx| ws.refs.read(cx).query().to_string());
    assert_eq!(
        typed, "",
        "the rows follow the filter on Enter, not while it is typed"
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

fn chooser_open(cx: &mut TestAppContext, win: &Win) -> bool {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_open())
}

#[gpui_kit::test]
fn the_column_chooser_is_a_small_checklist_in_the_middle_of_the_log(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo(), 11);
    // Right-click the SHA header (the sixth).
    let sha = bounds(&mut win, "log-head-5").center();
    right_click_at(cx, &mut win, sha);
    assert!(chooser_open(cx, &win));
    // No palette, no filter field: the terminal UI's checklist, boxes first.
    assert!(cx
        .update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
        .is_none());
    let labels = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_labels());
    assert_eq!(labels[0], "[x] Ref");
    assert!(labels.iter().any(|l| l == "[ ] Changes"), "{labels:?}");
    assert!(
        labels.contains(&gitpoulpi_i18n::msg::log_draw::column_menu_fit("SHA")),
        "{labels:?}"
    );
    // Centred over the Log, narrower than it.
    let popup = bounds(&mut win, "log-chooser");
    let row = bounds(&mut win, "log-row-1");
    let dx = (f32::from(popup.center().x) - f32::from(row.center().x)).abs();
    assert!(dx < 4.0, "centred: {popup:?} over {row:?}");
    assert!(popup.size.width < row.size.width);
    // A box flips and the chooser stays; a click away closes it.
    let changes = labels.iter().position(|l| l == "[ ] Changes").unwrap();
    let at = bounds(&mut win, &format!("log-chooser-row-{changes}")).center();
    click_at(cx, &mut win, at, NO_MODS);
    assert!(chooser_open(cx, &win), "it stays open on a toggle");
    let labels = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_labels());
    assert_eq!(labels[changes], "[x] Changes");
    let away = message_point(&mut win, 1);
    let away = gpui_kit::point(row.origin.x + gpui_kit::px(4.0), away.y);
    click_at(cx, &mut win, away, NO_MODS);
    assert!(!chooser_open(cx, &win), "a click away closes it");
    // The cross closes it too.
    right_click_at(cx, &mut win, sha);
    assert!(chooser_open(cx, &win));
    let cross = bounds(&mut win, "log-chooser-close").center();
    click_at(cx, &mut win, cross, NO_MODS);
    assert!(!chooser_open(cx, &win));
}

fn inline_open(cx: &mut TestAppContext, win: &Win) -> bool {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).inline_name_open())
}

fn inline_error(cx: &mut TestAppContext, win: &Win) -> Option<String> {
    win.ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).inline_name_error().map(str::to_string)
    })
}

fn head_branch(win: &Win) -> String {
    win.repo
        .git(&["branch", "--show-current"])
        .trim()
        .to_string()
}

#[gpui_kit::test]
fn the_toolbars_branch_and_tag_are_named_inline_on_the_head_row(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    let head_row = win
        .ws
        .read_with(cx, |ws, cx| {
            let log = ws.log.read(cx);
            log.row_of(oid_of(&win.repo, "HEAD"))
        })
        .unwrap();
    // The toolbar's Branch button: no dialog, a box in the Ref column of HEAD's row.
    click_on(cx, &mut win, "tb-branch");
    assert!(inline_open(cx, &win));
    assert!(!commit_ops_common::dialog_open(cx, win.window), "no modal");
    let field = bounds(&mut win, "log-inline-name");
    let row = bounds(&mut win, &format!("log-row-{head_row}"));
    let head = bounds(&mut win, "log-head-0");
    assert!(
        field.origin.y >= row.origin.y && field.origin.y < row.origin.y + row.size.height,
        "on HEAD's row: {field:?} in {row:?}"
    );
    assert!(
        (f32::from(field.origin.x) - f32::from(head.origin.x)).abs() < 2.0,
        "in the Ref column"
    );
    assert_eq!(
        mode_hint(cx, &win),
        Some(
            gitpoulpi_i18n::msg::footer::CONFIRM_HINT
                .get()
                .trim()
                .to_string()
        )
    );
    // A name that exists is refused on the row, the box stays.
    win.v.simulate_input("main");
    press_key(cx, &mut win, "enter");
    assert!(inline_open(cx, &win));
    assert!(inline_error(cx, &win).is_some());
    assert!(on_screen(&mut win, &format!("log-inline-error-{head_row}")));
    // Esc leaves; nothing was created.
    press_key(cx, &mut win, "escape");
    assert!(!inline_open(cx, &win));
    // Again with a new name: created and checked out, as the terminal UI's Enter does.
    click_on(cx, &mut win, "tb-branch");
    win.v.simulate_input("audit-br");
    press_key(cx, &mut win, "enter");
    assert!(!inline_open(cx, &win));
    let w = win.repo.root().to_path_buf();
    commit_ops_common::wait_until(cx, "the branch checked out", |_| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&w)
            .args(["branch", "--show-current"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "audit-br")
    });
    // The Tag button: the same box, a lightweight tag at HEAD.
    redraw(cx, &mut win);
    click_on(cx, &mut win, "tb-tag");
    assert!(inline_open(cx, &win));
    win.v.simulate_input("v9");
    press_key(cx, &mut win, "enter");
    commit_ops_common::wait_until(cx, "the tag", |_| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&w)
            .args(["cat-file", "-t", "refs/tags/v9"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "commit")
    });
    assert_eq!(head_branch(&win), "audit-br");
}

#[gpui_kit::test]
fn without_a_ref_column_the_name_box_takes_over(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    commit_ops_common::run(cx, win.window, "palette.toggle_column_ref");
    redraw(cx, &mut win);
    click_on(cx, &mut win, "tb-branch");
    assert!(!inline_open(cx, &win));
    assert!(
        commit_ops_common::dialog_open(cx, win.window),
        "the name box"
    );
}

fn oid_of(repo: &FixtureRepo, rev: &str) -> gitpoulpi_core::domain::Oid {
    gitpoulpi_core::domain::Oid::from_hex(repo.git(&["rev-parse", rev]).trim()).unwrap()
}
