//! The seed of the Create Pull Request form, as plain data: the provider
//! tabs (one per enabled profile that can open pull / merge requests), the
//! tab the repository's remote belongs to, the branch the request is for and
//! the branches it can target.
//!
//! How a frontend uses it: call [`build_seed`] with the branch, the loaded
//! refs and remotes and the configured integrations, show one tab per
//! [`PrTab`] (its `label` is unique), and start the form on `tab`. An `Err`
//! is the sentence to show when no provider is connected. [`pr_tabs`] alone
//! gives the profiles a provider list (the Radar's account plan) offers.

use gitpoulpi_core::domain::{Ref, RefKind, Remote};
use gitpoulpi_hosting::{remote_web_base, Integration};
use gitpoulpi_i18n::msg;

/// The configured integrations, via the shared settings loader (legacy kinds
/// migrated). Empty rather than an error: nothing configured is a legitimate,
/// common state. Reads `config.toml`: never call it on the thread that draws.
pub fn load_integrations() -> Vec<Integration> {
    gitpoulpi_config::Settings::resolve_ambient()
        .map(|settings| settings.config().integrations.clone())
        .unwrap_or_default()
}

/// One provider tab of the Create Pull Request form: a connected GitHub /
/// GitLab profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrTab {
    pub integration: Integration,
    /// `GitHub`, or `GitLab · corp` when two tabs would read the same.
    pub label: String,
}

/// What opens the Create Pull Request form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestSeed {
    /// The supported providers, one tab each.
    pub tabs: Vec<PrTab>,
    /// The tab the repository's remote belongs to.
    pub tab: usize,
    /// The local branch the form was opened for (may be empty: detached).
    pub local_branch: String,
    /// The repository the remote points at, when a tab answers for it.
    pub project: Option<String>,
    /// The branch as the remote spells it (the shorthand after the
    /// remote name in `Ref::upstream`), which is what the host's API
    /// wants as `head`/`source_branch`; `None` until it is pushed.
    pub source_branch: Option<String>,
    /// The remote's branches, for both branch dropdowns.
    pub branches: Vec<String>,
    /// The branch to merge into, by default.
    pub target: String,
}

/// The profile that answers for `remote`: the shared resolution rule
/// (`gitpoulpi_hosting::resolve_for_repo`), which ignores ports - an
/// instance's SSH and HTTPS remotes differ in them.
pub fn matching_integration<'a>(
    remote: &Remote,
    integrations: &'a [Integration],
) -> Option<&'a Integration> {
    gitpoulpi_hosting::resolve_for_repo(
        &[gitpoulpi_hosting::ResolveRemote::new(
            remote.name.clone(),
            remote.fetch_url.clone(),
        )],
        integrations,
        None,
    )
    .map(|r| r.integration)
}

/// The tabs the form offers: every enabled hosting profile with a client
/// (GitHub and GitLab families - nothing unsupported, not even grayed).
pub fn pr_tabs(integrations: &[Integration]) -> Vec<PrTab> {
    let usable: Vec<&Integration> = integrations
        .iter()
        .filter(|i| {
            let caps = i.kind.capabilities();
            i.enabled
                && caps.implemented
                && gitpoulpi_app::features::kind_built(i.kind)
                && caps.pull_requests
        })
        .collect();
    usable
        .iter()
        .map(|i| {
            let name = crate::hosting_rows::provider_name(i.kind);
            let clash = usable
                .iter()
                .filter(|o| crate::hosting_rows::provider_name(o.kind) == name)
                .count()
                > 1;
            let label = if clash {
                let own = if i.name.trim().is_empty() {
                    i.host().unwrap_or_else(|| i.id.clone())
                } else {
                    i.name.clone()
                };
                format!("{name} \u{00B7} {own}")
            } else {
                name.to_string()
            };
            PrTab {
                integration: (*i).clone(),
                label,
            }
        })
        .collect()
}

