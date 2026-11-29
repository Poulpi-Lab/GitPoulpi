//! The "Integration security check", frontend-neutral.
//!
//! A saved token is only sent where it was trusted: `gitpoulpi_hosting::trust`
//! refuses a client whose address, account or certificate changed and queues
//! the refusal. A frontend asks the person; this module is what it says for
//! each kind of change ([`lines`], [`choices`], [`label`]) and what an answer
//! does ([`apply`]).
//!
//! Trusting is a few small writes to `trust.toml` through the same
//! `TrustGate` doors the CLI's `integrations trust` uses, so the two can never
//! disagree. Disconnecting deletes the saved token, which may be a credential
//! helper subprocess: it runs on a worker thread (the render thread never
//! waits), and the frontend re-reads the profile list once it is done
//! ([`take_changed`]).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gitpoulpi_config::{set_list_in_file, Config, ConfigPaths, Integration};
use gitpoulpi_hosting::trust::{self, CertInfo, TlsMode, TlsRecord};
use gitpoulpi_hosting::{Account, TrustGate, TrustProblem, TrustSubject};
use gitpoulpi_i18n::msg::trust_dialog as msg;
use gitpoulpi_secrets::{CredentialHelperTokens, TokenStore};

/// What an answer does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Disconnect,
    Trust,
    Cancel,
}

/// An answer that changes something (a Cancel never leaves the dialog).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub problem: TrustProblem,
    pub choice: Choice,
}

/// How a body line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Heading,
    Muted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub tone: Tone,
}

fn line(text: impl Into<String>, tone: Tone) -> Line {
    Line {
        text: text.into(),
        tone,
    }
}

/// The answers offered for `problem`, in the order they are numbered. An
/// integration can be disconnected; an AI key profile has no token here to
/// delete, and a check that only knows a host can only be cancelled.
pub fn choices(problem: &TrustProblem) -> Vec<Choice> {
    match problem.subject() {
        TrustSubject::Integration(_) => vec![Choice::Disconnect, Choice::Trust, Choice::Cancel],
        TrustSubject::Ai(_) => vec![Choice::Trust, Choice::Cancel],
        TrustSubject::Host(_) => vec![Choice::Cancel],
    }
}

/// The text of the "Trust ..." answer for this kind of change.
pub fn trust_label(problem: &TrustProblem) -> &'static str {
    match problem {
        TrustProblem::OriginChanged { .. } => msg::ANSWER_TRUST_ORIGIN.get(),
        TrustProblem::AccountChanged { .. } => msg::ANSWER_TRUST_ACCOUNT.get(),
        TrustProblem::UntrustedCertificate { .. } | TrustProblem::CertificateChanged { .. } => {
            msg::ANSWER_TRUST_CERT.get()
        }
        TrustProblem::PlainHttp { .. } => msg::ANSWER_ALLOW_HTTP.get(),
    }
}

/// The label of one answer.
pub fn label(problem: &TrustProblem, choice: Choice) -> String {
    match choice {
        Choice::Disconnect => msg::ANSWER_DISCONNECT.get().to_string(),
        Choice::Trust => trust_label(problem).to_string(),
        Choice::Cancel => msg::ANSWER_CANCEL.get().to_string(),
    }
}

/// How the frontend measures and breaks text (terminal cells, pixels...).
pub struct Metrics<'a> {
    /// Breaks a text into lines of at most the given width.
    pub wrap: &'a dyn Fn(&str, usize) -> Vec<String>,
    /// The width of a text.
    pub width: &'a dyn Fn(&str) -> usize,
}

/// `text` cut into lines of at most `width` columns.
fn wrapped(text: &str, width: usize, tone: Tone, m: &Metrics<'_>, out: &mut Vec<Line>) {
    for l in (m.wrap)(text, width) {
        out.push(line(l, tone));
    }
}

