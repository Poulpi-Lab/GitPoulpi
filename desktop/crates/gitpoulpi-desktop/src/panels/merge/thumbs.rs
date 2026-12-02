//! The pictures of a picture conflict: each side's card shows the picture of its stage, read-only and
//! fitted (the terminal's `image_view::split::thumbs`). The bytes come from the daemon through the same
//! read the image view uses (`FileInsightKind::ImageBytes(DiffContentSide::Stage(n))`), so LFS pointers
//! and the size cap behave as they do there. The window sends the requests ([`MergePanel::thumb_requests`])
//! and hands the answers back ([`MergePanel::offer_thumb`]).

use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_core::domain::{ConflictSide, Oid};
use gitpoulpi_link::{
    DiffContentSide, FileInsightKind, FileInsightOutcome, FileInsightPayload, FileInsightRequest,
};
use gpui_kit::{Context, Image};

use super::cards::CardKind;
use super::MergePanel;

/// What one side's picture is doing.
#[derive(Clone)]
pub enum Slot {
    /// The read is out.
    Loading,
    Ready(Arc<Image>),
    /// Nothing to draw, and why (not a picture, too large, an LFS file that is not local...).
    Note(String),
}

#[derive(Default)]
pub struct Thumbs {
    /// The conflict the reads were made for: a different one starts them over.
    key: Option<(PathBuf, Vec<(ConflictSide, Oid)>)>,
    slots: Vec<(ConflictSide, FileInsightRequest, Slot)>,
}

impl Thumbs {
    pub fn slot(&self, side: ConflictSide) -> Option<&Slot> {
        self.slots
            .iter()
            .find(|(s, _, _)| *s == side)
            .map(|(_, _, slot)| slot)
    }

    /// Whether any picture is being shown or fetched.
    pub fn any(&self) -> bool {
        !self.slots.is_empty()
    }
}

/// The stage number git gives a side.
pub fn stage_number(side: ConflictSide) -> u8 {
    match side {
        ConflictSide::Base => 1,
        ConflictSide::Ours => 2,
        ConflictSide::Theirs => 3,
    }
}

impl MergePanel {
    /// What side `side`'s picture is doing (`None`: this conflict shows no pictures).
    pub fn thumb(&self, side: ConflictSide) -> Option<&Slot> {
        self.thumbs.slot(side)
    }

    /// The reads this conflict's pictures need, once per conflict (`None` of them when the conflict is not
    /// a picture, or `ui.image_view` is off). The window sends them to the link.
    pub fn thumb_requests(&mut self, cx: &gpui_kit::App) -> Vec<FileInsightRequest> {
        let wanted = self
            .card()
            .is_some_and(|c| matches!(c.kind, CardKind::Binary | CardKind::LfsPointer))
            && gitpoulpi_app::image_view::info::has_image_extension(self.path())
            && crate::prefs::PrefsStore::get(cx).common().ui.image_view;
        if !wanted {
            self.thumbs = Thumbs::default();
            return Vec::new();
        }
        let entry = &self.model().merge().entry;
        let stages: Vec<(ConflictSide, Oid)> =
            [ConflictSide::Ours, ConflictSide::Theirs, ConflictSide::Base]
                .into_iter()
                .filter_map(|s| entry.stage(s).map(|st| (s, st.oid)))
                .collect();
        let key = (self.path().to_path_buf(), stages.clone());
        if self.thumbs.key.as_ref() == Some(&key) {
            return Vec::new();
        }
        let path = self.path().to_path_buf();
        self.thumbs.slots = stages
            .iter()
            .map(|(side, _)| {
                let request = FileInsightRequest {
                    path: path.clone(),
                    at: Oid([0u8; 20]),
                    kind: FileInsightKind::ImageBytes(DiffContentSide::Stage(stage_number(*side))),
                    worktree: false,
                    staged: false,
                };
                (*side, request, Slot::Loading)
            })
            .collect();
        self.thumbs.key = Some(key);
        self.thumbs
            .slots
            .iter()
            .map(|(_, r, _)| r.clone())
            .collect()
    }

    /// Takes the answer to one of this card's reads; hands anything else back.
    pub fn offer_thumb(
        &mut self,
        outcome: FileInsightOutcome,
        cx: &mut Context<Self>,
    ) -> Option<FileInsightOutcome> {
        let Some(at) = self
            .thumbs
            .slots
            .iter()
            .position(|(_, r, _)| *r == outcome.request)
        else {
            return Some(outcome);
        };
        let max = u64::from(
            crate::prefs::PrefsStore::get(cx)
                .common()
                .ui
                .image_view_max_mib,
        ) * 1024
            * 1024;
        self.thumbs.slots[at].2 = match outcome.result {
            Err(e) => Slot::Note(gitpoulpi_i18n::msg::image_view::read_failed(e)),
            Ok(FileInsightPayload::ImageBytes(bytes)) => {
                crate::panels::file_views::image::thumb_of(bytes.body, max)
            }
            Ok(_) => Slot::Note(
                gitpoulpi_i18n::msg::image_view::NOT_AN_IMAGE
                    .get()
                    .to_string(),
            ),
        };
        cx.notify();
        None
    }
}
