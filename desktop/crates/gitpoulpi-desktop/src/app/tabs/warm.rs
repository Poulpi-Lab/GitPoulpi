//! Which repository tabs keep their data while out of sight.
//!
//! Each shown tab held its whole Log (every commit read, the graph layout, what is derived from them) for
//! as long as the tab was open, out of sight or not. The
//! tabs shown last ([`WARM_TABS`], the one on screen included) keep everything, so going back and forth
//! between them costs nothing; an older one gives that data back (`Workspace::cool`) and keeps the rest
//! of its state (selection, scroll, panes, view). Going back to it reads the Log again before it is shown
//! (`Shell::activate`, a few tens of milliseconds for a few thousand commits), so it comes back as it
//! was, without a loading flash.
//!
//! A tab out of the warm set keeps its link (the live updates, the tab bar's marks), resting
//! (`DaemonLink::park`): the link gives back its own copy of the last Log and its cached file lists, and
//! its refreshes leave the Log out until the tab is warm again. Every link runs on the one runtime of the
//! process (`gitpoulpi_link`'s `shared_rt`), so an open tab costs no threads of its own.
//!
//! [`Warm`] is the pure bookkeeping: the order the tabs were shown in, by repository path.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gitpoulpi_session::same_repo_path;
use gpui_kit::Context;

use super::Shell;

/// How many repository tabs keep their data, the one on screen included.
pub const WARM_TABS: usize = 3;

/// The longest a tab that gave its data back waits for its Log before it is shown anyway (it then says
/// it is loading). A Log of a few thousand commits is read again in well under this.
pub const THAW_WAIT: Duration = Duration::from_millis(400);

/// How often the wait looks whether the Log is back.
pub const THAW_POLL: Duration = Duration::from_millis(8);

impl Shell {
    /// The tab at `i` is shown: the tabs that fall out of the warm set give their data back.
    pub(super) fn cool_beyond_warm(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(path) = self.tabs.get(i).map(|t| t.path.clone()) else {
            return;
        };
        let mut cooled = false;
        for gone in self.warm.shown(&path) {
            if let Some(ws) = self.index_of(&gone).and_then(|j| self.workspace_at(j)) {
                ws.update(cx, |w, cx| w.cool(cx));
                cooled = true;
            }
        }
        if cooled {
            crate::memory::trim_soon(cx);
        }
    }

    /// The repository tabs that keep their data out of sight, least recently shown first.
    pub fn warm_tabs(&self) -> &[PathBuf] {
        self.warm.tabs()
    }

    /// A tab reads its Log again before it is shown.
    pub fn is_thawing(&self) -> bool {
        self.thawing.is_some()
    }
}

/// The repository tabs shown last, least recent first.
#[derive(Debug, Clone)]
pub struct Warm {
    order: Vec<PathBuf>,
    keep: usize,
}

impl Default for Warm {
    fn default() -> Self {
        Self::new(WARM_TABS)
    }
}

impl Warm {
    /// Keeps `keep` tabs warm (at least the one on screen).
    pub fn new(keep: usize) -> Self {
        Self {
            order: Vec::new(),
            keep: keep.max(1),
        }
    }

    /// The tab of `path` is shown: it becomes the most recent. Returns the tabs that fall out of the
    /// warm set, least recent first (they are no longer listed).
    pub fn shown(&mut self, path: &Path) -> Vec<PathBuf> {
        self.order.retain(|p| !same_repo_path(p, path));
        self.order.push(path.to_path_buf());
        let over = self.order.len().saturating_sub(self.keep);
        self.order.drain(..over).collect()
    }

    /// The tab of `path` closed: it is forgotten.
    pub fn closed(&mut self, path: &Path) {
        self.order.retain(|p| !same_repo_path(p, path));
    }

    /// The tab of `path` keeps its data.
    pub fn is_warm(&self, path: &Path) -> bool {
        self.order.iter().any(|p| same_repo_path(p, path))
    }

    /// The warm tabs, least recent first.
    pub fn tabs(&self) -> &[PathBuf] {
        &self.order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!("/repos/{name}"))
    }

    #[test]
    fn the_tabs_shown_last_stay_warm_and_older_ones_fall_out_in_order() {
        let mut warm = Warm::new(3);
        assert!(warm.shown(&p("a")).is_empty());
        assert!(warm.shown(&p("b")).is_empty());
        assert!(warm.shown(&p("c")).is_empty());
        assert_eq!(warm.shown(&p("d")), vec![p("a")]);
        assert_eq!(warm.tabs(), &[p("b"), p("c"), p("d")]);
        assert!(!warm.is_warm(&p("a")));
        // Going back to a warm tab moves it up and drops nothing.
        assert!(warm.shown(&p("b")).is_empty());
        assert_eq!(warm.tabs(), &[p("c"), p("d"), p("b")]);
        // A cold tab shown again is warm again; the least recent one falls out.
        assert_eq!(warm.shown(&p("a")), vec![p("c")]);
        assert!(warm.is_warm(&p("a")));
    }

    #[test]
    fn cycling_through_many_tabs_never_keeps_more_than_the_limit() {
        let mut warm = Warm::new(3);
        let mut cooled = Vec::new();
        for round in 0..4 {
            for t in ["a", "b", "c", "d", "e", "f", "g"] {
                cooled.extend(warm.shown(&p(t)));
                assert!(warm.tabs().len() <= 3, "round {round}, tab {t}");
            }
        }
        // Every tab but the last three cooled each time round after the first fill.
        assert_eq!(cooled.len(), 7 * 4 - 3);
    }

    #[test]
    fn a_closed_tab_is_forgotten_and_frees_its_place() {
        let mut warm = Warm::new(2);
        warm.shown(&p("a"));
        warm.shown(&p("b"));
        warm.closed(&p("a"));
        assert_eq!(warm.tabs(), &[p("b")]);
        assert!(
            warm.shown(&p("c")).is_empty(),
            "the closed tab's place was free"
        );
        // Closing a tab that is not warm changes nothing.
        warm.closed(&p("zzz"));
        assert_eq!(warm.tabs(), &[p("b"), p("c")]);
    }

    #[test]
    fn the_tab_on_screen_is_always_warm() {
        let mut warm = Warm::new(0);
        assert!(warm.shown(&p("a")).is_empty());
        assert_eq!(warm.shown(&p("b")), vec![p("a")]);
        assert!(warm.is_warm(&p("b")));
    }
}
