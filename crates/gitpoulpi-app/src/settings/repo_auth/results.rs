//! The lines of the connection test's results panel: per remote, the fetch
//! and the push check as ok or failed, the identity that answered (the SSH
//! key the server accepted, or the account whose token was accepted), the
//! duration, and for a failure the friendly reading.

use gitpoulpi_core::domain::{RemoteAccessReport, RemoteIdentity};
use gitpoulpi_core::failure::ErrorDetail;
use gitpoulpi_i18n::msg::repo_auth as t;

/// How a line of the panel is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Heading,
    Normal,
    Muted,
    Good,
    Bad,
    /// A command, shown verbatim.
    Command,
}

/// One line of a panel.
pub type Line = (LineKind, String);

/// The friendly reading of a failure: a summary and a hint, when the failure
/// has one (a frontend passes `gitpoulpi_link::friendly::wording` over the
/// detail's kind and stderr).
pub type Reading<'a> = &'a dyn Fn(&ErrorDetail) -> Option<(String, String)>;

/// One check's line and, for a failure, the reading under it.
fn check_lines(op: &str, report: Option<&RemoteAccessReport>, reading: Reading) -> Vec<Line> {
    let Some(r) = report else {
        return Vec::new();
    };
    let mut extra = Vec::new();
    if r.ok {
        extra.push(t::result_branches(r.ref_count as u64));
    }
    extra.push(t::result_ms(r.duration_ms));
    if r.ok {
        if let Some(key) = &r.ssh_accepted_key {
            extra.push(t::result_accepted_key(key));
        } else if let Some(who) = &r.accepted_identity {
            extra.push(t::result_accepted_account(who));
        } else {
            extra.push(t::RESULT_SYSTEM.get().to_string());
        }
    }
    let extra = extra.join(", ");
    if r.ok {
        return vec![(LineKind::Good, t::result_ok(op, extra))];
    }
    let mut out = vec![(LineKind::Bad, t::result_failed(op, extra))];
    if let Some(detail) = &r.error {
        match reading(detail) {
            Some((summary, hint)) => {
                out.push((LineKind::Normal, t::result_reason(summary)));
                out.push((LineKind::Muted, t::result_reason(hint)));
            }
            None => {
                if let Some(line) = detail.stderr.lines().rev().find(|l| !l.trim().is_empty()) {
                    out.push((LineKind::Normal, t::result_reason(line.trim())));
                }
            }
        }
    }
    out
}

/// The panel's lines for both checks.
pub fn lines(
    identities: &[RemoteIdentity],
    fetch: &[RemoteAccessReport],
    push: &[RemoteAccessReport],
    reading: Reading,
) -> Vec<Line> {
    let mut out = vec![
        (LineKind::Muted, t::RESULT_SAVED_NOTE.get().to_string()),
        (LineKind::Normal, String::new()),
    ];
    let mut names: Vec<&str> = Vec::new();
    for r in fetch.iter().chain(push) {
        if !names.contains(&r.remote.as_str()) {
            names.push(&r.remote);
        }
    }
    if names.is_empty() {
        out.push((LineKind::Normal, t::RESULT_NONE.get().to_string()));
        return out;
    }
    let fetch_op = t::RESULTS_FETCH.get();
    let push_op = t::RESULTS_PUSH.get();
    for name in names {
        let first = fetch
            .iter()
            .chain(push)
            .find(|r| r.remote == name)
            .map(|r| format!("{:?}", r.transport).to_ascii_lowercase())
            .unwrap_or_default();
        let who = identities
            .iter()
            .find(|i| i.remote == name)
            .map_or("?", |i| i.identity.as_str());
        out.push((LineKind::Heading, t::results_remote(name, first, who)));
        out.extend(check_lines(
            fetch_op,
            fetch.iter().find(|r| r.remote == name),
            reading,
        ));
        out.extend(check_lines(
            push_op,
            push.iter().find(|r| r.remote == name),
            reading,
        ));
        out.push((LineKind::Normal, String::new()));
    }
    out
}

/// The panel when the test itself could not run.
pub fn error_lines(why: &str) -> Vec<Line> {
    vec![(LineKind::Bad, t::result_error(why))]
}