/// One `label  value` pair, the value wrapped under itself.
fn field(
    label: &str,
    value: &str,
    label_w: usize,
    width: usize,
    m: &Metrics<'_>,
    out: &mut Vec<Line>,
) {
    let value = if value.is_empty() {
        msg::CERT_UNKNOWN.get()
    } else {
        value
    };
    let room = width.saturating_sub(label_w + 4).max(8);
    for (i, part) in (m.wrap)(value, room).into_iter().enumerate() {
        let head = if i == 0 {
            format!("{label:<label_w$}")
        } else {
            " ".repeat(label_w)
        };
        out.push(line(format!("  {head}  {part}"), Tone::Plain));
    }
}

/// A certificate as a small table: its key fingerprint in groups of four,
/// subject, issuer and validity.
fn certificate(title: &str, cert: &CertInfo, width: usize, m: &Metrics<'_>, out: &mut Vec<Line>) {
    out.push(line(title, Tone::Heading));
    let labels = [
        msg::CERT_FINGERPRINT.get(),
        msg::CERT_SUBJECT.get(),
        msg::CERT_ISSUER.get(),
        msg::CERT_VALID_FROM.get(),
        msg::CERT_VALID_TO.get(),
    ];
    let label_w = labels.iter().map(|l| (m.width)(l)).max().unwrap_or(0);
    let values = [
        cert.grouped(),
        cert.subject.clone(),
        cert.issuer.clone(),
        cert.not_before.clone(),
        cert.not_after.clone(),
    ];
    for (label, value) in labels.iter().zip(values.iter()) {
        field(label, value, label_w, width, m, out);
    }
}

/// The body for `problem`, wrapped to `width` columns.
pub fn lines(problem: &TrustProblem, width: usize, m: &Metrics<'_>) -> Vec<Line> {
    let name = problem.subject().name();
    let mut out = Vec::new();
    match problem {
        TrustProblem::OriginChanged { old, new, .. } => {
            wrapped(
                &msg::origin_changed(name, new, old),
                width,
                Tone::Plain,
                m,
                &mut out,
            );
        }
        TrustProblem::AccountChanged { old, new, .. } => {
            wrapped(&msg::account_changed(name), width, Tone::Plain, m, &mut out);
            out.push(line("", Tone::Plain));
            wrapped(
                &msg::account_was(&old.login, &old.id),
                width,
                Tone::Muted,
                m,
                &mut out,
            );
            wrapped(
                &msg::account_now(&new.login, &new.id),
                width,
                Tone::Plain,
                m,
                &mut out,
            );
        }
        TrustProblem::UntrustedCertificate { new, .. } => {
            wrapped(&msg::cert_untrusted(name), width, Tone::Plain, m, &mut out);
            out.push(line("", Tone::Plain));
            certificate(msg::CERT_NOW.get(), new, width, m, &mut out);
        }
        TrustProblem::CertificateChanged { old, new, .. } => {
            wrapped(&msg::cert_changed(name), width, Tone::Plain, m, &mut out);
            out.push(line("", Tone::Plain));
            certificate(msg::CERT_BEFORE.get(), old, width, m, &mut out);
            out.push(line("", Tone::Plain));
            certificate(msg::CERT_NOW.get(), new, width, m, &mut out);
        }
        TrustProblem::PlainHttp { origin, .. } => {
            wrapped(
                &msg::plain_http(name, origin),
                width,
                Tone::Plain,
                m,
                &mut out,
            );
        }
    }
    out
}

/// Set when a background answer rewrote the profile list.
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Whether the profile list changed under an open Settings page since the
/// last call.
pub fn take_changed() -> bool {
    CHANGED.swap(false, Ordering::SeqCst)
}

/// What a frontend does after an answer was performed.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Applied {
    /// The status line.
    pub message: Option<String>,
    /// A changed address was trusted: open the re-enter-the-token step of
    /// this integration.
    pub retoken: Option<String>,
    /// The profile list may have changed: re-read it if it is on screen.
    pub reload: bool,
}

