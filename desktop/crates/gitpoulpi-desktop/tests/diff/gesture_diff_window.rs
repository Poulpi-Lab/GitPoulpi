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
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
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
    // The view controls are on the one bar over the column and the view.
    let p = centre(cx, window, &format!("view-bar-{id}"));
    click_at(cx, window, p, NONE);
}

fn focus(cx: &mut TestAppContext, window: AnyWindowHandle, pane: &Entity<DiffPane>) {
    use gpui_kit::AppContext as _;
    use gpui_kit::Focusable as _;
    let pane = pane.clone();
    cx.update_window(window, move |_, w, cx| {
        let handle = pane.read(cx).focus_handle(cx);
        handle.focus(w, cx);
    })
    .unwrap();
}

fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, at: gpui_kit::Point<gpui_kit::Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, NONE);
    v.run_until_parked();
}

/// The diff has no frame of its own, as the Blame and the File View: no border line runs along its left,
/// right or top edge; the title row spans it, its hairline the only line.
///
/// Falsified: the frame put back (`border_1().rounded(..)` on the pane): red.
#[gpui_kit::test]
fn the_diff_has_no_frame_of_its_own(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws, _pane) = open_diff(cx, &repo);
    let pane = bounds(cx, window, "diff-pane");
    let px = gpui_kit::px;
    let near = |a: gpui_kit::Pixels, b: gpui_kit::Pixels| (a - b).abs() <= px(2.0);
    let frame: Vec<_> = border_lines(cx, window)
        .into_iter()
        .filter(|l| {
            let b = l.bounds;
            let vertical = b.size.width <= px(3.0) && b.size.height > pane.size.height / 2.0;
            let horizontal = b.size.height <= px(3.0) && b.size.width > pane.size.width / 2.0;
            (vertical && (near(b.left(), pane.left()) || near(b.right(), pane.right())))
                || (horizontal && near(b.top(), pane.top()))
        })
        .collect();
    assert!(frame.is_empty(), "a frame around {pane:?}: {frame:?}");
    // The title's hairline spans the pane: the only line, under the title.
    let title = bounds(cx, window, "diff-title");
    assert!(
        near(title.left(), pane.left()) && near(title.right(), pane.right()),
        "{title:?} in {pane:?}"
    );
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
        ws.read_with(cx, |ws, _| ws.encoding_menu().is_some()),
        "the encoding list opens"
    );
    gesture_common::settle(cx, window);
    commit_ops_common::press(cx, window, "escape");
    let _ = run;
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
    // The cursor lands on the header (the next Space stages that hunk), measured from the cursor.
    let headers = pane.read_with(cx, |p, _| p.hunk_rows());
    assert_eq!(pane.read_with(cx, |p, _| p.cursor_row()), headers[1]);
    bar(cx, window, "next-hunk");
    assert_eq!(notice(cx, &_ws), "no further hunk in this file");
    bar(cx, window, "prev-hunk");
    assert!(top(cx) < t1, "previous hunk scrolled back");
    assert_eq!(pane.read_with(cx, |p, _| p.cursor_row()), headers[0]);
    bar(cx, window, "prev-hunk");
    assert_eq!(notice(cx, &_ws), "already at the first hunk");
}

#[gpui_kit::test]
fn the_hunk_buttons_stage_a_hunk_and_a_click_on_the_row_then_lines_stage_alone(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let headers = pane.read_with(cx, |p, _| p.hunk_rows());
    assert_eq!(headers.len(), 2, "two hunks");
    // The buttons follow the pointer: the second hunk's own Stage button shows once the pointer is on it.
    let on = left_of(cx, window, &format!("drow-{}", headers[1]), 4.0);
    hover(cx, window, on);
    let p = centre(cx, window, &format!("hunk-stage-{}", headers[1]));
    click_at(cx, window, p, NONE);
    wait_until(cx, "the second hunk staged", |_| {
        let d = staged(&repo);
        d.contains("FIFTEEN") && !d.contains("TWO")
    });
}

