//! Start a pull request: from a local
//! branch's ref-menu row, either open the host's compare/new-request page
//! directly in a browser (no token, or no integration matches the
//! remote), or fill a small form and call the host's API through
//! `gitpoulpi-hosting`.
//!
//! No daemon involvement, by design (see the architect's plan): this is
//! the same shape as the Preferences screen's token store and
//! `gitpoulpi hosting` itself -- an adapter the TUI drives directly,
//! never state the other frontends need to agree on.
//!
//! # `[[integrations]]`
//!
//! `load_integrations` reads the same `config.toml` table
//! `gitpoulpi-cli`'s `hosting_cmd` does, with the same forward-compatible
//! parser (`gitpoulpi-config` does not carry the table yet -- see that
//! module's own comment). When the config crate grows the real type this
//! is replaced by `settings.config().integrations` and nothing else here
//! changes.

use super::*;
use crate::keymap::Action as Bind;
use crate::redraw::NotifySend as _;
use gitpoulpi_i18n::msg;

use std::sync::mpsc as std_mpsc;

use crossterm::event::MouseEvent;
use gitpoulpi_core::domain::{Ref, RefKind, Remote};
use gitpoulpi_hosting::{
    client_for, new_pull_request_url, remote_web_base, well_known_kind, CreatedPullRequest,
    DefaultTokenSource, Integration, NewPullRequest, TokenSource,
};

use crate::combo::{Combo, ComboOption, ComboOutcome};
use crate::dialog_kit::{self, ButtonState, CheckState};
use crate::hosting_task::{start_projects, ClientFactory, ProjectsReceiver, ProjectsState};
use crate::meta_picker::{self, MetaField, MetaFields, MetaSelection, MetaTarget};

pub(crate) use gitpoulpi_link::pr_seed::load_integrations;

/// `MenuContext::for_ref` plus `pr_reason`, computed from `remotes` and
/// the configured integrations. A thin wrapper rather than folding the
/// computation into `for_ref` itself: `for_ref` is defined in
/// `log_menu.rs`, shared with the commit menu, and has no reason to take
/// `remotes` or read `config.toml` for menus that are not about a
/// branch.
pub(crate) fn menu_context_for_ref(
    refs: &gitpoulpi_core::Result<Vec<Ref>>,
    log: &gitpoulpi_core::Result<gitpoulpi_core::domain::CommitGraph>,
    section: SidebarSection,
    name: &str,
    remotes: &[Remote],
    merge_ff: gitpoulpi_core::domain::MergeFastForward,
) -> MenuContext {
    let mut ctx = MenuContext::for_ref(refs, log, section, name);
    ctx.merge_ff = merge_ff;
    if section.ref_kind() == Some(RefRowKind::Local) {
        ctx.pr_reason = pull_request_reason(name, refs, remotes, &load_integrations());
    }
    ctx
}

/// Why "Start a pull request" is disabled for `branch`, or `None` to
/// offer it: no upstream (never pushed), or a remote whose host
/// `gitpoulpi-hosting` cannot address (no matching `[[integrations]]`
/// entry and not a github.com/gitlab.com hostname).
///
/// Never looks a token up: this runs on the render thread every time a
/// local branch's menu opens, and the token lookup spawns the git
/// credential helper (Git Credential Manager on Windows: seconds). A
/// token only picks between the form and the direct URL, both offered.
pub(crate) fn pull_request_reason(
    branch: &str,
    refs: &gitpoulpi_core::Result<Vec<Ref>>,
    remotes: &[Remote],
    integrations: &[Integration],
) -> Option<String> {
    let refs = refs.as_ref().ok()?;
    locate(branch, refs, remotes, integrations).err()
}

#[allow(unused_imports)] // `pr_tabs`: the tests
pub(crate) use gitpoulpi_link::pr_seed::{
    build_seed, default_target, matching_integration, pr_tabs, PrTab, PullRequestSeed,
};

