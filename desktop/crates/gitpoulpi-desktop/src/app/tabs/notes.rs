//! The Release notes tab of the window, the terminal UI's: transient (it exists from the click on the
//! version, `Help: Release notes` or the update panel's button until its cross, a middle click, `q`, Esc or
//! `Release Notes: Close Tab`), listed after the Radar and the Workspaces tabs.

use gpui_kit::{AppContext as _, Context, Entity, Window};

use super::model::Which;
use super::Shell;
use crate::updates::notes::NotesView;

impl Shell {
    /// The Release notes view, while its tab is open.
    pub fn notes(&self) -> Option<&Entity<NotesView>> {
        self.notes.as_ref()
    }

    /// Opens the tab (or shows it again) and makes it the one on screen.
    pub fn open_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notes.is_none() {
            let view = cx.new(NotesView::new);
            cx.subscribe_in(
                &view,
                window,
                |this, _, _: &crate::updates::notes::Close, window, cx| {
                    this.close_notes(window, cx)
                },
            )
            .detach();
            self.notes = Some(view);
        }
        self.activate(Which::Notes, window, cx);
    }

    /// The tab's cross, a middle click, `q`, Esc: the view goes.
    pub fn close_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notes.take().is_none() {
            return;
        }
        crate::updates::notes::mark_closed();
        if self.active == Which::Notes {
            self.activate(Which::Home, window, cx);
        }
        cx.notify();
    }
}
