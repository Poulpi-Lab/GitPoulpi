//! The commit composer's review in the window: as the terminal UI's, it takes over the Log's column and the
//! right pane lists the selected proposal's files (`crate::ai::compose`). It leaves on Create or Cancel and
//! the centre goes back to what it replaced.

use gpui_kit::{Context, Entity, Focusable as _, Subscription, Window};

use super::{Center, Workspace};
use crate::ai::compose::{ComposeEvent, ComposeView};

/// The open review and what it replaced.
#[derive(Default)]
pub struct ComposeState {
    pub(super) view: Option<(Entity<ComposeView>, [Subscription; 2])>,
    under: Option<Center>,
}

impl Workspace {
    /// Puts the review in the centre in place of the Log.
    pub fn show_compose(
        &mut self,
        view: Entity<ComposeView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &ComposeEvent, window, cx| match ev {
                ComposeEvent::Close => this.close_compose(window, cx),
            },
        );
        // The right pane is the workspace's: it repaints with the review.
        let watch = cx.observe(&view, |_, _, cx| cx.notify());
        if self.center != Center::Compose {
            self.compose.under = Some(self.center);
        }
        let focus = view.read(cx).focus_handle(cx);
        self.compose.view = Some((view, [sub, watch]));
        self.center = Center::Compose;
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Leaves the review: the centre goes back to what it replaced.
    pub fn close_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.compose.view = None;
        if self.center == Center::Compose {
            self.center = self.compose.under.take().unwrap_or(Center::Log);
            if self.center == Center::Compose {
                self.center = Center::Log;
            }
            self.log.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// The review, while it is in the centre.
    pub fn compose_view(&self) -> Option<&Entity<ComposeView>> {
        self.compose
            .view
            .as_ref()
            .filter(|_| self.center == Center::Compose)
            .map(|(v, _)| v)
    }

    /// The review as the centre's element, while it is in the centre.
    pub(super) fn compose_element(&self) -> Option<gpui_kit::AnyElement> {
        use gpui_kit::IntoElement as _;
        self.compose_view().map(|v| v.clone().into_any_element())
    }

    /// The right pane while the review is open: the selected proposal's files.
    pub(super) fn compose_pane(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let view = self.compose_view()?.clone();
        Some(view.update(cx, |v, cx| v.files_pane(cx)))
    }
}