/// A seed for `branch` (the checked-out one, or the one a ref menu was
/// opened on) over the configured `integrations`.
pub fn build_seed(
    branch: &str,
    refs: &[Ref],
    remotes: &[Remote],
    integrations: &[Integration],
) -> Result<PullRequestSeed, String> {
    let remote_names: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
    let upstream = refs
        .iter()
        .find(|r| matches!(&r.kind, RefKind::LocalBranch { name } if name == branch))
        .and_then(|r| r.upstream.as_deref())
        .and_then(|u| gitpoulpi_core::domain::split_remote_ref(u, &remote_names))
        .map(|(remote, b)| (remote, b.to_string()));
    seed_on(branch, upstream, None, refs, remotes, integrations)
}

/// A seed for a pull / merge request a drop starts
/// ([`crate::ref_drop::pull_request_drop`]): the form opens on the drop's
/// remote, from its source branch into its target branch.
pub fn build_drop_seed(
    drop: &crate::ref_drop::PrDrop,
    refs: &[Ref],
    remotes: &[Remote],
    integrations: &[Integration],
) -> Result<PullRequestSeed, String> {
    seed_on(
        drop.local_branch.as_deref().unwrap_or(&drop.source_branch),
        Some((drop.remote.clone(), drop.source_branch.clone())),
        Some(&drop.target_branch),
        refs,
        remotes,
        integrations,
    )
}

