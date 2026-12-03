//! The file-history view's model: the pages loaded so far, the selection
//! (a cursor row, or a range), what the right side shows (diff, file or blame)
//! and a cache of the diffs already visited. No painting and no terminal types:
//! a frontend wraps it with its own layout state, calls [`HistoryModel::next_request`]
//! until it returns `None`, feeds answers to [`HistoryModel::offer`], and asks
//! [`HistoryModel::sync_diff`] what to show on the right.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::{DiffTarget, FileChangeKind, FileDiff, FileHistoryEntry, Oid};

use crate::{
    FileDiffRequest, FileInsightKind, FileInsightOutcome, FileInsightPayload, FileInsightRequest,
};

/// Commits asked for per page (the client's constant).
pub const PAGE: usize = crate::HISTORY_PAGE;
/// The next page is asked for when the cursor is this close to the end.
const NEAR_END: usize = 15;
/// How long a selection must stand before its diff is asked for: a held
/// arrow key moves the cursor every ~30 ms and wants one diff at the end.
pub const DEBOUNCE: Duration = Duration::from_millis(40);
/// Diffs kept for the rows already visited.
const CACHE: usize = 32;
/// The diff state's synthetic commit key: how the rest of the window tells
/// the History's diff from a Log comparison's.
pub const HISTORY_KEY: Oid = Oid([0xA7; 20]);
/// The list's width, in percent of the central column, and its bounds.
pub const DEFAULT_SPLIT_PCT: u16 = 40;
pub const SPLIT_PCT_RANGE: (u16, u16) = (15, 75);
/// What one keyboard step of the splitter moves.
pub const SPLIT_STEP: u16 = 5;

/// What the right side shows for the selected commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewMode {
    /// The commit's diff of the file (the ordinary Diff view).
    Diff,
    /// The file as it was at the commit.
    File,
    /// The file blamed as of the commit.
    Blame,
}

impl ViewMode {
    /// The File View / Blame request a mode stands for, `None` for the diff.
    pub fn kind(self) -> Option<FileInsightKind> {
        match self {
            ViewMode::Diff => None,
            ViewMode::File => Some(FileInsightKind::Content),
            ViewMode::Blame => Some(FileInsightKind::Blame),
        }
    }

    pub fn of_kind(kind: FileInsightKind) -> Option<ViewMode> {
        match kind {
            FileInsightKind::Content => Some(ViewMode::File),
            FileInsightKind::Blame => Some(ViewMode::Blame),
            _ => None,
        }
    }
}

/// Which half of the view has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    List,
    Diff,
}

/// What the right side shows, in the terms the Diff view asks the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffSpec {
    pub target: DiffTarget,
    pub path: PathBuf,
    /// The other name of the file, when the two ends differ by a rename.
    pub also: Option<PathBuf>,
}

impl DiffSpec {
    /// Whether the answer can change under us (it reads the disk).
    fn is_live(&self) -> bool {
        matches!(self.target, DiffTarget::CommitVsWorkingTree(_))
    }
}

/// What [`HistoryModel::sync_diff`] decided about the diff on the right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffSync {
    /// Nothing to change.
    Keep,
    /// The selection has not stood long enough: look again at this instant.
    Wait(Instant),
    /// Show this diff (the model now counts it as shown).
    Show(DiffSpec),
}

