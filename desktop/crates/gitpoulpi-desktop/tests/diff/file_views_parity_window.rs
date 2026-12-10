//! The views opened from a file (Diff, File View, Blame, the editor, the File History) laid out and closed
//! as the terminal UI's, driven by real pointer gestures: the Hunks button shows the whole file and the
//! choice is kept, Side by side shows both halves in the pane with word wrap on or off, every view closes
//! with a cross (never an arrow back) and the cross goes where the terminal UI's goes.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{open, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::diff::DiffPane;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

/// `notes.txt`, 40 lines, edited in the middle: line 20 becomes a line far wider than the pane.
fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("notes.txt", &numbered(40), "add notes")
        .unwrap()
        .build();
    let long = format!("line twenty {}\n", "wide words ".repeat(60));
    std::fs::write(
        repo.root().join("notes.txt"),
        numbered(40).replace("line 20\n", &long),
    )
    .unwrap();
    repo
}

/// The window, its diff of `notes.txt` opened by a click on its Unstaged row, Inline.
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
    let p = centre(cx, window, &format!("view-bar-{id}"));
    click_at(cx, window, p, NONE);
    settle(cx, window);
}

fn ui(cx: &mut TestAppContext) -> gitpoulpi_config::DesktopUiConfig {
    cx.update(|cx| PrefsStore::get(cx).ui().clone())
}

#[gpui_kit::test]
fn the_hunks_button_shows_the_whole_file_and_keeps_the_choice(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let hunks = pane.read_with(cx, |p, _| p.row_count());
    assert!(pane.read_with(cx, |p, _| p.hunks_only()));
    bar(cx, window, "hunks");
    wait_until(cx, "the whole file", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) > hunks
    });
    // 40 lines, line 20 drawn as its removed and added rows, and the hunk's header in place.
    assert_eq!(pane.read_with(cx, |p, _| p.row_count()), 42);
    assert!(!pane.read_with(cx, |p, _| p.hunks_only()));
    // Kept, as the terminal UI keeps `ui.diff_hunks_only` (its own file, the same key).
    assert!(
        !ui(cx).diff_hunks_only,
        "ui.diff_hunks_only = false is saved"
    );
    // And the view starts over at the top (the terminal UI's `reset_position`).
    assert_eq!(pane.read_with(cx, |p, _| p.cursor_row()), 0);
    bar(cx, window, "hunks");
    wait_until(cx, "the hunks again", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) == hunks
    });
    assert!(pane.read_with(cx, |p, _| p.hunks_only()));
    assert!(ui(cx).diff_hunks_only, "ui.diff_hunks_only = true is saved");
}

/// Every row whose right half is drawn: its text's bounds.
fn right_halves(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    pane: &Entity<DiffPane>,
) -> Vec<(usize, gpui_kit::Bounds<gpui_kit::Pixels>)> {
    settle(cx, window);
    let rows = pane.read_with(cx, |p, _| p.row_count());
    let mut out = Vec::new();
    for r in 0..rows {
        let sel = format!("dtext-{r}-1");
        if drawn(cx, window, &sel) {
            out.push((r, bounds(cx, window, &sel)));
        }
    }
    out
}

