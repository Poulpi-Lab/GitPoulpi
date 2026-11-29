//! The pipeline's tests: a canned network, a temp cache directory, no
//! socket.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gitpoulpi_app::avatar::bitbucket::{Auth, BitbucketRepo};
use gitpoulpi_app::avatar::github::GitHubRepo;
use gitpoulpi_app::avatar::gitlab::GitLabHost;
use gitpoulpi_app::avatar::gravatar;
use gitpoulpi_app::avatar::plan::MAX_SHAS_PER_AUTHOR;
use gitpoulpi_app::avatar::{Hosting, Request};
use gitpoulpi_config::AvatarSources;

use super::super::cache::AvatarCache;
use super::super::resolve::{resolve, Context, Resolution};
use super::super::testing::{png_of, Canned};

use super::*;

#[cfg_attr(not(feature = "github"), allow(dead_code))]
const REPO_URL: &str = "https://api.github.com/repos/o/r/commits/";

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

fn context(dir: &std::path::Path, fetch: Arc<Canned>, token: Option<&str>) -> Context {
    let token = token.map(str::to_string);
    Context::new(
        AvatarCache::new(dir.to_path_buf()),
        fetch,
        16,
        Box::new(move || token),
    )
}

fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

fn found_color(resolution: &Resolution) -> Option<(u8, u8, u8)> {
    match resolution {
        Resolution::Found(image) => image.pixel(4, 4),
        _ => None,
    }
}

#[test]
fn a_gravatar_hit_never_spends_the_github_budget() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(Canned::default().on("gravatar.com", 200, &png_of((1, 2, 3))));
    let ctx = context(dir.path(), fetch.clone(), None);
    let req = request("ada@example.com", &["abc"], Some(repo()));
    let got = run(resolve(&req, &ctx, SystemTime::now()));
    assert_eq!(found_color(&got), Some((1, 2, 3)));
    assert_eq!(fetch.calls_to("api.github.com"), 0);
}

/// Once Gravatar has nothing: the commit's GitHub author, cached per
/// email, then the picture at `avatar_url`.
#[test]
#[cfg(feature = "github")]
fn with_no_gravatar_the_github_commit_author_supplies_the_picture() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on("gravatar.com", 404, b"")
            .on(
                REPO_URL,
                200,
                br#"{"author":{"avatar_url":"https://avatars.githubusercontent.com/u/9?v=4"}}"#,
            )
            .on("avatars.githubusercontent.com/u/9", 200, &png_of((9, 9, 9))),
    );
    let ctx = context(dir.path(), fetch.clone(), Some("tok"));
    let req = request("me@example.com", &["abc"], Some(repo()));
    let got = run(resolve(&req, &ctx, SystemTime::now()));
    assert_eq!(found_color(&got), Some((9, 9, 9)));
    let calls = fetch.calls.lock().unwrap().clone();
    let api: Vec<_> = calls.iter().filter(|(u, _)| u.contains(REPO_URL)).collect();
    assert_eq!(api.len(), 1);
    assert_eq!(
        api[0].1.as_deref(),
        Some("tok"),
        "the token goes to the API"
    );
    assert!(
        calls
            .iter()
            .filter(|(u, _)| !u.contains("api.github.com"))
            .all(|(_, token)| token.is_none()),
        "the token went to an image host: {calls:?}"
    );
    assert!(calls
        .iter()
        .any(|(u, _)| u.ends_with(&format!("?v=4&s={}", fetch_size(16)))));
    assert_eq!(
        ctx.cache.get_github(&req.hash, SystemTime::now()),
        GitHubLookup::Url("https://avatars.githubusercontent.com/u/9?v=4".into())
    );
}

/// Red if `put_negative` is written on every failed lookup.
#[test]
fn a_failed_request_is_not_remembered_as_no_avatar() {
    let dir = tempfile::tempdir().unwrap();
    // No rules: every request is a transport failure (a TLS error).
    let fetch = Arc::new(Canned::default());
    let ctx = context(dir.path(), fetch, None);
    let req = request("me@example.com", &[], None);
    assert!(matches!(
        run(resolve(&req, &ctx, SystemTime::now())),
        Resolution::Unknown
    ));
    assert_eq!(ctx.cache.get(&req.hash, SystemTime::now()), Lookup::Miss);
}

