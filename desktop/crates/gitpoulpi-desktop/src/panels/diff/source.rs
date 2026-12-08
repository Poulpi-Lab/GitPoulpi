//! What the diff's rows are made from besides the hunks: the file itself (the whole-file layout), the
//! file read in another encoding, and the toggles that decide (`Shift+H`, `r`, `Shift+C`).
//!
//! The reads are the link's `FileInsightRequest`s: the pane asks through [`DiffPaneEvent::Read`], the
//! window sends them, and the answers come back through [`DiffPane::offer`]. A chosen encoding is a second
//! read of the exact bytes of both sides, decoded and diffed by `gitpoulpi_link::diff_recode` (the same
//! code the terminal UI uses), so staging is off while one is chosen: the hunks are numbered there, not by
//! the daemon.

use std::sync::Arc;

use gitpoulpi_core::domain::{BlobContent, DiffTarget, FileDiff, FileStatus, Oid};
use gitpoulpi_core::textconv::Charset;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::diff_recode::{self, Status, Want};
use gitpoulpi_link::{
    DiffContentSide as Side, FileInsightKind, FileInsightOutcome, FileInsightPayload,
    FileInsightRequest,
};
use gpui_kit::Context;

use super::{DiffPane, DiffPaneEvent, DiffSource};

const ZERO: Oid = Oid([0u8; 20]);

impl DiffPane {
    /// Shows file `ix` of `files` opened from `commit` (the commit the diff is about) or from a comparison
    /// (`target`): what the whole-file layout and a chosen encoding read the file's sides from.
    pub fn show_at(
        &mut self,
        files: Arc<Vec<FileDiff>>,
        ix: usize,
        source: DiffSource,
        commit: Option<Oid>,
        target: Option<DiffTarget>,
        cx: &mut Context<Self>,
    ) {
        self.commit = commit;
        self.compare = target;
        self.open(files, ix, source, cx);
    }

    /// The two sides one open diff is made of.
    fn sides(&self) -> Option<(Side, Side, Oid)> {
        Some(match self.source {
            DiffSource::Commit => match self.compare {
                Some(DiffTarget::CommitRange(a, b)) => (Side::CommitAt(a), Side::CommitAt(b), b),
                Some(DiffTarget::CommitSpan(o, n)) => (Side::ParentOf(o), Side::CommitAt(n), n),
                Some(DiffTarget::CommitVsParent(c)) => (Side::ParentOf(c), Side::CommitAt(c), c),
                Some(DiffTarget::CommitVsWorkingTree(c)) => {
                    (Side::CommitAt(c), Side::WorkingTree, ZERO)
                }
                Some(_) => return None,
                None => (Side::Parent, Side::Commit, self.commit?),
            },
            DiffSource::Unstaged => (Side::Index, Side::WorkingTree, ZERO),
            DiffSource::Staged => (Side::Head, Side::Index, ZERO),
        })
    }

    /// The read of the new side the whole-file layout needs, `None` when it needs none or cannot tell.
    fn content_request(&self, file: &FileDiff) -> Option<FileInsightRequest> {
        let (_, new, at) = self.sides()?;
        let new = match new {
            // The request's own commit, or the working tree / index half.
            Side::CommitAt(c) => (Side::Commit, c),
            other => (other, at),
        };
        Some(FileInsightRequest {
            path: file.path.clone(),
            at: new.1,
            kind: FileInsightKind::DiffContent(new.0),
            worktree: false,
            staged: false,
        })
    }

    /// What to draw for `orig`: the diff (the file read in the chosen encoding when one is) and the new
    /// side's lines for the whole-file layout. Asks for what is missing.
    pub(super) fn resolve_source(
        &mut self,
        orig: FileDiff,
        cx: &mut Context<Self>,
    ) -> (FileDiff, Option<Arc<Vec<String>>>) {
        if let Some(charset) = self.encoding {
            if let Some(at) = self.owner_at.clone() {
                return self.owner_recode(at, charset, orig, cx);
            }
            let want = self.sides().map(|(old, new, at)| Want {
                path: orig.path.clone(),
                old,
                new,
                at,
                charset,
            });
            let Some(want) = want else {
                cx.emit(DiffPaneEvent::Say(
                    msg::desktop::DIFF_SIDES_UNKNOWN.get().into(),
                ));
                self.encoding = None;
                return (orig, None);
            };
            let status = diff_recode::resolve(&want, &orig);
            for request in diff_recode::take_requests() {
                cx.emit(DiffPaneEvent::Read(request));
            }
            return match status {
                Status::Ready(r) => (r.diff.clone(), Some(r.new_lines.clone())),
                Status::Loading { .. } => {
                    self.reading = true;
                    (orig, None)
                }
                Status::Failed(why) => {
                    cx.emit(DiffPaneEvent::Say(msg::diff_view::enc_failed(
                        charset.name(),
                        &why,
                    )));
                    (orig, None)
                }
            };
        }
        self.reading = false;
        let full = self.full_for(&orig, cx);
        (orig, full)
    }

