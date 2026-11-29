//! The Size tab: what the history weighs, the largest files, the biggest
//! folders and the files deleted from HEAD that the history still stores,
//! and the removal rules ticked rows turn into.
//!
//! The analysis reads sizes and paths only. "Remove from history" writes a
//! `RemovePaths` rule (exact paths, glob characters escaped), or, from the
//! Files list, a `RemoveBlobsOver` rule whose limit sits just under the
//! smallest ticked file. The space those rules free comes back only after
//! the rewrite, a purge of the old objects and a gc.

use std::collections::HashSet;

use gitpoulpi_core::domain::rewrite::{
    glob_for, BlobRow, BlobState, DeletedRow, FolderRow, Rule, RuleKind, Scope, SizeAnalysis,
};
use gitpoulpi_i18n::msg::rewrite_size as z;
use gitpoulpi_i18n::M;

/// A finished analysis.
pub struct SizeResult {
    pub analysis: SizeAnalysis,
    /// The scope it read, to tell when the recipe's has moved on.
    pub scope: Scope,
}

/// Which list is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SizeView {
    #[default]
    Files,
    Folders,
    Deleted,
}

impl SizeView {
    pub const ALL: [SizeView; 3] = [SizeView::Files, SizeView::Folders, SizeView::Deleted];

    pub fn label(self) -> M {
        match self {
            SizeView::Files => z::VIEW_FILES,
            SizeView::Folders => z::VIEW_FOLDERS,
            SizeView::Deleted => z::VIEW_DELETED,
        }
    }

    pub fn next(self) -> Self {
        match self {
            SizeView::Files => SizeView::Folders,
            SizeView::Folders => SizeView::Deleted,
            SizeView::Deleted => SizeView::Files,
        }
    }
}

/// How the list is ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SizeSort {
    #[default]
    Size,
    Path,
    DeletedFirst,
}

impl SizeSort {
    pub const ALL: [SizeSort; 3] = [SizeSort::Size, SizeSort::Path, SizeSort::DeletedFirst];

    pub fn label(self) -> M {
        match self {
            SizeSort::Size => z::SORT_SIZE,
            SizeSort::Path => z::SORT_PATH,
            SizeSort::DeletedFirst => z::SORT_DELETED,
        }
    }

    pub fn next(self) -> Self {
        match self {
            SizeSort::Size => SizeSort::Path,
            SizeSort::Path => SizeSort::DeletedFirst,
            SizeSort::DeletedFirst => SizeSort::Size,
        }
    }
}

/// A row of whichever list is shown.
#[derive(Clone, Copy)]
pub enum Row<'a> {
    Blob(&'a BlobRow),
    Folder(&'a FolderRow),
    Deleted(&'a DeletedRow),
}

impl Row<'_> {
    /// Stable between sorts: what the tick set holds.
    pub fn key(&self) -> String {
        match self {
            Row::Blob(b) => format!("b:{}", b.blob.to_hex()),
            Row::Folder(f) => format!("f:{}", f.path),
            Row::Deleted(d) => format!("d:{}", d.path),
        }
    }

    pub fn path(&self) -> &str {
        match self {
            Row::Blob(b) => &b.path,
            Row::Folder(f) => &f.path,
            Row::Deleted(d) => &d.path,
        }
    }

    pub fn size(&self) -> u64 {
        match self {
            Row::Blob(b) => b.size,
            Row::Folder(f) => f.size,
            Row::Deleted(d) => d.size,
        }
    }

    /// Not in HEAD any more.
    pub fn gone(&self) -> bool {
        match self {
            Row::Blob(b) => b.state == BlobState::Deleted,
            Row::Folder(f) => !f.in_head,
            Row::Deleted(_) => true,
        }
    }
}

/// What "Remove from history" did to the recipe's rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathsAdded {
    /// No row is ticked.
    NothingTicked,
    /// Every ticked path is already in the rule at this 1-based position.
    Already(usize),
    /// A new rule at this 0-based `index`, holding `count` paths.
    Added { count: u64, index: usize },
}