/// The History view's state with nothing to paint: the loaded pages, the
/// selection, the cache of visited diffs and what the right side shows. A
/// frontend adds its own layout state around it.
#[derive(Debug)]
pub struct HistoryModel {
    /// The file's name at the newest end of the walk.
    pub path: PathBuf,
    /// The commit the walk starts from (HEAD from the working tree).
    pub start: Oid,
    pub entries: Vec<FileHistoryEntry>,
    /// Older commits exist beyond `entries`.
    pub more: bool,
    /// The first page has answered (or failed, or HEAD is unborn).
    pub first_loaded: bool,
    /// The `skip` of the page in flight.
    inflight: Option<u32>,
    pub error: Option<String>,
    /// The row with the cursor, and the other end of a Shift range.
    pub cursor: usize,
    pub anchor: Option<usize>,
    pub offset: usize,
    /// Whether the offset follows the cursor (a key moved it) or stays where
    /// the wheel or the scrollbar left it.
    pub follow: bool,
    pub pane: Pane,
    /// The list's width, percent of the central column.
    pub split_pct: u16,
    pub dragging_split: bool,
    /// The list was hidden with its cross (remembered in the session layout,
    /// like the commit column's choice): a thin strip at the left of the
    /// right side brings it back, and the keyboard stays on the right side.
    pub hidden: bool,
    /// A commit to put the cursor on once its row has loaded (`ui show
    /// file ... history` with a revision).
    pub want: Option<Oid>,
    /// `true`: the right side compares the cursor row with the working tree.
    pub vs_worktree: bool,
    /// What the right side shows. Kept while the cursor moves between rows.
    /// `File` and `Blame` live in the window's `file_insight`, which this
    /// view re-points at the cursor row (`insight_request`). The view bar's
    /// File View / Diff View / Blame buttons (and their keys) set it.
    pub mode: ViewMode,
    changed_at: Instant,
    shown: Option<DiffSpec>,
    cache: Vec<(DiffSpec, Vec<FileDiff>)>,
}

impl HistoryModel {
    /// The view an open History request stands for.
    pub fn promote(request: &FileInsightRequest, split_pct: u16) -> Self {
        let now = Instant::now();
        HistoryModel {
            path: request.path.clone(),
            start: request.at,
            entries: Vec::new(),
            more: false,
            first_loaded: request.is_unborn(),
            inflight: None,
            error: None,
            cursor: 0,
            anchor: None,
            offset: 0,
            follow: true,
            pane: Pane::List,
            split_pct: clamp_pct(split_pct),
            dragging_split: false,
            hidden: false,
            want: None,
            vs_worktree: false,
            mode: ViewMode::Diff,
            // Long past: the first diff is asked for at once.
            changed_at: now - DEBOUNCE,
            shown: None,
            cache: Vec::new(),
        }
    }

    // ---- paging ---------------------------------------------------------

    /// The next page to ask for, marked in flight: the first one, then one
    /// whenever the cursor nears the end of what is loaded. At most one at a
    /// time, and none after a failure.
    pub fn next_request(&mut self, viewport: usize) -> Option<FileInsightRequest> {
        if self.inflight.is_some() || self.error.is_some() {
            return None;
        }
        let skip = if !self.first_loaded {
            0
        } else if self.more && (self.want.is_some() || self.near_end(viewport)) {
            self.entries.len()
        } else {
            return None;
        };
        self.inflight = Some(skip as u32);
        Some(FileInsightRequest {
            path: self.path.clone(),
            at: self.start,
            kind: FileInsightKind::HistoryPage(skip as u32),
            worktree: false,
            staged: false,
        })
    }

    fn near_end(&self, viewport: usize) -> bool {
        let last_seen = (self.offset + viewport).max(self.cursor + 1);
        last_seen + NEAR_END >= self.entries.len()
    }

    /// Takes the answer to one of this view's page reads; hands anything
    /// else back. A page that is not the one in flight is dropped.
    pub fn offer(&mut self, outcome: FileInsightOutcome) -> Option<FileInsightOutcome> {
        let FileInsightKind::HistoryPage(skip) = outcome.request.kind else {
            return Some(outcome);
        };
        if outcome.request.path != self.path
            || outcome.request.at != self.start
            || self.inflight != Some(skip)
        {
            return None;
        }
        self.inflight = None;
        match outcome.result {
            Ok(FileInsightPayload::HistoryPage(page)) => {
                self.more = page.more;
                self.entries.extend(page.entries);
                self.first_loaded = true;
                if let Some(want) = self.want {
                    if let Some(i) = self.entries.iter().position(|e| e.commit == want) {
                        self.want = None;
                        self.set_cursor(i, false);
                    } else if !self.more {
                        self.want = None;
                    }
                }
            }
            Ok(_) => {}
            Err(e) => {
                self.first_loaded = true;
                self.error = Some(e.to_string());
            }
        }
        None
    }

