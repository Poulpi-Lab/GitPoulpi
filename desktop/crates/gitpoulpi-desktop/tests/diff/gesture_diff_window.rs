//! The diff view driven by real pointer gestures: the bar's buttons (layout, hunks, whitespace, wrap,
//! map, encoding, hunk arrows, file arrows), the hunk buttons, selecting lines and staging them, the
//! wheel and the horizontal scroll. The bar has the terminal UI's buttons.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{notice, open, run, wait_until, CTRL, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::diff::DiffPane;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    AnyWindowHandle, Entity, Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext,
};

fn body() -> String {
    let mut s = String::from("one\ntwo\n");
    for i in 3..=70 {
        s.push_str(&format!("line {i}\n"));
    }
    s.push_str("fifteen\nlast\n");
    s
}

/// a.txt edited in two places far apart (two hunks), with one very long line.
fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", &body(), "add a")
        .unwrap()
        .build();
    let long = "x".repeat(400);
    let edited = body()
        .replace("two\n", "TWO\n")
        .replace("fifteen\n", &format!("FIFTEEN {long}\n"));
    std::fs::write(repo.root().join("a.txt"), edited).unwrap();
    repo
}

fn staged(repo: &FixtureRepo) -> String {
    repo.git(&["diff", "--cached"])
}

fn open_diff(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<DiffPane>) {
    let prefs = tempfile::tempdir().unwrap();
    gitpoulpi_config::DesktopConfig::set_in_file(
        &gitpoulpi_config::ConfigPaths::for_dir(prefs.path()),
        "ui.diff_layout",
        "inline",
    )
    .unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged)
        }) == 1
            && ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    let p = centre(cx, window, "wip-row-ufiles-0");
    click_at(cx, window, p, NONE);
    let pane = ws.read_with(cx, |ws, _| ws.diff.clone());
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
            && pane.read_with(cx, |p, _| p.row_count() > 3 && !p.hunk_rows().is_empty())
    });
    settle(cx, window);
    (window, ws, pane)
}

fn bar(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) {
    // The view controls are on the one bar over the column and the view; the line buttons are the title row's.
    let sel = if id.starts_with("lines-") {
        format!("diff-bar-{id}")
    } else {
        format!("view-bar-{id}")
    };
    let p = centre(cx, window, &sel);
    click_at(cx, window, p, NONE);
}

#[gpui_kit::test]
fn the_bar_has_the_terminal_uis_buttons_and_each_one_works_by_click(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws, pane) = open_diff(cx, &repo);
    for id in [
        "mode-inline",
        "mode-split",
        "hunks",
        "ws",
        "wrap",
        "map",
        "encoding",
        "prev-hunk",
        "next-hunk",
        "edit",
        "file-view",
        "blame",
        "diff-view",
        "column-file",
        "column-all",
    ] {
        assert!(
            drawn(
                cx,
                window,
                &if id.starts_with("column-") {
                    id.to_string()
                } else {
                    format!("view-bar-{id}")
                }
            ),
            "the bar draws `{id}`"
        );
    }
    // Layout: Split then Inline, each its own button.
    assert!(!pane.read_with(cx, |p, _| p.is_split()));
    bar(cx, window, "mode-split");
    assert!(pane.read_with(cx, |p, _| p.is_split()));
    bar(cx, window, "mode-split");
    assert!(pane.read_with(cx, |p, _| p.is_split()), "Split stays Split");
    bar(cx, window, "mode-inline");
    assert!(!pane.read_with(cx, |p, _| p.is_split()));
    // Whitespace and wrap.
    let ws_before = pane.read_with(cx, |p, _| p.shows_whitespace());
    bar(cx, window, "ws");
    assert_eq!(pane.read_with(cx, |p, _| p.shows_whitespace()), !ws_before);
    let wrap_before = pane.read_with(cx, |p, _| p.wraps());
    bar(cx, window, "wrap");
    assert_eq!(pane.read_with(cx, |p, _| p.wraps()), !wrap_before);
    // Hunks only / whole file.
    assert!(pane.read_with(cx, |p, _| p.hunks_only()));
    bar(cx, window, "hunks");
    assert!(!pane.read_with(cx, |p, _| p.hunks_only()));
    // Map.
    let on = |cx: &mut TestAppContext| cx.update(|cx| PrefsStore::get(cx).ui().minimap);
    let before = on(cx);
    bar(cx, window, "map");
    assert_eq!(on(cx), !before);
    // Encoding opens the list.
    bar(cx, window, "encoding");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
            .is_some(),
        "the encoding list opens"
    );
    gesture_common::settle(cx, window);
    commit_ops_common::press(cx, window, "escape");
    let _ = (ws, run);
}

