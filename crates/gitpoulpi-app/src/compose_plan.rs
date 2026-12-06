//! "Compose commits with AI": the plan under review, shared by the terminal UI's review
//! (`compose_ui`) and the desktop's centre view.
//!
//! The model proposes `[{message, files}]` (validated against the real change set before it gets here);
//! the review reorders the commits, edits a message, moves a file to another commit or into a commit of
//! its own, and drops a commit (its files then stay uncommitted). This is the pure part: the proposals,
//! the selected row, the rows in display order, every move and the checks before applying. Drawing,
//! the message editor, the drag and the "Move file to commit..." dropdown are each frontend's.

use crate::reword::split_message;
use gitpoulpi_i18n::msg::compose_ui as msg;

/// One commit of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeCommit {
    pub message: String,
    pub files: Vec<String>,
    /// Left out: its files stay uncommitted.
    pub dropped: bool,
    /// Its files are listed under it.
    pub expanded: bool,
}

/// A selectable row: a commit, or one of its files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeRow {
    Commit(usize),
    File(usize, usize),
}

impl ComposeRow {
    /// The proposal the row belongs to.
    pub fn commit(self) -> usize {
        match self {
            ComposeRow::Commit(i) | ComposeRow::File(i, _) => i,
        }
    }
}

/// Where "Move file to commit..." can send a file: another proposal, or a new commit of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveTarget {
    Commit(usize),
    New,
}

impl MoveTarget {
    /// The value a dropdown option carries (`"new"` or the proposal's index).
    pub fn value(self) -> String {
        match self {
            MoveTarget::Commit(k) => k.to_string(),
            MoveTarget::New => "new".to_string(),
        }
    }

    /// Reads [`Self::value`] back.
    pub fn parse(value: &str) -> Option<Self> {
        if value == "new" {
            return Some(MoveTarget::New);
        }
        value.parse().ok().map(MoveTarget::Commit)
    }
}

/// The plan under review, its selection and the last refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposePlan {
    pub commits: Vec<ComposeCommit>,
    /// What the model proposed: Reset goes back to it.
    pub initial: Vec<ComposeCommit>,
    pub selected: ComposeRow,
    /// Proposals open expanded (`ui.composer_files`), also the new ones.
    pub default_expanded: bool,
    /// Why the last move or apply was refused, shown in the footer until the next key.
    pub error: Option<String>,
}

impl ComposePlan {
    pub fn with_expanded(plan: Vec<(String, Vec<String>)>, expanded: bool) -> Self {
        let commits: Vec<ComposeCommit> = plan
            .into_iter()
            .map(|(message, files)| ComposeCommit {
                message,
                files,
                dropped: false,
                expanded,
            })
            .collect();
        Self {
            initial: commits.clone(),
            commits,
            selected: ComposeRow::Commit(0),
            default_expanded: expanded,
            error: None,
        }
    }

    /// The selected row is a file (what the palette's Move needs).
    pub fn file_selected(&self) -> bool {
        matches!(self.selected, ComposeRow::File(..))
    }

    /// The selected proposal (the commit itself, or the one owning the selected file) and its index:
    /// what the right pane lists.
    pub fn selected_commit(&self) -> Option<(usize, &ComposeCommit)> {
        let i = self.selected.commit();
        self.commits.get(i).map(|c| (i, c))
    }

    /// Every row in display order: a commit, then its files when it is expanded.
    pub fn rows(&self) -> Vec<ComposeRow> {
        let mut rows = Vec::new();
        for (i, commit) in self.commits.iter().enumerate() {
            rows.push(ComposeRow::Commit(i));
            if commit.expanded {
                for j in 0..commit.files.len() {
                    rows.push(ComposeRow::File(i, j));
                }
            }
        }
        rows
    }

    /// Up/Down: the previous or next row.
    pub fn move_selection(&mut self, delta: isize) {
        let rows = self.rows();
        if rows.is_empty() {
            return;
        }
        let at = rows.iter().position(|r| *r == self.selected).unwrap_or(0) as isize;
        let next = (at + delta).clamp(0, (rows.len() as isize - 1).max(0)) as usize;
        self.selected = rows[next];
    }

    /// Expands or collapses commit `i` (`None` flips it); collapsing a commit whose file is selected
    /// selects the commit.
    pub fn toggle_expanded(&mut self, i: usize, on: Option<bool>) {
        let Some(c) = self.commits.get_mut(i) else {
            return;
        };
        c.expanded = on.unwrap_or(!c.expanded);
        if !c.expanded {
            if let ComposeRow::File(k, _) = self.selected {
                if k == i {
                    self.selected = ComposeRow::Commit(i);
                }
            }
        }
    }