#[test]
#[cfg(feature = "github")]
fn a_definite_none_everywhere_is_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(Canned::default().on("gravatar.com", 404, b"").on(
        REPO_URL,
        200,
        br#"{"author":null}"#,
    ));
    let ctx = context(dir.path(), fetch.clone(), None);
    let req = request("me@example.com", &["abc"], Some(repo()));
    assert!(matches!(
        run(resolve(&req, &ctx, SystemTime::now())),
        Resolution::None
    ));
    assert_eq!(
        ctx.cache.get(&req.hash, SystemTime::now()),
        Lookup::Negative
    );
    assert_eq!(
        ctx.cache.get_github(&req.hash, SystemTime::now()),
        GitHubLookup::NoAccount
    );
}

/// A commit never pushed answers 422; the next sha by the same author
/// is asked instead, and no more than `MAX_SHAS_PER_AUTHOR`.
#[test]
#[cfg(feature = "github")]
fn an_unpushed_commit_moves_on_to_the_authors_next_commit() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on("gravatar.com", 404, b"")
            .on("commits/local1", 422, b"")
            .on(
                "commits/pushed",
                200,
                br#"{"author":{"avatar_url":"https://avatars.githubusercontent.com/u/5?v=4"}}"#,
            )
            .on("avatars.githubusercontent.com/u/5", 200, &png_of((5, 5, 5))),
    );
    let ctx = context(dir.path(), fetch.clone(), None);
    let req = request("me@example.com", &["local1", "pushed"], Some(repo()));
    assert_eq!(
        found_color(&run(resolve(&req, &ctx, SystemTime::now()))),
        Some((5, 5, 5))
    );

    let many = request(
        "other@example.com",
        &["local1", "local1", "local1", "local1", "local1"],
        Some(repo()),
    );
    let before = fetch.calls_to("commits/local1");
    let _ = run(resolve(&many, &ctx, SystemTime::now()));
    assert_eq!(
        fetch.calls_to("commits/local1") - before,
        MAX_SHAS_PER_AUTHOR
    );
}

/// Red if `blocked_until` is ignored (the second author calls the API
/// again).
#[test]
#[cfg(feature = "github")]
fn a_rate_limit_stops_every_api_call_until_it_resets() {
    let dir = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let fetch = Arc::new(
        Canned::default()
            .on("gravatar.com", 404, b"")
            .rate_limited(REPO_URL, now + Duration::from_secs(600)),
    );
    let ctx = context(dir.path(), fetch.clone(), None);
    let first = request("a@example.com", &["abc"], Some(repo()));
    assert!(matches!(
        run(resolve(&first, &ctx, now)),
        Resolution::Unknown
    ));
    let second = request("b@example.com", &["abc"], Some(repo()));
    assert!(matches!(
        run(resolve(&second, &ctx, now)),
        Resolution::Unknown
    ));
    assert_eq!(fetch.calls_to(REPO_URL), 1, "asked again while limited");
    // Nothing remembered on disk: both are asked again next session.
    assert_eq!(ctx.cache.get(&second.hash, now), Lookup::Miss);
    assert_eq!(ctx.cache.get_github(&second.hash, now), GitHubLookup::Miss);
}

/// A private repository without a token answers 404. It is not asked
/// again this session, and nobody is recorded as having no avatar
/// because of it.
#[test]
#[cfg(feature = "github")]
fn a_repository_the_api_cannot_see_is_asked_once_per_session() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(Canned::default().on("gravatar.com", 404, b"").on(
        REPO_URL,
        404,
        br#"{"message":"Not Found"}"#,
    ));
    let ctx = context(dir.path(), fetch.clone(), None);
    let now = SystemTime::now();
    for email in ["a@example.com", "b@example.com", "c@example.com"] {
        let req = request(email, &["abc"], Some(repo()));
        assert!(matches!(run(resolve(&req, &ctx, now)), Resolution::Unknown));
        assert_eq!(ctx.cache.get(&req.hash, now), Lookup::Miss);
    }
    assert_eq!(fetch.calls_to(REPO_URL), 1);
}