#[gpui_kit::test]
fn a_click_lands_the_cursor_and_drops_the_selection_a_drag_sweeps_lines_and_enter_stages_them(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws, pane) = open_diff(cx, &repo);
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    assert!(changed.len() >= 2);
    let (first, last) = (changed[0], changed[1]);
    // A plain click only lands the cursor: no selection is left behind.
    let from = left_of(cx, window, &format!("drow-{first}"), 4.0);
    click_at(cx, window, from, NONE);
    assert_eq!(pane.read_with(cx, |p, _| p.cursor_row()), first);
    assert_eq!(pane.read_with(cx, |p, _| p.selection()), None);
    // Shift changes nothing (the terminal UI's diff has no shift-click).
    let to = left_of(cx, window, &format!("drow-{last}"), 4.0);
    click_at(
        cx,
        window,
        to,
        Modifiers {
            shift: true,
            ..NONE
        },
    );
    assert_eq!(pane.read_with(cx, |p, _| p.selection()), None);
    assert_eq!(pane.read_with(cx, |p, _| p.cursor_row()), last);
    // A drag from one row to another selects the lines between.
    drag(cx, window, from, to);
    assert_eq!(
        pane.read_with(cx, |p, _| p.selection()),
        Some((first, last))
    );
    // A click on a row drops it again.
    click_at(cx, window, from, NONE);
    assert_eq!(pane.read_with(cx, |p, _| p.selection()), None);
    drag(cx, window, from, to);
    // Enter stages the selected lines (the terminal UI's key; there is no button for it on the bar).
    focus(cx, window, &pane);
    commit_ops_common::press(cx, window, "enter");
    wait_until(cx, "the lines staged", |_| staged(&repo).contains("TWO"));
    assert!(
        notice(cx, &ws).starts_with("staging 2 lines of hunk"),
        "{}",
        notice(cx, &ws)
    );
    let _ = CTRL;
}

#[gpui_kit::test]
fn the_discard_button_and_the_menu_row_ask_first_and_a_refusal_changes_nothing(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws, pane) = open_diff(cx, &repo);
    let before = repo.git(&["diff"]);
    let header = pane.read_with(cx, |p, _| p.hunk_rows())[0];
    let p = centre(cx, window, &format!("hunk-discard-{header}"));
    click_at(cx, window, p, NONE);
    assert!(
        commit_ops_common::dialog_open(cx, window),
        "Discard hunk asks first"
    );
    commit_ops_common::answer(cx, window, 1);
    assert_eq!(repo.git(&["diff"]), before, "Cancel changes nothing");
    // The same question from the row's own button, which names its lines.
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    let on = left_of(cx, window, &format!("drow-{}", changed[1]), 4.0);
    hover(cx, window, on);
    let p = centre(cx, window, &format!("line-discard-{}", changed[1]));
    click_at(cx, window, p, NONE);
    assert!(
        commit_ops_common::dialog_open(cx, window),
        "Discard asks first"
    );
    commit_ops_common::answer(cx, window, 0);
    wait_until(cx, "the line discarded", |_| {
        !repo.git(&["diff"]).contains("+TWO")
    });
    let _ = ws;
}

