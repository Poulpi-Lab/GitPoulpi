//! A blame result as the view needs it: the runs of `gitpoulpi_link::blame_runs` (consecutive lines one
//! revision last touched, with their age heat) plus an author colour per run, and the moves between
//! hunks. No painting here.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_app::palette::vocab::blame::BlameOp;
use gitpoulpi_core::domain::{BlameLine, Oid};
use gitpoulpi_i18n::msg::blame_view as msg;
use gitpoulpi_i18n::M;
use gpui_kit::Hsla;

use super::look::author_color;

/// A run of lines one commit last touched, with its look.
#[derive(Debug, Clone)]
pub struct Hunk {
    pub start: usize,
    pub end: usize,
    pub commit: Oid,
    /// The lines are the working tree's own edits.
    pub uncommitted: bool,
    /// The author's colour (the bar under the annotation of a long hunk).
    pub color: Hsla,
    /// 0.0 for the file's oldest line, 1.0 for its newest.
    pub heat: f32,
}

#[derive(Clone)]
pub struct BlameState {
    pub lines: Arc<Vec<BlameLine>>,
    pub hunks: Arc<Vec<Hunk>>,
    hunk_of: Arc<Vec<u32>>,
}

impl BlameState {
    pub fn new(lines: Vec<BlameLine>) -> Self {
        let (runs, hunk_of) = gitpoulpi_link::blame_runs::build(&lines);
        let mut colors: HashMap<String, Hsla> = HashMap::new();
        let hunks: Vec<Hunk> = runs
            .into_iter()
            .map(|r| {
                let line = &lines[r.start];
                let color = *colors
                    .entry(line.author_email.clone())
                    .or_insert_with(|| author_color(&line.author_email, &line.author_name));
                Hunk {
                    start: r.start,
                    end: r.end,
                    commit: r.commit,
                    uncommitted: r.uncommitted,
                    color,
                    heat: r.heat,
                }
            })
            .collect();
        Self {
            lines: Arc::new(lines),
            hunks: Arc::new(hunks),
            hunk_of: Arc::new(hunk_of),
        }
    }

    pub fn hunk_index(&self, line: usize) -> Option<usize> {
        self.hunk_of.get(line).map(|h| *h as usize)
    }

    pub fn hunk_at(&self, line: usize) -> Option<&Hunk> {
        self.hunks.get(self.hunk_index(line)?)
    }

    /// The commit of the hunk under `line`; `None` when the lines are not committed.
    pub fn commit_at(&self, line: usize) -> Option<Oid> {
        self.hunk_at(line)
            .filter(|h| !h.uncommitted)
            .map(|h| h.commit)
    }

    /// The line a hunk move from `line` lands on. `Err` is the status-line reason.
    pub fn step(&self, op: BlameOp, line: usize) -> Result<usize, M> {
        let Some(cur) = self.hunk_index(line) else {
            return Ok(line);
        };
        let same = |h: &&Hunk| h.commit == self.hunks[cur].commit;
        let target = match op {
            BlameOp::NextHunk => self.hunks.get(cur + 1).map(|h| h.start),
            BlameOp::PrevHunk => {
                if line > self.hunks[cur].start {
                    Some(self.hunks[cur].start)
                } else {
                    cur.checked_sub(1).map(|p| self.hunks[p].start)
                }
            }
            BlameOp::NextSame => self.hunks[cur + 1..].iter().find(same).map(|h| h.start),
            BlameOp::PrevSame => self.hunks[..cur].iter().rev().find(same).map(|h| h.start),
            _ => return Ok(line),
        };
        target.ok_or(match op {
            BlameOp::NextSame | BlameOp::PrevSame => msg::NO_SAME,
            _ => msg::NO_MORE_HUNKS,
        })
    }

