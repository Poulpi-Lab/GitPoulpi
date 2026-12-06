//! The buttons of a question box drawn as the terminal UI's `dialog_kit::button`: a filled grey cell,
//! lighter for the focused one, the lit answer on the accent, and no frame around any of them. Real
//! gestures: the new issue form opened from the palette, a title typed in, Esc, then Tab moving the focus.

use crate::gesture_common;
use crate::hosting_common;

use gpui_kit::{AnyWindowHandle, Hsla, TestAppContext};
use hosting_common::*;

/// The colours filled inside the drawn button `sel` (its own cell, not the dialog under it).
fn fills_in(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> Vec<Hsla> {
    // Past the dialog's fade-in, so its own fills are painted.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    let b = gesture_common::bounds(cx, window, sel);
    gesture_common::fills(cx, window)
        .into_iter()
        .filter(|p| {
            gesture_common::within(&p.bounds, &b) && p.bounds.size.width >= b.size.width * 0.9
        })
        .map(|p| p.color)
        .collect()
}

fn framed(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> bool {
    let b = gesture_common::bounds(cx, window, sel);
    gesture_common::border_lines(cx, window)
        .into_iter()
        .any(|p| gesture_common::within(&p.bounds, &b))
}

/// "Discard changes?": Keep editing is focused with the terminal UI's lighter grey fill, Discard is lit on
/// the accent, neither has a frame; Tab moves the lighter fill to Discard and Keep editing goes back to the
/// resting grey.
///
/// Falsified: with the bordered style back (accent frame on the focused button, no grey fill), the fills
/// and the frame checks fail.
#[gpui_kit::test]
fn the_focused_dialog_button_is_the_lighter_grey_cell_not_a_frame(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_issue");
    type_into(cx, window, 0, "Moons overlay flickers");
    key(cx, window, "escape");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
            .is_some(),
        "Discard changes? is open"
    );
    let skin = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().clone());
    let keep = fills_in(cx, window, "choice-0");
    assert!(
        keep.contains(&skin.button_hover),
        "Keep editing has the focused grey: {keep:?}"
    );
    assert!(!framed(cx, window, "choice-0"), "no frame on Keep editing");
    assert!(!framed(cx, window, "choice-1"), "no frame on Discard");
    let discard = fills_in(cx, window, "choice-1");
    assert!(
        discard.contains(&skin.accent),
        "Discard is lit on the accent: {discard:?}"
    );

    key(cx, window, "tab");
    let keep = fills_in(cx, window, "choice-0");
    assert!(
        keep.contains(&skin.button) && !keep.contains(&skin.button_hover),
        "Keep editing is back to the resting grey: {keep:?}"
    );
    let discard = fills_in(cx, window, "choice-1");
    assert!(
        !discard.contains(&skin.accent) && !discard.is_empty(),
        "the focused lit button is the lighter accent: {discard:?}"
    );
}

/// "Drop stash@{0}?": Drop sits on the confirmation's danger fill (the terminal UI's `InputMode::Confirm`
/// destructive button), Cancel on the grey one; Tab lifts Cancel to the lighter grey.
///
/// Falsified: with Drop drawn as a grey button in the danger text colour, the danger fill check fails.
#[gpui_kit::test]
fn a_destructive_answer_is_on_the_danger_fill(cx: &mut TestAppContext) {
    use crate::refs_ops_common as refs;
    let repo = refs::repo();
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    repo.git(&["stash"]);
    let (window, _ws) = refs::open(cx, &repo);
    refs::run(cx, window, "palette.stash_drop");
    assert!(refs::dialog_open(cx, window));
    let skin = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().clone());
    let drop = fills_in(cx, window, "choice-0");
    let cancel = fills_in(cx, window, "choice-1");
    // At rest the danger fill itself; focused, that fill lifted toward its label (same hue).
    let danger = skin.confirm_danger;
    assert!(
        drop.iter()
            .any(|c| *c == danger || ((c.h - danger.h).abs() < 0.02 && c.s > 0.2)),
        "Drop is on the danger fill: {drop:?}"
    );
    assert!(cancel.contains(&skin.button), "Cancel is grey: {cancel:?}");
    assert!(!framed(cx, window, "choice-0"), "no frame on Drop");
    refs::press(cx, window, "tab");
    let cancel = fills_in(cx, window, "choice-1");
    assert!(
        cancel.contains(&skin.button_hover),
        "the focused Cancel is the lighter grey: {cancel:?}"
    );
}
