//! "Copy link to branch / to commit on remote": the clipboard side. The URL
//! building lives in `gitpoulpi_link::remote_links`.

use super::*;

use gitpoulpi_core::domain::Remote;
use gitpoulpi_i18n::msg::remotes as msg;
pub(crate) use gitpoulpi_link::remote_links::{pick_remote, remote_link_url_for, LinkTarget};

/// The browser URL of `target` on `remote`, or why there is none.
pub(crate) fn remote_link_url(
    target: &LinkTarget,
    remote: &Remote,
    integrations: &[gitpoulpi_hosting::Integration],
) -> Result<String, String> {
    remote_link_url_for(
        target,
        remote,
        crate::pull_request::matching_integration(remote, integrations),
    )
}

/// Puts the link on the clipboard; always returns the status-line text.
pub(crate) fn copy_remote_link(
    target: &LinkTarget,
    remotes: &[Remote],
    preferred_remote: Option<&str>,
    clipboard: &mut clipboard::Clipboard,
) -> String {
    let Some(remote) = pick_remote(remotes, preferred_remote) else {
        return msg::NO_REMOTE.get().into();
    };
    match remote_link_url(target, remote, &crate::pull_request::load_integrations()) {
        Ok(url) => {
            let what = match target {
                LinkTarget::Branch(_) => msg::LINK_BRANCH.get(),
                LinkTarget::Commit(_) => msg::LINK_COMMIT.get(),
            };
            clipboard.copy(what, &url)
        }
        Err(why) => why,
    }
}

#[cfg(all(test, feature = "gitea"))]
mod tests {
    use super::*;
    use gitpoulpi_hosting::Integration;

    fn remote(url: &str) -> Remote {
        Remote {
            name: "origin".into(),
            fetch_url: url.into(),
            push_url: None,
        }
    }

    /// A self-hosted Gitea in a plain http Docker container: the link
    /// keeps http and the port, whether the remote is http or ssh.
    #[test]
    fn a_plain_http_server_keeps_its_scheme_and_port() {
        let gitea = Integration::new(
            "g",
            gitpoulpi_hosting::IntegrationKind::Gitea,
            "http://localhost:3000",
        );
        for fetch in [
            "http://localhost:3000/me/thing.git",
            "ssh://git@localhost:2222/me/thing.git",
        ] {
            assert_eq!(
                remote_link_url(
                    &LinkTarget::Branch("feat/x".into()),
                    &remote(fetch),
                    std::slice::from_ref(&gitea)
                )
                .unwrap(),
                "http://localhost:3000/me/thing/src/branch/feat/x",
                "{fetch}"
            );
        }
    }
}
