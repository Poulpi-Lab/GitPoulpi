//! The Ctrl+N badges of the main window: which sub-panes are shown (in the terminal UI's order: the Refs
//! filter, each Refs section, the Log, the right pane) and what a typed badge does.

use gpui_kit::{Context, Focusable as _, Window};

use super::Workspace;
use crate::commands::nav_badges::NavTarget;

impl Workspace {
    /// The sub-panes `Ctrl+N` can focus now, in badge order. A collapsed side pane contributes nothing.
    pub(crate) fn nav_targets(&self, cx: &gpui_kit::App) -> Vec<NavTarget> {
        let mut out = Vec::new();
        if self.show_left {
            out.push(NavTarget::RefsFilter);
            out.extend(
                self.refs
                    .read(cx)
                    .shown_sections()
                    .into_iter()
                    .map(NavTarget::Refs),
            );
        }
        out.push(NavTarget::Log);
        if self.show_right {
            out.push(NavTarget::Status);
        }
        out
    }

    /// The keyboard goes to the pane a badge names: the same focus a click on it gives.
    pub(crate) fn focus_nav_target(
        &mut self,
        target: NavTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            NavTarget::RefsFilter => self.refs.update(cx, |r, cx| r.focus_filter(window, cx)),
            NavTarget::Refs(kind) => {
                self.refs.update(cx, |r, cx| {
                    r.focus_section(kind, cx);
                });
                self.refs.read(cx).focus_handle(cx).focus(window, cx);
            }
            NavTarget::Log => self.focus_log(window, cx),
            NavTarget::Status => self.right.read(cx).focus_handle(cx).focus(window, cx),
        }
    }
}