    /// The files' new sides come from the pane's owner, read at `at` (a review: the host's API, at the
    /// request's head or at a commit), through [`DiffPaneEvent::WantWhole`] and [`DiffPane::give_whole`].
    /// `None`: the link reads them, as for a diff of the repository.
    pub fn read_whole_from_owner(&mut self, at: Option<String>, cx: &mut Context<Self>) {
        if self.owner_at != at {
            self.owner_at = at;
            if !self.opts.hunks_only {
                self.rebuild(cx);
            }
        }
    }

    /// The owner's answer to a [`DiffPaneEvent::WantWhole`]: `path`'s new side at `at`, or why it could
    /// not be read (the hunks stay, under a notice that says why, as the terminal UI's review draws it).
    pub fn give_whole(
        &mut self,
        at: &str,
        path: &str,
        lines: Result<Vec<String>, String>,
        cx: &mut Context<Self>,
    ) {
        let key = (at.to_string(), path.to_string());
        self.owner_held.insert(key, lines.map(Arc::new));
        let shown = self
            .files
            .get(self.selected)
            .map(|f| f.path.display().to_string());
        if self.owner_at.as_deref() == Some(at)
            && shown.as_deref() == Some(path)
            && !self.opts.hunks_only
        {
            self.rebuild(cx);
        }
    }

    /// `orig` read again in `charset` by the owner (a review: both sides from the host), asking for it once
    /// when it is not here yet. Until it comes, and when it could not be read, the file shows as it came.
    fn owner_recode(
        &mut self,
        at: String,
        charset: Charset,
        orig: FileDiff,
        cx: &mut Context<Self>,
    ) -> (FileDiff, Option<Arc<Vec<String>>>) {
        let key = (at, orig.path.display().to_string(), charset);
        match self.owner_recoded.get(&key) {
            Some(Ok((diff, lines))) => {
                self.reading = false;
                // The read guesses the status from the two sides: the host's own stays.
                let diff = FileDiff {
                    status: orig.status,
                    renamed_from: orig.renamed_from.clone(),
                    similarity: orig.similarity,
                    ..diff.clone()
                };
                (diff, Some(lines.clone()))
            }
            Some(Err(_)) => {
                self.reading = false;
                (orig, None)
            }
            None => {
                self.reading = true;
                if self.owner_recode_asked.insert(key.clone()) {
                    cx.emit(DiffPaneEvent::WantRecoded {
                        at: key.0,
                        path: key.1,
                        charset,
                    });
                }
                (orig, None)
            }
        }
    }

    /// The owner's answer to a [`DiffPaneEvent::WantRecoded`]: `path` read in `charset` (its diff and new
    /// side), or why it could not be (said once; the file stays as it came).
    pub fn give_recoded(
        &mut self,
        at: &str,
        path: &str,
        charset: Charset,
        read: Result<(FileDiff, Vec<String>), String>,
        cx: &mut Context<Self>,
    ) {
        if let Err(why) = &read {
            cx.emit(DiffPaneEvent::Say(msg::diff_view::enc_failed(
                charset.name(),
                why,
            )));
        }
        let key = (at.to_string(), path.to_string(), charset);
        self.owner_recoded
            .insert(key, read.map(|(diff, lines)| (diff, Arc::new(lines))));
        let shown = self
            .files
            .get(self.selected)
            .map(|f| f.path.display().to_string());
        if self.owner_at.as_deref() == Some(at)
            && shown.as_deref() == Some(path)
            && self.encoding == Some(charset)
        {
            self.rebuild(cx);
        }
    }

    /// The owner's new side of `orig`, asking for it once when it is not here yet. Until it comes the hunks
    /// show under "loading the whole file...", and a read that failed puts why over them (the terminal UI's
    /// review: `render_prepared`).
    fn owner_full(
        &mut self,
        at: String,
        orig: &FileDiff,
        cx: &mut Context<Self>,
    ) -> Option<Arc<Vec<String>>> {
        let key = (at, orig.path.display().to_string());
        match self.owner_held.get(&key) {
            Some(Ok(lines)) => Some(lines.clone()),
            Some(Err(why)) => {
                self.top_note = Some(msg::diff_content::whole_unavailable(why).to_string());
                None
            }
            None => {
                self.top_note = Some(msg::diff_content::LOADING_WHOLE.get().to_string());
                if self.owner_asked.insert(key.clone()) {
                    cx.emit(DiffPaneEvent::WantWhole {
                        at: key.0,
                        path: key.1,
                    });
                }
                None
            }
        }
    }

