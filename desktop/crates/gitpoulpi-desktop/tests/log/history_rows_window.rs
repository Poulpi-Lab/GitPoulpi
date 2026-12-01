//! The File list (the commit column's `File` mode), as the terminal UI's: two-line rows (badge, summary,
//! `+a -d` / avatar, author, age, rename, sha), every row the same height, the columns aligned, nothing past
//! its cell, at a wide and a narrow window.

use crate::gesture_common::bounds;
use crate::history_window::{history_repo, open_history, paint};

use gpui_kit::{px, size, Bounds, Pixels, TestAppContext, VisualTestContext};

fn inside(b: Bounds<Pixels>, r: Bounds<Pixels>) -> bool {
    let e = px(0.5);
    b.origin.x >= r.origin.x
        && b.right() <= r.right() + e
        && b.origin.y >= r.origin.y
        && b.bottom() <= r.bottom() + e
}

#[gpui_kit::test]
fn the_file_list_rows_are_two_aligned_lines_that_never_overflow(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, _ws, _panel) = open_history(cx, &repo);
    for (w, h) in [(1920.0, 1200.0), (1300.0, 800.0)] {
        let v = VisualTestContext::from_window(window, cx);
        v.simulate_resize(size(px(w), px(h)));
        paint(cx, window);
        let rows: Vec<_> = (0..4)
            .map(|ix| bounds(cx, window, &format!("history-row-{ix}")))
            .collect();
        let h0 = rows[0].size.height;
        for (ix, r) in rows.iter().enumerate() {
            assert_eq!(r.size.height, h0, "row {ix} height at {w}");
            assert_eq!(r.origin.x, rows[0].origin.x, "row {ix} left at {w}");
            assert_eq!(r.size.width, rows[0].size.width, "row {ix} width at {w}");
            if ix > 0 {
                assert_eq!(r.origin.y, rows[ix - 1].origin.y + h0, "rows stack at {w}");
            }
            let mut cell = |name: &str| bounds(cx, window, &format!("history-{name}-{ix}"));
            let badge = cell("badge");
            let summary = cell("summary");
            let avatar = cell("avatar");
            let author = cell("author");
            let date = cell("date");
            let sha = cell("sha");
            // Both lines' text starts in the same column, line 1 above line 2.
            assert_eq!(badge.origin.x, avatar.origin.x, "gutter {ix} at {w}");
            assert_eq!(summary.origin.x, author.origin.x, "text column {ix} at {w}");
            assert!(
                summary.bottom() <= author.origin.y + px(1.0),
                "two lines {ix} at {w}: {summary:?} {author:?} {r:?}"
            );
            for (n, b) in [
                ("badge", badge),
                ("summary", summary),
                ("avatar", avatar),
                ("author", author),
                ("date", date),
                ("sha", sha),
            ] {
                assert!(
                    inside(b, *r),
                    "{n} of row {ix} leaves its row at {w}: {b:?} in {r:?}"
                );
            }
            // Line 2 reads author, age, sha from the left and never overlaps.
            assert!(
                author.right() <= date.origin.x + px(0.5),
                "author/date {ix} at {w}"
            );
            assert!(
                date.right() <= sha.origin.x + px(0.5),
                "date/sha {ix} at {w}"
            );
        }
        // The stats are one aligned column on the right (wide list only).
        if w > 1500.0 {
            let right: Vec<_> = (0..4)
                .map(|ix| bounds(cx, window, &format!("history-stats-{ix}")).right())
                .collect();
            assert!(
                right.iter().all(|r| *r == right[0]),
                "stats aligned: {right:?}"
            );
            for ix in 0..4 {
                let s = bounds(cx, window, &format!("history-summary-{ix}"));
                assert!(
                    s.right()
                        <= bounds(cx, window, &format!("history-stats-{ix}")).origin.x + px(0.5)
                );
            }
        }
    }
}