    /// What blames the file as of the parent of the hunk's commit: the revision and path the line had
    /// before the commit (it follows renames). `Err` when the commit added the file or the lines are not
    /// committed.
    pub fn parent_target(&self, line: usize) -> Result<(Oid, PathBuf), M> {
        let hunk = self.hunk_at(line).ok_or(msg::NOT_COMMITTED_YET)?;
        if hunk.uncommitted {
            return Err(msg::NOT_COMMITTED_YET);
        }
        let first = self.lines.get(hunk.start).ok_or(msg::NOT_COMMITTED_YET)?;
        first.previous.clone().ok_or(msg::NO_PREVIOUS)
    }
}

/// The annotation column is never narrower than this when it is shown; below it only the heat and author
/// strips remain (the terminal UI's `blame_view::layout::MIN_ANN`).
const MIN_ANN: u16 = 12;
/// The code keeps at least this many columns when the annotation is shown (`MIN_TEXT`).
const MIN_TEXT: u16 = 40;
/// The share of the pane, in percent, the annotation may take (`MAX_SHARE`); the saved width is never
/// rewritten.
const MAX_SHARE: u16 = 40;
/// The columns between the code and the annotation: the border, the heat strip and the author bar.
const STRIP: u16 = 3;

/// The annotation's width in a pane `width` columns wide with `lines` lines, `want` being the saved width:
/// capped to a share of the pane and so that the code keeps [`MIN_TEXT`] columns; 0 (no annotation, only
/// the strips) when less than [`MIN_ANN`] is left. The terminal UI's `blame_view::layout::effective_ann`.
pub fn effective_ann(width: u16, lines: usize, want: u16) -> u16 {
    let digits = lines.max(1).to_string().len() as u16;
    let room = width.saturating_sub(digits + 1 + STRIP);
    let share = room * MAX_SHARE / 100;
    let eff = want.min(share).min(room.saturating_sub(MIN_TEXT));
    if eff >= MIN_ANN {
        eff
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(rev: u8, ts: i64) -> BlameLine {
        BlameLine {
            commit: Oid([rev; 20]),
            author_name: "Ada".into(),
            author_email: "ada@example.com".into(),
            timestamp: ts,
            committer_time: ts,
            summary: String::new(),
            final_line: 0,
            orig_line: 0,
            orig_path: Default::default(),
            previous: None,
            content: String::new(),
        }
    }

    #[test]
    fn hunks_move_forward_back_and_to_the_same_commit() {
        let s = BlameState::new(vec![line(1, 1), line(1, 1), line(2, 2), line(1, 1)]);
        assert_eq!(s.hunks.len(), 3);
        assert_eq!(s.step(BlameOp::NextHunk, 0), Ok(2));
        assert_eq!(s.step(BlameOp::NextSame, 0), Ok(3));
        assert_eq!(s.step(BlameOp::PrevSame, 3), Ok(0));
        // Inside a hunk the previous one goes to its start first.
        assert_eq!(s.step(BlameOp::PrevHunk, 1), Ok(0));
        assert!(s.step(BlameOp::PrevHunk, 0).is_err());
        assert!(s.step(BlameOp::NextHunk, 3).is_err());
        assert!(s.step(BlameOp::NextSame, 2).is_err());
    }

    #[test]
    fn the_annotation_shrinks_to_its_share_then_goes_in_a_narrow_pane() {
        // Wide: the saved width.
        assert_eq!(effective_ann(200, 19, 40), 40);
        // A share of the pane: 40 % of what is left after the gutter and the strips.
        assert_eq!(effective_ann(100, 19, 40), 37);
        // The code keeps 40 columns: 70 - 6 = 64 left, 24 for the annotation.
        assert_eq!(effective_ann(70, 19, 40), 24);
        // Too narrow for 12 columns: no annotation.
        assert_eq!(effective_ann(50, 19, 40), 0);
    }

    #[test]
    fn the_parent_target_follows_the_line_before_the_commit() {
        let mut l = line(1, 1);
        l.previous = Some((Oid([9; 20]), PathBuf::from("old.rs")));
        let s = BlameState::new(vec![l, line(2, 2)]);
        assert_eq!(
            s.parent_target(0),
            Ok((Oid([9; 20]), PathBuf::from("old.rs")))
        );
        assert!(s.parent_target(1).is_err());
    }
}
