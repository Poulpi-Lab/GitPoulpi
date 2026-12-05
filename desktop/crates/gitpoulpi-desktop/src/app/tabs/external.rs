//! Tabs opened or closed from outside (`gitpoulpi repo open|close` rewrites the session file, with no
//! event to the window), picked up as the terminal UI picks them up (`sync_external_tabs`): the tab row,
//! the marked tab and the repository on screen cannot drift apart. The window keeps the repository it
//! shows; when that repository's tab was closed it moves to the session's active tab, else the first one,
//! else the Home.

use std::time::{Duration, SystemTime};

use gitpoulpi_session::same_repo_path;
use gpui_kit::{Context, Window};

use super::{Shell, Which};

/// How often the session file is looked at: a `stat`, nothing read unless it changed.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// The session file's fingerprint (modification time, length).
pub(super) type Stamp = Option<(SystemTime, u64)>;

impl Shell {
    /// Starts the timer that looks at the session file. Call once, from the window's start.
    pub fn watch_external_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session_stamp = self.store.stamp();
        self._external_tabs = Some(cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(LOOK_EVERY).await;
            let alive = this.update_in(cx, |this, window, cx| this.sync_external_tabs(window, cx));
            if alive.is_err() {
                break;
            }
        }));
    }

    /// Takes the session file's tab list again when something else rewrote it.
    pub fn sync_external_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stamp = self.store.stamp();
        if stamp == self.session_stamp {
            return;
        }
        self.session_stamp = stamp;
        let stored = self.store.tabs();
        let mine = self.tab_paths();
        let same = stored.len() == mine.len()
            && stored
                .iter()
                .zip(&mine)
                .all(|(s, m)| same_repo_path(&s.path, m));
        if same {
            return;
        }
        let shown = self.active_path();
        // Gone from the file: the tab goes, and its link ends with its workspace.
        let before = self.tabs.len();
        let mut closed_shown = false;
        let mut kept = Vec::with_capacity(before);
        for tab in std::mem::take(&mut self.tabs) {
            if stored.iter().any(|s| same_repo_path(&s.path, &tab.path)) {
                kept.push(tab);
            } else {
                closed_shown |= shown.as_ref().is_some_and(|p| same_repo_path(p, &tab.path));
                if let Some(ws) = &tab.ws {
                    ws.update(cx, |w, cx| w.set_active(false, cx));
                }
            }
        }
        self.tabs = kept;
        // New in the file: a tab whose workspace is built when first shown.
        for s in &stored {
            if self.index_of(&s.path).is_none() {
                self.push_tab(s.path.clone(), None);
            }
        }
        if let Some(p) = self.previous.as_ref() {
            if self.index_of(p).is_none() {
                self.previous = None;
            }
        }
        self.sync_order_to(&stored);
        self.close_menu_quietly(cx);
        self.refresh_home(cx);
        match (&shown, closed_shown) {
            // Still there: the same repository stays on screen, at its new place.
            (Some(p), false) => {
                if let Some(i) = self.index_of(p) {
                    self.active = Which::Repo(i);
                    self.bar.follow = Some(i);
                }
            }
            // Its tab was closed: the session's active tab, else the first, else the Home.
            (Some(_), true) => {
                let next = stored
                    .iter()
                    .position(|s| s.active)
                    .or((!stored.is_empty()).then_some(0))
                    .and_then(|i| self.index_of(&stored[i].path));
                self.active = Which::Home;
                match next {
                    Some(i) => self.activate(Which::Repo(i), window, cx),
                    None => self.enter(Which::Home, window, cx),
                }
            }
            // The Home or another view on screen: it stays.
            (None, _) => {}
        }
        self.publish_agent_presence();
        cx.notify();
    }
}