fn seed_on(
    branch: &str,
    upstream: Option<(String, String)>,
    target_override: Option<&str>,
    refs: &[Ref],
    remotes: &[Remote],
    integrations: &[Integration],
) -> Result<PullRequestSeed, String> {
    let tabs = pr_tabs(integrations);
    if tabs.is_empty() {
        return Err(msg::pull_request::CONNECT_FIRST.get().to_string());
    }
    // The remote the form is about: the branch's own, else `origin`, else
    // the first.
    let remote = upstream
        .as_ref()
        .and_then(|(name, _)| remotes.iter().find(|r| &r.name == name))
        .or_else(|| remotes.iter().find(|r| r.name == "origin"))
        .or_else(|| remotes.first());
    let (tab, project) = match remote {
        Some(remote) => {
            let project = remote_web_base(&remote.fetch_url).map(|(_, p)| p);
            let matched = matching_integration(remote, integrations);
            let tab = matched
                .and_then(|i| tabs.iter().position(|t| t.integration.id == i.id))
                .unwrap_or(0);
            (tab, project.filter(|_| matched.is_some()))
        }
        None => (0, None),
    };
    let remote_name = remote.map(|r| r.name.clone());
    let mut branches: Vec<String> = refs
        .iter()
        .filter_map(|r| match &r.kind {
            RefKind::RemoteBranch { remote, name }
                if Some(remote) == remote_name.as_ref() && name != "HEAD" =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .collect();
    branches.sort();
    branches.dedup();
    let target = target_override
        .map(str::to_string)
        .or_else(|| remote_name.as_deref().and_then(|r| default_target(refs, r)))
        .filter(|t| t != "HEAD")
        .or_else(|| {
            ["main", "master", "develop"]
                .into_iter()
                .find(|n| branches.iter().any(|b| b == n))
                .map(str::to_string)
        })
        .unwrap_or_else(|| "main".to_string());
    Ok(PullRequestSeed {
        tabs,
        tab,
        local_branch: branch.to_string(),
        project,
        source_branch: upstream.map(|(_, b)| b),
        branches,
        target,
    })
}

/// Guesses the remote's default branch from the refs already loaded: a
/// remote-tracking `HEAD` when the backend surfaces one, else
/// `main`/`master` among that remote's branches, in that order.
pub fn default_target(refs: &[Ref], remote: &str) -> Option<String> {
    let has = |name: &str| {
        refs.iter().any(|r| {
            matches!(&r.kind, RefKind::RemoteBranch { remote: rm, name: n } if rm == remote && n == name)
        })
    };
    if has("HEAD") {
        return Some("HEAD".to_string());
    }
    ["main", "master"]
        .into_iter()
        .find(|n| has(n))
        .map(str::to_string)
}

/// Why "Start a pull request" is disabled for `branch`, or `None` to offer
/// it: no upstream (never pushed), or a remote whose host cannot be
/// addressed (no matching integration and not a well-known host). The same
/// rule the terminal UI's ref menu applies; no I/O and no token lookup.
pub fn pull_request_reason(
    branch: &str,
    refs: &[Ref],
    remotes: &[Remote],
    integrations: &[Integration],
) -> Option<String> {
    let this = refs
        .iter()
        .find(|r| matches!(&r.kind, RefKind::LocalBranch { name } if name == branch));
    let Some(this) = this else {
        return Some(msg::git_actions::gone(branch, ""));
    };
    let push_first = || Some(msg::pull_request::push_first(branch));
    let Some(upstream) = &this.upstream else {
        return push_first();
    };
    let remote_names: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
    let Some((remote_name, _)) = gitpoulpi_core::domain::split_remote_ref(upstream, &remote_names)
    else {
        return push_first();
    };
    let Some(remote) = remotes.iter().find(|r| r.name == remote_name) else {
        return push_first();
    };
    let Some((web_base, _)) = remote_web_base(&remote.fetch_url) else {
        return Some(msg::pull_request::HOST_UNKNOWN.get().into());
    };
    let integration = matching_integration(remote, integrations);
    let web_base = gitpoulpi_hosting::web_base_for(integration, web_base);
    let kind = integration
        .map(|i| i.kind)
        .or_else(|| gitpoulpi_hosting::well_known_kind(&web_base));
    kind.is_none()
        .then(|| msg::pull_request::HOST_UNKNOWN.get().into())
}

/// Why the pull / merge request a drop starts is blocked (the remote gone,
/// or a host nothing can address), or `None` to offer it. The same rule as
/// [`pull_request_reason`] for a pair already resolved to one remote's
/// branches; no I/O and no token lookup.
pub fn drop_pull_request_reason(
    drop: &crate::ref_drop::PrDrop,
    remotes: &[Remote],
    integrations: &[Integration],
) -> Option<String> {
    let Some(remote) = remotes.iter().find(|r| r.name == drop.remote) else {
        let branch = drop.local_branch.as_deref().unwrap_or(&drop.source_branch);
        return Some(msg::pull_request::push_first(branch));
    };
    let Some((web_base, _)) = remote_web_base(&remote.fetch_url) else {
        return Some(msg::pull_request::HOST_UNKNOWN.get().into());
    };
    let integration = matching_integration(remote, integrations);
    let web_base = gitpoulpi_hosting::web_base_for(integration, web_base);
    let kind = integration
        .map(|i| i.kind)
        .or_else(|| gitpoulpi_hosting::well_known_kind(&web_base));
    kind.is_none()
        .then(|| msg::pull_request::HOST_UNKNOWN.get().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote_branch(remote: &str, name: &str) -> Ref {
        Ref {
            kind: RefKind::RemoteBranch {
                remote: remote.into(),
                name: name.into(),
            },
            target: gitpoulpi_core::domain::Oid::from_hex(&"1".repeat(40)).unwrap(),
            visibility: Default::default(),
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    #[test]
    fn default_target_prefers_a_remote_head_then_main_then_master() {
        let with_head = [
            remote_branch("origin", "HEAD"),
            remote_branch("origin", "main"),
        ];
        assert_eq!(
            default_target(&with_head, "origin").as_deref(),
            Some("HEAD")
        );
        let with_master = [remote_branch("origin", "master")];
        assert_eq!(
            default_target(&with_master, "origin").as_deref(),
            Some("master")
        );
        let with_main = [remote_branch("origin", "main")];
        assert_eq!(
            default_target(&with_main, "origin").as_deref(),
            Some("main")
        );
        assert_eq!(default_target(&with_master, "other"), None);
        assert_eq!(default_target(&[], "origin"), None);
    }

    #[test]
    fn no_connected_provider_is_the_connect_first_sentence() {
        let err = build_seed("x", &[], &[], &[]).unwrap_err();
        assert_eq!(err, msg::pull_request::CONNECT_FIRST.get());
    }
}
