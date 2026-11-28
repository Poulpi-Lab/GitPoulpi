//! The split editor's model: the commit's numbered changes (`SplitSource`, read once by the daemon) and the
//! list of parts to create, oldest first. Every assignable unit (a whole-only file, or one changed line of a
//! hunk) belongs to at most one part, so a unit can never be given twice; `build_parts` folds the lines back
//! into the coarsest pieces (a hunk when a part owns all its changed lines, else the lines; a file for
//! whole-only files) and `validation` is the daemon's own check (`validate_split`), so the Split button is
//! enabled exactly when the daemon will accept the plan.
//!
//! The terminal UI keeps this model inside its `split_ui` (an extraction request for `main`).

use std::collections::HashMap;

use gitpoulpi_core::domain::{
    unassigned, validate_split, Hunk, LineOrigin, Oid, SplitCommit, SplitPart, SplitPiece,
    SplitRefusal, SplitSource,
};

/// One assignable unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    /// A whole-only file (binary, mode change, added, deleted, submodule, LFS).
    File(usize),
    /// One changed line: file, hunk (position in the file), line index.
    Line(usize, usize, u32),
}

/// One row of the changes list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row {
    File(usize),
    Hunk(usize, usize),
    /// A changed line of the hunk line mode opened.
    Line(usize, usize, u32),
}

/// Who owns what a row stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Unassigned,
    Part(usize),
    /// A file or hunk whose lines are split over several parts or only partly assigned.
    Mixed,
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

#[derive(Debug, Clone, PartialEq)]
pub struct SplitModel {
    source: SplitSource,
    /// The message of each part, oldest first.
    pub messages: Vec<String>,
    owner: HashMap<Unit, usize>,
    initial: (Vec<String>, HashMap<Unit, usize>),
    /// The hunk whose changed lines are listed (line mode).
    lines_open: Option<(usize, usize)>,
    pub sign: bool,
}

impl SplitModel {
    /// Two parts: the first holds everything with the original message, the second is empty. Moving changes
    /// into the second is the first thing a person does.
    pub fn new(source: SplitSource) -> Self {
        let messages = vec![source.message.clone(), String::new()];
        let mut owner = HashMap::new();
        for unit in Self::all_units(&source) {
            owner.insert(unit, 0);
        }
        let sign = source.sign_default;
        Self {
            initial: (messages.clone(), owner.clone()),
            source,
            messages,
            owner,
            lines_open: None,
            sign,
        }
    }

    pub fn commit(&self) -> Oid {
        self.source.commit
    }

    pub fn source(&self) -> &SplitSource {
        &self.source
    }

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

    fn row_units(&self, row: Row) -> Vec<Unit> {
        let hunk_units = |fi: usize, hi: usize| -> Vec<Unit> {
            self.source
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
        };
        match row {
            Row::File(fi) => match self.source.files.get(fi) {
                Some(f) if f.whole_only.is_some() => vec![Unit::File(fi)],
                Some(f) => (0..f.hunks.len())
                    .flat_map(|hi| hunk_units(fi, hi))
                    .collect(),
                None => Vec::new(),
            },
            Row::Hunk(fi, hi) => hunk_units(fi, hi),
            Row::Line(fi, hi, li) => vec![Unit::Line(fi, hi, li)],
        }
    }

