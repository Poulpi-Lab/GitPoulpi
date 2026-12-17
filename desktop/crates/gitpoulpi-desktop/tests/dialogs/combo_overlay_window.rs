//! A form's combobox list is an overlay under its field: as tall as eight rows at most however many it has,
//! the fields below it stay where they are, the wheel scrolls it and the arrows keep the highlighted row in
//! view. Real keys and wheel on the headless window.

use crate::gesture_common::{bounds, drawn, settle};
use crate::refs_ops_common;

use gpui_kit::{
    point, px, AppContext as _, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
};
use refs_ops_common::*;

#[gpui_kit::test]
fn a_long_combo_list_is_a_short_scrolling_overlay_that_keeps_the_highlight_in_view(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    for n in 0..40 {
        repo.git(&["branch", &format!("feature-{n:02}")]);
    }
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.create_worktree_from_current_branch");
    let f = form(cx);
    cx.update_window(window, |_, w, cx| {
        f.update(cx, |f, cx| f.focus_field(2, w, cx))
    })
    .unwrap();
    press(cx, window, "down");
    settle(cx, window);
    let rows = f.read_with(cx, |f, cx| f.combo_rows(2, cx));
    assert!(rows.len() > 30, "many rows: {}", rows.len());

    let field = bounds(cx, window, "form-field-2");
    let list = bounds(cx, window, "form-combo-list-2");
    assert!(
        list.top() >= field.bottom() - px(1.0),
        "under the field: {list:?} / {field:?}"
    );
    assert!(
        list.size.height <= px(8.0 * 22.0 + 4.0),
        "at most eight rows tall, not {:?}",
        list.size.height
    );
    // The next field did not move down by the rows.
    let below = bounds(cx, window, "form-field-3");
    assert!(
        below.top() - field.bottom() < px(80.0),
        "the form is not pushed down: {below:?} under {field:?}"
    );

    // The wheel scrolls the list: the first row leaves its top.
    let first = bounds(cx, window, "form-combo-2-0");
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_event(ScrollEvent {
            position: list.center(),
            delta: ScrollDelta::Pixels(point(px(0.0), px(-120.0))),
            ..Default::default()
        });
        v.run_until_parked();
    }
    settle(cx, window);
    let moved = bounds(cx, window, "form-combo-2-0");
    assert!(
        moved.top() < first.top() - px(20.0),
        "the wheel scrolled the list: {first:?} -> {moved:?}"
    );

    // Down keeps the highlighted row inside the list.
    for _ in 0..25 {
        press(cx, window, "down");
    }
    settle(cx, window);
    let list = bounds(cx, window, "form-combo-list-2");
    let at = f.read_with(cx, |f, cx| f.combo_highlight(2, cx)).unwrap();
    let ix = f
        .read_with(cx, |f, cx| f.combo_rows(2, cx))
        .iter()
        .position(|r| *r == at)
        .unwrap();
    let sel = format!("form-combo-2-{ix}");
    assert!(drawn(cx, window, &sel), "the highlighted row is drawn");
    let row = bounds(cx, window, &sel);
    assert!(
        row.top() >= list.top() - px(1.0) && row.bottom() <= list.bottom() + px(1.0),
        "the highlighted row {row:?} is inside the list {list:?}"
    );
}
