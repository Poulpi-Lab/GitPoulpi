//! A blame result as runs: consecutive lines one revision last touched, with
//! an age heat per run. Computed once per result by a frontend, which adds its
//! own per-author colour (the runs name no colours).

use gitpoulpi_app::palette::vocab::blame::BlameOp;
use gitpoulpi_core::domain::{BlameLine, Oid};
use gitpoulpi_i18n::msg::blame_view as msg;
use gitpoulpi_i18n::M;

use crate::client::FileInsightRequest;

/// A run of consecutive lines attributed to one revision.
#[derive(Debug, Clone, PartialEq)]
pub struct BlameRun {
    /// First line (0-based) and one past the last.
    pub start: usize,
    pub end: usize,
    pub commit: Oid,
    /// The lines are not saved in history yet (the working tree's own edits).
    pub uncommitted: bool,
    /// 0.0 for the file's oldest line, 1.0 for its newest (0.5 when the file
    /// has a single age or the run is uncommitted).
    pub heat: f32,
}

/// The runs of `lines` and, for every line, the index of its run.
pub fn build(lines: &[BlameLine]) -> (Vec<BlameRun>, Vec<u32>) {
    let mut runs: Vec<BlameRun> = Vec::new();
    let mut run_of = Vec::with_capacity(lines.len());
    let (mut oldest, mut newest) = (i64::MAX, i64::MIN);
    for (i, line) in lines.iter().enumerate() {
        let uncommitted = crate::wip_view::is_uncommitted(line.commit);
        if !uncommitted {
            oldest = oldest.min(line.timestamp);
            newest = newest.max(line.timestamp);
        }
        match runs.last_mut() {
            Some(last) if last.commit == line.commit => last.end = i + 1,
            _ => runs.push(BlameRun {
                start: i,
                end: i + 1,
                commit: line.commit,
                uncommitted,
                heat: 0.5,
            }),
        }
        run_of.push((runs.len() - 1) as u32);
    }
    if newest > oldest {
        let span = (newest - oldest) as f32;
        for r in &mut runs {
            if !r.uncommitted {
                r.heat = (lines[r.start].timestamp - oldest) as f32 / span;
            }
        }
    }
    (runs, run_of)
}

/// What the hunk moves need to know about a run (a frontend's hunk adds a
/// colour to a [`BlameRun`], so both implement this).
pub trait RunSpan {
    /// First line (0-based).
    fn first_line(&self) -> usize;
    fn commit(&self) -> Oid;
}

impl RunSpan for BlameRun {
    fn first_line(&self) -> usize {
        self.start
    }
    fn commit(&self) -> Oid {
        self.commit
    }
}

/// The line a hunk move lands on, from the run `cur` under the selected line
/// `selected`. `Ok(None)` when `op` is not a hunk move; `Err` is the
/// status-line reason when there is nowhere to go.
pub fn nav_target<R: RunSpan>(
    runs: &[R],
    cur: usize,
    selected: usize,
    op: BlameOp,
) -> Result<Option<usize>, M> {
    let target = match op {
        BlameOp::NextHunk => runs.get(cur + 1).map(RunSpan::first_line),
        BlameOp::PrevHunk => {
            if selected > runs[cur].first_line() {
                Some(runs[cur].first_line())
            } else {
                cur.checked_sub(1).map(|p| runs[p].first_line())
            }
        }
        BlameOp::NextSame => {
            let commit = runs[cur].commit();
            runs[cur + 1..]
                .iter()
                .find(|h| h.commit() == commit)
                .map(RunSpan::first_line)
        }
        BlameOp::PrevSame => {
            let commit = runs[cur].commit();
            runs[..cur]
                .iter()
                .rev()
                .find(|h| h.commit() == commit)
                .map(RunSpan::first_line)
        }
        _ => return Ok(None),
    };
    match target {
        Some(line) => Ok(Some(line)),
        None if matches!(op, BlameOp::NextSame | BlameOp::PrevSame) => Err(msg::NO_SAME),
        None => Err(msg::NO_MORE_HUNKS),
    }
}

