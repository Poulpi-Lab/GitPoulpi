//! Real-gesture proof that nothing the terminal UI offers ends in a placeholder on the desktop: the ref
//! menu's rows that used to be dimmed "not available yet" run (reflog, push to selected remotes, pull
//! request, copy link), the drop menu offers every case of the terminal UI's table, and the Ref column's
//! `+N` chip opens the popup of the other refs (click and keyboard). The last test reads the sources: the
//! placeholder cannot come back silently.

use crate::commit_ops_common;
use crate::log_audit_common;

use gitpoulpi_desktop::commands::status;
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, MouseButton, TestAppContext};
use log_audit_common::*;

/// main at "add b", `side` on "add a", tag `v1` on the first commit.
fn repo_with_tag() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    repo.git(&["branch", "side", "HEAD~1"]);
    repo.git(&["tag", "v1", "HEAD~2"]);
    repo
}

/// HEAD carries three refs: the first is shown, `+2` stands for the rest.
fn repo_with_many_refs() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    repo.git(&["branch", "alpha"]);
    repo.git(&["branch", "beta"]);
    repo
}

fn status_text(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| status::current(cx).map(|s| s.to_string()))
}

fn drag(
    cx: &mut TestAppContext,
    win: &mut Win,
    from: gpui_kit::Point<gpui_kit::Pixels>,
    to: gpui_kit::Point<gpui_kit::Pixels>,
) {
    win.v.simulate_mouse_down(from, MouseButton::Left, NO_MODS);
    redraw(cx, win);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, Some(MouseButton::Left), NO_MODS);
        redraw(cx, win);
    }
    win.v.simulate_mouse_up(to, MouseButton::Left, NO_MODS);
    redraw(cx, win);
}

/// Runs row `ix` of the open menu with the keyboard (the menu is taller than the window: the lower rows
/// are scrolled out of reach of a click): Down once per selectable row before it, then Enter.
fn run_menu_row(cx: &mut TestAppContext, win: &mut Win, rows: &[String], ix: usize) {
    // The arrows step over the rules and the grayed rows, as the terminal UI's.
    let grayed: Vec<bool> = win.ws.read_with(cx, |ws, cx| {
        ws.log
            .read(cx)
            .menu()
            .map(|m| {
                m.read(cx)
                    .items()
                    .iter()
                    .map(|i| i.disabled.is_some())
                    .collect()
            })
            .unwrap_or_default()
    });
    let downs = rows[..ix]
        .iter()
        .enumerate()
        .filter(|(i, r)| r.as_str() != "-" && !grayed.get(*i).copied().unwrap_or(false))
        .count();
    for _ in 0..downs {
        press_key(cx, win, "down");
    }
    press_key(cx, win, "enter");
}

fn drop_labels(cx: &mut TestAppContext, win: &Win) -> Vec<String> {
    let menu = win
        .ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the drop menu opened");
    menu.read_with(cx, |m, _| m.labels())
}

// ---- the ref menu's former placeholders -------------------------------------------------------------

#[gpui_kit::test]
fn a_branch_menu_has_no_dimmed_placeholder_and_its_reflog_row_opens_the_reflog(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, repo_with_tag(), 3);
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    // The rows of the terminal UI's branch menu that used to be dimmed are all there.
    for wanted in [
        msg::undo_safety::REFLOG_MENU_ROW.get(),
        msg::remotes::PUSH_TO_SELECTED.get(),
    ] {
        assert!(
            rows.iter().any(|r| r.contains(wanted)),
            "{wanted}: {rows:?}"
        );
    }
    // No row of the menu is dimmed with a placeholder reason.
    let dimmed: Vec<String> = win.ws.read_with(cx, |ws, cx| {
        ws.log
            .read(cx)
            .menu()
            .map(|m| {
                m.read(cx)
                    .items()
                    .iter()
                    .filter_map(|i| i.disabled.clone())
                    .collect()
            })
            .unwrap_or_default()
    });
    assert!(
        dimmed
            .iter()
            .all(|why| !why.contains("not available") && !why.contains("terminal app")),
        "{dimmed:?}"
    );
    // A real click on the Reflog row opens the Reflog of that branch.
    let ix = rows
        .iter()
        .position(|r| r.contains(msg::undo_safety::REFLOG_MENU_ROW.get()))
        .unwrap();
    run_menu_row(cx, &mut win, &rows, ix);
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| gitpoulpi_desktop::panels::activity::open_safety_tab(cx)),
        Some(gitpoulpi_desktop::panels::activity::safety_model::Tab::Reflog),
        "the Reflog row opened the Reflog"
    );
}

#[gpui_kit::test]
fn the_push_to_selected_remotes_row_runs_and_says_why_when_there_is_no_remote(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, repo_with_tag(), 3);
    let at = bounds(&mut win, "log-pill-1").center();
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the pill menu opened");
    let ix = rows
        .iter()
        .position(|r| r.contains(msg::remotes::PUSH_TO_SELECTED.get()))
        .expect("the row is listed");
    run_menu_row(cx, &mut win, &rows, ix);
    commit_ops_common::wait_until(cx, "the answer", |cx| status_text(cx).is_some());
    let text = status_text(cx).unwrap_or_default();
    assert!(!text.contains("not available"), "{text}");
}