    /// The new side's lines when the whole-file layout is on, asking for them when they are not here yet.
    fn full_for(&mut self, orig: &FileDiff, cx: &mut Context<Self>) -> Option<Arc<Vec<String>>> {
        let readable = !orig.hunks.is_empty()
            && !matches!(
                orig.status,
                FileStatus::Added | FileStatus::Untracked | FileStatus::Deleted
            );
        if let Some(at) = self.owner_at.clone() {
            return (readable && !self.opts.hunks_only)
                .then(|| self.owner_full(at, orig, cx))
                .flatten();
        }
        let request = readable.then(|| self.content_request(orig)).flatten();
        let Some(request) = request else {
            self.full_key = None;
            self.full_lines = None;
            self.full_diff = None;
            return None;
        };
        if self.opts.hunks_only {
            // Kept for the way back: the whole file again is one layout, not a read and two layouts.
            return None;
        }
        let same = self.full_key.as_ref() == Some(&request);
        if !(same && self.full_diff.as_ref() == Some(orig)) {
            // A different file, or the same one after a refresh: read it again. What is held stays on
            // screen until the new text lands.
            if !same {
                self.full_lines = None;
            }
            self.full_failed = None;
            self.full_key = Some(request.clone());
            self.full_diff = Some(orig.clone());
            cx.emit(DiffPaneEvent::Read(request));
        }
        if let Some(why) = &self.full_failed {
            // The hunks, under why the whole file is not there (the terminal UI's Diff view).
            self.top_note = Some(msg::diff_content::whole_unavailable(why).to_string());
        }
        self.full_lines.clone()
    }

    /// Takes the link's answer when it is one of this pane's reads, handing anything else back.
    pub fn offer(
        &mut self,
        outcome: FileInsightOutcome,
        cx: &mut Context<Self>,
    ) -> Option<FileInsightOutcome> {
        match outcome.request.kind {
            FileInsightKind::DiffRecoded { .. } => {
                if let Some(rest) = diff_recode::offer(outcome) {
                    return Some(rest);
                }
                if self.encoding.is_some() {
                    self.rebuild(cx);
                }
                None
            }
            FileInsightKind::DiffContent(_) if self.full_key.as_ref() == Some(&outcome.request) => {
                let note = match outcome.result {
                    Ok(FileInsightPayload::Content(blob)) => match blob.content {
                        BlobContent::Text { lines, .. } => {
                            if self.full_lines.as_deref() == Some(&lines) {
                                // A read again after a refresh that found the same text: the rows on
                                // screen were laid out with it already.
                                return None;
                            }
                            self.full_lines = Some(Arc::new(lines));
                            None
                        }
                        BlobContent::Binary => Some(msg::diff_content::BINARY.get().to_string()),
                        BlobContent::LfsPointer(_) => {
                            Some(msg::diff_content::LFS_OBJECT.get().to_string())
                        }
                        BlobContent::TooLarge => Some(msg::diff_content::too_large(blob.size)),
                    },
                    Ok(_) => Some(msg::diff_content::UNEXPECTED.get().to_string()),
                    Err(e) => Some(e.to_string()),
                };
                if note.is_some() {
                    self.full_lines = None;
                }
                self.full_failed = note;
                self.rebuild(cx);
                None
            }
            _ => Some(outcome),
        }
    }

    // -- the toggles ---------------------------------------------------------------------------------

    /// `Shift+H`: only the hunks, or the whole file with the hunks in place.
    pub fn toggle_hunks_only(&mut self, cx: &mut Context<Self>) {
        self.opts.hunks_only = !self.opts.hunks_only;
        let on = self.opts.hunks_only.to_string();
        self.toggled("ui.diff_hunks_only", on, cx);
        self.rebuild(cx);
    }

    pub fn hunks_only(&self) -> bool {
        self.opts.hunks_only
    }

    /// `r`: a Git LFS pointer as its card, or as the raw text git stores. As the terminal UI's key, it flips
    /// the switch on any file (it only changes how a pointer is drawn) and starts the cursor over; the new
    /// state comes back.
    pub fn toggle_lfs_raw(&mut self, cx: &mut Context<Self>) -> bool {
        self.opts.lfs_raw = !self.opts.lfs_raw;
        self.rebuild(cx);
        self.opts.lfs_raw
    }

    pub fn lfs_raw(&self) -> bool {
        self.opts.lfs_raw
    }

    /// The encoding the file is read in (`None` is Auto-detect).
    pub fn encoding(&self) -> Option<Charset> {
        self.encoding
    }

    /// Whether a chosen encoding's read is still out.
    pub fn is_reading(&self) -> bool {
        self.reading
    }

    /// Reads the file in `charset` from now on (remembered for the path), or back to auto-detect. Returns
    /// the status line.
    pub fn set_encoding(&mut self, charset: Option<Charset>, cx: &mut Context<Self>) -> String {
        self.encoding = charset;
        if let Some(path) = self.current_path() {
            diff_recode::remember(&path, charset);
        }
        self.anchor = None;
        self.rebuild(cx);
        match charset {
            Some(c) => msg::diff_view::enc_chosen(c.name()),
            None => msg::diff_view::ENC_AUTO_CHOSEN.get().to_string(),
        }
    }

    /// Staging names a hunk the daemon resolves; a diff read in another encoding is numbered here.
    pub(super) fn staging_blocked(&mut self, cx: &mut Context<Self>) -> bool {
        if self.encoding.is_some() {
            cx.emit(DiffPaneEvent::Say(
                msg::diff_view::ENC_STAGING_OFF.get().to_string(),
            ));
            return true;
        }
        false
    }
}
