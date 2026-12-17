//! The authors' avatars in the file views (the Blame's annotation, the File History's rows): the Log's
//! own pictures and fallback, so an author looks the same everywhere. `ui.avatars = off` draws none.

use std::sync::Arc;

use gitpoulpi_config::AvatarFallback;
use gpui_kit::{AnyElement, App, Entity, WeakEntity};

use crate::panels::log::avatar::{self, Who};
use crate::panels::log::pictures::Pictures;
use crate::panels::log::LogPanel;
use crate::theme::Skin;

/// What a view needs to draw avatars, a snapshot its row closures own.
#[derive(Clone)]
pub struct Avatars {
    pictures: Arc<Pictures>,
    fallback: AvatarFallback,
    log: WeakEntity<LogPanel>,
}

impl Avatars {
    /// The Log's pictures with the settings read now; `None` when avatars are off.
    pub fn of(log: &Entity<LogPanel>, cx: &App) -> Option<Self> {
        let prefs = crate::prefs::PrefsStore::get(cx);
        if avatar::placement(prefs.ui()) == gitpoulpi_config::AvatarPlacement::Off {
            return None;
        }
        let pictures = log.read(cx).pictures();
        pictures.set_sources(prefs.common().ui.avatar_sources);
        Some(Self {
            pictures,
            fallback: prefs.ui().avatar_fallback,
            log: log.downgrade(),
        })
    }

    /// A round avatar `size` px wide; `ix` names it for the tests.
    pub fn draw(
        &self,
        name: &str,
        email: &str,
        sha: &str,
        ix: usize,
        size: f32,
        skin: &Skin,
    ) -> AnyElement {
        avatar::avatar(
            &Who { name, email, sha },
            ix,
            self.fallback,
            crate::zoom::scale(size),
            skin,
            &self.pictures,
        )
    }

    /// [`draw`](Self::draw) square, with no round crop (the commit details' author).
    pub fn draw_square(
        &self,
        name: &str,
        email: &str,
        sha: &str,
        ix: usize,
        size: f32,
        skin: &Skin,
    ) -> AnyElement {
        avatar::avatar_shaped(
            &Who { name, email, sha },
            ix,
            self.fallback,
            crate::zoom::scale(size),
            skin,
            &self.pictures,
            avatar::Shape::Square,
        )
    }

    /// Starts the lookups the drawn rows asked for; the Log (watched by the view) repaints on each answer.
    pub fn flush(&self, cx: &mut App) {
        self.pictures.flush(&self.log, cx);
    }
}
