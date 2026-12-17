//! The Ctrl+N badges of the main window: which sub-panes are shown (in the terminal UI's order: the Refs
//! filter, each Refs section, the commit column, the Log or the view that replaced it, then the right
//! pane's lists, the commit form's Summary or the commit details' controls) and what a typed badge does.

use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gpui_kit::{Context, Focusable as _, Window};

use super::Workspace;
use crate::commands::nav_badges::NavTarget;

impl Workspace {
    /// The sub-panes `Ctrl+N` can focus now, in badge order. A collapsed side pane contributes nothing.
    pub(crate) fn nav_targets(&self, window: &Window, cx: &gpui_kit::App) -> Vec<NavTarget> {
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
        // The commit column, left of the view that replaced the Log: its own badge.
        if self.column_state(window, cx) == ColumnState::Graph {
            out.push(NavTarget::CommitColumn);
        }
        out.push(NavTarget::Log);
        if self.show_right {
            out.extend(self.right.read(cx).nav_targets());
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
            NavTarget::CommitColumn => {
                self.column.read(cx).focus_handle(cx).focus(window, cx);
            }
            NavTarget::StatusSection(_)
            | NavTarget::ComposerSummary
            | NavTarget::CommitFiles
            | NavTarget::CommitPathTree
            | NavTarget::CommitSort
            | NavTarget::CommitViewAll
            | NavTarget::CommitFilter => {
                self.right
                    .update(cx, |r, cx| r.focus_nav(target, window, cx));
            }
        }
    }
}