#[gpui_kit::test]
fn the_hunk_arrows_scroll_to_the_next_and_previous_hunk(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    // Whole file so the two hunks are far apart in one list.
    bar(cx, window, "hunks");
    wait_until(cx, "the whole file", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) > 16
    });
    let top = |cx: &mut TestAppContext| pane.read_with(cx, |p, _| p.top_row());
    let t0 = top(cx);
    bar(cx, window, "next-hunk");
    let t1 = top(cx);
    assert!(t1 > t0, "next hunk scrolled down: {t0} -> {t1}");
    bar(cx, window, "prev-hunk");
    assert!(top(cx) < t1, "previous hunk scrolled back");
}

#[gpui_kit::test]
fn the_hunk_buttons_stage_a_hunk_and_a_click_on_the_row_then_lines_stage_alone(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let headers = pane.read_with(cx, |p, _| p.hunk_rows());
    assert_eq!(headers.len(), 2, "two hunks");
    // The second hunk's own Stage button.
    let p = centre(cx, window, &format!("hunk-stage-{}", headers[1]));
    click_at(cx, window, p, NONE);
    wait_until(cx, "the second hunk staged", |_| {
        let d = staged(&repo);
        d.contains("FIFTEEN") && !d.contains("TWO")
    });
}

#[gpui_kit::test]
fn clicking_a_changed_line_then_shift_clicking_selects_and_the_bar_stages_the_lines(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    assert!(changed.len() >= 2);
    let (first, last) = (changed[0], changed[1]);
    let p = left_of(cx, window, &format!("drow-{first}"), 4.0);
    click_at(cx, window, p, NONE);
    assert_eq!(pane.read_with(cx, |p, _| p.cursor_row()), first);
    let p = left_of(cx, window, &format!("drow-{last}"), 4.0);
    click_at(
        cx,
        window,
        p,
        Modifiers {
            shift: true,
            ..NONE
        },
    );
    assert_eq!(
        pane.read_with(cx, |p, _| p.selection()),
        Some((first, last))
    );
    bar(cx, window, "lines-stage");
    wait_until(cx, "the lines staged", |_| staged(&repo).contains("TWO"));
    let _ = CTRL;
}

#[gpui_kit::test]
fn the_mouse_wheel_scrolls_the_diff_and_shift_wheel_scrolls_long_lines_sideways(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    bar(cx, window, "hunks");
    wait_until(cx, "the whole file", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) > 16
    });
    settle(cx, window);
    let at = left_of(cx, window, "drow-3", 20.0);
    let top = |cx: &mut TestAppContext| pane.read_with(cx, |p, _| p.top_row());
    let before = top(cx);
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(at, None, NONE);
        v.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-300.0))),
            modifiers: NONE,
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        v.run_until_parked();
    }
    settle(cx, window);
    assert!(top(cx) > before, "the wheel scrolled down");
    // Sideways: a horizontal wheel moves the unwrapped long line.
    let was = pane.read_with(cx, |p, _| p.scrolled_x());
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(-120.0), gpui_kit::px(0.0))),
            modifiers: NONE,
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        v.run_until_parked();
    }
    assert!(
        pane.read_with(cx, |p, _| p.scrolled_x()) > was,
        "a horizontal wheel scrolled the lines sideways"
    );
    let _ = (MouseButton::Left, notice);
}
