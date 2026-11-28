//! "Split commit", frontend-neutral: the plan a frontend's editor holds while
//! it recomposes one existing commit into several.
//!
//! The model holds the commit's numbered changes ([`SplitSource`], read once by
//! `GitBackend::split_source`) and a list of parts, oldest first. Every
//! assignable unit - a whole file that cannot be cut, or one changed line of a
//! hunk - is owned by at most one part, so a unit can never be assigned twice
//! by construction. A hunk is "all its changed lines", a whole text file "all
//! the lines of all its hunks": the model keeps lines, and
//! [`SplitModel::build_parts`] folds them back into the coarsest pieces
//! (`Hunk` when a part owns every changed line of a hunk, `Lines` otherwise,
//! `File` only for whole-only files). What the backend would refuse is answered
//! by the same pure check, `validate_split` ([`SplitModel::validation`]), so
//! the Split button is enabled exactly when the backend will accept the plan.
//!
//! A frontend wraps a [`SplitModel`] with its own widgets (the message editor,
//! the assignment list, the mouse state), calls these methods for every change
//! of the plan and submits [`SplitModel::request`] as the daemon's
//! `SplitCommit` action once [`SplitModel::validation`] is `Ok`. The words for
//! a [`SplitRefusal`] come from the frontend's error mapping
//! (`gitpoulpi_link::client::error_text::split_refusal`).

use std::collections::HashMap;

use gitpoulpi_core::domain::{
    unassigned, validate_split, Hunk, LineOrigin, Oid, SplitCommit, SplitPart, SplitPiece,
    SplitRefusal, SplitSource,
};

use crate::reword::split_message;

/// One selectable row of the changes pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitRow {
    /// File `.0` of the source.
    File(usize),
    /// Hunk `.1` of file `.0`.
    Hunk(usize, usize),
    /// Line `.2` (an index into `Hunk::lines`, always an add or a delete) of
    /// hunk `.1` of file `.0`. Only the hunk opened by line mode lists them.
    Line(usize, usize, u32),
}

/// The pane that has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitPane {
    /// The commits to create, oldest first.
    Parts,
    /// The files, hunks and lines of the original commit.
    Changes,
}

/// Who owns what a row stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowOwner {
    Unassigned,
    /// Part `.0` (0-based).
    Part(usize),
    /// A file or hunk whose lines are split over several parts or only
    /// partly assigned.
    Mixed,
}

/// One assignable unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Unit {
    /// A whole-only file (binary, mode change, added, deleted, submodule, LFS).
    File(usize),
    /// One changed line: file, hunk (position in the file), line index.
    Line(usize, usize, u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PartState {
    message: String,
}

fn is_change(hunk: &Hunk, index: u32) -> bool {
    hunk.lines
        .get(index as usize)
        .is_some_and(|l| l.origin != LineOrigin::Context)
}

fn changed_lines(hunk: &Hunk) -> Vec<u32> {
    (0..hunk.lines.len() as u32)
        .filter(|i| is_change(hunk, *i))
        .collect()
}

/// The plain state of the split editor: the source, the parts, who owns each
/// changed line, the cursors and the plan's validation.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitModel {
    /// The commit's changes the plan is made of.
    pub source: SplitSource,
    parts: Vec<PartState>,
    owner: HashMap<Unit, usize>,
    initial: (Vec<PartState>, HashMap<Unit, usize>),
    /// The pane that has the keyboard.
    pub pane: SplitPane,
    part_cursor: usize,
    /// Position in [`Self::rows`].
    pub row_cursor: usize,
    /// The hunk whose changed lines are listed (line mode), as (file, hunk).
    lines_open: Option<(usize, usize)>,
    /// Where a Shift+arrow range started, as a position in [`Self::rows`].
    anchor: Option<usize>,
    /// The "Sign commits" checkbox.
    pub sign: bool,
    /// Set when the editor was opened from the interactive-rebase popup:
    /// the upstream the popup is rebuilt on when the editor is left.
    pub return_to: Option<Oid>,
    /// The line shown under the editor (the last refusal of an action).
    pub error: Option<String>,
    /// The plan was sent to the daemon and its answer is awaited: the editor
    /// stays open (a refusal keeps the plan), closes on success.
    pub applying: bool,
}