    /// A page is being read: the list shows its loading row.
    pub fn loading(&self) -> bool {
        self.inflight.is_some() || !self.first_loaded
    }

    /// Rows the list scrolls over: the commits, and the loading row.
    pub fn rows(&self) -> usize {
        self.entries.len() + usize::from(self.more || self.loading())
    }

    // ---- selection ------------------------------------------------------

    pub fn current(&self) -> Option<&FileHistoryEntry> {
        self.entries.get(self.cursor)
    }

    /// The rows the selection covers, newest first: one, or a range.
    pub fn range(&self) -> (usize, usize) {
        match self.anchor {
            Some(a) => (a.min(self.cursor), a.max(self.cursor)),
            None => (self.cursor, self.cursor),
        }
    }

    pub fn is_range(&self) -> bool {
        self.anchor.is_some_and(|a| a != self.cursor)
    }

    pub fn in_selection(&self, row: usize) -> bool {
        let (lo, hi) = self.range();
        (lo..=hi).contains(&row)
    }

    /// Moves the cursor by `delta` rows; `extend` keeps (or starts) a range.
    pub fn move_by(&mut self, delta: isize, extend: bool) {
        let last = self.entries.len().saturating_sub(1) as isize;
        let next = (self.cursor as isize + delta).clamp(0, last.max(0)) as usize;
        self.set_cursor(next, extend);
    }

    pub fn set_cursor(&mut self, row: usize, extend: bool) {
        if self.entries.is_empty() {
            return;
        }
        let row = row.min(self.entries.len() - 1);
        if extend {
            self.anchor.get_or_insert(self.cursor);
        } else {
            self.anchor = None;
        }
        if row != self.cursor || !extend {
            self.vs_worktree = false;
        }
        if row != self.cursor {
            self.cursor = row;
            self.changed_at = Instant::now();
        }
        self.follow = true;
    }

    /// Switches the right side between the row's own diff and its diff
    /// against the working tree; `true` when it now compares.
    pub fn toggle_worktree(&mut self) -> bool {
        self.vs_worktree = !self.vs_worktree;
        self.anchor = None;
        self.changed_at = Instant::now();
        self.vs_worktree
    }

    /// Esc: drops a range or a working-tree comparison before closing.
    pub fn clear_extras(&mut self) -> bool {
        let had = self.anchor.take().is_some() || std::mem::take(&mut self.vs_worktree);
        if had {
            self.changed_at = Instant::now();
        }
        had
    }

    /// The wheel and the scrollbar: moves the viewport, not the cursor.
    pub fn scroll_to(&mut self, offset: usize, viewport: usize) {
        let max = self.rows().saturating_sub(viewport.max(1));
        self.offset = offset.min(max);
        self.follow = false;
    }

    /// Keeps the offset legal, and the cursor in view while it is followed.
    pub fn clamp(&mut self, viewport: usize) {
        let viewport = viewport.max(1);
        let max = self.rows().saturating_sub(viewport);
        if self.follow {
            if self.cursor < self.offset {
                self.offset = self.cursor;
            } else if self.cursor >= self.offset + viewport {
                self.offset = self.cursor + 1 - viewport;
            }
        }
        self.offset = self.offset.min(max);
    }

    /// Sets the list's width (percent of the central column), clamped.
    pub fn set_split(&mut self, pct: u16) {
        self.split_pct = clamp_pct(pct);
    }

    /// What the selection asks the daemon for.
    pub fn diff_spec(&self) -> Option<DiffSpec> {
        let entry = self.current()?;
        if self.vs_worktree {
            return Some(DiffSpec {
                target: DiffTarget::CommitVsWorkingTree(entry.commit),
                path: self.path.clone(),
                also: (entry.path != self.path).then(|| entry.path.clone()),
            });
        }
        if self.is_range() {
            let (lo, hi) = self.range();
            let (newer, older) = (self.entries.get(lo)?, self.entries.get(hi)?);
            return Some(DiffSpec {
                target: DiffTarget::CommitRange(older.commit, newer.commit),
                path: newer.path.clone(),
                also: (older.path != newer.path).then(|| older.path.clone()),
            });
        }
        Some(DiffSpec {
            target: DiffTarget::CommitVsParent(entry.commit),
            path: entry.path.clone(),
            also: match &entry.change {
                FileChangeKind::Renamed { from } => Some(from.clone()),
                _ => None,
            },
        })
    }