/// Performs `outcome` against the real config directory. `report` gets the
/// failure of a background token delete (the frontend's problem log).
pub fn apply(outcome: &Outcome, report: Arc<dyn Fn(String) + Send + Sync>) -> Applied {
    let Some(paths) = ConfigPaths::discover() else {
        return Applied::default();
    };
    apply_in(&paths, outcome, report)
}

/// [`apply`] over an explicit config directory (the tests' own).
pub fn apply_in(
    paths: &ConfigPaths,
    outcome: &Outcome,
    report: Arc<dyn Fn(String) + Send + Sync>,
) -> Applied {
    let gate = TrustGate::load(paths);
    let mut applied = Applied::default();
    match outcome.problem.subject().clone() {
        TrustSubject::Integration(id) => {
            let config = Config::load(&paths.config_file()).unwrap_or_default();
            let Some(integration) = config.integrations.iter().find(|i| i.id == id).cloned() else {
                applied.message = Some(msg::no_integration(&id));
                return applied;
            };
            match outcome.choice {
                Choice::Disconnect => {
                    applied.message = Some(msg::disconnecting(&id));
                    disconnect(paths.clone(), integration, report);
                }
                Choice::Trust => {
                    let (said, accepted) = trust_integration(&gate, &outcome.problem, &integration);
                    applied.message = Some(said);
                    let origin_change =
                        matches!(outcome.problem, TrustProblem::OriginChanged { .. });
                    if origin_change && accepted {
                        applied.retoken = Some(id);
                    } else {
                        applied.reload = true;
                    }
                }
                Choice::Cancel => {}
            }
        }
        TrustSubject::Ai(profile) => {
            if outcome.choice == Choice::Trust {
                applied.message = Some(trust_ai(&gate, &outcome.problem, &profile));
            }
        }
        TrustSubject::Host(_) => {}
    }
    applied
}

fn disconnect(
    paths: ConfigPaths,
    integration: Integration,
    report: Arc<dyn Fn(String) + Send + Sync>,
) {
    std::thread::spawn(move || {
        let tokens = CredentialHelperTokens::new();
        if let Err(err) = tokens.delete(&integration.token_ref) {
            report(err.to_string());
            return;
        }
        let file = paths.config_file();
        if let Ok(config) = Config::load(&file) {
            let mut list = config.integrations;
            if let Some(entry) = list.iter_mut().find(|i| i.id == integration.id) {
                entry.user = None;
            }
            let _ = set_list_in_file(&file, "integrations", &list);
        }
        trust::forget(&paths, &integration);
        CHANGED.store(true, Ordering::SeqCst);
        crate::redraw::poke();
    });
}

/// The current address of `integration` must still be the one the dialog
/// showed: a change since then is a new question. Returns the status line and
/// whether something was accepted.
fn trust_integration(
    gate: &TrustGate,
    problem: &TrustProblem,
    integration: &Integration,
) -> (String, bool) {
    let id = integration.id.as_str();
    let done = match problem {
        TrustProblem::OriginChanged { new, .. } => {
            let current = trust::integration_origin(integration).ok();
            if current.as_deref() != Some(new.as_str()) {
                return (msg::changed_again(id), false);
            }
            gate.trust_origin(integration)
                .map(|()| msg::trusted_origin(id))
        }
        TrustProblem::AccountChanged { new, .. } => gate
            .trust_account(
                integration,
                &Account {
                    login: new.login.clone(),
                    id: new.id.clone(),
                },
            )
            .map(|()| msg::trusted_account(id)),
        TrustProblem::UntrustedCertificate { new, .. }
        | TrustProblem::CertificateChanged { new, .. } => {
            let mode = gate
                .record_of(id)
                .and_then(|r| r.tls.map(|t| t.mode))
                .unwrap_or(TlsMode::Tofu);
            gate.trust_certificate(integration, new, mode)
                .map(|()| msg::trusted_cert(id))
        }
        TrustProblem::PlainHttp { .. } => gate
            .set_allow_plain_http(integration, true)
            .map(|()| msg::allowed_http(id)),
    };
    match done {
        Ok(said) => (said, true),
        Err(e) => (e.to_string(), false),
    }
}

