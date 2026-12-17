//! When a repository tab fetches on its own, as the terminal UI's window does (`event_loop/fetch_policy.rs`):
//! "Fetch when a tab opens" (`general.fetch_on_tab_open`) as the tab comes on screen, unless that repository
//! was fetched less than a minute ago, and the auto-fetch timer (`general.auto_fetch_interval_minutes`)
//! while the tab is on screen. Both go through the link's background fetch (`submit_auto_fetch`), the
//! toolbar's `Action::FetchAll` without its status line, so the tags the remotes have are learned (the tag
//! mirror) and the Refs pane marks them as pushed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gpui_kit::Context;

use super::workspace::Workspace;
use crate::prefs::PrefsStore;

/// A repository fetched within this long is not fetched again when a tab of it opens.
const FETCH_ON_OPEN_DEBOUNCE: Duration = Duration::from_secs(60);

static LAST_FETCH: Mutex<Option<HashMap<PathBuf, Instant>>> = Mutex::new(None);

/// The rule: fetch unless the last fetch was less than `debounce` ago.
fn should_fetch_on_open(last: Option<Instant>, now: Instant, debounce: Duration) -> bool {
    match last {
        Some(at) => now.saturating_duration_since(at) >= debounce,
        None => true,
    }
}

/// Whether a tab of `repo` opening should fetch it now; when it should, records it.
fn claim_fetch_on_open(repo: &Path) -> bool {
    let mut guard = LAST_FETCH.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    let now = Instant::now();
    if should_fetch_on_open(map.get(repo).copied(), now, FETCH_ON_OPEN_DEBOUNCE) {
        map.insert(repo.to_path_buf(), now);
        true
    } else {
        false
    }
}

impl Workspace {
    /// The tab came on screen (opened, or switched to): "Fetch when a tab opens".
    pub(super) fn fetch_on_open(&mut self, cx: &mut Context<Self>) {
        if !PrefsStore::get(cx).common().general.fetch_on_tab_open {
            return;
        }
        if claim_fetch_on_open(&self.backend.repo_root()) {
            self.backend.with_link(|link| link.submit_auto_fetch());
        }
    }

    /// The auto-fetch timer: every `general.auto_fetch_interval_minutes` (read again each round, so a
    /// change in Settings takes effect) a tab on screen fetches; off at zero. The count starts when the tab
    /// opens, as the terminal UI's window does.
    pub(super) fn start_auto_fetch(&mut self, cx: &mut Context<Self>) {
        const IDLE_CHECK: Duration = Duration::from_secs(60);
        self._auto_fetch = Some(cx.spawn(async move |this, cx| {
            let mut last = Instant::now();
            loop {
                let interval =
                    cx.update(|cx| PrefsStore::get(cx).common().general.auto_fetch_interval());
                let wait = match interval {
                    Some(every) => every
                        .saturating_sub(last.elapsed())
                        .max(Duration::from_secs(1)),
                    None => IDLE_CHECK,
                };
                cx.background_executor().timer(wait).await;
                let Some(every) = interval else {
                    continue;
                };
                if last.elapsed() < every {
                    continue;
                }
                last = Instant::now();
                let gone = this
                    .update(cx, |ws, _| {
                        if ws.active {
                            ws.backend.with_link(|link| link.submit_auto_fetch());
                        }
                    })
                    .is_err();
                if gone {
                    break;
                }
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_fetched_within_the_minute_is_not_fetched_again_on_open() {
        let t0 = Instant::now();
        let d = Duration::from_secs(60);
        assert!(should_fetch_on_open(None, t0, d));
        assert!(!should_fetch_on_open(Some(t0), t0, d));
        assert!(!should_fetch_on_open(
            Some(t0),
            t0 + Duration::from_secs(59),
            d
        ));
        assert!(should_fetch_on_open(Some(t0), t0 + d, d));
        let repo = Path::new("/tmp/desktop-fetch-policy-test");
        assert!(claim_fetch_on_open(repo));
        assert!(!claim_fetch_on_open(repo));
    }
}
