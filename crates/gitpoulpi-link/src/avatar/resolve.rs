//! Finding one author's picture: which sources, in which order, and what
//! is remembered about each answer. Runs on the avatar worker's runtime
//! (a frontend's avatar service), never on the input thread.
//!
//! ## The order, and why
//!
//! 1. **The disk cache** (`cache`): a picture or a definite "none" still
//!    fresh answers without any network.
//! 2. **A GitHub noreply address** (`github::noreply_avatar_url`): the
//!    address names the account, so the picture URL is known without an
//!    API call -- and Gravatar cannot know a noreply address anyway.
//! 3. **Gravatar** (`gravatar`, `d=404`): free and not rate limited.
//! 4. **The GitHub REST commits API** (`github`), only in a repository
//!    with a github.com remote and only for a commit sha by this author:
//!    last, because it is the one source with a budget (60 calls an hour
//!    unauthenticated, 5000 with a token). One call per author, its
//!    answer cached on disk for a week (a day for "no account").
//!
//! ## Only a definite answer is remembered
//!
//! A source that answers 404 (no Gravatar, no account) is a "none". A
//! source that fails (no network, TLS, a timeout, a 5xx, GitHub's rate
//! limit, a repository the API cannot see) is "unknown", and a lookup with
//! any unknown in it writes **nothing** to disk: the author stays on the
//! initials for this session and is asked again next time. Caching a
//! failure as "none" would make a TLS error look like "nobody has an
//! avatar" for hours.
//!
//! ## Testable without a network
//!
//! Every request goes through [`Fetch`], which a frontend fills with
//! [`TransportFetch`] and the tests with a canned table.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use gitpoulpi_app::avatar::bitbucket::{self, Auth, BitbucketRepo};
use gitpoulpi_app::avatar::github::{self, GitHubRepo};
use gitpoulpi_app::avatar::gitlab::{self, GitLabHost};
use gitpoulpi_app::avatar::{fetch_size, plan, Request, RgbaImage, Source};

use super::cache::{AvatarCache, GitHubLookup, Lookup};
use super::decode;
use super::fetch::{Fetch, Target};

/// Where the GitHub token comes from, asked at most once per session and
/// only when the GitHub API is actually about to be called (it may run
/// `git credential fill`).
pub type TokenProvider = Box<dyn FnOnce() -> Option<String> + Send>;

/// Prefix of the on-disk key a GitLab answer is remembered under, so a
/// GitHub "no account" never hides a GitLab account (same email, other
/// host).
const GITLAB_KEY_PREFIX: &str = "gl-";

/// The same, for Bitbucket Cloud.
const BITBUCKET_KEY_PREFIX: &str = "bb-";

/// What a lookup concluded.
#[derive(Debug)]
pub enum Resolution {
    /// The decoded picture at the size the host sent (a few times the
    /// picture box, see [`fetch_size`]): the frontend scales it to what it
    /// draws.
    Found(RgbaImage),
    /// Every source answered "none"; remembered on disk.
    None,
    /// Some source could not answer; nothing remembered.
    Unknown,
}

/// What GitHub is known not to answer this session.
#[derive(Debug, Default)]
struct GitHubSession {
    /// A rate limit is in force until then.
    blocked_until: Option<SystemTime>,
    /// Repositories (by slug) the API answered 401/403/404 for: private
    /// without a (good) token. Not asked again this session.
    unreachable: HashSet<String>,
    /// Bitbucket's rolling-hour rate limit is in force until then.
    bitbucket_blocked_until: Option<SystemTime>,
}

/// Everything every lookup shares: one per worker.
pub struct Context {
    pub cache: AvatarCache,
    pub fetch: Arc<dyn Fetch>,
    /// The square pixel box the frontend draws a picture in, which decides
    /// how large a picture is asked for ([`fetch_size`]). Shared with the
    /// frontend's service, which changes it when its zoom does.
    box_px: Arc<std::sync::atomic::AtomicU32>,
    token_provider: Mutex<Option<TokenProvider>>,
    token: OnceLock<Option<String>>,
    /// The GitLab token for a host (`base`), asked once per host.
    gitlab_tokens: GitLabTokens,
    gitlab_token_cache: Mutex<std::collections::HashMap<String, Option<String>>>,
    session: Mutex<GitHubSession>,
    /// Credentials of a Bitbucket integration (by id), asked once each.
    bitbucket_auth: BitbucketAuths,
    bitbucket_auth_cache: Mutex<std::collections::HashMap<String, Option<Auth>>>,
}