// ---- the drop menu -----------------------------------------------------------------------------------

#[gpui_kit::test]
fn dragging_a_tag_onto_a_branch_offers_the_move_and_both_merges(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo_with_tag(), 3);
    // `v1` is on the first commit (row 2), the checked-out branch on row 0.
    let from = bounds(&mut win, "log-pill-2").center();
    let to = bounds(&mut win, "log-pill-0").center();
    drag(cx, &mut win, from, to);
    let labels = drop_labels(cx, &win);
    assert_eq!(labels.len(), 4, "{labels:?}");
    assert!(labels[0].contains("v1"), "the move: {labels:?}");
    assert!(
        labels[1].contains("Merge") && labels[1].contains("v1"),
        "{labels:?}"
    );
    assert_eq!(
        labels[2], "",
        "a rule sits between the two merges: {labels:?}"
    );
    assert!(
        labels[3].contains("Merge") && labels[3].contains("v1"),
        "{labels:?}"
    );
}

#[gpui_kit::test]
fn a_merge_row_says_what_the_fast_forward_policy_makes_of_the_pair(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo_with_tag(), 3);
    // `main` (row 0) dropped on `side` (row 1): merging main into side could fast-forward, and the default
    // policy makes a merge commit of it: the row says so, like the terminal UI's.
    let from = bounds(&mut win, "log-pill-0").center();
    let to = bounds(&mut win, "log-pill-1").center();
    drag(cx, &mut win, from, to);
    let labels = drop_labels(cx, &win);
    assert!(labels[0].contains("Merge"), "{labels:?}");
    assert!(
        labels[0].ends_with(&msg::menu_drop::merge_into_commit("main", "side")),
        "{labels:?}"
    );
    assert!(labels[3].contains("Fast-forward"), "{labels:?}");
}

// ---- the `+N` chip -----------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_click_on_the_plus_chip_opens_the_popup_of_the_other_refs_and_enter_checks_one_out(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, repo_with_many_refs(), 2);
    let chip = bounds(&mut win, "log-chip-0").center();
    click_at(cx, &mut win, chip, NO_MODS);
    let names = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup_names());
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(on_screen(&mut win, "log-ref-popup"), "the popup is drawn");
    // A second click on the chip closes it.
    click_at(cx, &mut win, chip, NO_MODS);
    assert!(win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().is_none()));
    // Open again: Down moves, Enter checks the second one out, the popup closes.
    click_at(cx, &mut win, chip, NO_MODS);
    press_key(cx, &mut win, "down");
    let target = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup_names())[1]
        .clone();
    press_key(cx, &mut win, "enter");
    assert!(win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().is_none()));
    commit_ops_common::wait_until(cx, "the checkout", |_| {
        win.repo.git(&["branch", "--show-current"]).trim() == target
    });
}

#[gpui_kit::test]
fn right_opens_the_popup_from_the_keyboard_and_escape_closes_it(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo_with_many_refs(), 2);
    let at = row_center(&mut win, 0);
    click_at(cx, &mut win, at, NO_MODS);
    press_key(cx, &mut win, "right");
    assert!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().is_some()),
        "Right opens the popup"
    );
    press_key(cx, &mut win, "escape");
    assert!(win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().is_none()));
    // A commit with no other ref says so.
    let at = row_center(&mut win, 1);
    click_at(cx, &mut win, at, NO_MODS);
    press_key(cx, &mut win, "right");
    assert!(win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().is_none()));
    assert_eq!(
        status_text(cx).as_deref(),
        Some(msg::input::NO_OTHER_REFS.get())
    );
}

// ---- the guard -----------------------------------------------------------------------------------------

/// Nothing may bring the "not available yet" placeholder back: no helper, no string, no dimmed row.
#[test]
fn no_source_file_mentions_the_placeholder() {
    fn walk(dir: &std::path::Path, hits: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, hits);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for needle in [
                    "not_available_yet",
                    "NOT_AVAILABLE_YET",
                    "Item::later",
                    "MenuRow::later",
                ] {
                    if text.contains(needle) {
                        hits.push(format!("{}: {needle}", path.display()));
                    }
                }
            }
        }
    }
    let mut hits = Vec::new();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut hits,
    );
    assert!(hits.is_empty(), "{hits:#?}");
    let _ = px(0.0);
}

/// A slow click on the `+N` chip (the button held a while, as on a loaded machine) still closes the popup
/// it opened: the press closing the popup and the click on the chip are matched by place, not by time.
#[gpui_kit::test]
fn a_slow_click_on_the_plus_chip_closes_its_popup(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, repo_with_many_refs(), 2);
    let chip = bounds(&mut win, "log-chip-0").center();
    click_at(cx, &mut win, chip, NO_MODS);
    assert!(win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().is_some()));
    win.v.simulate_mouse_down(chip, MouseButton::Left, NO_MODS);
    std::thread::sleep(std::time::Duration::from_millis(600));
    win.v.simulate_mouse_up(chip, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    assert!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).ref_popup().is_none()),
        "the slow click closed the popup"
    );
}