/// What resolving a branch into a pull request found.
#[allow(clippy::large_enum_variant)] // short-lived, one per click
enum Resolution {
    /// No upstream, or a remote host `gitpoulpi-hosting` cannot address.
    Blocked(String),
    /// A matched integration with a usable token: open the form.
    Ready(PullRequestSeed),
    /// No integration matched, or it has no token: the compare/new-
    /// request URL to open directly instead.
    DirectUrl(String),
}

/// Where a branch's pull request would go, found without any I/O.
struct Located<'a> {
    integration: Option<Integration>,
    kind: gitpoulpi_config::IntegrationKind,
    web_base: String,
    project: String,
    source_branch: &'a str,
    target: String,
}

/// The cheap half of `resolve`: everything but the token, so the ref menu
/// can ask "blocked?" without spawning the credential helper. `Err` is the
/// reason the pull request is blocked.
fn locate<'a>(
    branch: &str,
    refs: &'a [Ref],
    remotes: &[Remote],
    integrations: &[Integration],
) -> Result<Located<'a>, String> {
    let Some(this) = refs
        .iter()
        .find(|r| matches!(&r.kind, RefKind::LocalBranch { name } if name == branch))
    else {
        return Err(crate::git_actions::gone(branch));
    };
    let Some(upstream) = &this.upstream else {
        return Err(msg::pull_request::push_first(branch));
    };
    let remote_names: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
    let Some((remote_name, source_branch)) =
        gitpoulpi_core::domain::split_remote_ref(upstream, &remote_names)
    else {
        return Err(msg::pull_request::push_first(branch));
    };
    locate_on(
        branch,
        &remote_name,
        source_branch,
        None,
        refs,
        remotes,
        integrations,
    )
}

/// `locate` for a pair already resolved to `remote_name`'s branches (a
/// drop): `target` replaces the remote's default branch. `branch` only
/// names the local branch in the "push first" sentence.
fn locate_on<'a>(
    branch: &str,
    remote_name: &str,
    source_branch: &'a str,
    target: Option<&str>,
    refs: &'a [Ref],
    remotes: &[Remote],
    integrations: &[Integration],
) -> Result<Located<'a>, String> {
    let Some(remote) = remotes.iter().find(|r| r.name == remote_name) else {
        return Err(msg::pull_request::push_first(branch));
    };
    let Some((web_base, project)) = remote_web_base(&remote.fetch_url) else {
        return Err(msg::pull_request::HOST_UNKNOWN.get().into());
    };
    let integration = matching_integration(remote, integrations).cloned();
    let web_base = gitpoulpi_hosting::web_base_for(integration.as_ref(), web_base);
    let kind = integration
        .as_ref()
        .map(|i| i.kind)
        .or_else(|| well_known_kind(&web_base));
    let Some(kind) = kind else {
        return Err(msg::pull_request::HOST_UNKNOWN.get().into());
    };
    let target = target.map(str::to_string).unwrap_or_else(|| {
        default_target(refs, remote_name)
            .filter(|t| t != "HEAD")
            .unwrap_or_else(|| "main".to_string())
    });
    Ok(Located {
        integration,
        kind,
        web_base,
        project,
        source_branch,
        target,
    })
}

/// Why a drop's pull request is blocked (host not recognized, the remote
/// gone), or `None` to offer it. Like `pull_request_reason`, no token lookup.
pub(crate) fn drop_pull_request_reason(
    drop: &gitpoulpi_link::ref_drop::PrDrop,
    refs: &[Ref],
    remotes: &[Remote],
    integrations: &[Integration],
) -> Option<String> {
    locate_on(
        drop.local_branch.as_deref().unwrap_or(&drop.source_branch),
        &drop.remote,
        &drop.source_branch,
        Some(&drop.target_branch),
        refs,
        remotes,
        integrations,
    )
    .err()
}

