//! What the repository's host protects, for the history-rewrite workbench (restated from the terminal
//! UI's `hosting_ui::rewrite_host`). Hosting is opt-in per repository: the host is asked only when the
//! user linked the repository (a pulls or issues source, or a pinned profile); an unlinked repository
//! still gets the how-to's settings links, built from its remote's URL, and no request is made for it.

use std::sync::mpsc;
use std::sync::Arc;

use gitpoulpi_config::Integration;
use gitpoulpi_core::domain::rewrite::HostProtection;
use gitpoulpi_hosting::protection::{locate, lookup, unknown_reason, Located, ProtectionLookup};
use gitpoulpi_link::hosting_task::ClientFactory;

use super::HostingUi;

/// What the workbench is given about the host.
pub struct HostWish {
    /// The host and its settings pages (nothing asked yet).
    pub base: HostProtection,
    /// What the lookup needs, for a linked repository.
    pub ask: Option<Ask>,
}

/// The lookup of the protected branches of a linked repository.
pub struct Ask {
    factory: Arc<dyn ClientFactory>,
    integration: Integration,
    all: Vec<Integration>,
    located: Located,
}

impl Ask {
    /// Runs the lookup on a thread of its own (an HTTP request needs a runtime of its own, and the render
    /// thread never waits); the answer arrives once on the channel.
    pub fn start(self) -> mpsc::Receiver<HostProtection> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let answer = (|| {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())?;
                let client = self
                    .factory
                    .client(&self.integration, &self.all)
                    .map_err(|e| unknown_reason(&e))?;
                Ok::<_, String>(runtime.block_on(lookup(&*client, &self.located.project)))
            })();
            let found = answer.unwrap_or_else(ProtectionLookup::Unknown);
            let _ = tx.send(self.located.protection(Some(found)));
        });
        rx
    }
}

impl HostingUi {
    /// The host of this repository. The outer `None`: the repository has not been read yet, ask again;
    /// the inner one: no host can be named.
    pub fn rewrite_host(&self) -> Option<Option<HostWish>> {
        let inputs = self.inputs.as_ref()?;
        let integrations = self.profiles();
        let link = self
            .pulls_source
            .as_ref()
            .or(self.issues_source.as_ref())
            .map(|s| (s.integration.as_str(), s.project.as_str()));
        let Some(located) = locate(
            &inputs.remotes,
            &integrations,
            link,
            self.override_id.as_deref(),
            None,
        ) else {
            return Some(None);
        };
        let base = located.protection(None);
        let ask = match (&located.integration, located.linked) {
            (Some(integration), true) => Some(Ask {
                factory: self.factory.clone(),
                integration: integration.clone(),
                all: integrations,
                located,
            }),
            _ => None,
        };
        Some(Some(HostWish { base, ask }))
    }
}
