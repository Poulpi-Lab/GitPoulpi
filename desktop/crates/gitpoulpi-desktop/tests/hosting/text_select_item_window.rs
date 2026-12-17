//! Selectable text in the item view (an issue's conversation), with a real mouse and real keys (the
//! terminal UI's `pty_text_select_conversation`): a drag over a comment selects its words and `Ctrl+C`
//! copies them ("copied text (...)"); the keyboard stays where it was and the drag is not the click that
//! picks the entry; `Esc` drops the selection first and the view stays; a plain click selects no text but
//! picks the entry; a double click selects no word (the terminal UI has none in a conversation).

use crate::hosting_common::{focus_sections, open, repo, select_item, wait_until, Host};
use crate::select_common::{
    clipboard, copy_key, drag, focused, frames, key, mark_clipboard, selected, status,
};

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::item::{ItemView, Phase};
use gitpoulpi_i18n::msg;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Focusable as _, Modifiers, MouseButton, Point,
    TestAppContext, VisualTestContext,
};

fn item(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<ItemView> {
    ws.read_with(cx, |ws, _| ws.item().cloned())
        .expect("a conversation is open")
}

/// The drawn body of the comment whose text is `needle`: its debug selector.
fn body_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    needle: &str,
) -> (usize, String) {
    let v = item(cx, ws);
    let n = v.read_with(cx, |v, _| v.shown().len());
    for ix in 0..n {
        let id = format!("item-body-text-{ix}-0");
        let shown = v.read_with(cx, |v, _| format!("{:?}", v.shown()[ix]));
        if shown.contains(needle)
            && VisualTestContext::from_window(window, cx)
                .debug_bounds(Box::leak(id.clone().into_boxed_str()))
                .is_some()
        {
            return (ix, id);
        }
    }
    panic!("no drawn comment says {needle:?}");
}

#[gpui_kit::test]
fn a_drag_over_a_comment_of_the_conversation_selects_it_and_ctrl_c_copies_it(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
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
    let v = item(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        let h = v.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    frames(cx, window);
    const TEXT: &str = "A comment of somebody else";
    let (ix, id) = body_of(cx, window, &ws, TEXT);
    // Another entry is the selected one: the drag must not pick this one.
    let other = if ix == 0 { 1 } else { 0 };
    v.update(cx, |v, cx| v.select(other, cx));
    frames(cx, window);
    let before = focused(cx, window);
    mark_clipboard(cx);

    let b = VisualTestContext::from_window(window, cx)
        .debug_bounds(Box::leak(id.into_boxed_str()))
        .unwrap();
    let y = b.top() + gpui_kit::px(8.0);
    drag(
        cx,
        window,
        Point::new(b.left() + gpui_kit::px(1.0), y),
        Point::new(b.right() - gpui_kit::px(2.0), y),
    );
    assert_eq!(selected(cx, window).trim(), TEXT);
    assert_eq!(focused(cx, window), before, "the drag keeps the keyboard");
    assert_eq!(
        v.read_with(cx, |v, _| v.selected_index()),
        Some(other),
        "a drag is not the click that picks the entry"
    );
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some(TEXT));
    assert_eq!(
        status(cx),
        msg::input::copied(msg::item_view::NOUN_TEXT.get(), TEXT)
    );

    // Esc drops the selection first; the conversation stays.
    key(cx, window, "escape");
    assert!(selected(cx, window).is_empty(), "Esc dropped the selection");
    assert!(ws.read_with(cx, |ws, _| ws.item_is_open()));

    // A plain click selects no text, and picks the entry.
    let at = Point::new(b.left() + gpui_kit::px(20.0), y);
    crate::select_common::click(cx, window, at);
    assert!(selected(cx, window).is_empty(), "a click selected text");
    assert_eq!(v.read_with(cx, |v, _| v.selected_index()), Some(ix));

    // A double click selects no word: the terminal UI has word selection only in the file views.
    let mut vcx = VisualTestContext::from_window(window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::default());
    for count in [1, 2] {
        vcx.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        vcx.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: count,
        });
    }
    frames(cx, window);
    assert!(
        selected(cx, window).is_empty(),
        "a double click selected a word: {:?}",
        selected(cx, window)
    );
}
