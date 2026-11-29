//! Which sources are tried for one author's picture, and in which order
//! (`ui.avatar_sources`). Pure: the fetching that follows the plan is
//! `gitpoulpi-link`'s.
//!
//! ## The order, and why
//!
//! 1. **A GitHub noreply address** ([`super::github::noreply_avatar_url`]):
//!    the address names the account, so the picture URL is known without an
//!    API call -- and Gravatar cannot know a noreply address anyway.
//! 2. **Gravatar** ([`super::gravatar`], `d=404`): free and not rate limited.
//! 3. **The hosting APIs** (GitHub commits, GitLab, Bitbucket commits), only
//!    for a repository on that host and only for a commit by this author:
//!    last, because they are the sources with a budget (60 calls an hour
//!    unauthenticated on GitHub, 5000 with a token).
//!
//! With a matching integration connected and `hosting_gravatar` /
//! `hosting`, the hosting sources go first.

use gitpoulpi_config::AvatarSources;

use super::bitbucket::BitbucketRepo;
use super::github::{self, GitHubRepo};
use super::gitlab::GitLabHost;
use super::gravatar;

/// How many of an author's commits the GitHub API is asked about before
/// giving up: a commit that was never pushed answers 422, and the
/// author's newest commits - the ones on screen first - are the likely
/// unpushed ones.
pub const MAX_SHAS_PER_AUTHOR: usize = 3;

/// Which hosting providers this build has (a custom build may leave some
/// out). Gravatar and the initials badge never depend on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Providers {
    pub github: bool,
    pub gitlab: bool,
    pub bitbucket: bool,
}

impl Providers {
    /// What this build was compiled with.
    pub const BUILT: Providers = Providers {
        github: crate::features::GITHUB,
        gitlab: crate::features::GITLAB,
        bitbucket: crate::features::BITBUCKET,
    };

    /// Every provider (tests, and a frontend that does not gate).
    pub const ALL: Providers = Providers {
        github: true,
        gitlab: true,
        bitbucket: true,
    };
}

/// One author to find a picture for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The Gravatar hash of the email: the cache key and the identity.
    pub hash: String,
    pub email: String,
    /// Commits by this author, in the order to ask GitHub about them.
    pub shas: Vec<String>,
    /// The window's github.com repository, if it has one.
    pub repo: Option<GitHubRepo>,
    /// The connected hosting integrations and the source order
    /// (`ui.avatar_sources`).
    pub hosting: Hosting,
}

/// What the resolver knows about the window's hosting, beyond the
/// github.com repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hosting {
    /// A connected GitLab instance the repository's remote points at.
    pub gitlab: Option<GitLabHost>,
    /// The window's Bitbucket Cloud repository, when an enabled Bitbucket
    /// integration is connected.
    pub bitbucket: Option<BitbucketRepo>,
    /// A github.com integration is connected (its token is available, so
    /// the user search is allowed after the commits API).
    pub github_connected: bool,
    pub sources: AvatarSources,
}

impl Hosting {
    /// Whether an integration matching the repository's host is
    /// connected: the hosting API goes before Gravatar when the order
    /// says so.
    fn connected(&self, repo: &Option<GitHubRepo>) -> bool {
        self.gitlab.is_some()
            || self.bitbucket.is_some()
            || (self.github_connected && repo.is_some())
    }
}

/// The sources a lookup tries, in order, after the disk cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A picture URL known up front: a noreply address, or Gravatar.
    Picture(String),
    /// Ask the GitHub commits API which account this author is.
    /// Also, with a token, the user search by email.
    GitHubCommits { repo: GitHubRepo, shas: Vec<String> },
    /// Ask the connected GitLab instance which account owns this email.
    GitLab { host: GitLabHost },
    /// Ask the Bitbucket Cloud commits API which account authored one of
    /// these commits.
    BitbucketCommits {
        repo: Box<BitbucketRepo>,
        shas: Vec<String>,
    },
}

/// The source order for `req` in this build (see the module header for
/// why, and [`AvatarSources`] for the presets).
pub fn plan(req: &Request, size: u32) -> Vec<Source> {
    plan_with(req, size, Providers::BUILT)
}