#[gpui_kit::test]
fn side_by_side_shows_both_halves_in_the_pane_with_word_wrap_on_or_off(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let body = bounds(cx, window, "diff-body");
    let half = body.size.width.as_f32() / 2.0;
    // Word wrap first, then Split: the order that showed nothing on the right.
    bar(cx, window, "wrap");
    assert!(pane.read_with(cx, |p, _| p.wraps()));
    bar(cx, window, "mode-split");
    wait_until(cx, "the split rows", |cx| {
        pane.read_with(cx, |p, _| p.is_split())
    });
    assert!(pane.read_with(cx, |p, _| p.wraps()), "wrap stays on");
    let rights = right_halves(cx, window, &pane);
    assert!(rights.len() > 3, "the right halves are drawn: {rights:?}");
    for (r, b) in &rights {
        let x = (b.origin.x - body.origin.x).as_f32();
        assert!(
            x > half - 40.0
                && b.origin.x + b.size.width <= body.origin.x + body.size.width + gpui_kit::px(1.0),
            "row {r}'s right half sits in the pane's right half: {b:?} in {body:?}"
        );
    }
    // The long line wraps in its half, under its own text (the line numbers keep their column).
    let tallest = rights
        .iter()
        .map(|(_, b)| b.size.height.as_f32())
        .fold(0.0, f32::max);
    assert!(
        tallest > 60.0,
        "the long line wraps over several rows: {tallest}"
    );
    // Word wrap off: each half is still half of the pane, the long line scrolls inside its half.
    bar(cx, window, "wrap");
    assert!(!pane.read_with(cx, |p, _| p.wraps()));
    assert!(pane.read_with(cx, |p, _| p.is_split()));
    let rights = right_halves(cx, window, &pane);
    assert!(rights.len() > 3, "the right halves are drawn: {rights:?}");
    for (r, b) in &rights {
        let x = (b.origin.x - body.origin.x).as_f32();
        assert!(
            x > half - 40.0 && x < half + 80.0,
            "row {r}'s right half starts in the middle of the pane, not past the longest line: {b:?} in {body:?}"
        );
        assert!(b.size.height.as_f32() < 30.0, "one line per row: {b:?}");
    }
    // The long line is cut at its half's edge with an ellipsis, inside the pane.
    let cuts: Vec<usize> = rights
        .iter()
        .map(|(r, _)| *r)
        .filter(|r| drawn(cx, window, &format!("dcut-{r}-1")))
        .collect();
    assert_eq!(cuts.len(), 1, "one right half is cut: {cuts:?}");
    let cut = bounds(cx, window, &format!("dcut-{}-1", cuts[0]));
    assert!(cut.origin.x + cut.size.width <= body.origin.x + body.size.width + gpui_kit::px(1.0));
    // Not scrolled sideways: no row starts with `«`. The wheel sideways over the body: every line does, in
    // its first text cell (the terminal UI's `scroll_content`), the short ones too.
    let (r0, _) = rights[0];
    assert!(!drawn(cx, window, &format!("dscrolled-{r0}-1")));
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_event(gpui_kit::ScrollEvent {
            position: body.center(),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::Point::new(
                gpui_kit::px(-120.0),
                gpui_kit::px(0.0),
            )),
            ..Default::default()
        });
        v.run_until_parked();
    }
    settle(cx, window);
    let half_x = body.origin.x + gpui_kit::px(half - 40.0);
    for (r, _) in right_halves(cx, window, &pane) {
        // Drawn, at the start of the right half's text column.
        let mark = bounds(cx, window, &format!("dscrolled-{r}-1"));
        assert!(mark.origin.x > half_x, "row {r}: `«` at {mark:?}");
    }
    // Both kept, as the terminal UI keeps them.
    let saved = ui(cx);
    assert_eq!(saved.diff_layout, gitpoulpi_config::DiffLayout::Split);
    assert!(!saved.diff_word_wrap);
}

/// The view titles as the terminal UI draws them on the border: plain, in the focused border's colour
/// (not the text's), for the Diff and then the editor opened from it.
///
/// Falsified: with the old semibold titles in the text colour, it fails.
#[gpui_kit::test]
fn the_diff_and_editor_titles_are_plain_in_the_focused_border_colour(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws, _pane) = open_diff(cx, &repo);
    let skin = window_skin(cx);
    assert_ne!(skin.border_focused, skin.text, "the theme tells them apart");
    assert!(!is_bold(cx, window, "diff-title-weight"));
    assert_eq!(
        text_color_of(cx, window, "diff-title-text"),
        skin.border_focused
    );
    bar(cx, window, "edit");
    wait_until(cx, "the editor", |cx| {
        ws.read_with(cx, |ws, _| ws.editor_view().is_some())
    });
    assert!(!is_bold(cx, window, "editor-title-text"));
    assert_eq!(
        text_color_of(cx, window, "editor-title-text"),
        skin.border_focused
    );
}

