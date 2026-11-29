//! Which commit the open view is of, and what it becomes when the column
//! picks another one. The rule lives in `gitpoulpi_app::commit_follow`; this
//! adapts the terminal's view states to it (the window applies the answer,
//! `event_loop/window/commit_follow.rs`).

use std::path::Path;

use gitpoulpi_app::commit_follow::{self as rule, Central, DiffFacts, InsightFacts};
use gitpoulpi_core::domain::Oid;

pub(crate) use gitpoulpi_app::commit_follow::{plan, Retarget, ViewKind};

use crate::chrome::CentralView;
use crate::daemon_link::FileInsightKind;
use crate::diff_view::{DiffSource, DiffViewState};
use crate::file_view::FileInsight;
use crate::history_view::HistoryView;

fn central(view: CentralView) -> Central {
    match view {
        CentralView::Log => Central::Log,
        CentralView::Diff => Central::Diff,
        CentralView::File => Central::File,
        CentralView::Editor => Central::Editor,
        CentralView::Merge => Central::Merge,
    }
}

fn diff_facts(diff: Option<&DiffViewState>) -> Option<DiffFacts<'_>> {
    diff.map(|d| DiffFacts {
        of_commit: d.source == DiffSource::Commit && !HistoryView::owns(d),
        commit: d.commit,
        path: d.path.as_path(),
    })
}

fn insight_facts(insight: Option<&FileInsight>) -> Option<InsightFacts<'_>> {
    insight.map(|f| InsightFacts {
        worktree: f.request.worktree,
        is_blame: f.request.kind == FileInsightKind::Blame,
        is_content_or_blame: matches!(
            f.request.kind,
            FileInsightKind::Content | FileInsightKind::Blame
        ),
        at: f.request.at,
        path: f.request.path.as_path(),
    })
}

/// The commit the open central view is of, when it is a view of one commit's
/// file (see `gitpoulpi_app::commit_follow::viewed_commit`).
pub(crate) fn viewed_commit(
    view: CentralView,
    diff: Option<&DiffViewState>,
    insight: Option<&FileInsight>,
) -> Option<Oid> {
    // A History split view owns its diff: the column does not serve it, even
    // when the Log's own commit diff is not what it shows.
    if diff.is_some_and(HistoryView::owns) {
        return None;
    }
    rule::viewed_commit(central(view), diff_facts(diff), insight_facts(insight))
}

/// What the open view's file is called, and which kind of view it is.
pub(crate) fn open_file<'a>(
    view: CentralView,
    diff: Option<&'a DiffViewState>,
    insight: Option<&'a FileInsight>,
) -> Option<(ViewKind, &'a Path)> {
    rule::open_file(central(view), diff_facts(diff), insight_facts(insight))
}