/// [`plan`] for an explicit set of providers.
pub fn plan_with(req: &Request, size: u32, providers: Providers) -> Vec<Source> {
    let order = req.hosting.sources;
    let mut sources = Vec::with_capacity(4);
    if providers.github {
        if let Some(url) = github::noreply_avatar_url(&req.email, size) {
            sources.push(Source::Picture(url));
        }
    }
    let gravatar = order
        .uses_gravatar()
        .then(|| Source::Picture(gravatar::avatar_url(&req.email, size)));
    let mut hosting = Vec::new();
    if order.uses_hosting() {
        if let Some(repo) = req.repo.as_ref().filter(|_| providers.github) {
            if !req.shas.is_empty() || req.hosting.github_connected {
                hosting.push(Source::GitHubCommits {
                    repo: repo.clone(),
                    shas: req.shas.iter().take(MAX_SHAS_PER_AUTHOR).cloned().collect(),
                });
            }
        }
        if let Some(host) = req.hosting.gitlab.as_ref().filter(|_| providers.gitlab) {
            hosting.push(Source::GitLab { host: host.clone() });
        }
        if let Some(repo) = req
            .hosting
            .bitbucket
            .as_ref()
            .filter(|_| providers.bitbucket)
            .filter(|_| !req.shas.is_empty())
        {
            hosting.push(Source::BitbucketCommits {
                repo: Box::new(repo.clone()),
                shas: req.shas.iter().take(MAX_SHAS_PER_AUTHOR).cloned().collect(),
            });
        }
    }
    // With no matching integration connected, `hosting_gravatar` keeps
    // the pre-integration order (Gravatar first, the unauthenticated
    // GitHub API last).
    if order.hosting_first() && req.hosting.connected(&req.repo) {
        sources.extend(hosting);
        sources.extend(gravatar);
    } else {
        sources.extend(gravatar);
        sources.extend(hosting);
    }
    sources
}

