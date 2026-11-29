//! What the repository's host protects, for the history rewrite workbench
//! (S23). The lookup itself is `gitpoulpi_link::rewrite_host`; this only hands
//! it what this window knows about the repository.

use crate::rewrite_view::HostHandle;

use super::*;

impl HostingUi {
    /// The host of this repository, and (when it is linked) the lookup of
    /// its protected branches on its own thread, answering once. The outer
    /// `None`: the repository has not been read yet, ask again; the inner
    /// one: no host can be named.
    pub(crate) fn rewrite_host(&self) -> Option<Option<HostHandle>> {
        let inputs = self.inputs.as_ref()?;
        let integrations = (self.integrations)();
        let link = self
            .pulls_source
            .as_ref()
            .or(self.issues_source.as_ref())
            .map(|s| (s.integration.as_str(), s.project.as_str()));
        Some(gitpoulpi_link::rewrite_host::locate_host(
            gitpoulpi_link::rewrite_host::HostQuery {
                remotes: &inputs.remotes,
                integrations: &integrations,
                link,
                pinned: self.override_id.as_deref(),
                factory: self.factory.clone(),
            },
        ))
    }
}
