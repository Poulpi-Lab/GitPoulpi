//! What the repository's host protects, for the history rewrite workbench
//! (S23). Hosting is opt-in per repository: the host is asked only when the
//! user linked the repository (a pulls or issues source, or a pinned
//! profile); an unlinked repository still gets the how-to's settings links,
//! built from its remote's URL, and no request is made for it.

use std::sync::mpsc;

use gitpoulpi_core::domain::rewrite::HostProtection;

/// What a window learned about the repository's host.
pub struct HostHandle {
    /// The host and its settings pages (nothing asked yet).
    pub base: HostProtection,
    /// The answer of the lookup, when the repository is linked.
    pub answer: Option<mpsc::Receiver<HostProtection>>,
}

/// What a frontend knows about the repository when it asks for its host.
#[cfg(feature = "hosting")]
pub struct HostQuery<'a> {
    pub remotes: &'a [gitpoulpi_hosting::ResolveRemote],
    pub integrations: &'a [gitpoulpi_config::Integration],
    /// The saved pulls or issues source: profile id and project.
    pub link: Option<(&'a str, &'a str)>,
    /// The repository's pinned profile.
    pub pinned: Option<&'a str>,
    pub factory: Option<std::sync::Arc<dyn crate::hosting_task::ClientFactory>>,
}

/// The host of the repository, and (when it is linked) the lookup of its
/// protected branches on its own thread, answering once. `None`: no host can
/// be named.
#[cfg(feature = "hosting")]
pub fn locate_host(query: HostQuery<'_>) -> Option<HostHandle> {
    use crate::redraw::NotifySend as _;

    let located = gitpoulpi_hosting::protection::locate(
        query.remotes,
        query.integrations,
        query.link,
        query.pinned,
        None,
    )?;
    let base = located.protection(None);
    let (Some(factory), Some(integration), true) =
        (query.factory, located.integration.clone(), located.linked)
    else {
        return Some(HostHandle { base, answer: None });
    };
    let integrations = query.integrations.to_vec();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let answer = (|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            let client = factory
                .client(&integration, &integrations)
                .map_err(|e| gitpoulpi_hosting::protection::unknown_reason(&e))?;
            Ok::<_, String>(runtime.block_on(gitpoulpi_hosting::protection::lookup(
                &*client,
                &located.project,
            )))
        })();
        let lookup =
            answer.unwrap_or_else(gitpoulpi_hosting::protection::ProtectionLookup::Unknown);
        let _ = tx.send_notify(located.protection(Some(lookup)));
    });
    Some(HostHandle {
        base,
        answer: Some(rx),
    })
}
