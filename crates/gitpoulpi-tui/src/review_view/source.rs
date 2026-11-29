//! Where the review view gets the request's code from: the shared source in
//! `gitpoulpi-link` (a clone through the daemon, or the host's API).

pub(super) use gitpoulpi_link::review_source::{ApiCode, CodeSource, Pending};
