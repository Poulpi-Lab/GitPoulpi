//! Headless tests of the item view's comment box and Back stack against the terminal's: the box is docked
//! open under the timeline from the start (Cancel never removes it), its footer names the markup and the
//! limit, and a link to another item of the linked sources opens it in the same view with Back returning.

use crate::gesture_common as g;
use crate::hosting_common;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::item::{Compose, ItemView, Phase};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Focusable as _, TestAppContext};
use hosting_common::refs::answer;
use hosting_common::*;

type Fixture = (
    AnyWindowHandle,
    Entity<Workspace>,
    gitpoulpi_testkit::FixtureRepo,
);

fn ready(cx: &mut TestAppContext, ws: &Entity<Workspace>, reference: &str) -> bool {
    ws.read_with(cx, |ws, cx| {
        ws.item().is_some_and(|v| {
            let v = v.read(cx);
            *v.phase() == Phase::Ready
                && v.identity().is_some()
                && v.page().is_some_and(|p| p.header.reference == reference)
        })
    })
}

fn item(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<ItemView> {
    ws.read_with(cx, |ws, _| ws.item().cloned())
        .expect("a conversation is open")
}

fn open_issue(cx: &mut TestAppContext, host: &Host) -> Fixture {
    let repo = repo();
    let (window, ws) = open(cx, &repo, host, true);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| ready(cx, &ws, "#10"));
    (window, ws, repo)
}

fn type_composer(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    text: &str,
) {
    let v = item(cx, ws);
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| v.set_composer_text(text, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn focus_item(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    let v = item(cx, ws);
    cx.update_window(window, |_, w, cx| {
        let h = v.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_comment_box_is_docked_open_from_the_start_and_cancel_keeps_it(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    let v = item(cx, &ws);
    // Open as a new comment with no button to open it, between the identity row and the key hints.
    assert_eq!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::New)
    );
    assert!(!g::drawn(cx, window, "item-new"));
    let y = |cx: &mut TestAppContext, sel: &str| f32::from(g::bounds(cx, window, sel).origin.y);
    let (identity, dock, footer) = (
        y(cx, "item-identity"),
        y(cx, "item-dock"),
        y(cx, "item-footer"),
    );
    assert!(identity < dock && dock < footer);
    // Its footer: the markup, the buttons Cancel then Send (right-aligned, Send last).
    assert!(g::drawn(cx, window, "item-flavor"));
    let x = |cx: &mut TestAppContext, sel: &str| f32::from(g::bounds(cx, window, sel).origin.x);
    assert!(x(cx, "item-cancel") < x(cx, "item-send"));
    // Unsent text is asked about before Cancel drops it; Keep leaves the box as it was.
    type_composer(cx, window, &ws, "half a thought");
    let at = g::centre(cx, window, "item-cancel");
    g::click_at(cx, window, at, Default::default());
    assert!(dialog_open(cx, window));
    answer(cx, window, 0);
    assert_eq!(
        v.read_with(cx, |v, cx| v.composer_text(cx)),
        "half a thought"
    );
    // Discard empties it, and the box stays docked as a new comment.
    let at = g::centre(cx, window, "item-cancel");
    g::click_at(cx, window, at, Default::default());
    answer(cx, window, 1);
    g::settle(cx, window);
    assert_eq!(v.read_with(cx, |v, cx| v.composer_text(cx)), "");
    assert_eq!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::New)
    );
    assert!(g::drawn(cx, window, "item-dock"));
    // With nothing typed Cancel asks nothing.
    let at = g::centre(cx, window, "item-cancel");
    g::click_at(cx, window, at, Default::default());
    assert!(!dialog_open(cx, window));
}

#[gpui_kit::test]
fn a_link_to_another_item_opens_in_the_view_and_back_returns(cx: &mut TestAppContext) {
    let mut host = Host::new();
    host.newest[1] = gitpoulpi_hosting::conversation::TimelineEntry::Comment(comment(
        "c4",
        "lee",
        "see #11 for the rest",
        None,
    ));
    let (window, ws, _repo) = open_issue(cx, &host);
    let v = item(cx, &ws);
    v.update(cx, |v, cx| v.select(1, cx));
    // Back is grayed while nothing was followed: a click changes nothing.
    let at = g::centre(cx, window, "item-back");
    g::click_at(cx, window, at, Default::default());
    assert!(v.read_with(cx, |v, _| v.target().key.number == 10));
    run(cx, window, "palette.item_links");
    let rows = chooser_labels(cx);
    assert!(rows.iter().any(|r| r.contains("#11")), "{rows:?}");
    choose(cx, window, "#11");
    wait_until(cx, "the followed item", |cx| ready(cx, &ws, "#11"));
    assert_eq!(host.saw("timeline 11 newest"), 1);
    assert_eq!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::New)
    );
    // Back returns to the first one, by its button.
    let at = g::centre(cx, window, "item-back");
    g::click_at(cx, window, at, Default::default());
    wait_until(cx, "the first item", |cx| ready(cx, &ws, "#10"));
    assert!(v.read_with(cx, |v, _| v.target().key.number == 10));
    // Nothing is left to go back to: Alt+Left says why.
    focus_item(cx, window, &ws);
    key(cx, window, "alt-left");
    assert!(
        notice(cx, &ws).contains("go back to"),
        "{}",
        notice(cx, &ws)
    );
}