    fn is_cached(&self, spec: &DiffSpec) -> bool {
        !spec.is_live() && self.cache.iter().any(|(s, _)| s == spec)
    }

    fn spec_of(request: &FileDiffRequest) -> Option<DiffSpec> {
        Some(DiffSpec {
            target: request.target.clone(),
            path: request.path.clone()?,
            also: request.also.clone(),
        })
    }

    /// The remembered answer for `request`, most recently used last.
    pub fn cached(&mut self, request: &FileDiffRequest) -> Option<Vec<FileDiff>> {
        let spec = Self::spec_of(request)?;
        if spec.is_live() {
            return None;
        }
        let at = self.cache.iter().position(|(s, _)| *s == spec)?;
        let hit = self.cache.remove(at);
        let files = hit.1.clone();
        self.cache.push(hit);
        Some(files)
    }

    /// Remembers an answer for the next visit of its row.
    pub fn remember(&mut self, request: &FileDiffRequest, files: &[FileDiff]) {
        let Some(spec) = Self::spec_of(request) else {
            return;
        };
        if spec.is_live() || self.cache.iter().any(|(s, _)| *s == spec) {
            return;
        }
        if self.cache.len() >= CACHE {
            self.cache.remove(0);
        }
        self.cache.push((spec, files.to_vec()));
    }

    /// When the loop must look again without input: a selection waiting out
    /// its debounce.
    pub fn next_deadline(&self, now: Instant) -> Option<Instant> {
        let due = self.changed_at + DEBOUNCE;
        (due > now && (self.mode != ViewMode::Diff || self.shown != self.diff_spec()))
            .then_some(due)
    }

    /// What a frontend does with the diff on the right, once the selection has
    /// stood for the debounce (or its diff is already cached). `intact` says the
    /// frontend's diff state is still this view's own.
    pub fn sync_diff(&mut self, intact: bool, now: Instant) -> DiffSync {
        let Some(spec) = self.diff_spec() else {
            return DiffSync::Keep;
        };
        if intact && self.shown.as_ref() == Some(&spec) {
            return DiffSync::Keep;
        }
        let due = self.changed_at + DEBOUNCE;
        if intact && now < due && !self.is_cached(&spec) {
            return DiffSync::Wait(due);
        }
        self.shown = Some(spec.clone());
        DiffSync::Show(spec)
    }

    // ---- rows -------------------------------------------------------------

    pub fn row_at(&self, row: usize) -> Option<&FileHistoryEntry> {
        self.entries.get(row)
    }

    // ---- the File / Blame side ------------------------------------------------

    /// The commit to read the file *at* for an entry: its own, except for a
    /// deletion, where the file is only in the parent.
    pub fn read_at(entry: &FileHistoryEntry) -> Oid {
        match entry.change {
            FileChangeKind::Deleted => entry.parents.first().copied().unwrap_or(entry.commit),
            _ => entry.commit,
        }
    }

    /// The File View / Blame read the cursor row asks for in `mode`.
    pub fn insight_request(&self, mode: ViewMode) -> Option<FileInsightRequest> {
        let entry = self.current()?;
        Some(FileInsightRequest {
            path: entry.path.clone(),
            at: Self::read_at(entry),
            kind: mode.kind()?,
            worktree: false,
            staged: false,
        })
    }

