//! The Log's Changes column: per-commit file and line counts, asked of the daemon for the commits on
//! screen only, never while the column is hidden, and kept once answered (a commit never changes).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gitpoulpi_core::domain::{CommitStat, Oid, OperationKind};
use gitpoulpi_i18n::msg;
use gpui_kit::{div, Context, Div, FontWeight, Hsla, ParentElement as _, Styled as _};

use super::LogPanel;
use crate::theme::Skin;

/// Most commits held before the cache starts over (a memory bound, not a freshness one).
const CACHE_MAX: usize = 20_000;

/// What the Changes cells know.
#[derive(Default)]
pub(super) struct Stats {
    pub held: Arc<HashMap<Oid, CommitStat>>,
    asked: HashSet<Oid>,
}

impl LogPanel {
    /// Asks for the statistics of the commits in `ids` that are neither held nor already asked for.
    pub(super) fn request_stats(&mut self, ids: Vec<Oid>, cx: &mut Context<Self>) {
        let wanted: Vec<Oid> = ids
            .into_iter()
            .filter(|id| !self.stats.held.contains_key(id) && !self.stats.asked.contains(id))
            .collect();
        if wanted.is_empty() {
            return;
        }
        self.stats.asked.extend(wanted.iter().copied());
        let answer = self.backend.call::<Vec<CommitStat>>(
            OperationKind::CommitStats,
            serde_json::json!({ "ids": wanted }),
        );
        cx.spawn(async move |this, cx| {
            // A failed batch stays marked as asked: retrying it every frame would hammer the daemon.
            let Ok(stats) = answer.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let s = &mut this.stats;
                if s.held.len() + stats.len() > CACHE_MAX {
                    s.held = Arc::default();
                    s.asked.clear();
                }
                Arc::make_mut(&mut s.held).extend(stats.into_iter().map(|c| (c.id, c)));
                cx.notify();
            });
        })
        .detach();
    }

    /// The statistics held for a commit (tests look at them).
    pub fn commit_stat(&self, oid: Oid) -> Option<CommitStat> {
        self.stats.held.get(&oid).cloned()
    }
}

/// The cell of one commit: `3 files +12 -4`, a muted `...` while the numbers are on their way. `dim`: the
/// row is left out by a search or the author filter, and every part of the cell takes that colour.
pub(super) fn cell(stat: Option<&CommitStat>, width: f32, skin: &Skin, dim: Option<Hsla>) -> Div {
    let base = div().w(gpui_kit::px(width)).flex_none().px_2().truncate();
    let muted = dim.unwrap_or(skin.muted);
    let Some(stat) = stat else {
        return base.text_color(muted).child("\u{2026}");
    };
    let files = msg::log_table::changes_files(u64::from(stat.files));
    let mut cell = base.text_color(muted).child(files);
    if stat.insertions > 0 || stat.deletions > 0 {
        cell = cell
            .child(
                div()
                    .child(format!(" +{}", stat.insertions))
                    .text_color(dim.unwrap_or(skin.success))
                    .font_weight(FontWeight::NORMAL),
            )
            .child(
                div()
                    .child(format!(" -{}", stat.deletions))
                    .text_color(dim.unwrap_or(skin.danger))
                    .font_weight(FontWeight::NORMAL),
            );
    }
    cell.flex().flex_row()
}
