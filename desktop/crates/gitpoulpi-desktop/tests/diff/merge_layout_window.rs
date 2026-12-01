//! The merge editor's frame as the terminal UI lays it out: a title row (the file and what is going on, the
//! file's place and its two arrows), a toolbar row under it (the conflict walker, Take all, Reset, Base, Full
//! file on the left; Save, Save & resolve and the close cross on the right), the panes, the Output with its
//! title (line ending, encoding, what was edited and what is left), and the key-hint row at the bottom.

use crate::gesture_common::*;
use crate::gesture_merge_window::{conflicting_merge, open_by_click, paint};

use gpui_kit::{px, TestAppContext};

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