/// How many pixels to ask the host for, given the picture box every avatar
/// ends up in.
///
/// **Several times the box, not the box.** The picture is averaged down to
/// the box, and an average of a larger source is what makes a face at 19 px
/// read as a face instead of a smudge. At least 128 px (Gravatar/GitHub
/// both serve those from cache), at most 460 (GitHub's cap,
/// [`github::sized`]).
pub fn fetch_size(box_px: u32) -> u32 {
    (box_px * 3).clamp(128, 460)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> GitHubRepo {
        GitHubRepo {
            owner: "o".into(),
            name: "r".into(),
        }
    }

    fn request(email: &str, shas: &[&str], repo: Option<GitHubRepo>) -> Request {
        Request {
            hash: gravatar::email_hash(email),
            email: email.into(),
            shas: shas.iter().map(|s| s.to_string()).collect(),
            repo,
            hosting: Hosting::default(),
        }
    }

    fn plan_all(req: &Request) -> Vec<Source> {
        plan_with(req, 16, Providers::ALL)
    }

    fn gitlab_host() -> GitLabHost {
        GitLabHost {
            base: "https://git.example.com".into(),
        }
    }

    fn kinds(plan: &[Source]) -> Vec<&'static str> {
        plan.iter()
            .map(|s| match s {
                Source::Picture(u) if u.contains("gravatar.com") => "gravatar",
                Source::Picture(_) => "noreply",
                Source::GitHubCommits { .. } => "github",
                Source::GitLab { .. } => "gitlab",
                Source::BitbucketCommits { .. } => "bitbucket",
            })
            .collect()
    }

    fn bitbucket_repo() -> BitbucketRepo {
        let mut integration = gitpoulpi_config::Integration::new(
            "bb",
            gitpoulpi_config::IntegrationKind::Bitbucket,
            "https://bitbucket.org",
        );
        integration.account = "me@x.test".into();
        BitbucketRepo {
            workspace: "ws".into(),
            slug: "repo".into(),
            integration,
        }
    }

    /// Red if the GitHub API is moved ahead of Gravatar in `plan`, or
    /// Gravatar ahead of the noreply URL.
    #[test]
    fn the_source_order_is_noreply_then_gravatar_then_the_github_api() {
        let noreply = request("7+me@users.noreply.github.com", &["abc"], Some(repo()));
        let order = plan_all(&noreply);
        assert!(
            matches!(&order[0], Source::Picture(u) if u.contains("avatars.githubusercontent.com/u/7"))
        );
        assert!(matches!(&order[1], Source::Picture(u) if u.contains("gravatar.com")));
        assert!(matches!(&order[2], Source::GitHubCommits { .. }));

        let plain = request("ada@example.com", &["abc"], Some(repo()));
        let order = plan_all(&plain);
        assert_eq!(order.len(), 2);
        assert!(matches!(&order[0], Source::Picture(u) if u.contains("gravatar.com")));

        // No github.com remote, or no commit to ask about: Gravatar only.
        assert_eq!(
            plan_all(&request("ada@example.com", &["abc"], None)).len(),
            1
        );
        assert_eq!(
            plan_all(&request("ada@example.com", &[], Some(repo()))).len(),
            1
        );
    }

    /// A build without a provider never plans it.
    #[test]
    fn a_provider_left_out_of_the_build_is_never_planned() {
        let none = Providers {
            github: false,
            gitlab: false,
            bitbucket: false,
        };
        let noreply = request("7+me@users.noreply.github.com", &["abc"], Some(repo()));
        assert_eq!(kinds(&plan_with(&noreply, 16, none)), ["gravatar"]);
    }

    /// Red if `hosting_first` is ignored in `plan` (always Gravatar first).
    #[test]
    fn a_connected_integration_puts_hosting_before_gravatar() {
        let base = request("ada@example.com", &["abc"], Some(repo()));
        let connected = |sources| {
            let mut req = base.clone();
            req.hosting = Hosting {
                gitlab: Some(gitlab_host()),
                bitbucket: None,
                github_connected: true,
                sources,
            };
            req
        };
        assert_eq!(
            kinds(&plan_all(&connected(AvatarSources::HostingGravatar))),
            ["github", "gitlab", "gravatar"]
        );
        assert_eq!(
            kinds(&plan_all(&connected(AvatarSources::GravatarHosting))),
            ["gravatar", "github", "gitlab"]
        );
        assert_eq!(
            kinds(&plan_all(&connected(AvatarSources::Gravatar))),
            ["gravatar"]
        );
        assert_eq!(
            kinds(&plan_all(&connected(AvatarSources::Hosting))),
            ["github", "gitlab"]
        );
        // Nothing connected: `hosting_gravatar` is today's order.
        assert_eq!(kinds(&plan_all(&base)), ["gravatar", "github"]);
        // A noreply address still leads.
        let noreply = request("7+me@users.noreply.github.com", &[], None);
        assert_eq!(kinds(&plan_all(&noreply)), ["noreply", "gravatar"]);
    }

    /// A GitLab host is asked only when one was connected for the remote.
    #[test]
    fn gitlab_is_never_planned_without_a_connected_host() {
        let plain = request("ada@example.com", &[], None);
        assert_eq!(kinds(&plan_all(&plain)), ["gravatar"]);
    }

    fn bitbucket_hosting() -> Hosting {
        Hosting {
            bitbucket: Some(bitbucket_repo()),
            sources: AvatarSources::HostingGravatar,
            ..Hosting::default()
        }
    }

    #[test]
    fn bitbucket_is_planned_only_for_a_connected_repository_with_commits() {
        let with = |shas: &[&str]| {
            let mut req = request("ada@example.com", shas, None);
            req.hosting = bitbucket_hosting();
            req
        };
        let none = request("ada@example.com", &["abc"], None);
        assert_eq!(kinds(&plan_all(&none)), ["gravatar"]);
        assert_eq!(kinds(&plan_all(&with(&["abc"]))), ["bitbucket", "gravatar"]);
        // No commit to ask about: nothing to plan.
        assert_eq!(kinds(&plan_all(&with(&[]))), ["gravatar"]);
        // At most MAX_SHAS_PER_AUTHOR commits are asked about.
        match &plan_all(&with(&["1", "2", "3", "4", "5"]))[0] {
            Source::BitbucketCommits { shas, .. } => assert_eq!(shas.len(), MAX_SHAS_PER_AUTHOR),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_fetch_size_is_a_multiple_of_the_box_within_the_hosts_limits() {
        assert_eq!(fetch_size(10), 128);
        assert_eq!(fetch_size(100), 300);
        assert_eq!(fetch_size(1000), 460);
    }
}