/// The tab's rows and selection.
#[derive(Default)]
pub struct SizeList {
    pub result: Option<SizeResult>,
    pub cursor: usize,
    pub view: SizeView,
    pub sort: SizeSort,
    /// Ticked rows, by [`Row::key`].
    pub ticked: HashSet<String>,
    /// A rewrite ran since the analysis.
    pub stale: bool,
    /// Why the last analysis failed.
    pub error: Option<String>,
}

impl SizeList {
    /// Why the rows on screen should not be trusted any more, given the
    /// recipe's current `scope`.
    pub fn stale_reason(&self, scope: &Scope) -> Option<M> {
        let result = self.result.as_ref()?;
        if self.stale {
            Some(z::STALE_REWRITE)
        } else if result.scope != *scope {
            Some(z::STALE_SCOPE)
        } else {
            None
        }
    }

    /// An analysis answered: keep it, cursor on top, nothing ticked.
    pub fn finished(&mut self, analysis: SizeAnalysis, scope: Scope) {
        self.result = Some(SizeResult { analysis, scope });
        self.cursor = 0;
        self.ticked.clear();
        self.stale = false;
    }

    /// The rows of the list on screen, in the chosen order.
    pub fn rows(&self) -> Vec<Row<'_>> {
        let Some(result) = self.result.as_ref() else {
            return Vec::new();
        };
        let a = &result.analysis;
        let mut rows: Vec<Row<'_>> = match self.view {
            SizeView::Files => a.blobs.iter().map(Row::Blob).collect(),
            SizeView::Folders => a.folders.iter().map(Row::Folder).collect(),
            SizeView::Deleted => a.deleted.iter().map(Row::Deleted).collect(),
        };
        match self.sort {
            SizeSort::Size => rows.sort_by(|x, y| (y.size(), x.path()).cmp(&(x.size(), y.path()))),
            SizeSort::Path => rows.sort_by(|x, y| (x.path(), y.size()).cmp(&(y.path(), x.size()))),
            SizeSort::DeletedFirst => rows.sort_by(|x, y| {
                (!x.gone(), y.size(), x.path()).cmp(&(!y.gone(), x.size(), y.path()))
            }),
        }
        rows
    }

    pub fn len(&self) -> usize {
        self.rows().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn ticked_count(&self) -> usize {
        self.rows()
            .iter()
            .filter(|r| self.ticked.contains(&r.key()))
            .count()
    }

    pub fn move_cursor(&mut self, delta: isize) {
        let last = self.len().saturating_sub(1);
        self.cursor = (self.cursor as isize + delta).clamp(0, last as isize) as usize;
    }

    /// Ticks or unticks row `index` of the list on screen.
    pub fn toggle(&mut self, index: usize) {
        let Some(key) = self.rows().get(index).map(Row::key) else {
            return;
        };
        if !self.ticked.remove(&key) {
            self.ticked.insert(key);
        }
    }

    pub fn check_all(&mut self) {
        let keys: Vec<String> = self.rows().iter().map(Row::key).collect();
        self.ticked.extend(keys);
    }

    pub fn uncheck_all(&mut self) {
        let keys: Vec<String> = self.rows().iter().map(Row::key).collect();
        for key in keys {
            self.ticked.remove(&key);
        }
    }

    /// Shows another list, cursor on top (the caller resets its scroll).
    pub fn set_view(&mut self, view: SizeView) {
        self.view = view;
        self.cursor = 0;
    }

    /// Orders the list another way, cursor on top (the caller resets its scroll).
    pub fn set_sort(&mut self, sort: SizeSort) {
        self.sort = sort;
        self.cursor = 0;
    }

    /// Bytes the ticked rows hold (an upper bound of what removing them
    /// frees: identical content kept elsewhere stays).
    pub fn ticked_bytes(&self) -> u64 {
        self.rows()
            .iter()
            .filter(|r| self.ticked.contains(&r.key()))
            .map(Row::size)
            .sum()
    }

    /// The size limit "Remove every file over" would set: just under the
    /// smallest ticked file (Files list only).
    pub fn over_limit(&self) -> Option<u64> {
        if self.view != SizeView::Files {
            return None;
        }
        self.rows()
            .iter()
            .filter(|r| self.ticked.contains(&r.key()))
            .map(Row::size)
            .min()
            .map(|s| s.saturating_sub(1))
    }

    /// The listed files above `limit`: how many and how big.
    pub fn over_estimate(&self, limit: u64) -> (u64, u64) {
        let Some(result) = self.result.as_ref() else {
            return (0, 0);
        };
        result
            .analysis
            .blobs
            .iter()
            .filter(|b| b.size > limit)
            .fold((0, 0), |(n, bytes), b| (n + 1, bytes + b.size))
    }

    /// "Remove from history": the ticked rows' paths become one `RemovePaths`
    /// rule of `rules` (a path already in a rule is not repeated).
    pub fn remove_ticked_paths(&self, rules: &mut Vec<Rule>) -> PathsAdded {
        let mut globs: Vec<String> = Vec::new();
        for row in self.rows() {
            if self.ticked.contains(&row.key()) {
                let glob = glob_for(row.path());
                if !globs.contains(&glob) {
                    globs.push(glob);
                }
            }
        }
        if globs.is_empty() {
            return PathsAdded::NothingTicked;
        }
        let held: Vec<(usize, &String)> = rules
            .iter()
            .enumerate()
            .filter_map(|(i, r)| match &r.kind {
                RuleKind::RemovePaths { globs } => Some(globs.iter().map(move |g| (i, g))),
                _ => None,
            })
            .flatten()
            .collect();
        let fresh: Vec<String> = globs
            .iter()
            .filter(|g| !held.iter().any(|(_, h)| h == g))
            .cloned()
            .collect();
        if fresh.is_empty() {
            let at = held
                .iter()
                .find(|(_, h)| globs.contains(h))
                .map_or(1, |(i, _)| i + 1);
            return PathsAdded::Already(at);
        }
        let count = fresh.len() as u64;
        rules.push(Rule::new(RuleKind::RemovePaths { globs: fresh }));
        PathsAdded::Added {
            count,
            index: rules.len() - 1,
        }
    }
}