    /// `*`: expands every proposal, or collapses them all when all are expanded.
    pub fn toggle_all(&mut self) {
        let on = !self.commits.iter().all(|c| c.expanded);
        for i in 0..self.commits.len() {
            self.toggle_expanded(i, Some(on));
        }
    }

    /// Moves commit `i` up (`-1`) or down (`+1`) the plan.
    pub fn move_commit(&mut self, i: usize, delta: isize) {
        let j = i as isize + delta;
        if j < 0 || j as usize >= self.commits.len() {
            return;
        }
        self.commits.swap(i, j as usize);
        self.selected = ComposeRow::Commit(j as usize);
    }

    /// Moves file `j` of commit `i` to the previous (`-1`) or next (`+1`) commit. An emptied commit is
    /// removed.
    pub fn move_file(&mut self, i: usize, j: usize, delta: isize) {
        let target = i as isize + delta;
        if target < 0
            || target as usize >= self.commits.len()
            || self.commits.get(i).is_none_or(|c| j >= c.files.len())
        {
            return;
        }
        self.move_file_to(i, j, target as usize);
    }

    /// Moves file `j` of commit `i` to the end of commit `target` (which opens). The file leaves `i`, so
    /// it stays in exactly one commit; an emptied commit is removed.
    pub fn move_file_to(&mut self, i: usize, j: usize, target: usize) {
        if target >= self.commits.len() || i >= self.commits.len() || i == target {
            return;
        }
        if j >= self.commits[i].files.len() {
            return;
        }
        let file = self.commits[i].files.remove(j);
        self.commits[target].files.push(file);
        self.commits[target].expanded = true;
        let at = self.commits[target].files.len() - 1;
        self.selected = ComposeRow::File(target, at);
        self.prune_empty();
    }

    /// Moves file `j` of commit `i` into a new commit right after `i`; a commit's only file says it is
    /// already its own commit.
    pub fn file_to_new_commit(&mut self, i: usize, j: usize) {
        if self
            .commits
            .get(i)
            .is_none_or(|c| j >= c.files.len() || c.files.len() == 1)
        {
            self.error = Some(msg::ONLY_FILE.get().into());
            return;
        }
        let file = self.commits[i].files.remove(j);
        self.commits.insert(
            i + 1,
            ComposeCommit {
                message: msg::NEW_COMMIT_MESSAGE.get().into(),
                files: vec![file],
                dropped: false,
                expanded: self.default_expanded,
            },
        );
        self.selected = ComposeRow::Commit(i + 1);
    }

    pub fn toggle_drop(&mut self, i: usize) {
        if let Some(c) = self.commits.get_mut(i) {
            c.dropped = !c.dropped;
        }
    }

    /// Alt+Up/Down and `K`/`J`: a commit moves up/down the plan, a file moves to the previous/next commit.
    pub fn shift(&mut self, delta: isize) {
        match self.selected {
            ComposeRow::Commit(i) => self.move_commit(i, delta),
            ComposeRow::File(i, j) => self.move_file(i, j, delta),
        }
    }

    fn prune_empty(&mut self) {
        // Removing a commit may shift the selected index.
        let selected_commit = self.selected.commit();
        let mut shift = 0;
        let mut keep = Vec::new();
        for (i, c) in std::mem::take(&mut self.commits).into_iter().enumerate() {
            if c.files.is_empty() {
                if i < selected_commit {
                    shift += 1;
                }
            } else {
                keep.push(c);
            }
        }
        self.commits = keep;
        self.selected = match self.selected {
            ComposeRow::Commit(i) => ComposeRow::Commit(i.saturating_sub(shift)),
            ComposeRow::File(i, j) => ComposeRow::File(i.saturating_sub(shift), j),
        };
    }

    /// Back to what the model proposed.
    pub fn reset(&mut self) {
        self.commits = self.initial.clone();
        self.selected = ComposeRow::Commit(0);
        self.error = None;
    }

    /// The commits that will be made, in order: not dropped, not empty.
    pub fn plan(&self) -> Vec<(String, Vec<String>)> {
        self.commits
            .iter()
            .filter(|c| !c.dropped && !c.files.is_empty())
            .map(|c| (c.message.clone(), c.files.clone()))
            .collect()
    }

