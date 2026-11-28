//! The work behind Connect and Check: what the credential helper and the network are asked, off the
//! window's thread. The tokens and the transport come from [`Env`], so a test puts in an in-memory store
//! and a recorded transport and never opens a socket or touches the real keychain.

use std::sync::Arc;

use gitpoulpi_config::Integration;
use gitpoulpi_hosting::{client_for, HttpTransport, TokenCheck, TrustGate};
use gitpoulpi_i18n::msg::integrations as msg;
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

/// What the form asked of the security check.
#[derive(Debug, Clone, Copy, Default)]
pub struct TrustOptions {
    /// The address moved together with a typed token (or the profile was never connected): trust it.
    pub trust_new_origin: bool,
    /// Allow a plain http address.
    pub allow_plain_http: bool,
    /// Strict certificate pinning.
    pub strict: bool,
}

/// The background half of Connect: check the token, and only then keep it. `gate` is where the check
/// is trusted.
pub fn run_check(
    tokens: &Tokens,
    integration: Integration,
    typed: String,
    transport: Option<Arc<dyn HttpTransport>>,
    trust: TrustOptions,
    gate: &TrustGate,
) -> Result<TokenCheck, String> {
    // A folder of notes has no token and no host: nothing to check.
    if integration.kind.capabilities().local_folder {
        let user = gitpoulpi_hosting::HostedUser {
            login: integration
                .local
                .as_ref()
                .map(|l| l.me.clone())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| integration.display_name().to_string()),
            ..Default::default()
        };
        return Ok(TokenCheck {
            user,
            ..Default::default()
        });
    }
    let secret = if typed.is_empty() {
        tokens
            .load(&integration.token_ref)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| msg::NO_TOKEN_STORED.get().to_string())?
    } else {
        typed.clone()
    };
    let transport: Arc<dyn HttpTransport> = match transport {
        Some(t) => t,
        None => Arc::new(gitpoulpi_hosting::ReqwestTransport::new().map_err(|e| e.to_string())?),
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(msg::check_start_failed)?;
    if trust.trust_new_origin {
        let current = gitpoulpi_hosting::trust::integration_origin(&integration).ok();
        let recorded = gate.record_of(&integration.id).map(|r| r.origin);
        if recorded.is_some() && recorded != current {
            gate.trust_origin(&integration).map_err(|e| e.to_string())?;
        }
    }
    let was_allowed = gate
        .record_of(&integration.id)
        .is_some_and(|r| r.allow_plain_http);
    if trust.allow_plain_http != was_allowed {
        gate.set_allow_plain_http(&integration, trust.allow_plain_http)
            .map_err(|e| e.to_string())?;
    }
    let client = client_for(integration.clone(), secret.clone(), transport, gate)
        .map_err(|e| e.to_string())?;
    let check = runtime
        .block_on(client.check_token())
        .map_err(|e| e.to_string())?;
    // The token must belong to the account this integration is trusted for: a typed token of another
    // account is refused before it is stored.
    gate.check_account(
        &integration,
        &gitpoulpi_hosting::Account {
            login: check.user.login.clone(),
            id: check.user.id.clone(),
        },
    )
    .map_err(|e| e.to_string())?;
    apply_pinning(gate, &integration, trust.strict);
    if !typed.is_empty() {
        tokens
            .store(&integration.token_ref, &secret)
            .map_err(msg::token_not_stored)?;
    }
    Ok(check)
}

/// Applies the form's "Strict certificate pinning" toggle after a passing check.
fn apply_pinning(gate: &TrustGate, integration: &Integration, strict: bool) {
    use gitpoulpi_hosting::trust::{self, TlsMode};
    let pinned = gate.record_of(&integration.id).and_then(|r| r.tls);
    match pinned {
        Some(tls) if (tls.mode == TlsMode::Strict) != strict => {
            let _ = gate.set_strict(integration, strict);
        }
        None if strict => {
            let observed = trust::integration_origin(integration)
                .ok()
                .and_then(|o| trust::origin::host_of(&o))
                .and_then(|host| trust::tls::observed(&host));
            if let Some(cert) = observed {
                let _ = gate.trust_certificate(integration, &cert, TlsMode::Strict);
            }
        }
        _ => {}
    }
}
