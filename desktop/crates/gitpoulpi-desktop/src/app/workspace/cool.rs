//! A tab out of the warm set gives its data back (`app::tabs::warm`), and reads it again before it is
//! shown. Its link rests meanwhile (`Backend::rest_link`): it drops its own copy of the Log and keeps
//! hearing the repository without it, so the tab mark still follows.

use gpui_kit::{App, Context};

use super::Workspace;

impl Workspace {
    /// Gives back what a tab out of sight can read again: the Log's commits. The selection, the panes
    /// and the view stay. Nothing on the tab on screen.
    pub fn cool(&mut self, cx: &mut Context<Self>) {
        if self.active {
            return;
        }
        self.log.update(cx, |log, _| log.cool());
        self.backend.rest_link();
    }

    /// The tab's link rests ([`Workspace::cool`]).
    pub fn link_rests(&self) -> bool {
        self.backend.link_rests()
    }

    /// The Log's commits were given back and are not read again yet.
    pub fn is_cold(&self, cx: &App) -> bool {
        self.log.read(cx).is_cold()
    }

    /// Reads the Log's commits again ([`Workspace::cool`]); the tab is shown once they are back.
    pub fn thaw(&mut self, cx: &mut Context<Self>) {
        self.backend.wake_link();
        self.log.update(cx, |log, cx| log.thaw(cx));
    }
}
