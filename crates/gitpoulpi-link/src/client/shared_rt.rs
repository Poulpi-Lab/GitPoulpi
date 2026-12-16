//! One runtime for every link of the process.
//!
//! A link used to own a thread and a multi-threaded tokio runtime of its own:
//! a worker per core, so a window with six repository tabs ran six runtimes
//! and well over a hundred threads that sat idle between two polls. Every
//! link now runs as tasks of [`runtime`], built once per process with a small
//! worker pool ([`WORKERS`]), and never dropped (like the embedded daemon's).
//!
//! Two things the per-link runtime gave for free are kept by hand:
//! - **Which link a hook belongs to** rode on the runtime's threads
//!   (`link_ctx`). A worker now serves every link, so the context rides on
//!   the task instead: [`spawn`] wraps the future in [`InLink`], which enters
//!   the link's context around every poll, and the tasks it spawns inherit it.
//! - **Ending a link ended its tasks** when its runtime dropped. Each link now
//!   keeps the abort handles of the tasks spawned for it ([`LinkTasks`]), and
//!   aborts them when it ends (`handle::start_at`), so its connection closes
//!   and nothing of it keeps running.
//!
//! The link code never blocks a worker for long: its reads are requests to the
//! daemon, and what has to run a program or wait on the user goes to a thread
//! of its own (`reader`'s window raise, for one).

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll};

use super::link_ctx::{self, LinkContext};

/// The worker threads every link of the process shares, at most. A link
/// spends its time waiting on its socket; the work it does (decoding an
/// answer, hashing it) is short, and the daemon does the reading.
pub(super) const WORKERS: usize = 4;

/// The blocking pool's ceiling (the link itself does not use it; a library
/// under it may, for a file read).
const BLOCKING: usize = 16;

/// The process's link runtime, built on first use. `Err` carries why it could
/// not be built (said on the link's `failure_rx`).
pub(super) fn runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            let workers = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .clamp(1, WORKERS);
            #[cfg(test)]
            RUNTIMES_BUILT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(workers)
                .max_blocking_threads(BLOCKING)
                .thread_name("gitpoulpi-link")
                .enable_all()
                .build()
                .map_err(gitpoulpi_i18n::msg::link_error::runtime_failed)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// How many link runtimes this process built (one, ever).
#[cfg(test)]
pub(super) static RUNTIMES_BUILT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// The tasks running for one link, aborted together when it ends.
#[derive(Default)]
pub(super) struct LinkTasks {
    handles: Mutex<Vec<tokio::task::AbortHandle>>,
    ended: std::sync::atomic::AtomicBool,
}

impl LinkTasks {
    fn add(&self, handle: tokio::task::AbortHandle) {
        if self.ended.load(std::sync::atomic::Ordering::SeqCst) {
            handle.abort();
            return;
        }
        let mut handles = self.handles.lock().unwrap_or_else(|e| e.into_inner());
        handles.retain(|h| !h.is_finished());
        handles.push(handle);
    }

    /// Ends every task of the link; one spawned later is aborted at once.
    pub(super) fn abort_all(&self) {
        self.ended.store(true, std::sync::atomic::Ordering::SeqCst);
        let handles = std::mem::take(&mut *self.handles.lock().unwrap_or_else(|e| e.into_inner()));
        for handle in handles {
            handle.abort();
        }
    }

    /// The link's tasks still running.
    #[cfg(test)]
    pub(super) fn live(&self) -> usize {
        self.handles
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|h| !h.is_finished())
            .count()
    }
}

thread_local! {
    /// The task registry of the link whose task this thread is polling.
    static TASKS: RefCell<Option<Arc<LinkTasks>>> = const { RefCell::new(None) };
}

/// A link's future: polled with the link's context and task registry entered.
pub(super) struct InLink<F> {
    context: Option<LinkContext>,
    tasks: Option<Arc<LinkTasks>>,
    inner: Pin<Box<F>>,
}

impl<F: Future> InLink<F> {
    pub(super) fn new(
        context: Option<LinkContext>,
        tasks: Option<Arc<LinkTasks>>,
        inner: F,
    ) -> Self {
        Self {
            context,
            tasks,
            inner: Box::pin(inner),
        }
    }
}

impl<F: Future> Future for InLink<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let this = self.get_mut();
        let _context = this.context.as_ref().map(|c| c.enter());
        let previous = TASKS.with(|slot| slot.replace(this.tasks.clone()));
        let _restore = Restore(previous);
        this.inner.as_mut().poll(cx)
    }
}

/// Puts the thread's previous task registry back, a panicking poll included.
struct Restore(Option<Arc<LinkTasks>>);

impl Drop for Restore {
    fn drop(&mut self) {
        let previous = self.0.take();
        TASKS.with(|slot| *slot.borrow_mut() = previous);
    }
}

/// `tokio::spawn` for the link code: the task carries the context of the link
/// it is spawned from, and ends with it. Off a link (a test driving the loop
/// on its own runtime) it is a plain spawn.
pub(super) fn spawn<F>(future: F) -> tokio::task::JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let context = link_ctx::current();
    let tasks = TASKS.with(|slot| slot.borrow().clone());
    let handle = tokio::spawn(InLink::new(context, tasks.clone(), future));
    if let Some(tasks) = tasks {
        tasks.add(handle.abort_handle());
    }
    handle
}

/// Starts a link's loop on the shared runtime, its tasks registered in `tasks`.
pub(super) fn spawn_link<F>(
    rt: &tokio::runtime::Runtime,
    context: LinkContext,
    tasks: Arc<LinkTasks>,
    future: F,
) where
    F: Future<Output = ()> + Send + 'static,
{
    let handle = rt.spawn(InLink::new(Some(context), Some(Arc::clone(&tasks)), future));
    tasks.add(handle.abort_handle());
}
