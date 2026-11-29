//! Author avatars, the frontend-neutral half: where a picture can come from
//! and what is drawn when none does. Pure functions of strings and settings,
//! no I/O, no toolkit; the terminal UI and the desktop UI both build on it so
//! an author looks the same in both. The fetching and the disk cache are
//! `gitpoulpi-link`'s `avatar` module.
//!
//! - [`gravatar`] -- the SHA-256 email hash (the cache key and identity) and
//!   the Gravatar URL.
//! - [`github`], [`gitlab`], [`bitbucket`] -- the code hosts as sources:
//!   noreply addresses, remotes, API URLs and answer parsing.
//! - [`plan`] -- which sources are tried, in which order
//!   (`ui.avatar_sources`).
//! - [`identicon`] -- the picture an author gets when no source knows them.
//! - [`crate::avatar_badge`] -- the initials badge, the last fallback.
//! - [`image`] -- the decoded picture type ([`RgbaImage`]).

pub mod bitbucket;
pub mod github;
pub mod gitlab;
pub mod gravatar;
pub mod identicon;
pub mod image;
pub mod plan;

use gitpoulpi_config::{Integration, IntegrationKind};

pub use image::RgbaImage;
pub use plan::{fetch_size, plan, plan_with, Hosting, Providers, Request, Source};

/// Whether an enabled github.com integration is connected (the avatar
/// worker may then use its token for the user search).
pub fn github_connected(integrations: &[Integration]) -> bool {
    integrations.iter().any(|i| {
        i.kind == IntegrationKind::Github && i.enabled && github::is_github_dot_com(&i.url)
    })
}