/// The request that blames a hunk's commit's parent: the revision and path
/// the line had before the commit (`BlameLine::previous`, which follows
/// renames), the rest taken from `base`. `uncommitted` is `None` without a
/// selected hunk; `first` is the hunk's first line. `Err` is the status-line
/// reason (not committed, or the commit added the file).
pub fn parent_request(
    base: &FileInsightRequest,
    uncommitted: Option<bool>,
    first: Option<&BlameLine>,
) -> Result<FileInsightRequest, M> {
    if uncommitted != Some(false) {
        return Err(msg::NOT_COMMITTED_YET);
    }
    let line = first.ok_or(msg::NOT_COMMITTED_YET)?;
    let (at, path) = line.previous.clone().ok_or(msg::NO_PREVIOUS)?;
    Ok(FileInsightRequest {
        at,
        path,
        worktree: false,
        staged: false,
        ..base.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(rev: u8, timestamp: i64) -> BlameLine {
        BlameLine {
            commit: Oid([rev; 20]),
            author_name: "a".into(),
            author_email: "a@example.com".into(),
            timestamp,
            committer_time: 0,
            summary: String::new(),
            final_line: 0,
            orig_line: 0,
            orig_path: Default::default(),
            previous: None,
            content: String::new(),
        }
    }

    #[test]
    fn consecutive_lines_of_a_revision_form_a_run_with_heat() {
        let (runs, of) = build(&[line(1, 100), line(1, 100), line(2, 200)]);
        assert_eq!(of, [0, 0, 1]);
        assert_eq!((runs[0].start, runs[0].end), (0, 2));
        assert_eq!(runs[0].heat, 0.0);
        assert_eq!(runs[1].heat, 1.0);
    }

    #[test]
    fn hunk_moves_walk_runs_and_report_dead_ends() {
        let (runs, _) = build(&[line(1, 1), line(2, 2), line(2, 2), line(1, 1)]);
        assert_eq!(nav_target(&runs, 0, 0, BlameOp::NextHunk), Ok(Some(1)));
        assert_eq!(nav_target(&runs, 1, 2, BlameOp::PrevHunk), Ok(Some(1)));
        assert_eq!(nav_target(&runs, 1, 1, BlameOp::PrevHunk), Ok(Some(0)));
        assert_eq!(nav_target(&runs, 0, 0, BlameOp::NextSame), Ok(Some(3)));
        assert_eq!(nav_target(&runs, 2, 3, BlameOp::PrevSame), Ok(Some(0)));
        assert_eq!(
            nav_target(&runs, 0, 0, BlameOp::PrevHunk),
            Err(msg::NO_MORE_HUNKS)
        );
        assert_eq!(
            nav_target(&runs, 1, 1, BlameOp::NextSame),
            Err(msg::NO_SAME)
        );
        assert_eq!(nav_target(&runs, 0, 0, BlameOp::Goto), Ok(None));
    }

    #[test]
    fn the_parent_request_follows_previous_and_refuses_the_rest() {
        let base = FileInsightRequest {
            path: "lib.rs".into(),
            at: Oid([1; 20]),
            kind: crate::client::FileInsightKind::Blame,
            worktree: true,
            staged: true,
        };
        let mut l = line(1, 1);
        assert_eq!(
            parent_request(&base, Some(false), Some(&l)),
            Err(msg::NO_PREVIOUS)
        );
        l.previous = Some((Oid([7; 20]), "old/lib.rs".into()));
        let r = parent_request(&base, Some(false), Some(&l)).unwrap();
        assert_eq!((r.at, r.path.to_str()), (Oid([7; 20]), Some("old/lib.rs")));
        assert!(!r.worktree && !r.staged);
        assert_eq!(
            parent_request(&base, Some(true), Some(&l)),
            Err(msg::NOT_COMMITTED_YET)
        );
        assert_eq!(
            parent_request(&base, None, None),
            Err(msg::NOT_COMMITTED_YET)
        );
    }
}
