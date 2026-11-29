//! The network, as the avatar pipeline sees it: [`Fetch`], one GET answered
//! with a status and a body, and [`TransportFetch`], the implementation over
//! `gitpoulpi-hosting`'s [`HttpTransport`] (so tests never open a socket:
//! they hand it a `RecordedTransport`, and `ReqwestTransport` is the only
//! thing that talks to a host).

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gitpoulpi_app::avatar::bitbucket::Auth;
use gitpoulpi_hosting::{HttpRequest, HttpTransport};

/// A hung DNS lookup or a slow host must not occupy a permit
/// indefinitely; the Log has already moved on by then.
pub const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

/// However many rows are visible, the ceiling on simultaneous outbound
/// requests - deliberately small (third-party hosts whose limits this
/// project does not control).
pub const MAX_CONCURRENT_FETCHES: usize = 4;

/// When GitHub says "rate limited" without saying until when.
const DEFAULT_RATE_LIMIT_PAUSE: Duration = Duration::from_secs(60 * 60);

/// What one request is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'a> {
    /// A picture: no credentials, whatever image host the URL names.
    Image,
    /// A GitHub REST call: the JSON media type and API version headers,
    /// and the token when there is one. The token is only ever sent to
    /// `api.github.com`, never to an image host.
    GitHubApi { token: Option<&'a str> },
    /// A GitLab REST call (JSON, bearer token when there is one). The
    /// token only ever goes to the connected host the URL was built from.
    GitLabApi { token: Option<&'a str> },
    /// A Bitbucket Cloud REST call (JSON). The credentials only ever go to
    /// `api.bitbucket.org`, the host the URL is built on.
    BitbucketApi { auth: Option<&'a Auth> },
}

/// A response, reduced to what the pipeline reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    pub status: u16,
    pub body: Vec<u8>,
    /// Set when the answer is GitHub's rate limit (see
    /// [`rate_limited_until`]).
    pub rate_limited_until: Option<SystemTime>,
}

pub type FetchFuture<'a> = Pin<Box<dyn Future<Output = Option<Fetched>> + Send + 'a>>;

/// The network, as the pipeline sees it. `None` is a transport failure
/// (no connection, TLS, timeout): "unknown", never "none".
pub trait Fetch: Send + Sync {
    fn get<'a>(&'a self, url: &'a str, target: Target<'a>) -> FetchFuture<'a>;
}

/// Whether a response is GitHub's rate limit, and until when: a 403 or
/// 429 with `x-ratelimit-remaining: 0` or a `retry-after`. The reset is
/// `x-ratelimit-reset` (epoch seconds), else `retry-after` (seconds),
/// else an hour.
pub fn rate_limited_until(
    status: u16,
    remaining: Option<&str>,
    reset: Option<&str>,
    retry_after: Option<&str>,
    now: SystemTime,
) -> Option<SystemTime> {
    if status != 403 && status != 429 {
        return None;
    }
    let exhausted = remaining.map(str::trim) == Some("0");
    let retry_after = retry_after.and_then(|v| v.trim().parse::<u64>().ok());
    if !exhausted && retry_after.is_none() {
        return None;
    }
    if let Some(reset) = reset.and_then(|v| v.trim().parse::<u64>().ok()) {
        return Some(UNIX_EPOCH + Duration::from_secs(reset));
    }
    Some(now + retry_after.map_or(DEFAULT_RATE_LIMIT_PAUSE, Duration::from_secs))
}

/// The network when no HTTP client could be built (or the build has none):
/// every request fails, so a lookup serves from the disk cache and falls back
/// to the identicon or initials.
pub struct Offline;

impl Fetch for Offline {
    fn get<'a>(&'a self, _url: &'a str, _target: Target<'a>) -> FetchFuture<'a> {
        Box::pin(async { None })
    }
}

/// The headers one [`Target`] needs. Credentials are only ever built for
/// the API targets, never for [`Target::Image`].
fn headers_for(target: Target<'_>) -> Vec<(String, String)> {
    let mut headers = Vec::new();
    let bearer = |token: &str| ("Authorization".to_string(), format!("Bearer {token}"));
    match target {
        Target::Image => {}
        Target::BitbucketApi { auth } => {
            headers.push(("Accept".into(), "application/json".into())); // i18n-english
            match auth {
                Some(Auth::Basic { user, token }) => {
                    let pair = format!("{user}:{token}");
                    headers.push((
                        "Authorization".into(),
                        format!("Basic {}", gitpoulpi_hosting::auth::base64(pair.as_bytes())),
                    ));
                }
                Some(Auth::Bearer(token)) => headers.push(bearer(token)),
                None => {}
            }
        }
        Target::GitHubApi { token } => {
            headers.push(("Accept".into(), "application/vnd.github+json".into())); // i18n-english
            headers.push(("X-GitHub-Api-Version".into(), "2022-11-28".into()));
            if let Some(token) = token {
                headers.push(bearer(token));
            }
        }
        Target::GitLabApi { token } => {
            headers.push(("Accept".into(), "application/json".into())); // i18n-english
            if let Some(token) = token {
                headers.push(bearer(token));
            }
        }
    }
    headers
}