/// Runs the drop's "Start a pull request": the form prefilled with both
/// branches, or the host's compare page in a browser when no token is stored.
pub(crate) fn start_pull_request_drop_now(
    drop: &gitpoulpi_link::ref_drop::PrDrop,
    refs: &[Ref],
    remotes: &[Remote],
    seed: &mut Option<PullRequestSeed>,
) -> String {
    let integrations = load_integrations();
    let located = match locate_on(
        drop.local_branch.as_deref().unwrap_or(&drop.source_branch),
        &drop.remote,
        &drop.source_branch,
        Some(&drop.target_branch),
        refs,
        remotes,
        &integrations,
    ) {
        Ok(located) => located,
        Err(reason) => return reason,
    };
    let token_source = DefaultTokenSource::for_integrations(&integrations);
    if let Some(integration) = &located.integration {
        if token_source.token(integration).is_ok() {
            if let Ok(found) =
                gitpoulpi_link::pr_seed::build_drop_seed(drop, refs, remotes, &integrations)
            {
                *seed = Some(found);
                return msg::pull_request::OPENING_FORM.get().to_string();
            }
        }
    }
    let url = new_pull_request_url(
        located.kind,
        &located.web_base,
        &located.project,
        located.source_branch,
        Some(&located.target),
    );
    match crate::repo_menu::open_url(&url) {
        Ok(()) => msg::pull_request::opened_in_browser(&url),
        Err(e) => {
            crate::activity_log::report_problem_clear(crate::activity_log::ProblemSource::Tool, &e)
        }
    }
}

fn resolve(
    branch: &str,
    refs: &[Ref],
    remotes: &[Remote],
    integrations: &[Integration],
    token_source: &dyn TokenSource,
) -> Resolution {
    let located = match locate(branch, refs, remotes, integrations) {
        Ok(located) => located,
        Err(reason) => return Resolution::Blocked(reason),
    };
    if let Some(integration) = &located.integration {
        if token_source.token(integration).is_ok() {
            if let Ok(seed) = build_seed(branch, refs, remotes, integrations) {
                return Resolution::Ready(seed);
            }
        }
    }
    Resolution::DirectUrl(new_pull_request_url(
        located.kind,
        &located.web_base,
        &located.project,
        located.source_branch,
        Some(&located.target),
    ))
}

/// Runs "Start a pull request" for `branch`: opens a browser directly, or
/// leaves `seed` for `repo_dialogs` to open the form from. Always
/// returns a status-line message.
pub(crate) fn start_pull_request_now(
    branch: &str,
    refs: &[Ref],
    remotes: &[Remote],
    seed: &mut Option<PullRequestSeed>,
) -> String {
    let integrations = load_integrations();
    match resolve(
        branch,
        refs,
        remotes,
        &integrations,
        &DefaultTokenSource::for_integrations(&integrations),
    ) {
        Resolution::Blocked(reason) => reason,
        Resolution::DirectUrl(url) => match crate::repo_menu::open_url(&url) {
            Ok(()) => msg::pull_request::opened_in_browser(&url),
            Err(e) => crate::activity_log::report_problem_clear(
                crate::activity_log::ProblemSource::Tool,
                &e,
            ),
        },
        Resolution::Ready(found) => {
            *seed = Some(found);
            msg::pull_request::OPENING_FORM.get().to_string()
        }
    }
}

/// The header's `+` / `n` / palette: the Create Pull Request form for the
/// checked-out branch, whatever its state (not pushed yet is said in the
/// form), over every connected provider.
pub(crate) fn create_pull_request_now(
    refs: &[Ref],
    remotes: &[Remote],
    seed: &mut Option<PullRequestSeed>,
) -> String {
    let head = refs.iter().find_map(|r| match &r.kind {
        RefKind::LocalBranch { name } if r.is_head => Some(name.clone()),
        _ => None,
    });
    match build_seed(
        head.as_deref().unwrap_or(""),
        refs,
        remotes,
        &load_integrations(),
    ) {
        Ok(found) => {
            *seed = Some(found);
            msg::pull_request::OPENING_FORM.get().to_string()
        }
        Err(reason) => reason,
    }
}

mod dialog;
mod render;

pub(crate) use dialog::*;
pub(crate) use render::*;

#[cfg(test)]
#[cfg(all(feature = "github", feature = "gitlab"))]
mod tests;
