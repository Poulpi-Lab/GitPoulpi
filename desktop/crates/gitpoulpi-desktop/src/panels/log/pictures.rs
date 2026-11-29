//! The pictures behind the Log's author avatars: found with the pipeline the terminal UI uses
//! (`gitpoulpi_link::avatar`: the shared disk cache, a GitHub noreply address, Gravatar, the connected
//! code hosts, in the order of `ui.avatar_sources`), never on the UI thread.
//!
//! A row asks [`Pictures::shown`], which answers from memory only: the picture when it is known, the
//! fallback (`ui.avatar_fallback`) while it is not or when there is none. The first ask for an author
//! queues a lookup; [`Pictures::flush`] (called once per render) starts the queued ones on the pictures'
//! own runtime and repaints the Log when one is answered. Each window keeps its answers in memory for
//! its lifetime, so an author is looked up at most once.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use gitpoulpi_app::avatar::bitbucket;
use gitpoulpi_app::avatar::github;
use gitpoulpi_app::avatar::gitlab;
use gitpoulpi_app::avatar::gravatar::email_hash;
use gitpoulpi_app::avatar::plan::MAX_SHAS_PER_AUTHOR;
use gitpoulpi_app::avatar::{github_connected, identicon, Hosting, Request, RgbaImage};
use gitpoulpi_config::{AvatarFallback, AvatarSources, Integration};
use gitpoulpi_core::domain::Remote;
use gitpoulpi_link::avatar::fetch::Offline;
use gitpoulpi_link::avatar::{resolve, AvatarCache, Context, Fetch, Resolution};
use gpui_kit::{App, Global, Image, ImageFormat, WeakEntity};

use super::LogPanel;

/// The square box, in pixels, a found picture is scaled to: enough for a 2x or 3x window scale of the
/// biggest avatar the Log draws (about 17 px).
pub const BOX_PX: u32 = 64;
/// The side of the identicon picture standing in for an author.
pub const IDENTICON_PX: u32 = 50;

/// Where the Log's pictures come from. The app installs the real network ([`install_network`]); without
/// it (every test) nothing is fetched, only the disk cache is read.
#[derive(Clone)]
pub struct AvatarSetup {
    pub fetch: Arc<dyn Fetch>,
    /// The directory of the disk cache; `None` is the one the terminal UI shares.
    pub cache_dir: Option<PathBuf>,
}

impl Global for AvatarSetup {}

/// Lets the Log's pictures use the network (Gravatar and the code hosts' APIs) and the shared cache.
pub fn install_network(cx: &mut App) {
    let fetch: Arc<dyn Fetch> = match gitpoulpi_link::avatar::TransportFetch::network() {
        Some(fetch) => Arc::new(fetch),
        None => Arc::new(Offline),
    };
    cx.set_global(AvatarSetup {
        fetch,
        cache_dir: None,
    });
}

/// What a row draws for one author.
#[derive(Clone)]
pub enum Shown {
    /// The author's picture.
    Picture(Arc<Image>),
    /// The identicon of the address (`gitpoulpi_app::avatar::identicon::rgba`).
    Identicon(Arc<Image>),
    /// The initials badge.
    Initials,
}

enum Entry {
    Ready(Arc<Image>),
    /// No source has a picture, or none could answer.
    Unavailable,
}

#[derive(Default)]
struct State {
    memory: HashMap<String, Entry>,
    inflight: HashSet<String>,
    /// Lookups asked for since the last flush.
    wanted: Vec<Request>,
    hashes: HashMap<String, String>,
    identicons: HashMap<String, Arc<Image>>,
    github_repo: Option<github::GitHubRepo>,
    hosting: Hosting,
}

pub struct Pictures {
    ctx: Arc<Context>,
    runtime: Mutex<Option<tokio::runtime::Runtime>>,
    state: Mutex<State>,
}

impl Pictures {
    pub fn new(
        setup: Option<AvatarSetup>,
        default_dir: PathBuf,
        integrations: &[Integration],
    ) -> Self {
        let setup = setup.unwrap_or(AvatarSetup {
            fetch: Arc::new(Offline),
            cache_dir: None,
        });
        let dir = setup.cache_dir.unwrap_or(default_dir);
        let ctx = Context::new(
            AvatarCache::new(dir),
            setup.fetch,
            BOX_PX,
            gitpoulpi_link::avatar::tokens::github_token_provider(integrations),
        )
        .with_gitlab_tokens(gitpoulpi_link::avatar::tokens::gitlab_token_provider(
            integrations,
        ));
        Pictures {
            ctx: Arc::new(ctx),
            runtime: Mutex::new(None),
            state: Mutex::default(),
        }
    }

    /// The directory the terminal UI keeps its pictures in.
    pub fn shared_cache_dir(paths: Option<&gitpoulpi_config::ConfigPaths>) -> PathBuf {
        paths
            .map(|p| p.cache_dir().join("avatars-v2"))
            .unwrap_or_else(std::env::temp_dir)
    }

    /// `ui.avatar_sources`: a change makes the authors without a picture be looked up again.
    pub fn set_sources(&self, sources: AvatarSources) {
        let mut st = self.state.lock().unwrap();
        if st.hosting.sources != sources {
            st.hosting.sources = sources;
            st.memory.retain(|_, e| matches!(e, Entry::Ready(_)));
        }
    }