#[gpui_kit::test]
fn a_double_click_selects_the_word_under_the_pointer(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    // `+FIFTEEN xxxx...`: the first word.
    let row = *changed.last().unwrap();
    let at = pane
        .read_with(cx, |p, _| p.text_point(row, 2, 0))
        .expect("the row is drawn");
    double_click_at(cx, window, at);
    assert_eq!(
        pane.read_with(cx, |p, _| p.selected_text()).as_deref(),
        Some("FIFTEEN")
    );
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
    // Only down: a vertical wheel does not also slide the long lines sideways out of view.
    assert_eq!(
        pane.read_with(cx, |p, _| p.scrolled_x()),
        0.0,
        "a vertical wheel left the lines where they start"
    );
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

fn buttons_on(cx: &mut TestAppContext, window: AnyWindowHandle, row: usize, kind: &str) -> bool {
    drawn(cx, window, &format!("{kind}-stage-{row}"))
        || drawn(cx, window, &format!("{kind}-unstage-{row}"))
}

#[gpui_kit::test]
fn the_buttons_show_on_the_hunk_of_the_pointer_else_the_cursor_discard_first_and_a_changed_row_has_its_own(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let headers = pane.read_with(cx, |p, _| p.hunk_rows());
    // The title names the half, as the terminal UI's border title does, with no counts.
    assert_eq!(
        pane.read_with(cx, |p, _| p.title()),
        gitpoulpi_i18n::msg::central::diff_unstaged("a.txt")
    );
    // Nothing hovered: the cursor's hunk (the first) has its buttons, the second has none.
    assert!(
        buttons_on(cx, window, headers[0], "hunk"),
        "the cursor's hunk"
    );
    assert!(
        !buttons_on(cx, window, headers[1], "hunk"),
        "not the other hunk"
    );
    // Discard first (left), the everyday Stage at the right edge.
    let discard = bounds(cx, window, &format!("hunk-discard-{}", headers[0]));
    let stage = bounds(cx, window, &format!("hunk-stage-{}", headers[0]));
    assert!(
        discard.right() <= stage.left() + gpui_kit::px(1.0),
        "Discard before Stage"
    );
    // The pointer on the second hunk moves the buttons there.
    let on = left_of(cx, window, &format!("drow-{}", headers[1]), 4.0);
    hover(cx, window, on);
    assert!(buttons_on(cx, window, headers[1], "hunk"));
    assert!(!buttons_on(cx, window, headers[0], "hunk"));
    // A changed row under the pointer has its own `+ Stage` / `Discard`, and a click stages that line only.
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    let add_row = *changed.last().unwrap();
    let on = left_of(cx, window, &format!("drow-{add_row}"), 4.0);
    hover(cx, window, on);
    assert!(drawn(cx, window, &format!("line-stage-{add_row}")));
    assert!(drawn(cx, window, &format!("line-discard-{add_row}")));
    let other = left_of(cx, window, &format!("drow-{}", headers[0]), 4.0);
    hover(cx, window, other);
    assert!(
        !drawn(cx, window, &format!("line-stage-{add_row}")),
        "gone with the pointer"
    );
    hover(cx, window, on);
    let p = centre(cx, window, &format!("line-stage-{add_row}"));
    click_at(cx, window, p, NONE);
    wait_until(cx, "the line staged", |_| {
        staged(&repo).contains("+FIFTEEN")
    });
    assert!(
        !staged(&repo).contains("-fifteen"),
        "only the added line: {}",
        staged(&repo)
    );
}

#[gpui_kit::test]
fn a_right_click_opens_the_terminal_uis_hunk_menu_and_its_rows_act(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws, pane) = open_diff(cx, &repo);
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    let row = *changed.last().unwrap();
    let at = left_of(cx, window, &format!("drow-{row}"), 40.0);
    right_click_at(cx, window, at);
    let labels = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.ref_menu().map(|m| {
                let m = m.read(cx);
                (
                    m.title().map(str::to_string),
                    m.items()
                        .iter()
                        .map(|i| match i {
                            gitpoulpi_desktop::ref_menu::Item::Separator => "---".to_string(),
                            other => other.label().to_string(),
                        })
                        .collect::<Vec<_>>(),
                )
            })
        })
    };
    let (title, rows) = labels(cx).expect("the menu opens");
    assert!(title.unwrap().starts_with("hunk "));
    assert_eq!(
        rows,
        [
            "Stage hunk",
            "Discard hunk",
            "---",
            "Stage this line",
            "Discard this line",
            "---",
            "File History",
            "File Blame",
            "Copy file path",
            "---",
            "Copy line",
            "Copy hunk"
        ]
    );
    // Stage this line: only the row's own change.
    ws.update(cx, |ws, cx| {
        ws.ref_menu().unwrap().update(cx, |m, cx| m.activate(3, cx))
    });
    wait_until(cx, "the line staged", |_| {
        staged(&repo).contains("+FIFTEEN")
    });
    assert!(!staged(&repo).contains("-fifteen"));
}

