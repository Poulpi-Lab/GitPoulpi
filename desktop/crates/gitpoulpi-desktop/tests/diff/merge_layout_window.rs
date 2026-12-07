//! The merge editor's frame as the terminal UI lays it out: a title row (the file and what is going on, the
//! file's place and its two arrows), a toolbar row under it (the conflict walker, Take all, Reset, Base, Full
//! file on the left; Save, Save & resolve and the close cross on the right), the panes, the Output with its
//! title (line ending, encoding, what was edited and what is left), and the key-hint row at the bottom.

use crate::gesture_common::*;
use crate::gesture_merge_window::{conflicting_merge, open_by_click, paint};

use gpui_kit::{px, AppContext as _, TestAppContext};

#[gpui_kit::test]
fn the_title_row_the_toolbar_row_the_panes_the_output_and_the_hint_row_stack_in_the_terminal_uis_order(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    paint(cx, window);
    let title = bounds(cx, window, "merge-title-row");
    let toolbar = bounds(cx, window, "merge-toolbar");
    let panes = bounds(cx, window, "merge-panes");
    let output = bounds(cx, window, "merge-output");
    let hints = bounds(cx, window, "merge-hints");
    assert!(
        title.bottom() <= toolbar.top() + px(1.0),
        "{title:?} {toolbar:?}"
    );
    assert!(
        toolbar.bottom() <= panes.top() + px(1.0),
        "{toolbar:?} {panes:?}"
    );
    assert!(
        panes.bottom() <= output.top() + px(8.0),
        "{panes:?} {output:?}"
    );
    assert!(
        output.bottom() <= hints.top() + px(1.0),
        "{output:?} {hints:?}"
    );

    // The toolbar, left to right: the walker, Take all, Reset, Base, Full file; then the right group with
    // the close cross last.
    let order = [
        "merge-prev-conflict",
        "merge-next-conflict",
        "merge-all-a",
        "merge-all-b",
        "merge-reset",
        "merge-base",
        "merge-full",
    ];
    let xs: Vec<_> = order
        .iter()
        .map(|s| bounds(cx, window, s).origin.x)
        .collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    let save = bounds(cx, window, "merge-save");
    let resolve = bounds(cx, window, "merge-save-resolve");
    let close = bounds(cx, window, "merge-close");
    assert!(save.right() <= resolve.left() && resolve.right() <= close.left());
    assert!(close.right() <= toolbar.right(), "inside the toolbar");
    assert!(
        bounds(cx, window, "merge-full").right() <= save.left(),
        "the groups do not overlap"
    );
    // Close is on the toolbar's row, not the title's; the file arrows are on the title's.
    assert!(close.top() >= toolbar.top() && close.bottom() <= toolbar.bottom());
    let arrow = bounds(cx, window, "merge-next-file");
    assert!(arrow.top() >= title.top() && arrow.bottom() <= title.bottom());
    // No AI button while the AI is off.
    assert!(!drawn(cx, window, "merge-ai"));

    // The Output's title says the line ending and the encoding, then what is left.
    let t = panel.read_with(cx, |p, _| p.output_title());
    assert!(t.contains("LF") && t.contains("UTF-8"), "{t}");
    assert!(
        t.contains(&gitpoulpi_i18n::msg::merge_view::tally_left(2)),
        "{t}"
    );
}

/// A side pane's title is bold while that pane is focused, plain otherwise (`merge_view/render.rs`); a
/// click on the other title moves the bold there.
///
/// Falsified: with the titles always plain, the clicked one is not bold.
#[gpui_kit::test]
fn the_focused_side_pane_title_is_bold(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, _ws, _panel) = open_by_click(cx, &repo);
    // Wide enough for the side panes to sit side by side under their titles.
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(1800.0), px(1000.0)));
    v.run_until_parked();
    paint(cx, window);
    for (on, off) in [(1, 2), (2, 1)] {
        let at = centre(cx, window, &format!("merge-side-title-{on}"));
        click_at(cx, window, at, crate::commit_ops_common::NONE);
        // The focus lands with the click; the titles follow on a later frame (more of them when loaded).
        crate::commit_ops_common::wait_until(cx, "the clicked title bold, the other plain", |cx| {
            paint(cx, window);
            is_bold(cx, window, &format!("merge-side-title-{on}"))
                && !is_bold(cx, window, &format!("merge-side-title-{off}"))
        });
    }
}

