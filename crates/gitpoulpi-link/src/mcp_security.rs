//! The MCP HTTP endpoint's security model, shared by every frontend: the
//! access token (masked, shown on request, made or rotated) and the
//! certificate fingerprint the TLS setting leads to.
//!
//! The token is not a config value but a user-only file
//! (`gitpoulpi_config::mcp_secrets`) the server re-reads on every request, so a
//! rotation applies at once. The token never reaches a status line or a log:
//! a frontend that offers Copy routes it through its secret-safe clipboard.

use gitpoulpi_config::{mcp_secrets, ConfigPaths, McpConfig, McpTls};
use gitpoulpi_i18n::msg::mcp_security as t;
use std::path::Path;

/// What the security rows remember between frames.
#[derive(Clone)]
pub struct McpSecurity {
    /// Where the secrets live (`None` when the OS gave no config folder).
    pub paths: Option<ConfigPaths>,
    /// The token as last read or written.
    pub token: Option<String>,
    /// The token is drawn in full.
    pub shown: bool,
}

impl McpSecurity {
    /// Reads the token file of this machine.
    pub fn read() -> Self {
        let paths = ConfigPaths::discover();
        let token = paths.as_ref().and_then(mcp_secrets::read_token);
        Self {
            paths,
            token,
            shown: false,
        }
    }

    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    /// The token as the row shows it masked ("no token yet" without one).
    pub fn masked(&self) -> String {
        match &self.token {
            None => t::TOKEN_NONE.get().to_string(),
            Some(token) => mcp_secrets::token_hint(token),
        }
    }

    /// The token in full, only while the user asked to see it.
    pub fn revealed(&self) -> Option<&str> {
        self.token.as_deref().filter(|_| self.shown)
    }

    /// Shows or hides the token (nothing without one).
    pub fn toggle_shown(&mut self) {
        if self.token.is_some() {
            self.shown = !self.shown;
        }
    }

    /// Makes the first token or replaces it (clients holding the old one stop
    /// working). The status line's answer, either way.
    pub fn rotate(&mut self) -> String {
        let Some(paths) = self.paths.as_ref() else {
            return gitpoulpi_i18n::msg::settings_screen::NO_CONFIG_DIR
                .get()
                .into();
        };
        match mcp_secrets::rotate_token(paths) {
            Ok(token) => {
                self.token = Some(token);
                t::TOKEN_ROTATED.get().into()
            }
            Err(err) => t::token_failed(err),
        }
    }

    /// The certificate fingerprint line for `mcp`'s TLS setting.
    pub fn fingerprint_text(&self, mcp: &McpConfig) -> String {
        match mcp.tls {
            McpTls::Off => t::FINGERPRINT_OFF.get().to_string(),
            McpTls::SelfSigned => match self.paths.as_ref() {
                Some(paths) => {
                    let cert = mcp_secrets::self_signed_cert(paths);
                    if !cert.exists() {
                        t::FINGERPRINT_PENDING.get().to_string()
                    } else {
                        fingerprint_of(&cert)
                    }
                }
                None => t::FINGERPRINT_PENDING.get().to_string(),
            },
            McpTls::Files => fingerprint_of(Path::new(mcp.tls_cert.trim())),
        }
    }
}

fn fingerprint_of(cert: &Path) -> String {
    mcp_secrets::fingerprint_of_file(cert).unwrap_or_else(|| t::FINGERPRINT_UNREADABLE.get().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_token_nothing_is_shown_and_toggling_does_nothing() {
        let mut sec = McpSecurity {
            paths: None,
            token: None,
            shown: false,
        };
        assert!(!sec.has_token());
        sec.toggle_shown();
        assert!(!sec.shown);
        assert_eq!(sec.masked(), t::TOKEN_NONE.get());
        assert_eq!(
            sec.rotate(),
            gitpoulpi_i18n::msg::settings_screen::NO_CONFIG_DIR.get()
        );
    }

    #[test]
    fn the_token_is_revealed_only_when_asked() {
        let mut sec = McpSecurity {
            paths: None,
            token: Some("secret-token-value-0123456789".into()),
            shown: false,
        };
        assert_eq!(sec.revealed(), None);
        assert!(!sec.masked().contains("secret-token-value"));
        sec.toggle_shown();
        assert_eq!(sec.revealed(), Some("secret-token-value-0123456789"));
    }

    #[test]
    fn the_fingerprint_line_follows_the_tls_setting() {
        let sec = McpSecurity {
            paths: None,
            token: None,
            shown: false,
        };
        let with = |tls| McpConfig {
            tls,
            ..McpConfig::default()
        };
        assert_eq!(
            sec.fingerprint_text(&with(McpTls::Off)),
            t::FINGERPRINT_OFF.get()
        );
        assert_eq!(
            sec.fingerprint_text(&with(McpTls::SelfSigned)),
            t::FINGERPRINT_PENDING.get()
        );
    }
}