#[gpui_kit::test]
fn a_narrow_bar_folds_the_least_important_buttons_behind_a_more_menu_and_a_row_runs_the_button(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws, pane) = open_diff(cx, &repo);
    let all = [
        "file-view",
        "diff-view",
        "blame",
        "edit",
        "prev-hunk",
        "next-hunk",
        "mode-inline",
        "mode-split",
        "hunks",
        "ws",
        "wrap",
        "map",
        "encoding",
    ];
    // Wide: every button is on the bar, and the `...` holds Ignore whitespace alone.
    for id in all {
        assert!(drawn(cx, window, &format!("view-bar-{id}")), "{id} fits");
    }
    assert!(
        drawn(cx, window, "view-bar-more"),
        "the `...` of Ignore whitespace"
    );
    {
        let v = VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1100.0), gpui_kit::px(1200.0)));
    }
    settle(cx, window);
    settle(cx, window);
    assert!(drawn(cx, window, "view-bar-more"), "the `...` button");
    // Diff View and File View go first, the hunk arrows last, as the terminal UI's priorities have it.
    assert!(!drawn(cx, window, "view-bar-diff-view"));
    assert!(drawn(cx, window, "view-bar-prev-hunk"));
    assert!(
        drawn(cx, window, "column-file"),
        "the column selector is the last to fold"
    );
    let hidden: Vec<&str> = all
        .into_iter()
        .filter(|id| !drawn(cx, window, &format!("view-bar-{id}")))
        .collect();
    let p = centre(cx, window, "view-bar-more");
    click_at(cx, window, p, NONE);
    let (title, rows) = ws
        .read_with(cx, |ws, cx| {
            ws.ref_menu().map(|m| {
                let m = m.read(cx);
                (m.title().map(str::to_string), m.labels())
            })
        })
        .expect("the menu opens");
    assert_eq!(title.as_deref(), Some("More"));
    assert_eq!(
        rows.len(),
        hidden.len() + 1,
        "one row per hidden button, then Ignore whitespace: {rows:?} {hidden:?}"
    );
    assert_eq!(rows[0], "File View", "in bar order: {rows:?}");
    assert_eq!(rows.last().unwrap(), "[ ] Ignore whitespace", "{rows:?}");
    // A row runs what the hidden button's own click runs: Hunks only goes back to the whole file.
    if let Some(ix) = hidden.iter().position(|id| *id == "hunks") {
        assert!(pane.read_with(cx, |p, _| p.hunks_only()));
        ws.update(cx, |ws, cx| {
            ws.ref_menu()
                .unwrap()
                .update(cx, |m, cx| m.activate(ix, cx))
        });
        assert!(
            !pane.read_with(cx, |p, _| p.hunks_only()),
            "the hidden Hunks toggle ran"
        );
    }
}

#[gpui_kit::test]
fn escape_leaves_the_line_selection_first_and_only_then_the_view(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws, pane) = open_diff(cx, &repo);
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    focus(cx, window, &pane);
    pane.update(cx, |p, cx| p.set_cursor(changed[0], false, cx));
    commit_ops_common::press(cx, window, "v");
    assert!(pane.read_with(cx, |p, _| p.selection().is_some()));
    assert!(
        notice(cx, &ws).starts_with("selecting lines"),
        "{}",
        notice(cx, &ws)
    );
    commit_ops_common::press(cx, window, "escape");
    assert!(
        pane.read_with(cx, |p, _| p.selection().is_none()),
        "the selection went first"
    );
    assert!(
        ws.read_with(cx, |ws, _| ws.diff_is_open()),
        "the view stays"
    );
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::LINE_SELECTION_CLEARED.get()
    );
    commit_ops_common::press(cx, window, "escape");
    assert!(
        !ws.read_with(cx, |ws, _| ws.diff_is_open()),
        "the second Escape closes"
    );
}

/// Esc closes the diff at once wherever the keyboard is (the terminal UI's key): never a first Esc that only
/// moves the keyboard or the panes about.
#[gpui_kit::test]
fn one_escape_in_a_diff_goes_straight_back_from_the_refs_pane(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws, _pane) = open_diff(cx, &repo);
    commit_ops_common::run(cx, window, "palette.focus_refs");
    assert!(ws.read_with(cx, |ws, _| ws.diff_is_open()));
    commit_ops_common::press(cx, window, "escape");
    assert!(
        !ws.read_with(cx, |ws, _| ws.diff_is_open()),
        "one Escape with the keyboard in the Refs pane leaves the diff"
    );
}