#[test]
#[cfg(feature = "github")]
fn a_cached_github_answer_costs_no_api_call() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(Canned::default().on("gravatar.com", 404, b"").on(
        "avatars.githubusercontent.com/u/3",
        200,
        &png_of((3, 3, 3)),
    ));
    let ctx = context(dir.path(), fetch.clone(), None);
    let req = request("me@example.com", &["abc"], Some(repo()));
    ctx.cache
        .put_github(
            &req.hash,
            Some("https://avatars.githubusercontent.com/u/3?v=4"),
        )
        .unwrap();
    assert_eq!(
        found_color(&run(resolve(&req, &ctx, SystemTime::now()))),
        Some((3, 3, 3))
    );
    assert_eq!(fetch.calls_to("api.github.com"), 0);
}

#[test]
#[cfg(feature = "github")]
fn a_noreply_address_is_fetched_directly() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(Canned::default().on(
        "avatars.githubusercontent.com/u/77",
        200,
        &png_of((7, 7, 7)),
    ));
    let ctx = context(dir.path(), fetch.clone(), None);
    let req = request("77+me@users.noreply.github.com", &["abc"], Some(repo()));
    assert_eq!(
        found_color(&run(resolve(&req, &ctx, SystemTime::now()))),
        Some((7, 7, 7))
    );
    assert_eq!(
        fetch.calls.lock().unwrap().len(),
        1,
        "one request, no Gravatar"
    );
}

// ---- ui.avatar_sources: the order, with connected hosting ----

fn gitlab_host() -> GitLabHost {
    GitLabHost {
        base: "https://git.example.com".into(),
    }
}

fn with_hosting(mut req: Request, hosting: Hosting) -> Request {
    req.hosting = hosting;
    req
}

fn hosting_first(gitlab: bool) -> Hosting {
    Hosting {
        gitlab: gitlab.then(gitlab_host),
        bitbucket: None,
        github_connected: !gitlab,
        sources: AvatarSources::HostingGravatar,
    }
}

#[test]
#[cfg(feature = "github")]
fn the_connected_github_account_answers_before_gravatar_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on(
                REPO_URL,
                200,
                br#"{"author":{"avatar_url":"https://avatars.githubusercontent.com/u/9?v=4"}}"#,
            )
            .on("avatars.githubusercontent.com/u/9", 200, &png_of((9, 9, 9)))
            .on("gravatar.com", 200, &png_of((1, 1, 1))),
    );
    let ctx = context(dir.path(), fetch.clone(), Some("tok"));
    let req = with_hosting(
        request("ada@example.com", &["abc"], Some(repo())),
        hosting_first(false),
    );
    let resolution = run(resolve(&req, &ctx, SystemTime::now()));
    assert_eq!(found_color(&resolution), Some((9, 9, 9)));
    assert_eq!(fetch.calls_to("gravatar.com"), 0, "Gravatar never asked");
}

/// Red if the `search_allowed` token test is dropped (the search runs
/// without a connected token).
#[test]
#[cfg(feature = "github")]
fn a_connected_token_finds_the_account_by_email_when_the_commit_has_none() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on(REPO_URL, 200, br#"{"author":null}"#)
            .on(
                "api.github.com/search/users",
                200,
                br#"{"items":[{"avatar_url":"https://avatars.githubusercontent.com/u/5?v=4"}]}"#,
            )
            .on("avatars.githubusercontent.com/u/5", 200, &png_of((5, 5, 5)))
            .on("gravatar.com", 404, b""),
    );
    let ctx = context(dir.path(), fetch.clone(), Some("tok"));
    let req = with_hosting(
        request("ada@example.com", &["abc"], Some(repo())),
        hosting_first(false),
    );
    let resolution = run(resolve(&req, &ctx, SystemTime::now()));
    assert_eq!(found_color(&resolution), Some((5, 5, 5)));
    assert_eq!(fetch.calls_to("search/users"), 1);

    // Without a token the search is never sent.
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on(REPO_URL, 200, br#"{"author":null}"#)
            .on("gravatar.com", 404, b""),
    );
    let ctx = context(dir.path(), fetch.clone(), None);
    let resolution = run(resolve(&req, &ctx, SystemTime::now()));
    assert!(matches!(resolution, Resolution::None));
    assert_eq!(fetch.calls_to("search/users"), 0);
}