#[gpui_kit::test]
fn the_arrow_walks_the_conflicts_and_the_cross_closes_the_view(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, ws, panel) = open_by_click(cx, &repo);
    let before = panel.read_with(cx, |p, _| p.model().current());
    let p = centre(cx, window, "merge-next-conflict");
    click_at(cx, window, p, crate::commit_ops_common::NONE);
    paint(cx, window);
    let after = panel.read_with(cx, |p, _| p.model().current());
    assert_ne!(before, after, "the arrow walks");
    // The cross closes the view.
    let p = centre(cx, window, "merge-close");
    click_at(cx, window, p, crate::commit_ops_common::NONE);
    crate::commit_ops_common::wait_until(cx, "the view closed", |cx| {
        ws.read_with(cx, |ws, _| !ws.view_open())
    });
}

#[gpui_kit::test]
fn the_output_marks_each_unpicked_conflict_in_place_and_a_click_on_one_goes_there(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_app::palette::vocab::merge_view::MergePane;
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    paint(cx, window);
    let n = panel.read_with(cx, |p, _| p.model().conflict_count());
    assert!(n >= 2, "{n}");
    // The terminal UI's `‹ Conflict n · nothing picked yet · ... ›`, one per conflict, each on a row of
    // its own just before the Output line where the conflict sits.
    for c in 0..n {
        let sel = format!("edvirtual-{c}");
        let row = bounds(cx, window, &sel);
        let line = panel
            .read_with(cx, |p, _| p.model().placeholder_line(c))
            .expect("an unpicked conflict");
        let after = bounds(cx, window, &format!("edline-{line}"));
        assert!(row.bottom() <= after.top() + px(1.0), "{row:?} {after:?}");
        let text = gitpoulpi_desktop::panels::merge::placeholder_text(c);
        assert!(
            text.contains(&gitpoulpi_i18n::msg::merge::placeholder(c + 1)),
            "{text}"
        );
    }
    // A click on the second one: that conflict, the caret in the Output.
    let p = centre(cx, window, "edvirtual-1");
    click_at(cx, window, p, crate::commit_ops_common::NONE);
    paint(cx, window);
    assert_eq!(panel.read_with(cx, |p, _| p.model().current()), 1);
    assert_eq!(
        panel.read_with(cx, |p, _| p.focused_pane()),
        MergePane::Output
    );
    // Taking a side everywhere picks every conflict: no placeholder is left.
    let p = centre(cx, window, "merge-all-a");
    click_at(cx, window, p, crate::commit_ops_common::NONE);
    paint(cx, window);
    for c in 0..n {
        assert!(!drawn(cx, window, &format!("edvirtual-{c}")));
    }
}

#[gpui_kit::test]
fn the_merge_view_takes_the_whole_width_and_the_side_panes_come_back_when_it_closes(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, ws, _panel) = open_by_click(cx, &repo);
    paint(cx, window);
    // The terminal UI's merge editor: Refs and the right column both give way.
    assert!(!ws.read_with(cx, |ws, _| ws.right_pane_shown()));
    assert!(!ws.read_with(cx, |ws, _| ws.left_pane_shown()));
    let view = bounds(cx, window, "merge-title-row");
    let room = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    assert!(view.size.width >= room.width * 0.95, "{view:?} in {room:?}");
    // Closed: the right pane is back as the Log had it.
    let p = centre(cx, window, "merge-close");
    click_at(cx, window, p, crate::commit_ops_common::NONE);
    crate::commit_ops_common::wait_until(cx, "the view closed", |cx| {
        ws.read_with(cx, |ws, _| !ws.view_open())
    });
    paint(cx, window);
    assert!(ws.read_with(cx, |ws, _| ws.right_pane_shown()));
}
