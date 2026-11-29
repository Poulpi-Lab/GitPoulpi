//! Connecting an integration profile: the background half of Connect (check
//! the token against the host, and only then keep it), what the check told
//! about the token's rights, and the profile it saves.
//!
//! A frontend runs [`run_check`] on a thread of its own (it blocks on the
//! network), then keeps the answer: [`Rights`] for the connected card and
//! [`save_checked_profile`] to write the profile.

use gitpoulpi_config::{set_list_in_file, Config, ConnectedUser, Integration};
use gitpoulpi_hosting::{client_for, HttpTransport, TokenCheck};
use gitpoulpi_i18n::msg::integrations as msg;
use gitpoulpi_secrets::TokenStore;
use std::sync::Arc;

/// What a token check told about the token's rights and lifetime, kept per
/// profile for the connected card (the host is asked once, at Connect).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rights {
    /// Granted scopes beyond what GitPoulpi needs, dangerous ones first.
    pub excess: Vec<String>,
    pub expires: Option<String>,
    /// Advise a fine-grained token with an expiry date.
    pub prefer_fine_grained: bool,
}

impl Rights {
    /// What `check` says about the token's rights.
    pub fn of(check: &TokenCheck) -> Self {
        Self {
            excess: check.excess_scopes.clone(),
            expires: check.expires_at.clone(),
            // A fine-grained token is what the advice asks for already.
            prefer_fine_grained: check.token_flavor
                != Some(gitpoulpi_hosting::TokenFlavor::FineGrained)
                && (check.recommend_fine_grained || !check.excess_scopes.is_empty()),
        }
    }

    /// Nothing to show on the card.
    pub fn is_empty(&self) -> bool {
        self.excess.is_empty() && self.expires.is_none() && !self.prefer_fine_grained
    }
}

/// What the form asks of the security check when Connect runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrustOptions {
    /// The address was changed and a token typed for it: accept it.
    pub trust_new_origin: bool,
    pub allow_plain_http: bool,
    pub strict: bool,
}

/// Upserts `integration`, connected as `check.user`, into the config file at
/// `path`.
pub fn save_checked_profile(
    path: &std::path::Path,
    mut integration: Integration,
    check: &TokenCheck,
) -> Result<(), String> {
    integration.user = Some(ConnectedUser {
        login: check.user.login.clone(),
        name: check.user.name.clone(),
        id: check.user.id.clone(),
    });
    integration.enabled = true;
    let mut list = Config::load(path)
        .map(|c| c.integrations)
        .map_err(|e| e.to_string())?;
    match list.iter().position(|i| i.id == integration.id) {
        Some(at) => list[at] = integration,
        None => list.push(integration),
    }
    set_list_in_file(path, "integrations", &list).map_err(|e| e.to_string())
}

/// The background half of Connect: check the token, and only then keep it.
/// `gate` is where the check is trusted (the real store in the app; tests
/// pass one over a temporary private directory, never the user's).
pub fn run_check(
    tokens: &(dyn TokenStore + Send + Sync),
    integration: Integration,
    typed: String,
    transport: Option<Arc<dyn HttpTransport>>,
    trust: TrustOptions,
    gate: &gitpoulpi_hosting::TrustGate,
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
    // What the person asked of the security check in the form comes first: an
    // address changed together with a typed token, a plain http address
    // allowed. A refusal after that is queued for the dialog (the gate does it)
    // and is an ordinary error text here.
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
    // The token must belong to the account this integration is trusted for:
    // a typed token of another account is refused before it is stored.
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

/// Applies the form's "Strict certificate pinning" toggle after a passing
/// check: switch an existing pin between first-use and strict, or pin what the
/// verifier saw. Without a certificate to read (a recorded transport, a plain
/// http address) there is nothing to pin.
fn apply_pinning(gate: &gitpoulpi_hosting::TrustGate, integration: &Integration, strict: bool) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rights_advise_a_fine_grained_token_only_when_it_is_not_one() {
        let mut check = TokenCheck::default();
        assert!(Rights::of(&check).is_empty());
        check.excess_scopes = vec!["delete_repo".into()];
        let rights = Rights::of(&check);
        assert!(rights.prefer_fine_grained && !rights.is_empty());
        assert_eq!(rights.excess, ["delete_repo"]);
        check.token_flavor = Some(gitpoulpi_hosting::TokenFlavor::FineGrained);
        assert!(!Rights::of(&check).prefer_fine_grained);
    }
}