#[gpui_kit::test]
fn the_editor_has_its_bar_over_its_frame_and_closes_with_a_cross_back_to_the_diff(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws, _pane) = open_diff(cx, &repo);
    bar(cx, window, "edit");
    wait_until(cx, "the editor", |cx| {
        ws.read_with(cx, |ws, _| ws.editor_view().is_some())
    });
    settle(cx, window);
    // The terminal UI's editor: the bar (Save ... Follow selection, the position and the chips) over the
    // bordered text, whose title row carries the file and the close cross.
    let bar_b = bounds(cx, window, "editor-bar");
    let title = bounds(cx, window, "editor-title");
    assert!(bar_b.origin.y + bar_b.size.height <= title.origin.y + gpui_kit::px(1.0));
    for id in [
        "editor-save",
        "editor-find",
        "editor-map",
        "editor-follow",
        "chip-enc",
    ] {
        let b = bounds(cx, window, id);
        assert!(within(&b, &bar_b), "{id} is on the bar");
    }
    let cross = bounds(cx, window, "editor-close");
    assert!(within(&cross, &title), "the cross is on the title row");
    assert!(
        cross.origin.x > title.center().x,
        "at the right end of the title row, where an arrow back used to be at the left"
    );
    click_at(cx, window, cross.center(), NONE);
    wait_until(cx, "the editor closed", |cx| {
        ws.read_with(cx, |ws, _| ws.editor_view().is_none())
    });
    assert!(
        ws.read_with(cx, |ws, _| ws.diff_is_open()),
        "back on the diff"
    );
}

#[gpui_kit::test]
fn the_file_view_and_the_blame_close_with_their_cross_to_the_graph(cx: &mut TestAppContext) {
    for tab in ["file-view", "blame"] {
        let repo = dirty();
        let (window, ws, _pane) = open_diff(cx, &repo);
        bar(cx, window, tab);
        wait_until(cx, "the view", |cx| {
            ws.read_with(cx, |ws, _| ws.insight_view().is_some())
        });
        let p = centre(cx, window, "insight-close");
        click_at(cx, window, p, NONE);
        wait_until(cx, "the view closed", |cx| {
            ws.read_with(cx, |ws, _| ws.insight_view().is_none())
        });
        // Not back on the diff it was opened from: the terminal UI's cross goes to the graph.
        assert!(
            !ws.read_with(cx, |ws, _| ws.diff_is_open()),
            "{tab}: the cross leaves the diff too"
        );
        assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
    }
}

/// `q` closes the File View or the Blame and the diff it was opened over, back to the graph (the terminal
/// UI's `close_file_panel`), as Esc and the cross do.
#[gpui_kit::test]
fn q_in_the_file_view_and_the_blame_goes_to_the_graph(cx: &mut TestAppContext) {
    for tab in ["file-view", "blame"] {
        let repo = dirty();
        let (window, ws, _pane) = open_diff(cx, &repo);
        bar(cx, window, tab);
        wait_until(cx, "the view", |cx| {
            ws.read_with(cx, |ws, _| ws.insight_view().is_some())
        });
        commit_ops_common::press(cx, window, "q");
        let (open, diff) = ws.read_with(cx, |ws, _| (ws.view_open(), ws.diff_is_open()));
        assert!(!open && !diff, "{tab}: view {open}, diff {diff}");
    }
}

#[gpui_kit::test]
fn the_diff_in_the_file_history_has_its_path_and_cross_and_the_cross_goes_to_the_graph(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws, _pane) = open_diff(cx, &repo);
    // The File History of the file at HEAD, its newest commit selected.
    let head = repo.git(&["rev-parse", "HEAD"]);
    let at = gitpoulpi_core::domain::Oid::from_hex(head.trim()).unwrap();
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_history("notes.txt".into(), at, Some(at), w, cx)
        })
    })
    .unwrap();
    wait_until(cx, "the History", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_some())
    });
    wait_until(cx, "its diff", |cx| drawn(cx, window, "diff-bar-close"));
    let title = bounds(cx, window, "diff-title");
    let cross = bounds(cx, window, "diff-bar-close");
    assert!(
        within(&cross, &title),
        "the cross is on the diff's title row"
    );
    click_at(cx, window, cross.center(), NONE);
    wait_until(cx, "the History closed", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_none())
    });
    assert!(
        !ws.read_with(cx, |ws, _| ws.diff_is_open()),
        "back on the graph"
    );
}