impl SplitModel {
    /// The editor for `source`: two parts, the first holding everything with
    /// the original message, the second empty. Moving changes into the
    /// second is the first thing a user does; starting from "everything in
    /// part 1" keeps the plan valid except for the empty part.
    pub fn new(source: SplitSource) -> Self {
        let message = source.message.clone();
        Self::build(
            source,
            vec![
                PartState { message },
                PartState {
                    message: String::new(),
                },
            ],
            None,
        )
    }

    /// The editor prefilled with `parts` (an AI proposal, or a plan from
    /// elsewhere). Pieces that do not exist in `source` are ignored; a unit
    /// named twice stays with its first part (the editor cannot hold it
    /// twice). Fewer than two parts are padded with empty ones.
    pub fn with_parts(source: SplitSource, parts: Vec<SplitPart>) -> Self {
        let mut states: Vec<PartState> = parts
            .iter()
            .map(|p| PartState {
                message: p.message.clone(),
            })
            .collect();
        while states.len() < 2 {
            states.push(PartState {
                message: String::new(),
            });
        }
        Self::build(source, states, Some(parts))
    }

    /// Remembers the rebase popup this editor was opened from (by its
    /// upstream), so leaving the editor returns to it.
    pub fn returning_to_rebase(mut self, upstream: Oid) -> Self {
        self.return_to = Some(upstream);
        self
    }

    /// The upstream of the rebase popup to reopen on leaving, if any.
    pub fn return_to(&self) -> Option<Oid> {
        self.return_to
    }

    /// Shows `reason` under the editor (the AI could not plan the split).
    pub fn note(&mut self, reason: String) {
        self.error = Some(reason);
    }

    fn build(source: SplitSource, parts: Vec<PartState>, plan: Option<Vec<SplitPart>>) -> Self {
        let mut owner = HashMap::new();
        match plan {
            None => {
                for unit in Self::all_units(&source) {
                    owner.insert(unit, 0);
                }
            }
            Some(plan) => {
                for (k, part) in plan.iter().enumerate() {
                    for piece in &part.pieces {
                        for unit in Self::piece_units(&source, piece) {
                            owner.entry(unit).or_insert(k);
                        }
                    }
                }
            }
        }
        let sign = source.sign_default;
        Self {
            source,
            initial: (parts.clone(), owner.clone()),
            parts,
            owner,
            pane: SplitPane::Changes,
            part_cursor: 0,
            row_cursor: 0,
            lines_open: None,
            anchor: None,
            sign,
            error: None,
            return_to: None,
            applying: false,
        }
    }

    // ---- what the source holds -------------------------------------------

    fn all_units(source: &SplitSource) -> Vec<Unit> {
        let mut out = Vec::new();
        for (fi, file) in source.files.iter().enumerate() {
            if file.whole_only.is_some() {
                out.push(Unit::File(fi));
                continue;
            }
            for (hi, hunk) in file.hunks.iter().enumerate() {
                for li in changed_lines(hunk) {
                    out.push(Unit::Line(fi, hi, li));
                }
            }
        }
        out
    }

    fn file_units(source: &SplitSource, fi: usize) -> Vec<Unit> {
        let Some(file) = source.files.get(fi) else {
            return Vec::new();
        };
        if file.whole_only.is_some() {
            return vec![Unit::File(fi)];
        }
        (0..file.hunks.len())
            .flat_map(|hi| Self::hunk_units(source, fi, hi))
            .collect()
    }