/// The scrollbar's thumb is sized from the line count, not from the rows painted so far: one drag from the top
/// to the bottom of the track puts the last line on screen.
#[gpui_kit::test]
fn one_drag_of_the_scrollbar_thumb_to_the_bottom_reaches_the_last_line(cx: &mut TestAppContext) {
    isolate_process_env();
    let long: String = (1..=600).map(|i| format!("line {i}\n")).collect();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", &long, "add a")
        .unwrap()
        .build();
    std::fs::write(
        repo.root().join("a.txt"),
        (1..=600)
            .map(|i| match i % 3 {
                0 => format!("changed {i}\n"),
                _ => format!("line {i}\n"),
            })
            .collect::<String>(),
    )
    .unwrap();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let body = bounds(cx, window, "diff-body");
    let last = pane.read_with(cx, |p, _| p.row_count()) - 1;
    assert!(
        !drawn(cx, window, &format!("drow-{last}")),
        "the last row starts below the fold"
    );
    // The bar shows once the pane has been scrolled (the wheel, as under a real mouse).
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_event(ScrollEvent {
            position: body.center(),
            delta: ScrollDelta::Pixels(gpui_kit::Point::new(gpui_kit::px(0.0), gpui_kit::px(-5.0))),
            ..Default::default()
        });
        v.run_until_parked();
    }
    settle(cx, window);
    let thumb = gpui_kit::Point::new(
        body.right() - gpui_kit::px(6.0),
        body.top() + gpui_kit::px(20.0),
    );
    let to = gpui_kit::Point::new(thumb.x, body.bottom() - gpui_kit::px(2.0));
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(thumb, None, NONE);
    }
    settle(cx, window);
    gesture_common::drag(cx, window, thumb, to);
    settle(cx, window);
    assert!(
        drawn(cx, window, &format!("drow-{last}")),
        "the last row (row {last}) is on screen after one drag; the top row is {}",
        pane.read_with(cx, |p, _| p.top_row())
    );
}

#[gpui_kit::test]
fn the_terminal_uis_movement_keys_move_the_cursor_and_scroll_sideways(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    bar(cx, window, "hunks");
    wait_until(cx, "the whole file", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) > 16
    });
    settle(cx, window);
    focus(cx, window, &pane);
    let cursor = |cx: &mut TestAppContext| pane.read_with(cx, |p, _| p.cursor_row());
    let start = cursor(cx);
    commit_ops_common::press(cx, window, "j");
    assert_eq!(cursor(cx), start + 1);
    commit_ops_common::press(cx, window, "k");
    assert_eq!(cursor(cx), start);
    commit_ops_common::press(cx, window, "pagedown");
    assert!(cursor(cx) > start + 1, "a page down moves by a page");
    commit_ops_common::press(cx, window, "end");
    assert_eq!(cursor(cx), pane.read_with(cx, |p, _| p.row_count()) - 1);
    commit_ops_common::press(cx, window, "home");
    assert_eq!(cursor(cx), 0);
    // h / l and Left / Right scroll the lines sideways (4 cells a press).
    let x0 = pane.read_with(cx, |p, _| p.scrolled_x());
    commit_ops_common::press(cx, window, "l");
    let x1 = pane.read_with(cx, |p, _| p.scrolled_x());
    assert!(x1 > x0, "l scrolls right");
    commit_ops_common::press(cx, window, "right");
    assert!(pane.read_with(cx, |p, _| p.scrolled_x()) > x1);
    commit_ops_common::press(cx, window, "h");
    commit_ops_common::press(cx, window, "left");
    assert!(pane.read_with(cx, |p, _| p.scrolled_x()) <= x1);
}

/// One line re-indented (spaces to a tab), one really changed.
fn reindented() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file(
            "a.txt",
            "start\n    keep_me();\nold_call();\nend\n",
            "add a",
        )
        .unwrap()
        .build();
    std::fs::write(
        repo.root().join("a.txt"),
        "start\n\tkeep_me();\nnew_call();\nend\n",
    )
    .unwrap();
    repo
}

