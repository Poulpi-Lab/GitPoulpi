//! The workspace search (`Ctrl+Alt+F`, `Search: Workspace...`): a fuzzy
//! finder over every repository of the scope - the active workspace's, else
//! the open tabs - for repositories, branches, tags, worktrees, stashes,
//! commit messages, and the pull/merge requests and issues of the hosting
//! caches. see the workspaces design ("Workspace search").
//!
//! The controller (debounce, generation, partial-answer retries, the
//! highlight, the intent Enter hands to the window) is
//! `gitpoulpi_link::workspace_search::controller`, shared with the desktop
//! frontend. This module adds what is the terminal's: the scope from the open
//! tabs, the chip keys, the review feature check and the paint.
//!
//! - **Matching** is the daemon's `Search` read, one per repository, sent on
//!   the window's connection (`Requester::call_in`, off the render thread),
//!   debounced after the last keystroke. A generation number tags every
//!   fan-out: an answer of an older generation is dropped.
//! - **Enter** hands a `UiIntent` to the window (`UiViewer::go`).
//!
//! `model` is the pure half, `scope` the repository choice, `view` the paint.

#[allow(unused_imports)]
use std::sync::{Arc, Mutex};
#[allow(unused_imports)]
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
#[allow(unused_imports)]
use gitpoulpi_core::domain::{RepoId, SearchHit, SearchHits, SearchKind, SearchTarget};
#[allow(unused_imports)]
use gitpoulpi_hosting::cache_search::CachedItems;
#[allow(unused_imports)]
use gitpoulpi_ipc::ui::{HostingItem, UiIntent};

use crate::daemon_link::Requester;
use crate::repo_switcher::RepoTab;

use gitpoulpi_link::workspace_search::controller::WorkspaceSearch as Controller;

mod model;
mod scope;
mod view;

#[allow(unused_imports)]
pub(crate) use model::{first_item_row, Item, Row};
#[cfg(test)]
pub(crate) use scope::search_scope_in;
#[allow(unused_imports)]
pub(crate) use scope::{search_scope, Scope};
pub(crate) use view::{chip_at, close_at, render};

/// How long after the last keystroke the fan-out goes out.
#[allow(dead_code)]
pub(crate) const DEBOUNCE: Duration = gitpoulpi_link::workspace_search::controller::DEBOUNCE;

/// The open popup: the shared controller (reached through `Deref`) plus the
/// terminal's own entry points.
pub(crate) struct WorkspaceSearch(Controller);

impl std::ops::Deref for WorkspaceSearch {
    type Target = Controller;

    fn deref(&self) -> &Controller {
        &self.0
    }
}

impl std::ops::DerefMut for WorkspaceSearch {
    fn deref_mut(&mut self) -> &mut Controller {
        &mut self.0
    }
}

impl WorkspaceSearch {
    /// Opens the popup over the scope of `session` and starts reading the
    /// hosting caches.
    pub(crate) fn open(session: &str, open_tabs: &[RepoTab], requester: Requester) -> Self {
        Self(Controller::open(
            search_scope(session, open_tabs),
            requester,
        ))
    }

    /// The popup over `scope` with the hosting caches arriving in `caches`
    /// (tests fill it themselves).
    #[cfg(test)]
    pub(crate) fn with_parts(
        scope: Scope,
        requester: Requester,
        caches: Arc<Mutex<Option<Vec<CachedItems>>>>,
    ) -> Self {
        Self(Controller::with_parts(scope, requester, caches))
    }

    /// The highlighted result as a request to review: its repository's
    /// folder and the number. `None` for any other kind of result.
    pub(crate) fn review_request(&self) -> Option<(std::path::PathBuf, u64)> {
        if !crate::build_features::REVIEW {
            return None;
        }
        self.0.pull_request_target()
    }

    /// The keys the popup owns besides the text field. Returns whether the
    /// key was one of them.
    pub(crate) fn on_chip_key(&mut self, key: &KeyEvent) -> bool {
        if !key.modifiers.contains(KeyModifiers::ALT) {
            return false;
        }
        match key.code {
            KeyCode::Char(c) => self.0.on_chip_char(c),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