    fn hunk_units(source: &SplitSource, fi: usize, hi: usize) -> Vec<Unit> {
        source
            .files
            .get(fi)
            .and_then(|f| f.hunks.get(hi))
            .map(|h| {
                changed_lines(h)
                    .into_iter()
                    .map(|li| Unit::Line(fi, hi, li))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn piece_units(source: &SplitSource, piece: &SplitPiece) -> Vec<Unit> {
        let find = |path: &std::path::Path| source.files.iter().position(|f| f.path == path);
        let hunk_at = |fi: usize, id| source.files[fi].hunks.iter().position(|h| h.id == id);
        match piece {
            SplitPiece::File { path } => find(path)
                .map(|fi| Self::file_units(source, fi))
                .unwrap_or_default(),
            SplitPiece::Hunk { path, hunk } => find(path)
                .and_then(|fi| hunk_at(fi, *hunk).map(|hi| Self::hunk_units(source, fi, hi)))
                .unwrap_or_default(),
            SplitPiece::Lines { path, hunk, lines } => find(path)
                .and_then(|fi| {
                    let hi = hunk_at(fi, *hunk)?;
                    let h = &source.files[fi].hunks[hi];
                    Some(
                        lines
                            .iter()
                            .filter(|li| is_change(h, **li))
                            .map(|li| Unit::Line(fi, hi, *li))
                            .collect(),
                    )
                })
                .unwrap_or_default(),
        }
    }

    // ---- reading the state (what a renderer draws from) --------------------

    /// The commit being split.
    pub fn commit(&self) -> Oid {
        self.source.commit
    }

    /// The pane that has the keyboard.
    pub fn pane(&self) -> SplitPane {
        self.pane
    }

    /// How many commits the plan creates.
    pub fn part_count(&self) -> usize {
        self.parts.len()
    }

    /// The message of part `part` (empty when there is no such part).
    pub fn part_message(&self, part: usize) -> &str {
        self.parts.get(part).map_or("", |p| p.message.as_str())
    }

    /// Replaces the message of part `part` (the frontend's message editor
    /// confirmed). A part that does not exist changes nothing.
    pub fn set_part_message(&mut self, part: usize, message: String) {
        if let Some(p) = self.parts.get_mut(part) {
            p.message = message;
        }
    }

    /// The part the commits pane has selected.
    pub fn selected_part(&self) -> usize {
        self.part_cursor
    }

    /// Whether the "Sign commits" checkbox is on.
    pub fn sign(&self) -> bool {
        self.sign
    }

    /// Sets the "Sign commits" checkbox (it starts as the effective
    /// `commit.gpgSign`, which `SplitSource::sign_default` carries).
    pub fn set_sign(&mut self, sign: bool) {
        self.sign = sign;
    }

    /// Line mode is on: a hunk lists its changed lines.
    pub fn line_mode(&self) -> bool {
        self.lines_open.is_some()
    }

    /// Every row of the changes pane, in display order: a file, then its
    /// hunks; the hunk opened by line mode is followed by its changed lines.
    pub fn rows(&self) -> Vec<SplitRow> {
        let mut rows = Vec::new();
        for (fi, file) in self.source.files.iter().enumerate() {
            rows.push(SplitRow::File(fi));
            if file.whole_only.is_some() {
                continue;
            }
            for (hi, hunk) in file.hunks.iter().enumerate() {
                rows.push(SplitRow::Hunk(fi, hi));
                if self.lines_open == Some((fi, hi)) {
                    rows.extend(
                        changed_lines(hunk)
                            .into_iter()
                            .map(|li| SplitRow::Line(fi, hi, li)),
                    );
                }
            }
        }
        rows
    }

    /// The row the changes pane's cursor is on.
    pub fn cursor_row(&self) -> Option<SplitRow> {
        self.rows().get(self.row_cursor).copied()
    }

    /// Moves the changes cursor onto `row` (a click); no-op if it is not listed.
    pub fn select_row(&mut self, row: SplitRow) {
        if let Some(at) = self.rows().iter().position(|r| *r == row) {
            self.pane = SplitPane::Changes;
            self.row_cursor = at;
            self.anchor = None;
        }
    }

    /// The rows an assignment applies to: the Shift-extended line range, else
    /// the cursor row.
    pub fn selection(&self) -> Vec<SplitRow> {
        let rows = self.rows();
        let Some(cursor) = rows.get(self.row_cursor).copied() else {
            return Vec::new();
        };
        if let (Some(anchor), SplitRow::Line(..)) = (self.anchor, cursor) {
            let (lo, hi) = (anchor.min(self.row_cursor), anchor.max(self.row_cursor));
            let range: Vec<SplitRow> = rows[lo..=hi]
                .iter()
                .copied()
                .filter(|r| matches!(r, SplitRow::Line(..)))
                .collect();
            if !range.is_empty() {
                return range;
            }
        }
        vec![cursor]
    }

    fn row_units(&self, row: SplitRow) -> Vec<Unit> {
        match row {
            SplitRow::File(fi) => Self::file_units(&self.source, fi),
            SplitRow::Hunk(fi, hi) => Self::hunk_units(&self.source, fi, hi),
            SplitRow::Line(fi, hi, li) => vec![Unit::Line(fi, hi, li)],
        }
    }

    fn owner_of(&self, units: &[Unit]) -> RowOwner {
        let mut owners = units.iter().map(|u| self.owner.get(u).copied());
        let Some(first) = owners.next() else {
            return RowOwner::Unassigned;
        };
        if owners.any(|o| o != first) {
            return RowOwner::Mixed;
        }
        first.map_or(RowOwner::Unassigned, RowOwner::Part)
    }

    /// Who owns `row` (the `[N]` of a hunk's combo, the gutter colour).
    pub fn row_owner(&self, row: SplitRow) -> RowOwner {
        self.owner_of(&self.row_units(row))
    }

    /// How many pieces part `part` will carry (the number next to a commit).
    pub fn part_pieces(&self, part: usize) -> usize {
        self.build_parts().get(part).map_or(0, |p| p.pieces.len())
    }

    /// The plan as the backend takes it: per part, a `File` for each
    /// whole-only file, a `Hunk` for each hunk the part owns completely and
    /// `Lines` for the rest.
    pub fn build_parts(&self) -> Vec<SplitPart> {
        let mut out: Vec<SplitPart> = self
            .parts
            .iter()
            .map(|p| SplitPart {
                message: p.message.clone(),
                pieces: Vec::new(),
            })
            .collect();
        for (fi, file) in self.source.files.iter().enumerate() {
            if file.whole_only.is_some() {
                if let Some(&k) = self.owner.get(&Unit::File(fi)) {
                    out[k].pieces.push(SplitPiece::File {
                        path: file.path.clone(),
                    });
                }
                continue;
            }
            for (hi, hunk) in file.hunks.iter().enumerate() {
                let changed = changed_lines(hunk);
                for (k, part) in out.iter_mut().enumerate() {
                    let mine: Vec<u32> = changed
                        .iter()
                        .copied()
                        .filter(|li| self.owner.get(&Unit::Line(fi, hi, *li)) == Some(&k))
                        .collect();
                    if mine.is_empty() {
                        continue;
                    }
                    part.pieces.push(if mine.len() == changed.len() {
                        SplitPiece::Hunk {
                            path: file.path.clone(),
                            hunk: hunk.id,
                        }
                    } else {
                        SplitPiece::Lines {
                            path: file.path.clone(),
                            hunk: hunk.id,
                            lines: mine,
                        }
                    });
                }
            }
        }
        out
    }

    /// The request the daemon's `SplitCommit` action carries.
    pub fn request(&self) -> SplitCommit {
        SplitCommit {
            commit: self.source.commit,
            parts: self.build_parts(),
            sign: self.sign,
        }
    }

    /// The first thing `validate_split` (the backend's own check) would refuse.
    pub fn validation(&self) -> Result<(), SplitRefusal> {
        validate_split(&self.source, &self.build_parts())
    }

    /// How many pieces (whole files, hunks, or runs of lines) no part owns.
    pub fn unassigned_count(&self) -> usize {
        unassigned(&self.source, &self.build_parts()).len()
    }

    // ---- editing the plan ---------------------------------------------------

    /// Gives the selected rows to `part` (`None` takes them back). A part
    /// that does not exist changes nothing.
    pub fn assign_selection(&mut self, part: Option<usize>) {
        if part.is_some_and(|k| k >= self.parts.len()) {
            return;
        }
        let units: Vec<Unit> = self
            .selection()
            .into_iter()
            .flat_map(|row| self.row_units(row))
            .collect();
        for unit in units {
            match part {
                Some(k) => {
                    self.owner.insert(unit, k);
                }
                None => {
                    self.owner.remove(&unit);
                }
            }
        }
        self.error = None;
    }

    /// Puts the selected rows into a new last part, which becomes selected.
    pub fn new_part_from_selection(&mut self) {
        let k = self.add_part();
        self.assign_selection(Some(k));
        self.pane = SplitPane::Changes;
        self.part_cursor = k;
    }

    /// Appends an empty part (empty message) and selects it.
    pub fn add_part(&mut self) -> usize {
        self.parts.push(PartState {
            message: String::new(),
        });
        self.part_cursor = self.parts.len() - 1;
        self.part_cursor
    }

    /// Deletes part `k`: its changes become unassigned. A split needs two
    /// parts, so the last two cannot be deleted: that is
    /// `Err(SplitRefusal::TooFewParts)` for the frontend to word and show. An
    /// index that does not exist changes nothing.
    pub fn try_remove_part(&mut self, k: usize) -> Result<(), SplitRefusal> {
        if k >= self.parts.len() {
            return Ok(());
        }
        if self.parts.len() <= 2 {
            return Err(SplitRefusal::TooFewParts);
        }
        self.parts.remove(k);
        self.owner.retain(|_, o| *o != k);
        for o in self.owner.values_mut() {
            if *o > k {
                *o -= 1;
            }
        }
        self.part_cursor = self.part_cursor.min(self.parts.len() - 1);
        self.error = None;
        Ok(())
    }

    /// Moves part `k` up (`-1`) or down (`+1`) the list; its changes go with it.
    pub fn move_part(&mut self, k: usize, delta: isize) {
        let j = k as isize + delta;
        if k >= self.parts.len() || j < 0 || j as usize >= self.parts.len() {
            return;
        }
        let j = j as usize;
        self.parts.swap(k, j);
        for o in self.owner.values_mut() {
            if *o == k {
                *o = j;
            } else if *o == j {
                *o = k;
            }
        }
        self.part_cursor = j;
    }

    /// Back to what the editor opened with.
    pub fn reset(&mut self) {
        self.parts = self.initial.0.clone();
        self.owner = self.initial.1.clone();
        self.part_cursor = 0;
        self.row_cursor = 0;
        self.lines_open = None;
        self.anchor = None;
        self.error = None;
    }

    /// Line mode: the hunk under the cursor lists its changed lines (each can
    /// go to a part on its own); again, back to hunks. Whole files and
    /// whole-only files have no lines.
    pub fn toggle_line_mode(&mut self) {
        self.anchor = None;
        if let Some((fi, hi)) = self.lines_open.take() {
            self.select_row(SplitRow::Hunk(fi, hi));
            return;
        }
        if let Some(SplitRow::Hunk(fi, hi) | SplitRow::Line(fi, hi, _)) = self.cursor_row() {
            self.lines_open = Some((fi, hi));
            if let Some(first) = changed_lines(&self.source.files[fi].hunks[hi]).first() {
                self.select_row(SplitRow::Line(fi, hi, *first));
            }
        }
    }

    /// Moves the changes cursor `delta` rows; `extend` (Shift) ranges lines of
    /// the open hunk.
    pub fn move_cursor(&mut self, delta: isize, extend: bool) {
        let len = self.rows().len();
        if len == 0 {
            return;
        }
        if extend && self.lines_open.is_some() {
            self.anchor.get_or_insert(self.row_cursor);
        } else {
            self.anchor = None;
        }
        self.row_cursor =
            (self.row_cursor as isize + delta).clamp(0, (len as isize - 1).max(0)) as usize;
    }

    /// Moves the commits pane's cursor `delta` parts.
    pub fn move_part_cursor(&mut self, delta: isize) {
        self.part_cursor = (self.part_cursor as isize + delta)
            .clamp(0, (self.parts.len() as isize - 1).max(0)) as usize;
    }

    /// Switches the keyboard between the commits and the changes pane.
    pub fn toggle_pane(&mut self) {
        self.pane = match self.pane {
            SplitPane::Parts => SplitPane::Changes,
            SplitPane::Changes => SplitPane::Parts,
        };
    }

    /// Selects part `k` in the commits pane; no-op when it does not exist.
    pub fn select_part(&mut self, k: usize) {
        if k < self.parts.len() {
            self.pane = SplitPane::Parts;
            self.part_cursor = k;
        }
    }

    /// "2 feat: the second part": the number and the summary of a message.
    pub fn part_label(&self, k: usize) -> String {
        let (summary, _) = split_message(self.part_message(k));
        if summary.trim().is_empty() {
            format!(
                "{} {}",
                k + 1,
                gitpoulpi_i18n::msg::split_ui::NO_MESSAGE.get()
            )
        } else {
            format!("{} {}", k + 1, summary)
        }
    }

    /// Extends the selection from the cursor row to `row` (a mouse drag over
    /// lines); only lines of the open hunk can be ranged.
    pub fn extend_selection_to(&mut self, row: SplitRow) {
        if !matches!(row, SplitRow::Line(..))
            || !matches!(self.cursor_row(), Some(SplitRow::Line(..)))
        {
            return;
        }
        if let Some(at) = self.rows().iter().position(|r| *r == row) {
            self.anchor.get_or_insert(self.row_cursor);
            self.row_cursor = at;
        }
    }

    // ---- closing and applying -----------------------------------------------

    /// The plan differs from what the editor opened with.
    pub fn is_dirty(&self) -> bool {
        self.parts != self.initial.0 || self.owner != self.initial.1
    }

    /// The plan was sent: keep the editor, show the work in flight.
    pub fn begin_applying(&mut self) {
        self.applying = true;
        self.error = None;
    }

    /// Whether the plan was sent and its answer is awaited.
    pub fn is_applying(&self) -> bool {
        self.applying
    }

    /// The daemon refused or failed: the plan stays, the reason shows.
    pub fn refused(&mut self, text: String) {
        self.applying = false;
        self.error = Some(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{
        DiffLine, FileStatus, HunkId, SplitFile, SplitSource, WholeReason,
    };

    fn line(origin: LineOrigin) -> DiffLine {
        DiffLine {
            origin,
            content: "x\n".into(),
            staged: false,
        }
    }

    /// Indices: 0 context, 1 add, 2 add, 3 delete, 4 context.
    fn hunk(id: u32) -> Hunk {
        use LineOrigin::{Add, Context, Delete};
        Hunk {
            id: HunkId(id),
            old_start: 1,
            old_lines: 3,
            new_start: 1,
            new_lines: 4,
            lines: vec![
                line(Context),
                line(Add),
                line(Add),
                line(Delete),
                line(Context),
            ],
        }
    }

    /// `src/a.rs` (two hunks), `src/b.rs` (one hunk), `logo.png` (binary).
    fn source() -> SplitSource {
        SplitSource {
            commit: Oid([3; 20]),
            parent: Some(Oid([2; 20])),
            message: "feat: parser and logo".into(),
            sign_default: false,
            files: vec![
                SplitFile {
                    path: "src/a.rs".into(),
                    status: FileStatus::Modified,
                    whole_only: None,
                    hunks: vec![hunk(0), hunk(1)],
                },
                SplitFile {
                    path: "src/b.rs".into(),
                    status: FileStatus::Modified,
                    whole_only: None,
                    hunks: vec![hunk(0)],
                },
                SplitFile {
                    path: "logo.png".into(),
                    status: FileStatus::Added,
                    whole_only: Some(WholeReason::Binary),
                    hunks: vec![],
                },
            ],
        }
    }

    fn form() -> SplitModel {
        SplitModel::new(source())
    }

    fn piece_hunk(path: &str, hunk: u32) -> SplitPiece {
        SplitPiece::Hunk {
            path: path.into(),
            hunk: HunkId(hunk),
        }
    }

    fn piece_file(path: &str) -> SplitPiece {
        SplitPiece::File { path: path.into() }
    }

    /// Moves the changes cursor onto `row`.
    fn at(f: &mut SplitModel, row: SplitRow) {
        f.select_row(row);
        assert_eq!(f.cursor_row(), Some(row));
    }

    fn name_second_part(f: &mut SplitModel) {
        f.set_part_message(1, "feat: second".into());
    }

    #[test]
    fn a_split_always_keeps_two_parts() {
        let mut f = form();
        assert_eq!(f.try_remove_part(0), Err(SplitRefusal::TooFewParts));
        assert_eq!(f.part_count(), 2);
        // An index that does not exist is not a refusal.
        assert_eq!(f.try_remove_part(9), Ok(()));
    }

    #[test]
    fn it_starts_with_everything_in_the_first_part_and_the_second_empty() {
        let f = form();
        assert_eq!(f.part_count(), 2);
        assert_eq!(f.part_message(0), "feat: parser and logo");
        assert_eq!(f.part_message(1), "");
        let parts = f.build_parts();
        assert_eq!(
            parts[0].pieces,
            [
                piece_hunk("src/a.rs", 0),
                piece_hunk("src/a.rs", 1),
                piece_hunk("src/b.rs", 0),
                piece_file("logo.png"),
            ]
        );
        assert!(parts[1].pieces.is_empty());
        assert_eq!(f.validation(), Err(SplitRefusal::EmptyPart));
    }

    #[test]
    fn a_whole_only_file_moves_as_a_file_piece() {
        let mut f = form();
        name_second_part(&mut f);
        at(&mut f, SplitRow::File(2));
        f.assign_selection(Some(1));
        assert_eq!(f.row_owner(SplitRow::File(2)), RowOwner::Part(1));
        assert_eq!(f.build_parts()[1].pieces, [piece_file("logo.png")]);
        assert_eq!(f.validation(), Ok(()));
        assert_eq!(f.unassigned_count(), 0);
    }

    #[test]
    fn a_hunk_moves_between_parts_and_back() {
        let mut f = form();
        name_second_part(&mut f);
        at(&mut f, SplitRow::Hunk(0, 1));
        f.assign_selection(Some(1));
        assert_eq!(f.row_owner(SplitRow::Hunk(0, 1)), RowOwner::Part(1));
        assert_eq!(f.row_owner(SplitRow::Hunk(0, 0)), RowOwner::Part(0));
        // The file now has hunks in two parts.
        assert_eq!(f.row_owner(SplitRow::File(0)), RowOwner::Mixed);
        assert_eq!(f.build_parts()[1].pieces, [piece_hunk("src/a.rs", 1)]);
        assert_eq!(f.validation(), Ok(()));
        // Back to part 1: part 2 is empty again.
        f.assign_selection(Some(0));
        assert_eq!(f.validation(), Err(SplitRefusal::EmptyPart));
    }

    #[test]
    fn a_whole_text_file_assigns_every_hunk_and_never_double_books_one() {
        let mut f = form();
        name_second_part(&mut f);
        // Hunk 0 of a.rs goes to part 2 first, then the whole file goes to
        // part 1: the hunk is taken over, not assigned twice.
        at(&mut f, SplitRow::Hunk(0, 0));
        f.assign_selection(Some(1));
        at(&mut f, SplitRow::File(0));
        f.assign_selection(Some(0));
        assert_eq!(f.row_owner(SplitRow::File(0)), RowOwner::Part(0));
        assert_eq!(f.row_owner(SplitRow::Hunk(0, 0)), RowOwner::Part(0));
        assert_ne!(f.validation(), Err(SplitRefusal::AssignedTwice));
        // Giving the file to part 2 builds hunk pieces, never File + Hunk.
        f.assign_selection(Some(1));
        assert_eq!(
            f.build_parts()[1].pieces,
            [piece_hunk("src/a.rs", 0), piece_hunk("src/a.rs", 1)]
        );
        assert_eq!(f.validation(), Ok(()));
    }

    #[test]
    fn a_plan_naming_a_file_and_one_of_its_hunks_keeps_the_first_owner() {
        let parts = vec![
            SplitPart {
                message: "one".into(),
                pieces: vec![piece_file("src/a.rs"), piece_file("logo.png")],
            },
            SplitPart {
                message: "two".into(),
                pieces: vec![piece_hunk("src/a.rs", 0), piece_hunk("src/b.rs", 0)],
            },
        ];
        // As typed, the plan is refused by the shared check...
        assert_eq!(
            validate_split(&source(), &parts),
            Err(SplitRefusal::AssignedTwice)
        );
        // ...the editor cannot hold it, so hunk 0 stays with the file's part.
        let f = SplitModel::with_parts(source(), parts);
        assert_eq!(f.row_owner(SplitRow::Hunk(0, 0)), RowOwner::Part(0));
        assert_eq!(f.row_owner(SplitRow::Hunk(1, 0)), RowOwner::Part(1));
        assert_eq!(f.validation(), Ok(()));
    }

    #[test]
    fn line_mode_toggles_back_to_the_hunk_and_ignores_files() {
        let mut f = form();
        at(&mut f, SplitRow::File(0));
        f.toggle_line_mode();
        assert!(!f.line_mode(), "a file row has no lines to list");
        at(&mut f, SplitRow::File(2));
        f.toggle_line_mode();
        assert!(!f.line_mode(), "a whole-only file has no lines");
        at(&mut f, SplitRow::Hunk(1, 0));
        f.toggle_line_mode();
        assert!(f.line_mode());
        f.toggle_line_mode();
        assert!(!f.line_mode());
        assert_eq!(f.cursor_row(), Some(SplitRow::Hunk(1, 0)));
        assert!(f.rows().iter().all(|r| !matches!(r, SplitRow::Line(..))));
    }

    #[test]
    fn a_new_part_takes_the_selection_and_unassign_gives_it_back() {
        let mut f = form();
        at(&mut f, SplitRow::Hunk(1, 0));
        f.new_part_from_selection();
        assert_eq!(f.part_count(), 3);
        assert_eq!(f.row_owner(SplitRow::Hunk(1, 0)), RowOwner::Part(2));
        assert_eq!(f.selected_part(), 2);
        at(&mut f, SplitRow::Hunk(1, 0));
        f.assign_selection(None);
        assert_eq!(f.row_owner(SplitRow::Hunk(1, 0)), RowOwner::Unassigned);
        assert_eq!(f.unassigned_count(), 1);
    }

    #[test]
    fn removing_a_part_unassigns_its_changes_and_renumbers_the_rest() {
        let mut f = form();
        f.add_part(); // three parts
        at(&mut f, SplitRow::Hunk(1, 0));
        f.assign_selection(Some(2));
        at(&mut f, SplitRow::File(2));
        f.assign_selection(Some(1));
        f.try_remove_part(1).unwrap();
        assert_eq!(f.part_count(), 2);
        // The logo was part 2's: unassigned now. The b.rs hunk was part 3's:
        // part 2 now.
        assert_eq!(f.row_owner(SplitRow::File(2)), RowOwner::Unassigned);
        assert_eq!(f.row_owner(SplitRow::Hunk(1, 0)), RowOwner::Part(1));
        assert_eq!(f.unassigned_count(), 1);
        assert_eq!(f.validation(), Err(SplitRefusal::EmptyMessage));
    }

    #[test]
    fn reordering_parts_carries_their_changes() {
        let mut f = form();
        name_second_part(&mut f);
        at(&mut f, SplitRow::File(2));
        f.assign_selection(Some(1));
        f.move_part(1, -1);
        assert_eq!(f.part_message(0), "feat: second");
        assert_eq!(f.row_owner(SplitRow::File(2)), RowOwner::Part(0));
        assert_eq!(f.row_owner(SplitRow::Hunk(0, 0)), RowOwner::Part(1));
        assert_eq!(f.selected_part(), 0);
        // Off the ends: nothing.
        f.move_part(0, -1);
        assert_eq!(f.part_message(0), "feat: second");
    }

    #[test]
    fn reset_restores_the_opening_plan() {
        let mut f = form();
        name_second_part(&mut f);
        f.add_part();
        at(&mut f, SplitRow::File(2));
        f.assign_selection(Some(2));
        f.reset();
        assert_eq!(f.part_count(), 2);
        assert_eq!(f.part_message(1), "");
        assert_eq!(f.row_owner(SplitRow::File(2)), RowOwner::Part(0));
    }
}
