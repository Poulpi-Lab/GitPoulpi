//! The File History's page reads. The History that asks owns the answer (`panels::file_views::history`):
//! a page goes straight to the daemon on the link's connection and comes back to the task that asked, so
//! a History closed or replaced meanwhile never sees it. Pages already read are kept by the shared
//! `gitpoulpi_link::file_history_cache` (the terminal UI's reads use it too), which the link empties for
//! a repository when its refs move.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll};

use gitpoulpi_core::domain::{FileHistoryPage, Oid, OperationKind};
use gitpoulpi_link::file_history_cache::{self, Key};

use super::Backend;

type Fut<T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'static>>;

impl Backend {
    /// The cache's key for one page of `path`'s history walking from `start`.
    pub fn history_page_key(&self, path: &Path, start: Oid, skip: u32) -> Key {
        Key {
            repo: self.repo_root(),
            path: path.to_path_buf(),
            start,
            skip,
        }
    }

    /// One page of `path`'s history from `start`, read by the daemon (never on the render thread: the
    /// caller awaits it on a task). The answer is kept in the shared cache.
    pub fn file_history_page(&self, key: Key) -> Fut<FileHistoryPage> {
        file_history_cache::count_read();
        gate::count(&key.path);
        let limit = if key.skip == 0 {
            gitpoulpi_link::HISTORY_FIRST_PAGE
        } else {
            gitpoulpi_link::HISTORY_PAGE
        };
        let read = self.call::<FileHistoryPage>(
            OperationKind::FileHistory,
            serde_json::json!({
                "path": key.path,
                "start": key.start,
                "skip": key.skip,
                "limit": limit,
            }),
        );
        Box::pin(async move {
            let page = read.await;
            gate::Held(key.path.clone()).await;
            if let Ok(page) = &page {
                file_history_cache::put(key, page.clone());
            }
            page
        })
    }
}

/// A test seam: answers for a held path wait until it is released, as if the daemon were slow for that
/// file. Nothing is held unless a test holds it.
#[doc(hidden)]
pub mod gate {
    use super::*;
    use std::sync::Mutex;
    use std::task::Waker;

    static HELD: Mutex<Vec<(PathBuf, Vec<Waker>)>> = Mutex::new(Vec::new());
    static SENT: Mutex<Vec<(PathBuf, usize)>> = Mutex::new(Vec::new());

    pub(super) fn count(path: &Path) {
        let mut sent = SENT.lock().unwrap_or_else(|e| e.into_inner());
        match sent.iter_mut().find(|(p, _)| p == path) {
            Some((_, n)) => *n += 1,
            None => sent.push((path.to_path_buf(), 1)),
        }
    }

    /// How many pages of `path`'s history were asked of the daemon so far, in this process.
    pub fn sent(path: impl AsRef<Path>) -> usize {
        let sent = SENT.lock().unwrap_or_else(|e| e.into_inner());
        sent.iter()
            .find(|(p, _)| p == path.as_ref())
            .map_or(0, |(_, n)| *n)
    }

    /// The answers for `path` wait from now on, until [`release`].
    pub fn hold(path: impl Into<PathBuf>) {
        let path = path.into();
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if !held.iter().any(|(p, _)| *p == path) {
            held.push((path, Vec::new()));
        }
    }

    /// The answers for `path` go on.
    pub fn release(path: impl AsRef<Path>) {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = held.iter().position(|(p, _)| p == path.as_ref()) {
            for waker in held.remove(at).1 {
                waker.wake();
            }
        }
    }

    static NEXT_WORKING: Mutex<Vec<(PathBuf, PathBuf)>> = Mutex::new(Vec::new());

    /// The next working-tree diff read of the repository at `repo` (a click on a Status file) waits until
    /// [`release`] of the token returned.
    pub fn hold_next_working_diff(repo: &Path) -> PathBuf {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let token = PathBuf::from(format!(
            "<working diff {}>",
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        hold(token.clone());
        let repo = repo.canonicalize().unwrap_or_else(|_| repo.to_path_buf());
        NEXT_WORKING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((repo, token.clone()));
        token
    }

    /// The hold armed for the next working-tree diff read of `repo`, taken (`None`: none, always outside
    /// tests).
    pub(in crate::daemon) fn take_working_hold(repo: impl FnOnce() -> PathBuf) -> Option<PathBuf> {
        let mut next = NEXT_WORKING.lock().unwrap_or_else(|e| e.into_inner());
        if next.is_empty() {
            return None;
        }
        let repo = repo();
        let repo = repo.canonicalize().unwrap_or(repo);
        let at = next.iter().position(|(r, _)| *r == repo)?;
        Some(next.remove(at).1)
    }

    pub(in crate::daemon) struct Held(pub(in crate::daemon) PathBuf);

    impl Future for Held {
        type Output = ();

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
            match held.iter_mut().find(|(p, _)| *p == self.0) {
                Some((_, wakers)) => {
                    wakers.push(cx.waker().clone());
                    Poll::Pending
                }
                None => Poll::Ready(()),
            }
        }
    }
}
