//! The lines of the connection test's results panel
//! (`gitpoulpi_app::settings::repo_auth::results`), with the friendly reading
//! of a failure this window uses.

use gitpoulpi_app::settings::repo_auth::results as shared;
use gitpoulpi_core::domain::{RemoteAccessReport, RemoteIdentity};

use super::panes::Kind;

/// The panel's lines for both checks.
pub(super) fn lines(
    identities: &[RemoteIdentity],
    fetch: &[RemoteAccessReport],
    push: &[RemoteAccessReport],
) -> Vec<(Kind, String)> {
    shared::lines(identities, fetch, push, &|detail| {
        crate::activity_log::friendly::wording(detail.kind(), &detail.stderr)
    })
}

/// The panel when the test itself could not run.
pub(super) fn error_lines(why: &str) -> Vec<(Kind, String)> {
    shared::error_lines(why)
}
