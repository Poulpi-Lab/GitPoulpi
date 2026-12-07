//! The drop targets of a carried ref, lit while it is in the air (the terminal UI's lit drop target,
//! `overlay_menus.rs`): every ref pill and Refs row that can take the carried ref wears a soft accent frame,
//! and the one under the pointer the strong house hover treatment (`plain_button_style(true)`), so where
//! the ref may land is visible before the pointer gets there. A ref that cannot take it stays dark.
//!
//! The ref picked up is noted as the drag starts ([`note`]) and forgotten when the button goes up or a new
//! press starts ([`forget`], from the workspace's pointer watch), so another kind of drag never lights refs.

use std::cell::RefCell;

use gpui_kit::{div, ElementId, Hsla, InteractiveElement as _, Styled as _};

use super::DraggedRef;
use crate::ref_target::RefTarget;
use crate::zoom::zpx;

thread_local! {
    static CARRIED: RefCell<Option<RefTarget>> = const { RefCell::new(None) };
}

/// The ref a drag has just picked up.
pub(crate) fn note(source: &RefTarget) {
    CARRIED.with(|c| *c.borrow_mut() = Some(source.clone()));
}

/// No ref is carried any more (the button went up, or a new press starts).
pub(crate) fn forget() {
    CARRIED.with(|c| *c.borrow_mut() = None);
}

/// The ref in the air, if one is.
pub(crate) fn carried() -> Option<RefTarget> {
    CARRIED.with(|c| c.borrow().clone())
}

/// Whether one of `takers` (the refs a drop on an element can mean: the pill's, or every ref of a Log row's
/// pill) can take a drop of `source`: the gesture's own rule (`ref_drop::drop_is_valid`), never a ref on itself.
pub(crate) fn takes(source: &RefTarget, takers: &[RefTarget]) -> bool {
    let Some(sk) = source.kind() else {
        return false;
    };
    let name = source.name();
    takers.iter().any(|t| {
        t.kind().is_some_and(|tk| {
            gitpoulpi_link::ref_drop::drop_is_valid(&name, sk, &t.name(), tk)
        })
    })
}

/// The lit frame over a valid drop target, while a ref is carried and `takers` can take it (`None` else):
/// a soft accent frame, the strong accent fill while the carried ref is over it. Laid over the element (it
/// takes no room and no click), with `debug_selector` `drop-lit-<sel>`.
pub(crate) fn overlay(
    id: impl Into<ElementId>,
    sel: String,
    takers: &[RefTarget],
    accent: Hsla,
) -> Option<gpui_kit::Stateful<gpui_kit::Div>> {
    let source = carried()?;
    if !takes(&source, takers) {
        return None;
    }
    Some(
        div()
            .id(id)
            .debug_selector(move || format!("drop-lit-{sel}"))
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(zpx(4.0))
            .border_1()
            .border_color(accent)
            .bg(accent.opacity(0.14))
            .drag_over::<DraggedRef>(move |s, _, _, _| {
                s.border_2().border_color(accent).bg(accent.opacity(0.5))
            }),
    )
}