    /// The window's remotes and the connected integrations: where the hosting APIs may be asked.
    pub fn set_remotes(&self, remotes: &[Remote], integrations: &[Integration]) {
        let pairs = || {
            remotes
                .iter()
                .map(|r| (r.name.as_str(), r.fetch_url.as_str()))
        };
        let mut st = self.state.lock().unwrap();
        st.github_repo = github::pick_repo(pairs());
        st.hosting.gitlab = gitlab::pick_host(pairs(), integrations);
        st.hosting.bitbucket = bitbucket::pick_repo(pairs(), integrations);
        st.hosting.github_connected = github_connected(integrations);
    }

    /// What to draw for `email` now; a lookup is queued the first time an author is asked about.
    pub fn shown(&self, email: &str, sha: &str, fallback: AvatarFallback) -> Shown {
        let mut st = self.state.lock().unwrap();
        let hash = st
            .hashes
            .entry(email.to_string())
            .or_insert_with(|| email_hash(email))
            .clone();
        if let Some(Entry::Ready(image)) = st.memory.get(&hash) {
            return Shown::Picture(image.clone());
        }
        if !st.memory.contains_key(&hash) {
            if st.inflight.insert(hash.clone()) {
                let request = Request {
                    hash: hash.clone(),
                    email: email.to_string(),
                    shas: Vec::new(),
                    repo: st.github_repo.clone(),
                    hosting: st.hosting.clone(),
                };
                st.wanted.push(request);
            }
            if let Some(req) = st.wanted.iter_mut().find(|r| r.hash == hash) {
                if !sha.is_empty()
                    && req.shas.len() < MAX_SHAS_PER_AUTHOR
                    && !req.shas.iter().any(|s| s == sha)
                {
                    req.shas.push(sha.to_string());
                }
            }
        }
        match fallback {
            AvatarFallback::Initials => Shown::Initials,
            AvatarFallback::Identicon => Shown::Identicon(
                st.identicons
                    .entry(hash)
                    .or_insert_with(|| {
                        Arc::new(Image::from_bytes(
                            ImageFormat::Png,
                            encode_png(&identicon::rgba(email, IDENTICON_PX)),
                        ))
                    })
                    .clone(),
            ),
        }
    }

    /// Starts the lookups asked for since the last call, off the UI thread; the Log repaints as each
    /// one is answered.
    pub fn flush(self: &Arc<Self>, log: &WeakEntity<LogPanel>, cx: &mut App) {
        let wanted = std::mem::take(&mut self.state.lock().unwrap().wanted);
        for request in wanted {
            let hash = request.hash.clone();
            let (tx, rx) = tokio::sync::oneshot::channel();
            let ctx = self.ctx.clone();
            {
                let mut rt = self.runtime.lock().unwrap();
                let rt = rt.get_or_insert_with(|| {
                    tokio::runtime::Builder::new_multi_thread()
                        .worker_threads(2)
                        .enable_all()
                        .build()
                        .expect("the avatar runtime")
                });
                rt.spawn(async move {
                    let found = match resolve(&request, &ctx, SystemTime::now()).await {
                        Resolution::Found(full) => {
                            let small = scale_down(&full, BOX_PX);
                            Some(Arc::new(Image::from_bytes(
                                ImageFormat::Png,
                                encode_png(&small),
                            )))
                        }
                        Resolution::None | Resolution::Unknown => None,
                    };
                    let _ = tx.send(found);
                });
            }
            let (this, log) = (self.clone(), log.clone());
            cx.spawn(async move |cx| {
                let found = rx.await.ok().flatten();
                {
                    let mut st = this.state.lock().unwrap();
                    st.inflight.remove(&hash);
                    st.memory
                        .insert(hash, found.map_or(Entry::Unavailable, Entry::Ready));
                }
                let _ = log.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        if let Some(rt) = self.runtime.lock().unwrap().take() {
            rt.shutdown_background();
        }
    }
}

/// `image` scaled to fit a `side` x `side` box (never enlarged), averaging the source pixels each
/// destination pixel covers.
pub fn scale_down(image: &RgbaImage, side: u32) -> RgbaImage {
    let (w, h) = (image.width, image.height);
    if w == 0 || h == 0 || (w <= side && h <= side) {
        return image.clone();
    }
    let k = side as f32 / w.max(h) as f32;
    let (dw, dh) = (
        ((w as f32 * k) as u32).max(1),
        ((h as f32 * k) as u32).max(1),
    );
    let mut data = Vec::with_capacity((dw * dh * 4) as usize);
    for y in 0..dh {
        let (y0, y1) = (y * h / dh, ((y + 1) * h / dh).max(y * h / dh + 1).min(h));
        for x in 0..dw {
            let (x0, x1) = (x * w / dw, ((x + 1) * w / dw).max(x * w / dw + 1).min(w));
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let at = ((sy * w + sx) * 4) as usize;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += u32::from(image.data[at + c]);
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)).max(1);
            data.extend(sum.iter().map(|s| (s / n) as u8));
        }
    }
    RgbaImage {
        width: dw,
        height: dh,
        data,
    }
}

/// The picture as a PNG, the form the toolkit's `Image` takes.
pub fn encode_png(image: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(&image.data);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_averages_and_never_enlarges() {
        let big = RgbaImage::new(128, 96, (10, 20, 30));
        let small = scale_down(&big, 64);
        assert_eq!((small.width, small.height), (64, 48));
        assert_eq!(small.pixel(3, 3), Some((10, 20, 30)));
        let tiny = RgbaImage::new(20, 20, (1, 2, 3));
        assert_eq!(scale_down(&tiny, 64).width, 20);
    }
}
