//! A GitHub alert block in a comment (`> [!WARNING]`) reads as the terminal UI shows it: its label
//! ("Warning") opens the quote, the literal marker is not drawn. Checked on the drawn text: a real drag over
//! the comment selects what is on screen.

use crate::hosting_common::{comment, focus_sections, open, repo, select_item, wait_until, Host};
use crate::select_common::{drag, frames, selected};

use gitpoulpi_desktop::panels::item::Phase;
use gitpoulpi_hosting::conversation::TimelineEntry;
use gpui_kit::{AppContext as _, Focusable as _, Point, TestAppContext, VisualTestContext};

#[gpui_kit::test]
fn an_alert_block_in_a_comment_is_labelled_not_shown_as_its_marker(cx: &mut TestAppContext) {
    let mut host = Host::new();
    host.newest = vec![TimelineEntry::Comment(comment(
        "c7",
        "lee",
        "> [!WARNING]\n> Mind the gap.",
        None,
    ))];
    let repo = repo();
    let (window, ws) = open(cx, &repo, &host, true);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    crate::hosting_common::key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.item()
                .is_some_and(|v| *v.read(cx).phase() == Phase::Ready)
        })
    });
    let v = ws.read_with(cx, |ws, _| ws.item().cloned()).unwrap();
    cx.update_window(window, |_, w, cx| {
        let h = v.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    frames(cx, window);
    let b = VisualTestContext::from_window(window, cx)
        .debug_bounds("item-body-text-0-0")
        .expect("the comment is drawn");
    // From the label's first letter (past the quote's bar) to the bottom-right corner: every drawn line.
    drag(
        cx,
        window,
        Point::new(b.left() + gpui_kit::px(20.0), b.top() + gpui_kit::px(8.0)),
        Point::new(
            b.right() - gpui_kit::px(2.0),
            b.bottom() - gpui_kit::px(2.0),
        ),
    );
    let text = selected(cx, window);
    assert!(text.contains("Mind the gap."), "{text:?}");
    assert!(
        text.contains(gitpoulpi_i18n::msg::md_render::ALERT_WARNING.get()),
        "the label opens the quote: {text:?}"
    );
    assert!(!text.contains("[!"), "the marker is not drawn: {text:?}");
}
