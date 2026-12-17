//! The environment of Connect and Check: what the credential helper and the network are asked, off the
//! window's thread (the check itself is `gitpoulpi_link::token_check::run_check`). The tokens and the
//! transport come from [`Env`], so a test puts in an in-memory store
//! and a recorded transport and never opens a socket or touches the real keychain.

use std::sync::Arc;

use gitpoulpi_hosting::HttpTransport;
use gitpoulpi_secrets::{CredentialHelperTokens, TokenStore};
use gpui_kit::{App, Global};

/// A token store a worker thread may hold.
pub type Tokens = Arc<dyn TokenStore + Send + Sync>;

/// Where the page reads and keeps tokens and how it reaches the hosts.
#[derive(Clone)]
pub struct Env {
    pub tokens: Tokens,
    /// `None`: the real HTTP client.
    pub transport: Option<Arc<dyn HttpTransport>>,
}

impl Env {
    /// The machine's credential helper and the real network.
    pub fn real() -> Self {
        Self {
            tokens: Arc::new(CredentialHelperTokens::new()),
            transport: None,
        }
    }
}

impl Global for Env {}

/// The environment of this run (the real one until something installs another).
pub fn env(cx: &App) -> Env {
    cx.try_global::<Env>().cloned().unwrap_or_else(Env::real)
}

/// Replaces the environment (tests).
pub fn install(cx: &mut App, env: Env) {
    cx.set_global(env);
}

pub use gitpoulpi_link::token_check::{run_check, TrustOptions};
