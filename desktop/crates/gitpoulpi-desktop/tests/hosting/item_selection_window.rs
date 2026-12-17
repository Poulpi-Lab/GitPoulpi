//! Headless tests of the conversation's selection and buttons against the terminal UI's
//! (`conversation_ui`): the opening is the item selected when it opens, only the selected item is lit, its
//! buttons sit right-aligned on its head row (Reply, Quote in a discussion, Edit and Delete only when they
//! can, Links when it has some), a Mermaid block has its Open diagram button, and the comment box is the
//! terminal's: the titled rule, the modes over the text, the markup and the send key under it.

use crate::gesture_common as g;
use crate::hosting_common;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::item::{ItemView, Phase};
use gitpoulpi_hosting::conversation::TimelineEntry;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext,
};
use hosting_common::*;

fn open_issue(cx: &mut TestAppContext, host: &Host) -> (AnyWindowHandle, Entity<Workspace>) {
    let repo = Box::leak(Box::new(repo()));
    let (window, ws) = open(cx, repo, host, true);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.item().is_some_and(|v| {
                let v = v.read(cx);
                *v.phase() == Phase::Ready && v.identity().is_some()
            })
        })
    });
    let v = item(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        let h = v.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    g::settle(cx, window);
    (window, ws)
}

fn item(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<ItemView> {
    ws.read_with(cx, |ws, _| ws.item().cloned())
        .expect("a conversation is open")
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = g::centre(cx, window, sel);
    g::click_at(cx, window, at, Modifiers::default());
    g::settle(cx, window);
}

/// The conversation opens on its opening, as the terminal's (`sel: 0`): the description is lit with its
/// Reply on its head row and no entry carries buttons; Down goes to the first entry, Up back to the
/// opening. Falsified: with the load putting the cursor on the newest entry again, the opening's Reply is
/// not drawn.
#[gpui_kit::test]
fn the_opening_is_selected_first_and_the_keys_walk_from_it(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws) = open_issue(cx, &host);
    let v = item(cx, &ws);
    assert!(v.read_with(cx, |v, _| v.opening_selected()));
    assert_eq!(v.read_with(cx, |v, _| v.selected_index()), None);
    assert!(g::drawn(cx, window, "item-opening-reply"));
    assert!(!g::drawn(cx, window, "item-reply"), "no entry has buttons");
    key(cx, window, "down");
    g::settle(cx, window);
    assert_eq!(v.read_with(cx, |v, _| v.selected_index()), Some(0));
    assert!(!g::drawn(cx, window, "item-opening-reply"));
    assert!(g::drawn(cx, window, "item-reply"));
    key(cx, window, "up");
    g::settle(cx, window);
    assert!(v.read_with(cx, |v, _| v.opening_selected()));
    // Up on the opening stays there.
    key(cx, window, "up");
    assert!(v.read_with(cx, |v, _| v.opening_selected()));
}

/// The opening's Reply, clicked, starts a new comment quoting the description (the terminal's Reply on the
/// opening). Falsified: with the button wired to `start_reply` on no entry, the box stays empty.
#[gpui_kit::test]
fn the_openings_reply_quotes_the_description(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws) = open_issue(cx, &host);
    click(cx, window, "item-opening-reply");
    let v = item(cx, &ws);
    let text = v.read_with(cx, |v, cx| v.composer_text(cx));
    assert!(
        text.starts_with("> The description of the item"),
        "{text:?}"
    );
}