/// Where a Bitbucket integration's credentials come from, asked once per
/// integration, on the worker.
pub type BitbucketAuths = Box<dyn Fn(&gitpoulpi_config::Integration) -> Option<Auth> + Send + Sync>;

/// Where a GitLab host's token comes from (the integration whose URL is
/// that host), asked once per host, on the worker.
pub type GitLabTokens = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

impl Context {
    pub fn new(
        cache: AvatarCache,
        fetch: Arc<dyn Fetch>,
        box_px: u32,
        token: TokenProvider,
    ) -> Context {
        Context {
            cache,
            fetch,
            box_px: Arc::new(std::sync::atomic::AtomicU32::new(box_px)),
            token_provider: Mutex::new(Some(token)),
            token: OnceLock::new(),
            gitlab_tokens: Box::new(|_| None),
            gitlab_token_cache: Mutex::new(Default::default()),
            session: Mutex::new(GitHubSession::default()),
            bitbucket_auth: super::tokens::bitbucket_auth_provider(),
            bitbucket_auth_cache: Mutex::new(Default::default()),
        }
    }

    /// The current picture box, in pixels.
    pub fn box_px(&self) -> u32 {
        self.box_px.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// A handle that changes [`Context::box_px`] from another thread.
    pub fn box_px_handle(&self) -> Arc<std::sync::atomic::AtomicU32> {
        Arc::clone(&self.box_px)
    }

    pub fn with_gitlab_tokens(mut self, tokens: GitLabTokens) -> Context {
        self.gitlab_tokens = tokens;
        self
    }

    pub fn with_bitbucket_auth(mut self, auths: BitbucketAuths) -> Context {
        self.bitbucket_auth = auths;
        self
    }

    fn bitbucket_auth(&self, integration: &gitpoulpi_config::Integration) -> Option<Auth> {
        let mut cache = self
            .bitbucket_auth_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        cache
            .entry(integration.id.clone())
            .or_insert_with(|| (self.bitbucket_auth)(integration))
            .clone()
    }

    fn gitlab_token(&self, base: &str) -> Option<String> {
        let mut cache = self
            .gitlab_token_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        cache
            .entry(base.to_string())
            .or_insert_with(|| (self.gitlab_tokens)(base).filter(|t| !t.trim().is_empty()))
            .clone()
    }

    fn token(&self) -> Option<&str> {
        self.token
            .get_or_init(|| {
                let provider = self.token_provider.lock().ok()?.take()?;
                provider().filter(|t| !t.trim().is_empty())
            })
            .as_deref()
    }

    fn session(&self) -> std::sync::MutexGuard<'_, GitHubSession> {
        // A poisoned lock only means another lookup panicked mid-update;
        // the data (a timestamp and a set) is still usable.
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Finds `req`'s picture: cache, then [`plan`]'s sources in order.
pub async fn resolve(req: &Request, ctx: &Context, now: SystemTime) -> Resolution {
    match ctx.cache.get(&req.hash, now) {
        Lookup::Hit(bytes) => {
            if let Some(image) = decode::decode(&bytes) {
                return Resolution::Found(image);
            }
            // A corrupt cache file: fetch it again.
        }
        Lookup::Negative => return Resolution::None,
        Lookup::Miss => {}
    }

    let mut unknown = false;
    for source in plan(req, fetch_size(ctx.box_px())) {
        let url = match source {
            Source::Picture(url) => url,
            Source::GitHubCommits { repo, shas } => {
                match github_avatar_url(req, &repo, &shas, ctx, now).await {
                    Answer::Url(url) => github::sized(&url, fetch_size(ctx.box_px())),
                    Answer::NoAccount => continue,
                    Answer::Unknown => {
                        unknown = true;
                        continue;
                    }
                }
            }
            Source::BitbucketCommits { repo, shas } => {
                match bitbucket_avatar_url(req, &repo, &shas, ctx, now).await {
                    Answer::Url(url) => url,
                    Answer::NoAccount => continue,
                    Answer::Unknown => {
                        unknown = true;
                        continue;
                    }
                }
            }
            Source::GitLab { host } => match gitlab_avatar_url(req, &host, ctx, now).await {
                Answer::Url(url) => url,
                Answer::NoAccount => continue,
                Answer::Unknown => {
                    unknown = true;
                    continue;
                }
            },
        };
        match ctx.fetch.get(&url, Target::Image).await {
            Some(f) if (200..300).contains(&f.status) => {
                if let Some(image) = decode::decode(&f.body) {
                    let _ = ctx.cache.put_hit(&req.hash, &f.body);
                    return Resolution::Found(image);
                }
                // A 200 that is not a PNG/JPEG (an HTML error page, a
                // WebP): nothing usable from this source.
            }
            Some(f) if f.status == 404 || f.status == 410 => {}
            _ => unknown = true,
        }
    }
    if unknown {
        Resolution::Unknown
    } else {
        let _ = ctx.cache.put_negative(&req.hash);
        Resolution::None
    }
}

enum Answer {
    Url(String),
    NoAccount,
    Unknown,
}

/// The author's GitHub `avatar_url`: the disk cache, else one API call
/// per sha until one is a commit GitHub knows.
async fn github_avatar_url(
    req: &Request,
    repo: &GitHubRepo,
    shas: &[String],
    ctx: &Context,
    now: SystemTime,
) -> Answer {
    match ctx.cache.get_github(&req.hash, now) {
        GitHubLookup::Url(url) => return Answer::Url(url),
        GitHubLookup::NoAccount => return Answer::NoAccount,
        GitHubLookup::Miss => {}
    }
    let slug = repo.slug();
    {
        let session = ctx.session();
        if session.blocked_until.is_some_and(|until| until > now) {
            return Answer::Unknown;
        }
        if session.unreachable.contains(&slug) {
            return Answer::Unknown;
        }
    }
    let token = ctx.token();
    for sha in shas {
        let url = github::commit_api_url(repo, sha);
        let Some(response) = ctx.fetch.get(&url, Target::GitHubApi { token }).await else {
            return Answer::Unknown;
        };
        if let Some(until) = response.rate_limited_until {
            ctx.session().blocked_until = Some(until);
            return Answer::Unknown;
        }
        match response.status {
            200 => match github::author_avatar_url(&response.body) {
                Some(url) => {
                    let _ = ctx.cache.put_github(&req.hash, Some(&url));
                    return Answer::Url(url);
                }
                None => {
                    // GitHub linked no account to this commit's email.
                    // With a connected token, the user search may still
                    // know the address; without, that is the answer.
                    if !search_allowed(req, token) {
                        let _ = ctx.cache.put_github(&req.hash, None);
                        return Answer::NoAccount;
                    }
                    return match github_user_search(req, ctx, token).await {
                        Answer::Url(url) => Answer::Url(url),
                        Answer::NoAccount => {
                            let _ = ctx.cache.put_github(&req.hash, None);
                            Answer::NoAccount
                        }
                        Answer::Unknown => Answer::Unknown,
                    };
                }
            },
            // "No commit found for SHA": never pushed. Try the next one.
            422 => continue,
            401 | 403 | 404 => {
                ctx.session().unreachable.insert(slug);
                return Answer::Unknown;
            }
            _ => return Answer::Unknown,
        }
    }
    // No commit of theirs is on GitHub (or none was offered): a connected
    // token can still find them by email.
    if search_allowed(req, token) {
        if let Answer::Url(url) = github_user_search(req, ctx, token).await {
            return Answer::Url(url);
        }
    }
    Answer::Unknown
}

/// The user search needs a connected github.com integration's token.
fn search_allowed(req: &Request, token: Option<&str>) -> bool {
    req.hosting.github_connected && token.is_some()
}

/// `GET /search/users?q=<email> in:email` -> the first account's picture.
/// A definite `NoAccount` on 200 with no hit; rate limits are shared with
/// the commits API's.
async fn github_user_search(req: &Request, ctx: &Context, token: Option<&str>) -> Answer {
    let url = github::search_users_url(&req.email);
    let Some(response) = ctx.fetch.get(&url, Target::GitHubApi { token }).await else {
        return Answer::Unknown;
    };
    if let Some(until) = response.rate_limited_until {
        ctx.session().blocked_until = Some(until);
        return Answer::Unknown;
    }
    match response.status {
        200 => match github::search_avatar_url(&response.body) {
            Some(url) => {
                let _ = ctx.cache.put_github(&req.hash, Some(&url));
                Answer::Url(url)
            }
            None => Answer::NoAccount,
        },
        _ => Answer::Unknown,
    }
}

/// The author's account picture on the connected GitLab host: the disk
/// cache (under a `gl-` key), then `/avatar?email=`, then, with a token,
/// the users API.
async fn gitlab_avatar_url(
    req: &Request,
    host: &GitLabHost,
    ctx: &Context,
    now: SystemTime,
) -> Answer {
    let key = format!("{GITLAB_KEY_PREFIX}{}", req.hash);
    match ctx.cache.get_github(&key, now) {
        GitHubLookup::Url(url) => return Answer::Url(url),
        GitHubLookup::NoAccount => return Answer::NoAccount,
        GitHubLookup::Miss => {}
    }
    if ctx.session().unreachable.contains(&host.base) {
        return Answer::Unknown;
    }
    let token = ctx.gitlab_token(&host.base);
    let token = token.as_deref();
    let size = fetch_size(ctx.box_px());
    let mut urls = vec![gitlab::avatar_api_url(host, &req.email, size)];
    if token.is_some() {
        urls.push(gitlab::users_search_url(host, &req.email));
    }
    for url in urls {
        let Some(response) = ctx.fetch.get(&url, Target::GitLabApi { token }).await else {
            return Answer::Unknown;
        };
        match response.status {
            200 => {
                if let Some(picture) = gitlab::avatar_url(host, &response.body) {
                    let _ = ctx.cache.put_github(&key, Some(&picture));
                    return Answer::Url(picture);
                }
            }
            401 | 403 => {
                ctx.session().unreachable.insert(host.base.clone());
                return Answer::Unknown;
            }
            404 => {}
            _ => return Answer::Unknown,
        }
    }
    let _ = ctx.cache.put_github(&key, None);
    Answer::NoAccount
}

/// The author's Bitbucket Cloud account picture: the disk cache (under a
/// `bb-` key), else one commits API call per sha until one is a commit
/// Bitbucket knows. Anonymous when no token is stored (public repositories
/// only); a 401/403/404 marks the repository unreachable for the session
/// and a 429 pauses Bitbucket until it resets.
async fn bitbucket_avatar_url(
    req: &Request,
    repo: &BitbucketRepo,
    shas: &[String],
    ctx: &Context,
    now: SystemTime,
) -> Answer {
    let key = format!("{BITBUCKET_KEY_PREFIX}{}", req.hash);
    match ctx.cache.get_github(&key, now) {
        GitHubLookup::Url(url) => return Answer::Url(url),
        GitHubLookup::NoAccount => return Answer::NoAccount,
        GitHubLookup::Miss => {}
    }
    {
        let session = ctx.session();
        if session
            .bitbucket_blocked_until
            .is_some_and(|until| until > now)
            || session.unreachable.contains(&repo.key())
        {
            return Answer::Unknown;
        }
    }
    let auth = ctx.bitbucket_auth(&repo.integration);
    for sha in shas {
        let url = bitbucket::commit_api_url(repo, sha);
        let Some(response) = ctx
            .fetch
            .get(
                &url,
                Target::BitbucketApi {
                    auth: auth.as_ref(),
                },
            )
            .await
        else {
            return Answer::Unknown;
        };
        if let Some(until) = response.rate_limited_until {
            ctx.session().bitbucket_blocked_until = Some(until);
            return Answer::Unknown;
        }
        match response.status {
            200 => {
                return match bitbucket::author_avatar_url(&response.body) {
                    Some(picture) => {
                        let _ = ctx.cache.put_github(&key, Some(&picture));
                        Answer::Url(picture)
                    }
                    // Bitbucket linked no account to this commit's email.
                    None => {
                        let _ = ctx.cache.put_github(&key, None);
                        Answer::NoAccount
                    }
                };
            }
            // Either never pushed, or the repository is not visible: only
            // a repeated 404 across every sha says the latter, and then
            // asking again this session would not help either.
            404 => continue,
            401 | 403 => {
                ctx.session().unreachable.insert(repo.key());
                return Answer::Unknown;
            }
            _ => return Answer::Unknown,
        }
    }
    Answer::Unknown
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;