    /// Whether `shown` (the File View / Blame on the right side) already is
    /// what the cursor row asks for in `mode`, so following the row would
    /// only read the same file again. The row's own request, or the file at
    /// the commit the walk started from while the cursor is on the newest
    /// row: a commit that did not touch the file (View all files on it) has
    /// the same file as the newest commit that did, so re-pointing there
    /// would drop and re-read identical content (a picture's pane included).
    pub fn stands_for_cursor(&self, shown: &FileInsightRequest, mode: ViewMode) -> bool {
        let Some(wanted) = self.insight_request(mode) else {
            return false;
        };
        if *shown == wanted {
            return true;
        }
        let Some(entry) = self.current() else {
            return false;
        };
        self.cursor == 0
            && self.anchor.is_none()
            && entry.change != FileChangeKind::Deleted
            && shown.kind == wanted.kind
            && !shown.worktree
            && shown.path == wanted.path
            && shown.at == self.start
    }

    /// Whether a File View / Blame request is this view's own right side
    /// (one of the file's commits), not some other file opened meanwhile.
    pub fn owns_insight(&self, request: &FileInsightRequest) -> bool {
        ViewMode::of_kind(request.kind).is_some()
            && !request.worktree
            && (request.path == self.path || self.entries.iter().any(|e| e.path == request.path))
    }

    /// When the selection last changed, for the debounce of the File /
    /// Blame read.
    pub fn changed_at(&self) -> Instant {
        self.changed_at
    }
}

