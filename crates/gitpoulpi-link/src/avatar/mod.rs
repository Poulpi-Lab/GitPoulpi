//! Author avatars, the fetching half (the pure half is
//! `gitpoulpi_app::avatar`): find one author's picture from the disk cache,
//! a noreply address, Gravatar or the connected code hosts, and hand back
//! decoded pixels the frontend draws however it likes. Shared by the
//! terminal UI (which scales it into terminal image protocols) and the
//! desktop UI.
//!
//! - [`cache`] -- the on-disk cache (hit / negative / expiry).
//! - [`fetch`] -- [`Fetch`] and [`TransportFetch`]: HTTP through
//!   `gitpoulpi-hosting`'s `HttpTransport`, bounded concurrency and
//!   timeouts; tests hand it a `RecordedTransport`, so no socket opens.
//! - [`decode`] -- PNG/JPEG bytes to an [`RgbaImage`].
//! - [`resolve`] -- the pipeline: [`resolve::resolve`] with a
//!   [`resolve::Context`] answers [`resolve::Resolution`].
//! - [`tokens`] -- credentials from the integrations.
//!
//! The privacy gate stays with the caller: nothing here runs unless the
//! frontend decided `ui.avatars` is on, and `ui.avatar_sources` (carried in
//! the request's `Hosting`) decides whether Gravatar and/or the hosting APIs
//! are asked.

pub mod cache;
pub mod decode;
pub mod fetch;
pub mod resolve;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;
pub mod tokens;

pub use cache::AvatarCache;
pub use fetch::{Fetch, Fetched, Target, TransportFetch};
pub use resolve::{resolve, Context, Resolution, TokenProvider};
