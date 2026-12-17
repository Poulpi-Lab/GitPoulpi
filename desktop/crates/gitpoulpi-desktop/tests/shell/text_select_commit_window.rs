//! The commit details' message is selectable, with a real mouse and real keys (the terminal UI's
//! `pty_text_select_commit`): a drag over a line of it selects the words, `Ctrl+C` copies them and the
//! status line echoes what went to the clipboard, the keyboard stays on the Log, `Esc` drops the selection
//! (the Log stays) and a plain click selects nothing.

use crate::commit_ops_common::*;
use crate::select_common::*;

use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, Focusable as _, Point, TestAppContext, VisualTestContext};

#[gpui_kit::test]
fn a_drag_over_the_commit_message_selects_it_and_ctrl_c_copies_it(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "alpha beta gamma\n\nthe body line")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 2);
    select(cx, &ws, oid(&repo, "HEAD"));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    frames(cx, window);
    let log_focused = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| {
            ws.read(cx)
                .log
                .read(cx)
                .focus_handle(cx)
                .contains_focused(w, cx)
        })
        .unwrap()
    };
    assert!(log_focused(cx), "the Log has the keyboard");
    let before = focused(cx, window);
    mark_clipboard(cx);

    // A drag across the summary line, from its first glyph to past its end.
    let b = VisualTestContext::from_window(window, cx)
        .debug_bounds("detail-summary")
        .expect("the summary is drawn");
    let y = b.center().y;
    drag(
        cx,
        window,
        Point::new(b.left() + gpui_kit::px(1.0), y),
        Point::new(b.right() - gpui_kit::px(2.0), y),
    );
    assert_eq!(selected(cx, window).trim(), "alpha beta gamma");
    assert!(log_focused(cx), "the drag keeps the keyboard on the Log");
    assert_eq!(focused(cx, window), before);
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some("alpha beta gamma"));
    assert_eq!(
        status(cx),
        msg::input::copied(msg::input::WHAT_SELECTION.get(), "alpha beta gamma")
    );

    // Esc drops it; the Log stays (and keeps the keyboard).
    key(cx, window, "escape");
    assert!(selected(cx, window).is_empty(), "Esc dropped the selection");
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit()));
    assert!(log_focused(cx));

    // A plain click selects nothing, and leaves the keyboard on the Log too.
    click(cx, window, b.center());
    assert!(selected(cx, window).is_empty(), "a click selected text");
    assert!(
        log_focused(cx),
        "a click on the message keeps the Log's keyboard"
    );

    // A double click selects no word: the terminal UI has word selection only in the file views.
    let mut v = VisualTestContext::from_window(window, cx);
    let word_at = Point::new(b.left() + gpui_kit::px(6.0), y);
    v.simulate_mouse_move(word_at, None, gpui_kit::Modifiers::default());
    for count in [1, 2] {
        v.simulate_event(gpui_kit::MouseDownEvent {
            position: word_at,
            modifiers: gpui_kit::Modifiers::default(),
            button: gpui_kit::MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        v.simulate_event(gpui_kit::MouseUpEvent {
            position: word_at,
            modifiers: gpui_kit::Modifiers::default(),
            button: gpui_kit::MouseButton::Left,
            click_count: count,
        });
    }
    frames(cx, window);
    assert!(
        selected(cx, window).is_empty(),
        "a double click selected a word: {:?}",
        selected(cx, window)
    );

    // The message's rich text paints its selection in the theme's text selection colour.
    let painted_in = cx.update(|cx| gpui_kit::component::ActiveTheme::theme(cx).selection);
    assert_eq!(painted_in, selection_colour(cx));
}
