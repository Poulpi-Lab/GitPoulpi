//! Making the "Write with AI" panel of a surface (a review's comment box, a form's description) and
//! subscribing its owner to it.

use std::rc::Rc;

use gitpoulpi_link::md_ai::AiScope;
use gpui_kit::{App, AppContext as _, Context, Entity, FocusHandle, Subscription, Window};

use super::write::{SourceOf, WriteAi, WriteEvent};

/// Makes the panel and subscribes `owner` to it: `on_event` is the owner's answer to a [`WriteEvent`]. The
/// subscription goes with the owner.
#[allow(clippy::too_many_arguments)]
pub fn attach<T: 'static>(
    scope: AiScope,
    source_of: SourceOf,
    reads_repository: bool,
    text_of: Rc<dyn Fn(&App) -> String>,
    text_focus: FocusHandle,
    window: &mut Window,
    cx: &mut Context<T>,
    on_event: impl Fn(&mut T, &WriteEvent, &mut Window, &mut Context<T>) + 'static,
) -> (Entity<WriteAi>, Subscription) {
    let panel = cx.new(|cx| {
        WriteAi::new(
            scope,
            source_of,
            reads_repository,
            text_of,
            text_focus,
            window,
            cx,
        )
    });
    let sub = cx.subscribe_in(
        &panel,
        window,
        move |this, _, ev: &WriteEvent, window, cx| on_event(this, ev, window, cx),
    );
    (panel, sub)
}