/// A selected comment's buttons are on its head row, at its right, above its text: Reply and, for an answer
/// in a discussion, Quote; not Edit or Delete for somebody else's comment. Clicking a comment selects it.
/// Falsified: with the buttons back under the text, Reply's top is below the text's.
#[gpui_kit::test]
fn a_selected_comments_buttons_are_on_its_head_row(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws) = open_issue(cx, &host);
    let v = item(cx, &ws);
    // The first entry (c3, kai's, in discussion d1): clicked, it is selected.
    let text = g::bounds(cx, window, "item-body-text-0-0");
    g::click_at(
        cx,
        window,
        gpui_kit::Point::new(text.right() - gpui_kit::px(4.0), text.center().y),
        Modifiers::default(),
    );
    g::settle(cx, window);
    assert_eq!(v.read_with(cx, |v, _| v.selected_index()), Some(0));
    let reply = g::bounds(cx, window, "item-reply");
    let text = g::bounds(cx, window, "item-body-text-0-0");
    assert!(reply.bottom() <= text.top(), "Reply sits above the text");
    assert!(
        reply.right() > text.center().x,
        "Reply is at the right of the row"
    );
    assert!(
        g::drawn(cx, window, "item-quote"),
        "an answer in a discussion has Quote"
    );
    // lee's flat comment: Reply, no Quote; not the viewer's, so no Edit or Delete.
    key(cx, window, "down");
    g::settle(cx, window);
    assert_eq!(v.read_with(cx, |v, _| v.selected_index()), Some(1));
    assert!(g::drawn(cx, window, "item-reply"));
    assert!(!g::drawn(cx, window, "item-quote"));
    assert!(!g::drawn(cx, window, "item-edit"));
    assert!(!g::drawn(cx, window, "item-delete"));
}

/// A comment with links has Links on its head row; a Mermaid block has Open diagram under it, selected or
/// not. Falsified: without `markdown_with_diagrams` the button is not drawn.
#[gpui_kit::test]
fn links_and_diagrams_have_their_buttons(cx: &mut TestAppContext) {
    let mut host = Host::new();
    host.newest.push(TimelineEntry::Comment(comment(
        "c5",
        "lee",
        "See https://example.com/doc\n\n```mermaid\ngraph TD; A-->B\n```",
        None,
    )));
    let (window, ws) = open_issue(cx, &host);
    let v = item(cx, &ws);
    assert!(g::drawn(cx, window, "item-diagram-200-0"));
    v.update(cx, |v, cx| v.select(2, cx));
    g::settle(cx, window);
    assert!(g::drawn(cx, window, "item-links"));
}

/// "Open diagram" is right under its Mermaid block, as the terminal's `md_render` puts it: the paragraph
/// after the block comes under the button, not over it.
#[gpui_kit::test]
fn the_diagram_button_is_right_under_its_block(cx: &mut TestAppContext) {
    let mut host = Host::new();
    host.newest.push(TimelineEntry::Comment(comment(
        "c5",
        "lee",
        "Before.\n\n```mermaid\ngraph TD; A-->B\n```\n\nParagraph after the block.\n\nAnd one more.",
        None,
    )));
    let (window, _ws) = open_issue(cx, &host);
    g::settle(cx, window);
    let body = g::bounds(cx, window, "item-body-text-2-0");
    let button = g::bounds(cx, window, "item-diagram-200-0");
    assert!(
        body.bottom() - button.bottom() > gpui_kit::px(30.0),
        "the two paragraphs after the block are under the button: {button:?} in {body:?}"
    );
}

/// The comment box is the terminal's: the titled rule first, the modes over the text (Write lit), the
/// markup's name, the send key, Cancel and Send under it. Falsified: with the modes back in the footer,
/// `item-dock-modes` is below the text.
#[gpui_kit::test]
fn the_comment_box_has_the_modes_over_the_text(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, _ws) = open_issue(cx, &host);
    let title = g::bounds(cx, window, "item-dock-title");
    let modes = g::bounds(cx, window, "item-dock-modes");
    let footer = g::bounds(cx, window, "item-dock-footer");
    assert!(title.bottom() <= modes.top(), "the title is over the modes");
    assert!(
        modes.bottom() < footer.top(),
        "the modes are over the footer"
    );
    let send = g::bounds(cx, window, "item-send");
    let flavor = g::bounds(cx, window, "item-flavor");
    let hint = g::bounds(cx, window, "item-send-key");
    assert!(flavor.left() < hint.left() && hint.right() <= send.left());
    assert!(footer.contains(&send.center()) && footer.contains(&flavor.center()));
}