#[cfg(feature = "gitlab")]
fn gitlab_ctx(dir: &std::path::Path, fetch: Arc<Canned>, token: Option<&'static str>) -> Context {
    context(dir, fetch, None).with_gitlab_tokens(Box::new(move |base| {
        assert_eq!(base, "https://git.example.com");
        token.map(str::to_string)
    }))
}

#[test]
#[cfg(feature = "gitlab")]
fn a_connected_gitlab_host_supplies_the_picture_before_gravatar() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on(
                "git.example.com/api/v4/avatar",
                200,
                br#"{"avatar_url":"https://git.example.com/uploads/u.png"}"#,
            )
            .on("git.example.com/uploads/u.png", 200, &png_of((7, 7, 7)))
            .on("gravatar.com", 200, &png_of((1, 1, 1))),
    );
    let ctx = gitlab_ctx(dir.path(), fetch.clone(), Some("glpat"));
    let req = with_hosting(request("ada@example.com", &[], None), hosting_first(true));
    let resolution = run(resolve(&req, &ctx, SystemTime::now()));
    assert_eq!(found_color(&resolution), Some((7, 7, 7)));
    assert_eq!(fetch.calls_to("gravatar.com"), 0);
    // The token went to the connected host only.
    let calls = fetch.calls.lock().unwrap();
    assert!(calls
        .iter()
        .any(|(u, t)| u.contains("/api/v4/avatar") && t.as_deref() == Some("glpat")));
    assert!(calls
        .iter()
        .filter(|(u, _)| u.contains("uploads"))
        .all(|(_, t)| t.is_none()));
}

/// GitLab answers an unknown address with a Gravatar URL: the order
/// moves on to Gravatar itself, then the fallback.
#[test]
#[cfg(feature = "gitlab")]
fn gitlabs_gravatar_stand_in_falls_through_to_gravatar_then_none() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on(
                "api/v4/avatar",
                200,
                br#"{"avatar_url":"https://www.gravatar.com/avatar/x?d=identicon"}"#,
            )
            .on("gravatar.com/avatar", 404, b""),
    );
    let ctx = gitlab_ctx(dir.path(), fetch.clone(), None);
    let req = with_hosting(request("ada@example.com", &[], None), hosting_first(true));
    let resolution = run(resolve(&req, &ctx, SystemTime::now()));
    assert!(matches!(resolution, Resolution::None), "{resolution:?}");
    // Asked in the order: the host, then Gravatar.
    let calls = fetch.calls.lock().unwrap();
    assert!(calls[0].0.contains("api/v4/avatar"), "{calls:?}");
    assert!(calls[1].0.contains("gravatar.com"), "{calls:?}");
}

#[cfg(feature = "bitbucket")]
const BB_COMMIT: &str = "api.bitbucket.org/2.0/repositories/ws/repo/commit/";

#[cfg(feature = "bitbucket")]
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

#[cfg(feature = "bitbucket")]
fn bitbucket_hosting() -> Hosting {
    Hosting {
        bitbucket: Some(bitbucket_repo()),
        sources: AvatarSources::HostingGravatar,
        ..Hosting::default()
    }
}

#[cfg(feature = "bitbucket")]
fn bitbucket_ctx(dir: &std::path::Path, fetch: Arc<Canned>) -> Context {
    context(dir, fetch, None).with_bitbucket_auth(Box::new(|_| {
        Some(Auth::Basic {
            user: "me@x.test".into(),
            token: "tok".into(),
        })
    }))
}

#[cfg(feature = "bitbucket")]
const BB_LINKED: &[u8] = br#"{"author":{"raw":"Ada <ada@example.com>","user":{
    "links":{"avatar":{"href":"https://bitbucket.org/account/ada/avatar/32/"}}}}}"#;