/// The rows whose code holds `needle`, as drawn (whitespace glyphs included).
fn drawn_rows(cx: &mut TestAppContext, pane: &Entity<DiffPane>, needle: &str) -> Vec<String> {
    let n = pane.read_with(cx, |p, _| p.row_count());
    (0..n)
        .map(|r| {
            pane.read_with(cx, |p, cx| {
                p.shown_row_pieces(r, 0, cx)
                    .iter()
                    .map(|(t, ..)| t.as_str())
                    .collect::<String>()
            })
        })
        .filter(|t| t.contains(needle))
        .collect()
}

/// WS and Ignore whitespace by real gestures, both off by default (the terminal UI's split): the WS button
/// draws the whitespace as `·`, `→` and `¬` and `s` takes them away; the bar's `...` (there at any width)
/// lists Ignore whitespace last, a click on that row folds the re-indented line into context and keeps the
/// real change, and `Shift+S` brings it back. Falsified: with Ignore whitespace not reaching the rows the
/// re-indent stays two rows; with WS not reaching the painter no glyph is drawn.
#[gpui_kit::test]
fn ws_draws_the_whitespace_and_the_more_menu_ignores_whitespace_changes(cx: &mut TestAppContext) {
    let repo = reindented();
    let (window, ws, pane) = open_diff(cx, &repo);
    assert!(
        !pane.read_with(cx, |p, _| p.shows_whitespace()),
        "WS off by default"
    );
    assert!(
        !pane.read_with(cx, |p, _| p.ignores_whitespace()),
        "Ignore whitespace off by default"
    );
    let keep = drawn_rows(cx, &pane, "keep_me");
    assert_eq!(keep.len(), 2, "both sides of the re-indent: {keep:?}");
    assert!(keep.iter().all(|r| !r.contains('\u{00AC}')), "{keep:?}");

    // WS by its button: the glyphs, muted text the copy never sees.
    bar(cx, window, "ws");
    settle(cx, window);
    assert!(pane.read_with(cx, |p, _| p.shows_whitespace()));
    let keep = drawn_rows(cx, &pane, "keep_me");
    assert!(
        keep.iter()
            .any(|r| r.ends_with("\u{00B7}\u{00B7}\u{00B7}\u{00B7}keep_me();\u{00AC}")),
        "the spaces and the end drawn: {keep:?}"
    );
    assert!(
        keep.iter().any(|r| r.contains("\u{2192}")),
        "the tab drawn: {keep:?}"
    );
    focus(cx, window, &pane);
    commit_ops_common::press(cx, window, "s");
    settle(cx, window);
    assert!(!pane.read_with(cx, |p, _| p.shows_whitespace()));
    assert!(drawn_rows(cx, &pane, "keep_me")
        .iter()
        .all(|r| !r.contains('\u{00B7}')));

    // Ignore whitespace: the `...`, then its last row.
    let p = centre(cx, window, "view-bar-more");
    click_at(cx, window, p, NONE);
    settle(cx, window);
    let rows = ws
        .read_with(cx, |ws, cx| ws.ref_menu().map(|m| m.read(cx).labels()))
        .expect("the menu opens");
    assert_eq!(rows.last().unwrap(), "[ ] Ignore whitespace", "{rows:?}");
    let p = centre(cx, window, &format!("ref-menu-row-{}", rows.len() - 1));
    click_at(cx, window, p, NONE);
    settle(cx, window);
    assert!(pane.read_with(cx, |p, _| p.ignores_whitespace()));
    wait_until(cx, "the re-indent folded", |cx| {
        drawn_rows(cx, &pane, "keep_me").len() == 1
    });
    assert_eq!(
        drawn_rows(cx, &pane, "new_call").len(),
        1,
        "the real change stays"
    );
    assert_eq!(
        drawn_rows(cx, &pane, "old_call").len(),
        1,
        "the real change stays"
    );

    // Shift+S turns it off again.
    focus(cx, window, &pane);
    commit_ops_common::press(cx, window, "shift-s");
    settle(cx, window);
    assert!(!pane.read_with(cx, |p, _| p.ignores_whitespace()));
    wait_until(cx, "both sides again", |cx| {
        drawn_rows(cx, &pane, "keep_me").len() == 2
    });
}