    /// The plan to apply, or why not (also kept in [`Self::error`]).
    pub fn ready(&mut self) -> Option<Vec<(String, Vec<String>)>> {
        let plan = self.plan();
        if plan.is_empty() {
            self.error = Some(msg::NOTHING_TO_COMMIT.get().into());
            return None;
        }
        if let Some((message, _)) = plan.iter().find(|(m, _)| m.trim().is_empty()) {
            self.error = Some(msg::empty_message(format!("{message:?}")));
            return None;
        }
        Some(plan)
    }

    /// The file "Move file to commit..." acts on: the selected file, or the selected proposal's first
    /// file when a commit row is selected.
    pub fn move_source(&self) -> Option<(usize, usize)> {
        match self.selected {
            ComposeRow::File(i, j) => Some((i, j)),
            ComposeRow::Commit(i) => {
                if self.commits.get(i).is_none_or(|c| c.files.is_empty()) {
                    None
                } else {
                    Some((i, 0))
                }
            }
        }
    }

    /// The dropdown's options for moving file `from`: every other proposal (`"N. summary"`), then a new
    /// commit when the file has company. `None` (and [`Self::error`] set) when there is nowhere to go.
    pub fn move_options(&mut self, from: (usize, usize)) -> Option<Vec<(String, MoveTarget)>> {
        let mut options: Vec<(String, MoveTarget)> = self
            .commits
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != from.0)
            .map(|(k, c)| {
                let (summary, _) = split_message(&c.message);
                (format!("{}. {summary}", k + 1), MoveTarget::Commit(k))
            })
            .collect();
        if self.commits.get(from.0).is_some_and(|c| c.files.len() > 1) {
            options.push((msg::NEW_COMMIT_OPTION.get().to_string(), MoveTarget::New));
        }
        if options.is_empty() {
            self.error = Some(msg::NO_OTHER_COMMIT.get().into());
            return None;
        }
        Some(options)
    }

    /// The pick of the dropdown: file `from` goes to `target`.
    pub fn finish_move(&mut self, from: (usize, usize), target: MoveTarget) {
        match target {
            MoveTarget::New => self.file_to_new_commit(from.0, from.1),
            MoveTarget::Commit(k) => self.move_file_to(from.0, from.1, k),
        }
    }

    /// How many files the plan holds in all.
    pub fn file_count(&self) -> usize {
        self.commits.iter().map(|c| c.files.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> ComposePlan {
        ComposePlan::with_expanded(
            vec![
                ("feat: a".into(), vec!["a.rs".into(), "b.rs".into()]),
                ("fix: c".into(), vec!["c.rs".into()]),
                ("docs: d".into(), vec!["d.md".into()]),
            ],
            true,
        )
    }

    #[test]
    fn rows_list_the_files_of_expanded_commits_only() {
        let mut p = plan();
        assert_eq!(p.rows().len(), 7);
        p.toggle_expanded(0, Some(false));
        assert_eq!(p.rows()[1], ComposeRow::Commit(1));
        p.selected = ComposeRow::File(1, 0);
        p.toggle_expanded(1, Some(false));
        assert_eq!(
            p.selected,
            ComposeRow::Commit(1),
            "folding selects the commit"
        );
    }

    #[test]
    fn a_file_moves_and_an_emptied_commit_goes() {
        let mut p = plan();
        p.move_file(1, 0, -1);
        assert_eq!(p.commits.len(), 2);
        assert_eq!(p.commits[0].files, ["a.rs", "b.rs", "c.rs"]);
        assert_eq!(p.selected, ComposeRow::File(0, 2));
    }

    #[test]
    fn move_options_name_the_other_commits_and_a_new_one() {
        let mut p = plan();
        let options = p.move_options((0, 0)).unwrap();
        let labels: Vec<_> = options.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            ["2. fix: c", "3. docs: d", msg::NEW_COMMIT_OPTION.get()]
        );
        let options = p.move_options((1, 0)).unwrap();
        assert!(!options.iter().any(|(_, t)| *t == MoveTarget::New));
        assert_eq!(
            MoveTarget::parse(&MoveTarget::New.value()),
            Some(MoveTarget::New)
        );
        assert_eq!(MoveTarget::parse("2"), Some(MoveTarget::Commit(2)));
    }

    #[test]
    fn ready_refuses_an_empty_plan_and_an_empty_message() {
        let mut p = plan();
        for i in 0..3 {
            p.toggle_drop(i);
        }
        assert!(p.ready().is_none());
        p.reset();
        p.commits[1].message = " ".into();
        assert!(p.ready().is_none());
        assert!(p.error.is_some());
    }
}