#[gpui_kit::test]
fn the_editor_draws_the_whole_file_on_its_own_first_paints(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws, _pane) = open_diff(cx, &repo);
    let p = centre(cx, window, "view-bar-edit");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the editor", |cx| {
        ws.read_with(cx, |ws, _| ws.editor_view().is_some())
    });
    // No forced redraw: only the paints the editor asks for itself. The pane holds some 30 rows, so line 25
    // is drawn (it used to stay cut to the few rows counted before the first paint).
    for _ in 0..5 {
        cx.run_until_parked();
    }
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    assert!(
        v.debug_bounds("edline-24").is_some(),
        "line 25 is drawn without a redraw from outside"
    );
}

/// The File View and the Blame scroll their code sideways as the terminal UI's File Insight: a sideways wheel
/// and Shift + the wheel (the shapes Windows sends, after a key press and with no pointer move, as a touchpad
/// swipe), and Left / Right; never before the start. Falsified: the code was cut with an ellipsis and nothing
/// scrolled it (`side_scrolled` stayed 0).
#[gpui_kit::test]
fn the_file_view_and_the_blame_scroll_sideways_by_the_wheel_and_the_arrows(
    cx: &mut TestAppContext,
) {
    for tab in ["file-view", "blame"] {
        let repo = dirty();
        let (window, ws, _pane) = open_diff(cx, &repo);
        bar(cx, window, tab);
        wait_until(cx, "the view", |cx| {
            ws.read_with(cx, |ws, cx| {
                ws.insight_view().is_some_and(|v| v.read(cx).rows() > 30)
            })
        });
        settle(cx, window);
        let view = ws.read_with(cx, |ws, _| ws.insight_view().unwrap().clone());
        let scrolled = |cx: &mut TestAppContext| view.read_with(cx, |v, _| v.side_scrolled());
        let over = centre(cx, window, "insight-body");
        hover_at(cx, window, over);
        commit_ops_common::press(cx, window, "down");
        let text_x = bounds(cx, window, "blame-text-19").left();

        windows_side_wheel(cx, window, over, 1.0, false);
        let a = scrolled(cx);
        assert!(a > 0.0, "{tab}: the sideways wheel scrolled the code");
        assert!(
            bounds(cx, window, "blame-text-19").left() < text_x,
            "{tab}: the line moved left"
        );
        windows_side_wheel(cx, window, over, 1.0, true);
        let b = scrolled(cx);
        assert!(
            b > a,
            "{tab}: Shift + the wheel scrolled further: {a} -> {b}"
        );
        // Well into the long line, its text still runs past the cell's right end: it was not cut to the
        // cell's width before it moved (Windows showed blank lines past the first notch).
        windows_side_wheel(cx, window, over, 10.0, false);
        let text = bounds(cx, window, "blame-text-19");
        let cell = bounds(cx, window, "blame-code-19");
        assert!(
            text.right() > cell.right(),
            "{tab}: the scrolled line is still drawn across the cell: {text:?} in {cell:?}"
        );
        let b = scrolled(cx);
        commit_ops_common::press(cx, window, "left");
        let c = scrolled(cx);
        assert!(c < b, "{tab}: Left scrolls back: {b} -> {c}");
        commit_ops_common::press(cx, window, "right");
        assert!(scrolled(cx) > c, "{tab}: Right scrolls on");
        windows_side_wheel(cx, window, over, -50.0, false);
        assert_eq!(scrolled(cx), 0.0, "{tab}: never before the start");
    }
}

/// The diff scrolls its lines sideways by the shapes Windows sends, after a key press and with no pointer
/// move (a touchpad swipe moves none): its scroller asks `should_handle_scroll`, so the key does not stop it,
/// as it stopped the Log's columns. A guard: the Log's catcher was the only one asking `is_hovered`.
#[gpui_kit::test]
fn the_diff_scrolls_sideways_by_the_windows_wheel_after_a_key(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo);
    let over = centre(cx, window, "diff-body");
    hover_at(cx, window, over);
    commit_ops_common::press(cx, window, "j");
    let x0 = pane.read_with(cx, |p, _| p.scrolled_x());
    windows_side_wheel(cx, window, over, 1.0, false);
    let x1 = pane.read_with(cx, |p, _| p.scrolled_x());
    assert!(x1 > x0, "the sideways wheel: {x0} -> {x1}");
    commit_ops_common::press(cx, window, "j");
    windows_side_wheel(cx, window, over, 1.0, true);
    let x2 = pane.read_with(cx, |p, _| p.scrolled_x());
    assert!(x2 > x1, "Shift + the wheel: {x1} -> {x2}");
}