pub fn clamp_pct(pct: u16) -> u16 {
    let (lo, hi) = SPLIT_PCT_RANGE;
    if pct == 0 {
        DEFAULT_SPLIT_PCT
    } else {
        pct.clamp(lo, hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileDiffRequest, FileInsightKind, FileInsightOutcome, FileInsightPayload};
    use gitpoulpi_core::domain::{FileChangeKind, FileHistoryPage};
    use std::path::PathBuf;

    fn oid(n: u8) -> Oid {
        Oid([n; 20])
    }

    fn entry(n: u8, path: &str, change: FileChangeKind) -> FileHistoryEntry {
        FileHistoryEntry {
            commit: oid(n),
            parents: vec![oid(n.wrapping_add(100))],
            author_name: "Ada Lovelace".into(),
            author_email: "ada@example.com".into(),
            timestamp: 1_700_000_000,
            committer_timestamp: 1_700_000_000,
            summary: format!("commit {n}"),
            path: PathBuf::from(path),
            change,
            added: Some(3),
            removed: Some(1),
        }
    }

    fn request() -> FileInsightRequest {
        FileInsightRequest {
            path: PathBuf::from("new.txt"),
            at: oid(9),
            kind: FileInsightKind::History,
            worktree: false,
            staged: false,
        }
    }

    /// A view that holds `entries`, as after its first page.
    fn view(entries: Vec<FileHistoryEntry>, more: bool) -> HistoryModel {
        let mut v = HistoryModel::promote(&request(), 0);
        v.first_loaded = true;
        v.entries = entries;
        v.more = more;
        v
    }

    fn page_outcome(skip: u32, entries: Vec<FileHistoryEntry>, more: bool) -> FileInsightOutcome {
        FileInsightOutcome {
            request: FileInsightRequest {
                kind: FileInsightKind::HistoryPage(skip),
                ..request()
            },
            result: Ok(FileInsightPayload::HistoryPage(FileHistoryPage {
                entries,
                more,
            })),
        }
    }

    fn three() -> Vec<FileHistoryEntry> {
        vec![
            entry(3, "new.txt", FileChangeKind::Modified),
            entry(
                2,
                "new.txt",
                FileChangeKind::Renamed {
                    from: PathBuf::from("old.txt"),
                },
            ),
            entry(1, "old.txt", FileChangeKind::Added),
        ]
    }

    #[test]
    fn the_first_page_is_asked_for_once_and_the_answer_fills_the_list() {
        let mut v = HistoryModel::promote(&request(), 0);
        let first = v.next_request(10).expect("the first page");
        assert_eq!(first.kind, FileInsightKind::HistoryPage(0));
        assert_eq!(first.at, oid(9));
        assert!(v.next_request(10).is_none(), "one page in flight at a time");
        assert!(v.loading());
        assert!(v.offer(page_outcome(0, three(), false)).is_none());
        assert_eq!(v.entries.len(), 3);
        assert!(!v.loading());
        assert!(v.next_request(10).is_none(), "nothing more to ask");
    }

    #[test]
    fn scrolling_near_the_end_asks_for_the_next_page_from_where_it_stopped() {
        let many: Vec<_> = (0..PAGE as u8)
            .map(|n| entry(n, "new.txt", FileChangeKind::Modified))
            .collect();
        let mut v = view(many, true);
        // Far from the end: nothing.
        assert!(v.next_request(10).is_none());
        v.set_cursor(PAGE - 5, false);
        let next = v.next_request(10).expect("near the end");
        assert_eq!(next.kind, FileInsightKind::HistoryPage(PAGE as u32));
        // A stale page (another skip) is dropped, the right one is taken.
        assert!(v.offer(page_outcome(7, three(), false)).is_none());
        assert_eq!(v.entries.len(), PAGE);
        assert!(v.offer(page_outcome(PAGE as u32, three(), false)).is_none());
        assert_eq!(v.entries.len(), PAGE + 3);
        assert!(!v.more);
    }

    #[test]
    fn rows_count_the_loading_row_while_more_exist() {
        let v = view(three(), true);
        assert_eq!(v.rows(), 4);
        assert_eq!(view(three(), false).rows(), 3);
    }

    #[test]
    fn a_single_row_asks_for_its_commit_against_its_parent_and_a_rename_names_both_paths() {
        let mut v = view(three(), false);
        let spec = v.diff_spec().unwrap();
        assert_eq!(spec.target, DiffTarget::CommitVsParent(oid(3)));
        assert_eq!(
            (spec.path.as_path(), spec.also),
            (std::path::Path::new("new.txt"), None)
        );
        v.set_cursor(1, false);
        let spec = v.diff_spec().unwrap();
        assert_eq!(spec.target, DiffTarget::CommitVsParent(oid(2)));
        assert_eq!(spec.path, PathBuf::from("new.txt"));
        assert_eq!(spec.also, Some(PathBuf::from("old.txt")));
        // The commit before the rename: the old path.
        v.set_cursor(2, false);
        let spec = v.diff_spec().unwrap();
        assert_eq!(spec.path, PathBuf::from("old.txt"));
        assert_eq!(spec.also, None);
    }

    #[test]
    fn a_range_compares_the_two_ends_with_the_path_each_had() {
        let mut v = view(three(), false);
        v.set_cursor(0, false);
        v.move_by(2, true);
        assert!(v.is_range());
        assert_eq!(v.range(), (0, 2));
        let spec = v.diff_spec().unwrap();
        assert_eq!(spec.target, DiffTarget::CommitRange(oid(1), oid(3)));
        assert_eq!(spec.path, PathBuf::from("new.txt"));
        assert_eq!(spec.also, Some(PathBuf::from("old.txt")));
        assert!(v.in_selection(1));
        // Moving without Shift drops the range.
        v.move_by(-1, false);
        assert!(!v.is_range());
    }

    #[test]
    fn comparing_with_the_working_tree_is_dropped_by_moving() {
        let mut v = view(three(), false);
        assert!(v.toggle_worktree());
        assert_eq!(
            v.diff_spec().unwrap().target,
            DiffTarget::CommitVsWorkingTree(oid(3))
        );
        v.move_by(1, false);
        assert_eq!(
            v.diff_spec().unwrap().target,
            DiffTarget::CommitVsParent(oid(2))
        );
    }

    #[test]
    fn the_cache_hands_back_what_it_kept_and_never_keeps_the_working_tree() {
        let mut v = view(three(), false);
        let commit = FileDiffRequest::file(DiffTarget::CommitVsParent(oid(3)), PathBuf::from("a"));
        let live =
            FileDiffRequest::file(DiffTarget::CommitVsWorkingTree(oid(3)), PathBuf::from("a"));
        v.remember(&commit, &[]);
        v.remember(&live, &[]);
        assert!(v.cached(&commit).is_some());
        assert!(v.cached(&live).is_none());
        let other = FileDiffRequest::file(DiffTarget::CommitVsParent(oid(4)), PathBuf::from("a"));
        assert!(v.cached(&other).is_none());
    }

    #[test]
    fn a_wanted_commit_is_selected_when_its_page_lands() {
        let mut v = HistoryModel::promote(&request(), 0);
        v.want = Some(oid(1));
        let _ = v.next_request(10);
        assert!(v.offer(page_outcome(0, three(), false)).is_none());
        assert_eq!(v.cursor, 2);
        assert!(v.want.is_none());
    }

    /// A file opened at a commit that did not touch it (View all files on
    /// HEAD) becomes a History whose newest row is an older commit: the
    /// File View already shows that row's file, so following the row must
    /// not re-read it (a picture's pane was dropped and read again). Any
    /// other row, or a range, still re-points.
    #[test]
    fn the_newest_row_stands_for_the_file_at_the_start_and_other_rows_do_not() {
        let mut v = view(three(), false);
        let at_start = FileInsightRequest {
            kind: FileInsightKind::Content,
            ..request()
        };
        assert!(v.stands_for_cursor(&at_start, ViewMode::File));
        let row = v.insight_request(ViewMode::File).unwrap();
        assert_eq!(row.at, oid(3));
        assert!(v.stands_for_cursor(&row, ViewMode::File));
        // Another mode, another file, the working tree: not the same read.
        assert!(!v.stands_for_cursor(&at_start, ViewMode::Blame));
        let other = FileInsightRequest {
            path: PathBuf::from("else.txt"),
            ..at_start.clone()
        };
        assert!(!v.stands_for_cursor(&other, ViewMode::File));
        let wip = FileInsightRequest {
            worktree: true,
            ..at_start.clone()
        };
        assert!(!v.stands_for_cursor(&wip, ViewMode::File));
        // Another row (another commit) re-points.
        v.set_cursor(1, false);
        assert!(!v.stands_for_cursor(&at_start, ViewMode::File));
        // A newest row that deleted the file: the start has no such file.
        let mut gone = view(vec![entry(3, "new.txt", FileChangeKind::Deleted)], false);
        gone.cursor = 0;
        assert!(!gone.stands_for_cursor(&at_start, ViewMode::File));
    }

    #[test]
    fn the_wheel_moves_the_view_not_the_cursor_and_a_key_brings_it_back() {
        let many: Vec<_> = (0..50u8)
            .map(|n| entry(n, "new.txt", FileChangeKind::Modified))
            .collect();
        let mut v = view(many, false);
        v.scroll_to(20, 10);
        assert_eq!((v.offset, v.cursor), (20, 0));
        v.clamp(10);
        assert_eq!(v.offset, 20, "the wheel's offset is not dragged back");
        v.move_by(1, false);
        v.clamp(10);
        assert_eq!(v.offset, 1);
    }

    #[test]
    fn the_diff_waits_out_the_debounce_unless_cached_and_the_model_counts_what_it_showed() {
        let mut v = view(three(), false);
        let t0 = Instant::now();
        // The first selection is shown at once.
        let DiffSync::Show(spec) = v.sync_diff(false, t0 + DEBOUNCE) else {
            panic!("the first diff is shown at once");
        };
        assert_eq!(spec.target, DiffTarget::CommitVsParent(oid(3)));
        assert_eq!(v.sync_diff(true, t0 + DEBOUNCE), DiffSync::Keep);
        // A fresh move waits out the debounce...
        v.move_by(1, false);
        let now = Instant::now();
        let DiffSync::Wait(due) = v.sync_diff(true, now) else {
            panic!("held back");
        };
        assert!(due > now);
        // ... then shows, with the rename's second path.
        let DiffSync::Show(spec) = v.sync_diff(true, due) else {
            panic!("shown once settled");
        };
        assert_eq!(spec.also, Some(PathBuf::from("old.txt")));
        // A row whose diff is cached skips the wait.
        let request =
            FileDiffRequest::file(DiffTarget::CommitVsParent(oid(3)), PathBuf::from("new.txt"));
        v.remember(&request, &[]);
        v.move_by(-1, false);
        assert!(matches!(
            v.sync_diff(true, Instant::now()),
            DiffSync::Show(_)
        ));
    }
}