/// "Remove every file over": a size rule just under the smallest ticked
/// file. One size limit is enough: the lower one wins. Returns the rule's
/// index and the limit it holds.
pub fn add_over_rule(rules: &mut Vec<Rule>, limit: u64) -> (usize, u64) {
    let existing = rules
        .iter()
        .position(|r| matches!(r.kind, RuleKind::RemoveBlobsOver { .. }));
    let index = match existing {
        Some(i) => {
            if let RuleKind::RemoveBlobsOver { bytes } = &mut rules[i].kind {
                *bytes = (*bytes).min(limit);
            }
            i
        }
        None => {
            rules.push(Rule::new(RuleKind::RemoveBlobsOver { bytes: limit }));
            rules.len() - 1
        }
    };
    let bytes = match &rules[index].kind {
        RuleKind::RemoveBlobsOver { bytes } => *bytes,
        _ => limit,
    };
    (index, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_views_and_sorts_cycle() {
        assert_eq!(SizeView::Files.next().next().next(), SizeView::Files);
        assert_eq!(SizeSort::Size.next().next().next(), SizeSort::Size);
    }

    #[test]
    fn nothing_ticked_adds_no_rule() {
        let list = SizeList::default();
        let mut rules = Vec::new();
        assert_eq!(
            list.remove_ticked_paths(&mut rules),
            PathsAdded::NothingTicked
        );
        assert!(rules.is_empty());
        assert_eq!(list.over_limit(), None);
        assert_eq!(list.over_estimate(0), (0, 0));
    }

    #[test]
    fn the_lower_size_limit_wins() {
        let mut rules = Vec::new();
        assert_eq!(add_over_rule(&mut rules, 5000), (0, 5000));
        assert_eq!(add_over_rule(&mut rules, 9000), (0, 5000));
        assert_eq!(add_over_rule(&mut rules, 100), (0, 100));
        assert_eq!(rules.len(), 1);
    }
}
