//! `Integrations: Review security check`: the integration security check, one question at a time.
//!
//! A saved token is only sent where it was trusted: `gitpoulpi_hosting::trust` refuses a client whose
//! address, account or certificate changed and queues the refusal. This is what asks the person, with the
//! same words and the same three answers as the terminal UI's dialog: **Disconnect** (deletes the saved
//! token and what was cached from it), **Trust** the new address, account or certificate, **Cancel**
//! (nothing changes; the check is remembered for the next review). No answer is highlighted before an
//! arrow key or a digit, so a stray Enter never accepts a change. Escape and the close control cancel.
//!
//! The wording of each kind of change and what an answer writes (to `trust.toml`, through the same
//! `TrustGate` doors the CLI's `integrations trust` uses) restate the terminal UI's `trust_dialog` module;
//! see the extraction requests (a shared `gitpoulpi_link::trust_review`).

use std::sync::Mutex;

use gitpoulpi_config::{set_list_in_file, Config, ConfigPaths, Integration};
use gitpoulpi_hosting::trust::{self, CertInfo, TlsMode, TlsRecord};
use gitpoulpi_hosting::{Account, TrustGate, TrustProblem, TrustSubject};
use gitpoulpi_i18n::msg::trust_dialog as msg;
use gitpoulpi_secrets::{CredentialHelperTokens, TokenStore};
use gpui_kit::{App, AppContext as _, Window};

use crate::commands::status;
use crate::dialogs::{self, Choice as Answer, Spec};

/// What an answer does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Disconnect,
    Trust,
    Cancel,
}

/// The checks that were cancelled, kept for the next review (they are not asked again by themselves).
static SNOOZED: Mutex<Vec<TrustProblem>> = Mutex::new(Vec::new());

fn snoozed() -> std::sync::MutexGuard<'static, Vec<TrustProblem>> {
    SNOOZED.lock().unwrap_or_else(|p| p.into_inner())
}

fn same_question(a: &TrustProblem, b: &TrustProblem) -> bool {
    a.subject() == b.subject() && a.change() == b.change()
}

/// The answers offered for `problem`, in the order they are numbered. An integration can be
/// disconnected; an AI key profile has no token here to delete, and a check that only knows a host can
/// only be cancelled.
pub fn choices(problem: &TrustProblem) -> Vec<Choice> {
    match problem.subject() {
        TrustSubject::Integration(_) => vec![Choice::Disconnect, Choice::Trust, Choice::Cancel],
        TrustSubject::Ai(_) => vec![Choice::Trust, Choice::Cancel],
        TrustSubject::Host(_) => vec![Choice::Cancel],
    }
}

fn trust_label(problem: &TrustProblem) -> &'static str {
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

fn certificate(title: &str, cert: &CertInfo, out: &mut Vec<String>) {
    out.push(title.to_string());
    let value = |v: &str| {
        if v.is_empty() {
            msg::CERT_UNKNOWN.get().to_string()
        } else {
            v.to_string()
        }
    };
    for (label, v) in [
        (msg::CERT_FINGERPRINT.get(), cert.grouped()),
        (msg::CERT_SUBJECT.get(), cert.subject.clone()),
        (msg::CERT_ISSUER.get(), cert.issuer.clone()),
        (msg::CERT_VALID_FROM.get(), cert.not_before.clone()),
        (msg::CERT_VALID_TO.get(), cert.not_after.clone()),
    ] {
        out.push(format!("  {label}: {}", value(&v)));
    }
}

/// What the dialog says for `problem`, one line each.
pub fn lines(problem: &TrustProblem) -> Vec<String> {
    let name = problem.subject().name();
    let mut out = Vec::new();
    match problem {
        TrustProblem::OriginChanged { old, new, .. } => {
            out.push(msg::origin_changed(name, new, old));
        }
        TrustProblem::AccountChanged { old, new, .. } => {
            out.push(msg::account_changed(name));
            out.push(msg::account_was(&old.login, &old.id));
            out.push(msg::account_now(&new.login, &new.id));
        }
        TrustProblem::UntrustedCertificate { new, .. } => {
            out.push(msg::cert_untrusted(name));
            certificate(msg::CERT_NOW.get(), new, &mut out);
        }
        TrustProblem::CertificateChanged { old, new, .. } => {
            out.push(msg::cert_changed(name));
            certificate(msg::CERT_BEFORE.get(), old, &mut out);
            certificate(msg::CERT_NOW.get(), new, &mut out);
        }
        TrustProblem::PlainHttp { origin, .. } => out.push(msg::plain_http(name, origin)),
    }
    out
}