#[test]
#[cfg(feature = "bitbucket")]
fn the_linked_account_picture_is_fetched_with_credentials_for_the_api_only() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on(BB_COMMIT, 200, BB_LINKED)
            .on("bitbucket.org/account/ada/avatar", 200, &png_of((4, 5, 6)))
            .on("gravatar.com", 200, &png_of((1, 1, 1))),
    );
    let ctx = bitbucket_ctx(dir.path(), fetch.clone());
    let req = with_hosting(
        request("ada@example.com", &["abc"], None),
        bitbucket_hosting(),
    );
    let resolution = run(resolve(&req, &ctx, SystemTime::now()));
    assert_eq!(found_color(&resolution), Some((4, 5, 6)));
    assert_eq!(fetch.calls_to("gravatar.com"), 0);
    let calls = fetch.calls.lock().unwrap();
    assert!(calls
        .iter()
        .any(|(u, t)| u.contains(BB_COMMIT) && t.as_deref().is_some_and(|t| t.contains("Basic"))));
    assert!(calls
        .iter()
        .filter(|(u, _)| u.contains("avatar"))
        .all(|(_, t)| t.is_none()));
}

/// A definite "no account" is remembered on disk and not asked again.
#[test]
#[cfg(feature = "bitbucket")]
fn an_author_without_an_account_is_remembered_and_falls_through() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(
        Canned::default()
            .on(
                BB_COMMIT,
                200,
                br#"{"author":{"raw":"Ada <ada@example.com>"}}"#,
            )
            .on("gravatar.com", 200, &png_of((2, 2, 2))),
    );
    let ctx = bitbucket_ctx(dir.path(), fetch.clone());
    let req = with_hosting(
        request("ada@example.com", &["abc"], None),
        bitbucket_hosting(),
    );
    let first = run(resolve(&req, &ctx, SystemTime::now()));
    assert_eq!(found_color(&first), Some((2, 2, 2)));
    // Same author in another session: Bitbucket's answer is cached.
    let again = bitbucket_ctx(dir.path(), fetch.clone());
    let other = Request {
        hash: format!("{}-2", req.hash),
        ..req.clone()
    };
    let _ = run(resolve(&other, &again, SystemTime::now()));
    let _ = run(resolve(&req, &again, SystemTime::now()));
    assert_eq!(
        fetch.calls_to(BB_COMMIT),
        2,
        "the cached author is not asked again"
    );
}

#[test]
#[cfg(feature = "bitbucket")]
fn an_unpushed_commit_tries_the_next_sha_and_a_rate_limit_pauses_bitbucket() {
    let dir = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let fetch = Arc::new(
        Canned::default()
            .on("/commit/aaa", 404, b"")
            .on("/commit/bbb", 200, BB_LINKED)
            .on("bitbucket.org/account/ada/avatar", 200, &png_of((3, 3, 3))),
    );
    let ctx = bitbucket_ctx(dir.path(), fetch.clone());
    let req = with_hosting(
        request("ada@example.com", &["aaa", "bbb"], None),
        bitbucket_hosting(),
    );
    assert_eq!(found_color(&run(resolve(&req, &ctx, now))), Some((3, 3, 3)));
    assert_eq!(fetch.calls_to("/commit/"), 2);

    let limited =
        Arc::new(Canned::default().rate_limited(BB_COMMIT, now + Duration::from_secs(600)));
    let dir2 = tempfile::tempdir().unwrap();
    let ctx = bitbucket_ctx(dir2.path(), limited.clone());
    let a = with_hosting(
        request("a@example.com", &["aaa"], None),
        bitbucket_hosting(),
    );
    let b = with_hosting(
        request("b@example.com", &["bbb"], None),
        bitbucket_hosting(),
    );
    assert!(!matches!(run(resolve(&a, &ctx, now)), Resolution::Found(_)));
    assert!(!matches!(run(resolve(&b, &ctx, now)), Resolution::Found(_)));
    assert_eq!(limited.calls_to(BB_COMMIT), 1, "paused until the reset");
}

#[test]
#[cfg(feature = "bitbucket")]
fn an_unreachable_repository_is_not_asked_again_this_session() {
    let dir = tempfile::tempdir().unwrap();
    let fetch = Arc::new(Canned::default().on(BB_COMMIT, 403, b""));
    let ctx = bitbucket_ctx(dir.path(), fetch.clone());
    for email in ["a@example.com", "b@example.com"] {
        let req = with_hosting(request(email, &["abc"], None), bitbucket_hosting());
        let resolution = run(resolve(&req, &ctx, SystemTime::now()));
        // Nothing definite is remembered about the author.
        assert!(matches!(resolution, Resolution::Unknown), "{resolution:?}");
    }
    assert_eq!(fetch.calls_to(BB_COMMIT), 1);
}