/// The same answers for an API-key AI profile (bound to the origin of its
/// base URL).
fn trust_ai(gate: &TrustGate, problem: &TrustProblem, profile: &str) -> String {
    let origin = match gate.ai_record_of(profile) {
        Some(r) => r.origin,
        None => problem.new_text(),
    };
    let done = match problem {
        TrustProblem::OriginChanged { new, .. } => gate
            .trust_ai_origin(profile, new)
            .map(|()| msg::trusted_origin(profile)),
        TrustProblem::PlainHttp { origin: url, .. } => gate
            .update_ai_record(profile, url, |r| r.allow_plain_http = true)
            .map(|()| msg::allowed_http(profile)),
        TrustProblem::UntrustedCertificate { new, .. }
        | TrustProblem::CertificateChanged { new, .. } => gate
            .update_ai_record(profile, &origin, |r| r.tls = Some(pin(new, r.tls.as_ref())))
            .map(|()| msg::trusted_cert(profile)),
        TrustProblem::AccountChanged { .. } => Ok(String::new()),
    };
    done.unwrap_or_else(|e| e.to_string())
}

fn pin(cert: &CertInfo, old: Option<&TlsRecord>) -> TlsRecord {
    TlsRecord {
        mode: old.map_or(TlsMode::Tofu, |t| t.mode),
        cert: cert.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_config::IntegrationKind;

    fn origin(name: &str, new: &str) -> TrustProblem {
        TrustProblem::OriginChanged {
            subject: TrustSubject::Integration(name.into()),
            old: "https://old.example.com".into(),
            new: new.into(),
        }
    }

    fn cert(seed: &str) -> CertInfo {
        CertInfo {
            spki_sha256: seed.repeat(16 / seed.len()).repeat(4)[..64].to_string(),
            subject: "CN=git.example.com".into(),
            issuer: "CN=Example CA".into(),
            not_before: "2026-01-01".into(),
            not_after: "2027-01-01".into(),
        }
    }

    fn setup(url: &str) -> (tempfile::TempDir, ConfigPaths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths::for_dir(dir.path());
        let integration = Integration::new("work", IntegrationKind::GitlabSelfManaged, url);
        set_list_in_file(
            &paths.config_file(),
            "integrations",
            std::slice::from_ref(&integration),
        )
        .unwrap();
        (dir, paths)
    }

    fn answer(paths: &ConfigPaths, problem: TrustProblem, choice: Choice) -> Applied {
        apply_in(paths, &Outcome { problem, choice }, Arc::new(|_| {}))
    }

    #[test]
    fn the_answers_follow_the_subject() {
        assert_eq!(
            choices(&origin("work", "https://x")),
            vec![Choice::Disconnect, Choice::Trust, Choice::Cancel]
        );
        let ai = TrustProblem::PlainHttp {
            subject: TrustSubject::Ai("p".into()),
            origin: "http://x".into(),
        };
        assert_eq!(choices(&ai), vec![Choice::Trust, Choice::Cancel]);
    }

    #[test]
    fn a_certificate_is_a_table_of_five_fields() {
        let wrap = |t: &str, _: usize| vec![t.to_string()];
        let width = |t: &str| t.chars().count();
        let problem = TrustProblem::UntrustedCertificate {
            subject: TrustSubject::Integration("work".into()),
            new: Box::new(cert("ab12")),
        };
        let out = lines(
            &problem,
            80,
            &Metrics {
                wrap: &wrap,
                width: &width,
            },
        );
        assert_eq!(out.iter().filter(|l| l.tone == Tone::Heading).count(), 1);
        assert!(out.iter().any(|l| l.text.contains("CN=Example CA")));
    }

    #[test]
    fn trusting_an_account_records_it() {
        let (_dir, paths) = setup("https://git.example.com");
        let applied = answer(
            &paths,
            TrustProblem::AccountChanged {
                subject: TrustSubject::Integration("work".into()),
                old: Box::default(),
                new: Box::new(Account {
                    login: "new".into(),
                    id: "42".into(),
                }),
            },
            Choice::Trust,
        );
        assert_eq!(
            applied.message.as_deref(),
            Some("work: the new account is trusted.")
        );
        assert!(applied.reload && applied.retoken.is_none());
        let record = TrustGate::load(&paths).record_of("work").unwrap();
        assert_eq!(
            (record.account_id.as_str(), record.account_login.as_str()),
            ("42", "new")
        );
    }

    #[test]
    fn trusting_a_certificate_pins_it_and_trusting_plain_http_allows_it() {
        let (_dir, paths) = setup("http://git.example.com");
        answer(
            &paths,
            TrustProblem::UntrustedCertificate {
                subject: TrustSubject::Integration("work".into()),
                new: Box::new(cert("ef56")),
            },
            Choice::Trust,
        );
        let record = TrustGate::load(&paths).record_of("work").unwrap();
        assert_eq!(
            record.tls.as_ref().unwrap().cert.spki_sha256,
            cert("ef56").spki_sha256
        );
        assert_eq!(record.tls.unwrap().mode, TlsMode::Tofu);
        let applied = answer(
            &paths,
            TrustProblem::PlainHttp {
                subject: TrustSubject::Integration("work".into()),
                origin: "http://git.example.com".into(),
            },
            Choice::Trust,
        );
        assert_eq!(
            applied.message.as_deref(),
            Some("work: plain http is allowed.")
        );
        assert!(
            TrustGate::load(&paths)
                .record_of("work")
                .unwrap()
                .allow_plain_http
        );
    }

    #[test]
    fn an_accepted_new_address_asks_for_the_token_again() {
        let (_dir, paths) = setup("https://second.example.com");
        let applied = answer(
            &paths,
            origin("work", "https://second.example.com"),
            Choice::Trust,
        );
        assert_eq!(applied.retoken.as_deref(), Some("work"));
        assert!(!applied.reload);
    }

    #[test]
    fn an_address_that_changed_again_is_not_trusted() {
        let (_dir, paths) = setup("https://third.example.com");
        let applied = answer(
            &paths,
            origin("work", "https://second.example.com"),
            Choice::Trust,
        );
        assert_eq!(
            applied.message.as_deref(),
            Some("work changed again: nothing was trusted. Review it again.")
        );
        assert!(TrustGate::load(&paths).record_of("work").is_none());
    }

    #[test]
    fn an_integration_that_is_gone_says_so() {
        let (_dir, paths) = setup("https://git.example.com");
        let applied = answer(
            &paths,
            origin("missing", "https://x.example.com"),
            Choice::Trust,
        );
        assert_eq!(
            applied.message.as_deref(),
            Some("missing is no longer in the configuration.")
        );
    }

    #[test]
    fn trusting_an_ai_profile_origin_records_it() {
        let (_dir, paths) = setup("https://git.example.com");
        let applied = answer(
            &paths,
            TrustProblem::OriginChanged {
                subject: TrustSubject::Ai("openai".into()),
                old: "https://api.openai.com".into(),
                new: "https://proxy.example.com".into(),
            },
            Choice::Trust,
        );
        assert_eq!(
            applied.message.as_deref(),
            Some("openai: the new address is trusted.")
        );
        let record = TrustGate::load(&paths).ai_record_of("openai").unwrap();
        assert_eq!(record.origin, "https://proxy.example.com");
    }
}
