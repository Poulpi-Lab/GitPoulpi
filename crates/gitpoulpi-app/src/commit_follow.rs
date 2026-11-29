//! Which commit the open view is of, and what it becomes when the commit
//! column picks another one. Pure: a frontend describes its open view with
//! the plain facts below and applies the answer itself.

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::{FileDiff, Oid};

/// What the central area shows, as far as the rule cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Central {
    Log,
    Diff,
    File,
    Editor,
    Merge,
}

/// What the open view shows of the file, for the retargeting rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    /// The commit's diff of the file.
    Diff,
    /// The file as it was at the commit (View all files, or the File View
    /// button).
    Content,
    /// The file blamed as of the commit.
    Blame,
    /// The file as it was at the commit, even when the commit changed it
    /// (the column's menu asks for it: the diff is the other row).
    FileAsIs,
}

/// The open diff view, reduced to what the rule reads.
#[derive(Debug, Clone, Copy)]
pub struct DiffFacts<'a> {
    /// The diff is one commit's (not the working tree's, a comparison, or
    /// the file History, which the column does not serve).
    pub of_commit: bool,
    pub commit: Oid,
    pub path: &'a Path,
}

/// The open file view (content or blame), reduced to what the rule reads.
#[derive(Debug, Clone, Copy)]
pub struct InsightFacts<'a> {
    /// The file on disk, not at a revision.
    pub worktree: bool,
    pub is_blame: bool,
    /// Content or blame (and not the History or another page).
    pub is_content_or_blame: bool,
    pub at: Oid,
    pub path: &'a Path,
}

/// The commit the open central view is of, when it is a view of one commit's
/// file: a Diff of a commit, a File View or Blame at a commit, or nothing
/// else. `None` for the Editor (the working copy), the working tree's views,
/// a comparison and the File History.
pub fn viewed_commit(
    central: Central,
    diff: Option<DiffFacts<'_>>,
    insight: Option<InsightFacts<'_>>,
) -> Option<Oid> {
    let of_insight = || {
        insight
            .filter(|f| !f.worktree && f.is_content_or_blame)
            .map(|f| f.at)
    };
    let of_diff = || diff.filter(|d| d.of_commit).map(|d| d.commit);
    match central {
        Central::Diff => of_diff(),
        Central::File => of_insight(),
        // The editor edits the working copy, not a commit's file.
        Central::Editor | Central::Log | Central::Merge => None,
    }
}

/// What the open view's file is called, and which kind of view it is.
pub fn open_file<'a>(
    central: Central,
    diff: Option<DiffFacts<'a>>,
    insight: Option<InsightFacts<'a>>,
) -> Option<(ViewKind, &'a Path)> {
    let from_insight = || {
        insight.map(|f| {
            let kind = if f.is_blame {
                ViewKind::Blame
            } else {
                ViewKind::Content
            };
            (kind, f.path)
        })
    };
    let from_diff = || diff.map(|d| (ViewKind::Diff, d.path));
    match central {
        Central::Diff => from_diff(),
        Central::File => from_insight(),
        Central::Editor => from_insight().or_else(from_diff),
        Central::Log | Central::Merge => None,
    }
}

/// What the view becomes at the commit that was picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Retarget {
    /// The commit changed the file: its diff there (`file_index` into the
    /// commit's changed files).
    Diff { file_index: usize, path: PathBuf },
    /// The commit did not touch the file: the file as it was there, with the
    /// "unchanged" notice. A file that does not exist there fails to read
    /// and says so.
    Content { path: PathBuf },
    /// Blame as of the commit; `changed` is the file's index when the commit
    /// changed it (so the bar's Diff View has something to show).
    Blame {
        path: PathBuf,
        changed: Option<usize>,
    },
}

/// The rule: a Diff or File View shows the file's diff when the commit
/// changed it and the file as it was otherwise; a Blame stays a Blame.
pub fn plan(kind: ViewKind, path: &Path, changed_files: Option<&[FileDiff]>) -> Retarget {
    let index = changed_files.and_then(|files| files.iter().position(|f| f.path == path));
    match (kind, index) {
        (ViewKind::Blame, changed) => Retarget::Blame {
            path: path.to_path_buf(),
            changed,
        },
        (ViewKind::FileAsIs, _) => Retarget::Content {
            path: path.to_path_buf(),
        },
        (_, Some(file_index)) => Retarget::Diff {
            file_index,
            path: path.to_path_buf(),
        },
        (_, None) => Retarget::Content {
            path: path.to_path_buf(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(n: u8) -> Oid {
        Oid([n; 20])
    }

    fn insight(p: &Path) -> InsightFacts<'_> {
        InsightFacts {
            worktree: false,
            is_blame: true,
            is_content_or_blame: true,
            at: oid(2),
            path: p,
        }
    }

    #[test]
    fn viewed_commit_follows_commit_views_only() {
        let p = Path::new("a.rs");
        let d = DiffFacts {
            of_commit: true,
            commit: oid(1),
            path: p,
        };
        let wip = DiffFacts {
            of_commit: false,
            ..d
        };
        let i = insight(p);
        assert_eq!(viewed_commit(Central::Diff, Some(d), None), Some(oid(1)));
        assert_eq!(viewed_commit(Central::Diff, Some(wip), None), None);
        assert_eq!(viewed_commit(Central::File, None, Some(i)), Some(oid(2)));
        let disk = InsightFacts {
            worktree: true,
            ..i
        };
        assert_eq!(viewed_commit(Central::File, None, Some(disk)), None);
        assert_eq!(viewed_commit(Central::Editor, Some(d), Some(i)), None);
        assert_eq!(viewed_commit(Central::Log, Some(d), None), None);
    }

    #[test]
    fn open_file_names_the_kind() {
        let p = Path::new("a.rs");
        let i = insight(p);
        assert_eq!(
            open_file(Central::File, None, Some(i)),
            Some((ViewKind::Blame, p))
        );
        assert_eq!(open_file(Central::Log, None, Some(i)), None);
    }

    #[test]
    fn plan_without_changes_is_content_and_blame_stays_blame() {
        let r = plan(ViewKind::Blame, Path::new("x"), None);
        assert_eq!(
            r,
            Retarget::Blame {
                path: "x".into(),
                changed: None
            }
        );
        let r = plan(ViewKind::Diff, Path::new("x"), None);
        assert_eq!(r, Retarget::Content { path: "x".into() });
    }
}
