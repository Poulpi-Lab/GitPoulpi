//! The process-wide AI state: the `[ai]` table as the file says now and the request that runs.
//!
//! **Off by default and invisible while off.** [`enabled`] is `ai.enabled` of `config.toml` (and the
//! build having the feature); every entry point checks it, so with AI off nothing on screen mentions AI.
//! The table is read again when the file changes (its length or time), so a change made in Settings, in
//! the terminal UI or by hand is seen at once without a reload hook.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Instant, SystemTime};

use gitpoulpi_ai::AiClient;
use gitpoulpi_config::{AiConfig, ConfigPaths};

use super::run::CancelSlot;

struct Cached {
    stamp: Option<(SystemTime, u64)>,
    config: AiConfig,
}

static CONFIG: Mutex<Option<Cached>> = Mutex::new(None);
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
/// The client the Settings connection test uses instead of the real one (tests only).
static TEST_CLIENT: Mutex<Option<Arc<dyn AiClient>>> = Mutex::new(None);

/// The request that runs now.
#[derive(Clone)]
pub struct Running {
    /// "Commit message via Claude Code".
    pub label: String,
    pub started: Instant,
    pub(super) cancel: CancelSlot,
}

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn stamp() -> Option<(SystemTime, u64)> {
    let path = ConfigPaths::discover()?.config_file();
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// The `[ai]` table of `config.toml` as it is now (the defaults when there is none).
pub fn config() -> AiConfig {
    let now = stamp();
    let mut cache = lock(&CONFIG);
    if let Some(c) = cache.as_ref() {
        if c.stamp == now {
            return c.config.clone();
        }
    }
    let config = gitpoulpi_config::Settings::resolve_ambient()
        .map(|s| s.config().ai.clone())
        .unwrap_or_default();
    *cache = Some(Cached {
        stamp: now,
        config: config.clone(),
    });
    config
}

/// Whether AI entry points are shown at all.
pub fn enabled() -> bool {
    gitpoulpi_app::features::AI && config().enabled
}

/// A request runs.
pub fn running() -> bool {
    lock(&RUNNING).is_some()
}

/// The running request, if any.
pub fn current() -> Option<Running> {
    lock(&RUNNING).clone()
}

pub(super) fn set_running(run: Running) {
    *lock(&RUNNING) = Some(run);
}

pub(super) fn clear_running() {
    *lock(&RUNNING) = None;
}

/// Esc: stops the running request. `true` when one was running.
pub fn cancel() -> bool {
    match current() {
        Some(run) => {
            super::run::stop(&run.cancel);
            true
        }
        None => false,
    }
}

/// Substitutes `client` for the provider or agent in the Settings "Test connection" and in every request
/// the window starts (tests only: the test then never opens a socket or starts a program; the request's
/// gates, "What is sent" included, still run). `None` puts the profile's own client back.
#[doc(hidden)]
pub fn set_test_client(client: Option<Arc<dyn AiClient>>) {
    // The client, the running request and the cached profile are process-wide: the test that installs a
    // client runs with no other window alive.
    crate::process_lock::exclusive();
    *lock(&TEST_CLIENT) = client;
}

pub(crate) fn test_client() -> Option<Arc<dyn AiClient>> {
    lock(&TEST_CLIENT).clone()
}