/// [`Fetch`] over an [`HttpTransport`], at most [`MAX_CONCURRENT_FETCHES`]
/// requests in flight, each bounded by [`FETCH_TIMEOUT`] (so a permit is
/// never held by one hung connection). A transport that cannot carry a
/// binary body answers `None` for everything: every author then falls back
/// to the identicon or initials.
pub struct TransportFetch {
    transport: Arc<dyn HttpTransport>,
    permits: tokio::sync::Semaphore,
}

impl TransportFetch {
    pub fn new(transport: Arc<dyn HttpTransport>) -> TransportFetch {
        TransportFetch {
            transport,
            permits: tokio::sync::Semaphore::new(MAX_CONCURRENT_FETCHES),
        }
    }

    /// Over the real network (`ReqwestTransport`), `None` when no HTTP
    /// client could be built (no TLS backend?).
    #[cfg(feature = "avatar-fetch")]
    pub fn network() -> Option<TransportFetch> {
        let transport = gitpoulpi_hosting::ReqwestTransport::with_timeout(FETCH_TIMEOUT).ok()?;
        Some(TransportFetch::new(Arc::new(transport)))
    }
}

impl Fetch for TransportFetch {
    fn get<'a>(&'a self, url: &'a str, target: Target<'a>) -> FetchFuture<'a> {
        Box::pin(async move {
            let _permit = self.permits.acquire().await.ok()?;
            let mut request = HttpRequest::get(url);
            request.headers = headers_for(target);
            let response = tokio::time::timeout(FETCH_TIMEOUT, self.transport.fetch_bytes(request))
                .await
                .ok()?
                .ok()?;
            let header = |name: &str| {
                response
                    .headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(name))
                    .map(|(_, v)| v.as_str())
            };
            let rate_limited_until = rate_limited_until(
                response.status,
                header("x-ratelimit-remaining"),
                header("x-ratelimit-reset"),
                header("retry-after"),
                SystemTime::now(),
            );
            Some(Fetched {
                status: response.status,
                body: response.body,
                rate_limited_until,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_limit_headers_are_read_as_documented() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000);
        assert_eq!(
            rate_limited_until(403, Some("0"), Some("1600"), None, now),
            Some(UNIX_EPOCH + Duration::from_secs(1_600))
        );
        assert_eq!(
            rate_limited_until(429, None, None, Some("30"), now),
            Some(now + Duration::from_secs(30))
        );
        assert_eq!(
            rate_limited_until(403, Some("0"), None, None, now),
            Some(now + DEFAULT_RATE_LIMIT_PAUSE)
        );
        // A 403 that is not the rate limit (no access), and a success.
        assert_eq!(
            rate_limited_until(403, Some("41"), Some("1600"), None, now),
            None
        );
        assert_eq!(
            rate_limited_until(200, Some("0"), Some("1600"), None, now),
            None
        );
    }

    fn run<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(future)
    }

    /// Credentials go with the API targets only, never with a picture.
    #[test]
    fn only_the_api_targets_carry_credentials() {
        assert!(headers_for(Target::Image).is_empty());
        let github = headers_for(Target::GitHubApi { token: Some("t") });
        assert!(github.contains(&("Authorization".into(), "Bearer t".into())));
        let basic = Auth::Basic {
            user: "me".into(),
            token: "tok".into(),
        };
        let bitbucket = headers_for(Target::BitbucketApi { auth: Some(&basic) });
        let auth = bitbucket
            .iter()
            .find(|(k, _)| k == "Authorization")
            .map(|(_, v)| v.as_str());
        assert_eq!(auth, Some("Basic bWU6dG9r"));
    }

    /// The fetch goes through the injected transport: status, body and the
    /// rate-limit headers come back, and nothing opens a socket.
    #[test]
    fn a_fetch_reads_status_body_and_the_rate_limit_from_the_transport() {
        let transport = Arc::new(
            gitpoulpi_hosting::RecordedTransport::new()
                .on("/commits/", 404, "nope")
                .on("img.example", 200, "PNGBYTES"),
        );
        let fetch = TransportFetch::new(transport.clone());
        let image = run(fetch.get("https://img.example/a.png", Target::Image)).unwrap();
        assert_eq!(
            (image.status, image.body.as_slice()),
            (200, &b"PNGBYTES"[..])
        );
        let api = run(fetch.get(
            "https://api.example/commits/abc",
            Target::GitHubApi { token: Some("tok") },
        ))
        .unwrap();
        assert_eq!(api.status, 404);
        let seen = transport.requests();
        assert_eq!(seen.len(), 2);
        assert!(!seen[0].headers.iter().any(|(k, _)| k == "Authorization"));
        assert!(seen[1]
            .headers
            .contains(&("Authorization".into(), "Bearer tok".into())));
    }

    /// A transport that cannot carry bytes is "unknown", never a panic.
    #[test]
    fn a_transport_that_cannot_fetch_is_a_transport_failure() {
        struct Refuses;
        #[async_trait::async_trait]
        impl HttpTransport for Refuses {
            async fn send(
                &self,
                _request: HttpRequest,
            ) -> gitpoulpi_hosting::Result<gitpoulpi_hosting::HttpResponse> {
                unreachable!()
            }
        }
        let fetch = TransportFetch::new(Arc::new(Refuses));
        assert!(run(fetch.get("https://x.example/a.png", Target::Image)).is_none());
    }
}