    /// Every row of the changes list, in display order: a file, then its hunks; the hunk opened by line mode
    /// is followed by its changed lines.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for (fi, file) in self.source.files.iter().enumerate() {
            rows.push(Row::File(fi));
            if file.whole_only.is_some() {
                continue;
            }
            for (hi, hunk) in file.hunks.iter().enumerate() {
                rows.push(Row::Hunk(fi, hi));
                if self.lines_open == Some((fi, hi)) {
                    rows.extend(
                        changed_lines(hunk)
                            .into_iter()
                            .map(|li| Row::Line(fi, hi, li)),
                    );
                }
            }
        }
        rows
    }

    pub fn line_mode(&self) -> Option<(usize, usize)> {
        self.lines_open
    }

    /// Line mode: the hunk of `row` lists its changed lines; again, back to hunks.
    pub fn toggle_line_mode(&mut self, row: Row) {
        if self.lines_open.take().is_some() {
            return;
        }
        if let Row::Hunk(fi, hi) | Row::Line(fi, hi, _) = row {
            self.lines_open = Some((fi, hi));
        }
    }

    pub fn owner_of(&self, row: Row) -> Owner {
        let units = self.row_units(row);
        let mut owners = units.iter().map(|u| self.owner.get(u).copied());
        let Some(first) = owners.next() else {
            return Owner::Unassigned;
        };
        if owners.any(|o| o != first) {
            return Owner::Mixed;
        }
        first.map_or(Owner::Unassigned, Owner::Part)
    }

    /// Gives `row` to `part` (`None` takes it back). A part that does not exist changes nothing.
    pub fn assign(&mut self, row: Row, part: Option<usize>) {
        if part.is_some_and(|k| k >= self.messages.len()) {
            return;
        }
        for unit in self.row_units(row) {
            match part {
                Some(k) => {
                    self.owner.insert(unit, k);
                }
                None => {
                    self.owner.remove(&unit);
                }
            }
        }
    }

    /// Appends an empty part and returns its index.
    pub fn add_part(&mut self) -> usize {
        self.messages.push(String::new());
        self.messages.len() - 1
    }

    /// Deletes part `k`: its changes become unassigned. A split needs two parts.
    pub fn remove_part(&mut self, k: usize) -> Result<(), SplitRefusal> {
        if k >= self.messages.len() {
            return Ok(());
        }
        if self.messages.len() <= 2 {
            return Err(SplitRefusal::TooFewParts);
        }
        self.messages.remove(k);
        self.owner.retain(|_, o| *o != k);
        for o in self.owner.values_mut() {
            if *o > k {
                *o -= 1;
            }
        }
        Ok(())
    }

    /// Moves part `k` by `delta` places; its changes go with it. The new index, if it moved.
    pub fn move_part(&mut self, k: usize, delta: isize) -> Option<usize> {
        let j = k as isize + delta;
        if k >= self.messages.len() || j < 0 || j as usize >= self.messages.len() {
            return None;
        }
        let j = j as usize;
        self.messages.swap(k, j);
        for o in self.owner.values_mut() {
            if *o == k {
                *o = j;
            } else if *o == j {
                *o = k;
            }
        }
        Some(j)
    }

    /// Back to what the editor opened with.
    pub fn reset(&mut self) {
        self.messages = self.initial.0.clone();
        self.owner = self.initial.1.clone();
        self.lines_open = None;
        self.sign = self.source.sign_default;
    }

    /// The plan differs from what the editor opened with.
    pub fn is_dirty(&self) -> bool {
        self.messages != self.initial.0 || self.owner != self.initial.1
    }

    /// The plan as the daemon takes it.
    pub fn build_parts(&self) -> Vec<SplitPart> {
        let mut out: Vec<SplitPart> = self
            .messages
            .iter()
            .map(|m| SplitPart {
                message: m.clone(),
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

    /// What `Action::SplitCommit` carries.
    pub fn request(&self) -> SplitCommit {
        SplitCommit {
            commit: self.source.commit,
            parts: self.build_parts(),
            sign: self.sign,
        }
    }

    /// The first thing the daemon's own check would refuse.
    pub fn validation(&self) -> Result<(), SplitRefusal> {
        validate_split(&self.source, &self.build_parts())
    }

    /// How many pieces (whole files, hunks, or runs of lines) no part owns.
    pub fn unassigned_count(&self) -> usize {
        unassigned(&self.source, &self.build_parts()).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{DiffLine, FileStatus, HunkId, SplitFile};
    use std::path::PathBuf;

    fn hunk(id: u32, lines: &[(LineOrigin, &str)]) -> Hunk {
        Hunk {
            id: HunkId(id),
            old_start: 1,
            old_lines: 1,
            new_start: 1,
            new_lines: lines.len() as u32,
            lines: lines
                .iter()
                .map(|(origin, text)| DiffLine {
                    origin: origin.clone(),
                    content: (*text).into(),
                    staged: false,
                })
                .collect(),
        }
    }

    fn source() -> SplitSource {
        SplitSource {
            commit: Oid([7; 20]),
            parent: Some(Oid([6; 20])),
            message: "original".into(),
            files: vec![SplitFile {
                path: PathBuf::from("a.txt"),
                status: FileStatus::Modified,
                whole_only: None,
                hunks: vec![hunk(
                    1,
                    &[
                        (LineOrigin::Context, "keep\n"),
                        (LineOrigin::Add, "one\n"),
                        (LineOrigin::Add, "two\n"),
                    ],
                )],
            }],
            sign_default: false,
        }
    }

    #[test]
    fn everything_starts_in_the_first_part_and_the_second_is_empty() {
        let m = SplitModel::new(source());
        assert_eq!(m.messages.len(), 2);
        assert_eq!(m.owner_of(Row::Hunk(0, 0)), Owner::Part(0));
        assert_eq!(m.validation(), Err(SplitRefusal::EmptyPart));
    }

    #[test]
    fn giving_lines_to_the_second_part_makes_the_plan_valid() {
        let mut m = SplitModel::new(source());
        m.toggle_line_mode(Row::Hunk(0, 0));
        let lines: Vec<Row> = m
            .rows()
            .into_iter()
            .filter(|r| matches!(r, Row::Line(..)))
            .collect();
        assert_eq!(lines.len(), 2);
        m.assign(lines[1], Some(1));
        assert_eq!(m.owner_of(Row::Hunk(0, 0)), Owner::Mixed);
        m.messages[1] = "second".into();
        assert_eq!(m.validation(), Ok(()));
        assert!(m.is_dirty());
        m.assign(lines[1], None);
        assert_eq!(m.unassigned_count(), 1);
        m.reset();
        assert!(!m.is_dirty());
    }

    #[test]
    fn parts_move_with_their_changes_and_two_parts_stay() {
        let mut m = SplitModel::new(source());
        assert_eq!(m.remove_part(1), Err(SplitRefusal::TooFewParts));
        m.add_part();
        m.assign(Row::Hunk(0, 0), Some(1));
        assert_eq!(m.move_part(1, 1), Some(2));
        assert_eq!(m.owner_of(Row::Hunk(0, 0)), Owner::Part(2));
        assert_eq!(m.remove_part(2), Ok(()));
        assert_eq!(m.owner_of(Row::Hunk(0, 0)), Owner::Unassigned);
    }
}
