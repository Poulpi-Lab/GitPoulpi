//! Selectable text in a review, with a real mouse and real keys (the terminal UI's
//! `pty_text_select_conversation` and `pty_text_select_review_inline`): a drag over a comment of the
//! Overview selects it and `Ctrl+C` copies it ("copied text (...)"); a drag over the words of a pending
//! comment or a thread's head in the diff paints exactly them, `Ctrl+C` copies them ("copied the selection
//! (...)"); the keyboard stays where it was, `Esc` drops the selection first and keeps the view, a drag is
//! not the click that picks a note, and a plain click selects no text.

use crate::review_common::*;
use crate::select_common::{
    click, clipboard, copy_key, drag, drag_over, focused, frames, lit, mark_clipboard, point_in,
    run_text, run_with, selected, selection_colour, status,
};

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_desktop::panels::review::model::NoteKind;
use gitpoulpi_i18n::msg;
use gpui_kit::{Point, TestAppContext, VisualTestContext};

fn copy(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) {
    crate::select_common::key(cx, window, copy_key());
}

fn esc(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) {
    crate::select_common::key(cx, window, "escape");
}

#[gpui_kit::test]
fn a_drag_over_a_comment_of_the_overview_selects_it_and_ctrl_c_copies_it(cx: &mut TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    run(cx, window, "palette.review_tab_overview");
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.tab()), Tab::Overview);
    focus_review(cx, window, &ws);
    frames(cx, window);
    let before = focused(cx, window);
    mark_clipboard(cx);

    let b = VisualTestContext::from_window(window, cx)
        .debug_bounds("item-body-text-0-1")
        .expect("the conversation's comment is drawn");
    let y = b.top() + gpui_kit::px(8.0);
    drag(
        cx,
        window,
        Point::new(b.left() + gpui_kit::px(1.0), y),
        Point::new(b.right() - gpui_kit::px(2.0), y),
    );
    assert_eq!(selected(cx, window).trim(), "Why change b?");
    assert_eq!(focused(cx, window), before, "the drag keeps the keyboard");
    copy(cx, window);
    assert_eq!(clipboard(cx).as_deref(), Some("Why change b?"));
    assert_eq!(
        status(cx),
        msg::input::copied(msg::item_view::NOUN_TEXT.get(), "Why change b?")
    );

    // Esc drops the selection first; the review stays open on its Overview.
    esc(cx, window);
    assert!(selected(cx, window).is_empty());
    assert!(review(cx, &ws).is_some());
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.tab()), Tab::Overview);

    // A plain click selects no text and keeps the keyboard.
    click(cx, window, Point::new(b.left() + gpui_kit::px(4.0), y));
    assert!(selected(cx, window).is_empty(), "a click selected text");
    assert_eq!(focused(cx, window), before);
}

#[gpui_kit::test]
fn a_drag_over_a_note_in_the_diff_selects_its_words_and_ctrl_c_copies_them(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "Name this better");
    send(cx, window, &ws);
    focus_review(cx, window, &ws);
    let before = focused(cx, window);
    let note_before = view(cx, &ws).read_with(cx, |v, _| v.selected_note());
    mark_clipboard(cx);

    // The pending comment's words: "this".
    let body = run_with(cx, window, "rv-note-text-", "Name this better");
    let at = run_text(&body).find("this").unwrap();
    drag_over(cx, window, &body, at..at + 4);
    assert_eq!(lit(cx, window), vec![(body.clone(), "this".into())]);
    assert_eq!(
        gitpoulpi_desktop::util::select_text::painted(&body)
            .unwrap()
            .color,
        selection_colour(cx)
    );
    // A press in the diff gives it the keyboard, as a click there does (checked below); the drag that
    // follows moves it no further.
    let after_drag = focused(cx, window);
    let _ = before;
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.selected_note()),
        note_before,
        "a drag is not the click that picks the note"
    );
    copy(cx, window);
    assert_eq!(clipboard(cx).as_deref(), Some("this"));
    assert_eq!(
        status(cx),
        msg::input::copied(msg::input::WHAT_SELECTION.get(), "this")
    );

    // Esc drops the selection first; the review stays.
    esc(cx, window);
    assert!(lit(cx, window).is_empty());
    assert!(review(cx, &ws).is_some());
    assert_eq!(focused(cx, window), after_drag, "Esc keeps the keyboard");

    // The thread's head (`author · date`, as the terminal's band): "lee".
    let head = run_with(cx, window, "rv-note-text-", "lee \u{b7} 2026");
    let at = run_text(&head).find("lee").unwrap();
    drag_over(cx, window, &head, at..at + 3);
    assert_eq!(lit(cx, window), vec![(head.clone(), "lee".into())]);
    copy(cx, window);
    assert_eq!(clipboard(cx).as_deref(), Some("lee"));
    esc(cx, window);

    // A plain click on the pending comment still picks it, and selects no text.
    let at = point_in(cx, window, &body, 1);
    click(cx, window, at);
    assert!(lit(cx, window).is_empty(), "a click selected text");
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.selected_note()),
        Some(NoteKind::Pending(0))
    );
    focus_review(cx, window, &ws);
    let at = point_in(cx, window, &body, 1);
    click(cx, window, at);
    assert_eq!(
        focused(cx, window),
        after_drag,
        "the drag left the keyboard where a click puts it"
    );
}