/// The dialog's texts for the first of `queue`.
pub fn spec_of(queue: &[TrustProblem]) -> Option<Spec> {
    let problem = queue.first()?;
    let mut body = lines(problem);
    if queue.len() > 1 {
        body.push(msg::more_waiting(queue.len() - 1));
    }
    Some(Spec {
        title: msg::TITLE.get().to_string(),
        lines: body,
        choices: choices(problem)
            .into_iter()
            .map(|c| match c {
                Choice::Disconnect => Answer::destructive(label(problem, c)),
                _ => Answer::new(label(problem, c)),
            })
            .collect(),
        hint: msg::HINT.get().to_string(),
        highlight_first: false,
        yes_no_keys: false,
    })
}

/// Everything waiting: the cancelled checks, then the ones the hosting tasks queued since; one per
/// subject and kind, the newest wins. Taking them empties the cancelled list (the review asks them all).
pub fn collect(pending: Vec<TrustProblem>) -> Vec<TrustProblem> {
    let mut queue = std::mem::take(&mut *snoozed());
    for problem in pending {
        match queue.iter().position(|p| same_question(p, &problem)) {
            Some(at) => queue[at] = problem,
            None => queue.push(problem),
        }
    }
    queue
}

/// `Integrations: Review security check`. The status line says so when nothing waits.
pub fn review(window: &mut Window, cx: &mut App) {
    let queue = collect(trust::take_pending());
    if queue.is_empty() {
        status::set(cx, msg::NONE_WAITING.get());
        return;
    }
    ask(queue, window, cx);
}

/// Asks the first check of `queue`; what is answered or cancelled leaves the queue, then the next one is
/// asked.
pub fn ask(queue: Vec<TrustProblem>, window: &mut Window, cx: &mut App) {
    let Some(spec) = spec_of(&queue) else {
        return;
    };
    let handle = window.window_handle();
    let paths = crate::prefs::PrefsStore::get(cx).paths().cloned();
    let (for_answer, for_dismiss) = (queue.clone(), queue);
    dialogs::open(
        window,
        cx,
        spec,
        move |ix, cx| {
            let mut rest = for_answer;
            let problem = rest.remove(0);
            let choice = choices(&problem).get(ix).copied().unwrap_or(Choice::Cancel);
            match choice {
                Choice::Cancel => snoozed().push(problem),
                choice => {
                    if let Some(paths) = &paths {
                        let said = apply(paths, &problem, choice);
                        status::set(cx, said);
                    }
                }
            }
            if !rest.is_empty() {
                // After this callback: it runs inside the window's own update.
                cx.spawn(async move |cx| {
                    let _ = cx.update_window(handle, |_, window, cx| ask(rest, window, cx));
                })
                .detach();
            }
        },
        move || {
            // Escape, the cross or a click outside: the same as Cancel, and the rest waits for the next review.
            let mut rest = for_dismiss;
            let first = rest.remove(0);
            let mut snoozed = snoozed();
            snoozed.push(first);
            snoozed.extend(rest);
        },
    );
}

/// Performs `choice` for `problem` against the config directory in `paths`; the status line's text.
pub fn apply(paths: &ConfigPaths, problem: &TrustProblem, choice: Choice) -> String {
    let gate = TrustGate::load(paths);
    match problem.subject().clone() {
        TrustSubject::Integration(id) => {
            let config = Config::load(&paths.config_file()).unwrap_or_default();
            let Some(integration) = config.integrations.iter().find(|i| i.id == id).cloned() else {
                return msg::no_integration(&id);
            };
            match choice {
                Choice::Disconnect => {
                    disconnect(paths.clone(), integration);
                    msg::disconnecting(&id)
                }
                Choice::Trust => {
                    let (said, accepted) = trust_integration(&gate, problem, &integration);
                    let origin = matches!(problem, TrustProblem::OriginChanged { .. });
                    if origin && accepted {
                        format!("{said} {}", msg::TOKEN_RETYPE_HINT.get())
                    } else {
                        said
                    }
                }
                Choice::Cancel => String::new(),
            }
        }
        TrustSubject::Ai(profile) => {
            if choice == Choice::Trust {
                trust_ai(&gate, problem, &profile)
            } else {
                String::new()
            }
        }
        TrustSubject::Host(_) => String::new(),
    }
}

/// Deletes the saved token (a credential helper subprocess, so on a thread of its own), clears the
/// profile's user and forgets what was trusted and cached.
fn disconnect(paths: ConfigPaths, integration: Integration) {
    std::thread::spawn(move || {
        let tokens = CredentialHelperTokens::new();
        if tokens.delete(&integration.token_ref).is_err() {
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
    });
}

/// The current address of `integration` must still be the one the dialog showed: a change since then is a
/// new question. Returns the status line and whether something was accepted.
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

/// The same answers for an API-key AI profile (bound to the origin of its base URL).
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

/// The cancelled checks (tests).
pub fn snoozed_count() -> usize {
    snoozed().len()
}

/// Forgets the cancelled checks (tests).
pub fn reset() {
    snoozed().clear();
}
