//! The board without a window: which cards are in which column, the selection, the filters and the moves
//! in flight. Restated from the terminal UI's `board_view` (its model half); the column and move rules are
//! the shared `gitpoulpi_hosting::board`.
//!
//! A move shows on the board at once (optimistic): the card sits in the column it was sent to until the
//! provider answers, and snaps back with the error when it refuses.

use gitpoulpi_app::palette::vocab::board::BoardAvail;
use gitpoulpi_hosting::board::{
    self, BoardColumn, BoardFilter, BoardSource, BoardSpec, ColumnRole, FilterChoices, MovePlan,
};
use gitpoulpi_hosting::IssueSummary;
use gitpoulpi_i18n::msg::board as msg;

/// A move waiting for the provider.
#[derive(Debug, Clone)]
pub struct PendingMove {
    pub number: u64,
    /// The column the card shows in meanwhile.
    pub to: usize,
    pub caption: String,
    pub column_title: String,
    pub plan: MovePlan,
    /// A further column asked for while this move was in flight (key repeat): sent once this one landed.
    pub queued: Option<usize>,
}

/// Which filter dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    Assignee,
    Label,
    Milestone,
}

impl FilterKind {
    pub const ALL: [FilterKind; 3] = [
        FilterKind::Assignee,
        FilterKind::Label,
        FilterKind::Milestone,
    ];

    pub fn placeholder(self) -> &'static str {
        match self {
            FilterKind::Assignee => msg::ALL_ASSIGNEES.get(),
            FilterKind::Label => msg::ALL_LABELS.get(),
            FilterKind::Milestone => msg::ALL_MILESTONES.get(),
        }
    }
}

#[derive(Default)]
pub struct BoardModel {
    pub issues: Vec<IssueSummary>,
    pub spec: BoardSpec,
    pub columns: Vec<BoardColumn>,
    pub loaded: bool,
    /// Issue indexes per column, after the filters.
    pub cards: Vec<Vec<usize>>,
    pub filter: BoardFilter,
    pub choices: FilterChoices,
    pub sel_col: usize,
    pub sel_number: Option<u64>,
    pub moves: Vec<PendingMove>,
}

impl BoardModel {
    pub fn new(labels: Vec<String>, local: bool) -> Self {
        let mut model = Self {
            spec: BoardSpec {
                source: if local {
                    BoardSource::LocalStatus
                } else {
                    BoardSource::OpenClosed
                },
                declared: Vec::new(),
                labels,
            },
            ..Self::default()
        };
        model.rebuild();
        model
    }

    /// The title a column is shown with (the two fixed ones are translated).
    pub fn column_title(&self, col: usize) -> String {
        match self.columns.get(col) {
            Some(c) if c.role == ColumnRole::Open => msg::COLUMN_OPEN.get().to_string(),
            Some(c) if c.role == ColumnRole::Closed => msg::COLUMN_CLOSED.get().to_string(),
            Some(c) => c.name.clone(),
            None => String::new(),
        }
    }

    /// The column `issue` shows in: where a move in flight put it, else its own.
    fn column_of(&self, issue: &IssueSummary) -> usize {
        match self.moves.iter().find(|m| m.number == issue.number) {
            Some(m) => m.to.min(self.columns.len().saturating_sub(1)),
            None => board::column_index(&self.spec, &self.columns, issue),
        }
    }

    /// Lays the cards out in their columns again (after a load, a move, a filter change) and keeps the
    /// selection on its card when it can.
    pub fn rebuild(&mut self) {
        self.columns = board::columns(&self.spec, &self.issues);
        self.choices = board::filter_choices(&self.issues);
        let mut cards: Vec<Vec<usize>> = vec![Vec::new(); self.columns.len()];
        for (i, issue) in self.issues.iter().enumerate() {
            if self.filter.matches(issue) {
                let col = self.column_of(issue);
                if let Some(slot) = cards.get_mut(col) {
                    slot.push(i);
                }
            }
        }
        self.cards = cards;
        self.sel_col = self.sel_col.min(self.columns.len().saturating_sub(1));
        // Follow the selected card to its column; else keep the column.
        if let Some(number) = self.sel_number {
            let found = self
                .cards
                .iter()
                .position(|col| col.iter().any(|&i| self.issues[i].number == number));
            match found {
                Some(col) => self.sel_col = col,
                None => self.sel_number = None,
            }
        }
        if self.sel_number.is_none() {
            self.sel_number = self
                .cards
                .get(self.sel_col)
                .and_then(|col| col.first().map(|&i| self.issues[i].number));
        }
    }

    pub fn selected_issue(&self) -> Option<&IssueSummary> {
        let number = self.sel_number?;
        self.issues.iter().find(|i| i.number == number)
    }

    /// The row of the selected card in its column.
    pub fn sel_row(&self) -> Option<usize> {
        let number = self.sel_number?;
        self.cards
            .get(self.sel_col)?
            .iter()
            .position(|&i| self.issues[i].number == number)
    }

    pub fn select(&mut self, col: usize, row: Option<usize>) {
        self.sel_col = col.min(self.columns.len().saturating_sub(1));
        self.sel_number = row
            .and_then(|r| self.cards.get(self.sel_col)?.get(r).copied())
            .map(|i| self.issues[i].number);
    }

    /// Up / Down: `delta` cards in the column (clamped).
    pub fn step_card(&mut self, delta: isize) {
        let Some(col) = self.cards.get(self.sel_col) else {
            return;
        };
        if col.is_empty() {
            return;
        }
        let at = self
            .sel_row()
            .map_or(0, |r| r.saturating_add_signed(delta))
            .min(col.len() - 1);
        self.select(self.sel_col, Some(at));
    }

    /// Left / Right: the column `delta` away, with the card at the same row (or the last one there).
    pub fn step_column(&mut self, delta: isize) {
        let n = self.columns.len();
        if n == 0 {
            return;
        }
        let col = self.sel_col.saturating_add_signed(delta).min(n - 1);
        let row = self.sel_row().unwrap_or(0);
        let len = self.cards.get(col).map_or(0, Vec::len);
        self.select(col, (len > 0).then(|| row.min(len - 1)));
        self.sel_col = col;
    }

    pub fn set_filter(&mut self, kind: FilterKind, value: Option<String>) {
        match kind {
            FilterKind::Assignee => self.filter.assignee = value,
            FilterKind::Label => self.filter.label = value,
            FilterKind::Milestone => self.filter.milestone = value,
        }
        self.rebuild();
    }

    pub fn set_text(&mut self, text: &str) {
        self.filter.text = text.to_string();
        self.rebuild();
    }

    pub fn clear_filters(&mut self) {
        self.filter = BoardFilter::default();
        self.rebuild();
    }

    pub fn can_move(&self) -> bool {
        self.spec.source.movable()
    }

    pub fn label_columns(&self) -> bool {
        self.spec.source == BoardSource::Labels
    }

    /// What the New issue form should start in for the selected column.
    pub fn new_in(&self) -> NewIn {
        let column = self.columns.get(self.sel_col);
        match (self.spec.source, column) {
            (BoardSource::LocalStatus | BoardSource::Lists, Some(c)) => NewIn {
                column: Some(c.name.clone()),
                label: None,
            },
            (BoardSource::Labels, Some(c)) if c.role == ColumnRole::Named => NewIn {
                column: None,
                label: Some(c.name.clone()),
            },
            _ => NewIn::default(),
        }
    }

    /// The pending move of card `number`, for its spinner.
    pub fn pending(&self, number: u64) -> Option<&PendingMove> {
        self.moves.iter().find(|m| m.number == number)
    }

    /// Starts moving `number` to column `to`: the board shows it there at once. `Err` is the line to say;
    /// `Ok(None)` means nothing to do or the move was queued behind one in flight; `Ok(Some(..))` is the
    /// move to send to the provider.
    pub fn begin_move(
        &mut self,
        number: u64,
        to: usize,
    ) -> Result<Option<(IssueSummary, BoardColumn)>, String> {
        if !self.can_move() {
            return Err(msg::READ_ONLY.get().to_string());
        }
        let Some(issue) = self.issues.iter().find(|i| i.number == number).cloned() else {
            return Ok(None);
        };
        let Some(column) = self.columns.get(to).cloned() else {
            return Ok(None);
        };
        // Asked again while the provider is still busy with this card (key repeat): the board shows the
        // new column now, the call follows.
        if let Some(m) = self.moves.iter_mut().find(|m| m.number == number) {
            m.queued = Some(to);
            m.to = to;
            self.sel_number = Some(number);
            self.rebuild();
            return Ok(None);
        }
        let plan = board::plan_move(&self.spec, &issue, &column)
            .map_err(|_| msg::READ_ONLY.get().to_string())?;
        if plan.is_empty() {
            return Ok(None);
        }
        self.moves.push(PendingMove {
            number,
            to,
            caption: format!("{} {}", issue.iid_label, issue.title),
            column_title: self.column_title(to),
            plan,
            queued: None,
        });
        self.sel_number = Some(number);
        self.rebuild();
        Ok(Some((issue, column)))
    }

    /// The provider answered for card `number`. Returns the status line and the follow-up move to start.
    pub fn finish_move(
        &mut self,
        number: u64,
        result: Result<(), String>,
    ) -> Option<(String, Option<usize>)> {
        let at = self.moves.iter().position(|m| m.number == number)?;
        let m = self.moves.remove(at);
        let (text, follow) = match result {
            Ok(()) => {
                if let Some(issue) = self.issues.iter_mut().find(|x| x.number == m.number) {
                    board::apply_plan(issue, &m.plan);
                }
                (msg::moved(&m.caption, &m.column_title), m.queued)
            }
            // The card snaps back: its column is its own again.
            Err(why) => (msg::move_failed(&m.caption, &why), None),
        };
        self.rebuild();
        Some((text, follow))
    }

    /// What the palette needs to gray a board command out.
    pub fn avail(&self, can_edit_meta: bool, assignment_blocked: bool) -> BoardAvail {
        let row = self.sel_row();
        BoardAvail {
            loaded: self.loaded,
            has_card: self.selected_issue().is_some(),
            can_move: self.can_move(),
            has_left: row.is_some() && self.sel_col > 0,
            has_right: row.is_some() && self.sel_col + 1 < self.columns.len(),
            can_edit_meta,
            assignment_blocked,
            label_columns: self.label_columns(),
            filtered: !self.filter.is_empty(),
        }
    }
}

/// The column a New issue form should start in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewIn {
    /// The status / list the new issue starts in (local Markdown, Trello).
    pub column: Option<String>,
    /// The label to add (a host board's status label).
    pub label: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_hosting::IssueState;

    fn issue(n: u64, status: &str) -> IssueSummary {
        IssueSummary {
            number: n,
            iid_label: format!("#{n}"),
            title: format!("Issue {n}"),
            state: IssueState::Open,
            status_label: Some(status.to_string()),
            ..IssueSummary::default()
        }
    }

    fn local() -> BoardModel {
        let mut m = BoardModel::new(Vec::new(), true);
        m.issues = vec![issue(1, "todo"), issue(2, "todo"), issue(3, "doing")];
        m.spec.declared = vec!["todo".into(), "doing".into(), "done".into()];
        m.loaded = true;
        m.rebuild();
        m
    }

    #[test]
    fn cards_sit_in_the_column_of_their_status_and_the_first_is_selected() {
        let m = local();
        assert_eq!(m.columns.len(), 3);
        assert_eq!(m.cards[0].len(), 2);
        assert_eq!(m.cards[1].len(), 1);
        assert_eq!(m.sel_number, Some(1));
    }

    #[test]
    fn a_move_shows_at_once_and_a_refusal_puts_the_card_back() {
        let mut m = local();
        let sent = m.begin_move(1, 2).unwrap();
        assert!(sent.is_some());
        assert_eq!(m.sel_col, 2, "the selection follows the card");
        assert_eq!(m.cards[2].len(), 1);
        let (text, _) = m.finish_move(1, Err("no".into())).unwrap();
        assert!(text.contains("no"));
        assert_eq!(m.cards[0].len(), 2, "back in its own column");
    }

    #[test]
    fn a_landed_move_changes_the_card_and_a_second_ask_queues() {
        let mut m = local();
        m.begin_move(1, 1).unwrap();
        assert!(
            m.begin_move(1, 2).unwrap().is_none(),
            "queued behind the first"
        );
        let (_, follow) = m.finish_move(1, Ok(())).unwrap();
        assert_eq!(follow, Some(2));
        assert_eq!(m.issues[0].status_label.as_deref(), Some("doing"));
    }

    #[test]
    fn filters_narrow_the_cards_and_clear_restores_them() {
        let mut m = local();
        m.set_text("issue 3");
        assert_eq!(m.cards.iter().map(Vec::len).sum::<usize>(), 1);
        assert!(m.avail(true, false).filtered);
        m.clear_filters();
        assert_eq!(m.cards.iter().map(Vec::len).sum::<usize>(), 3);
        assert!(!m.avail(true, false).filtered);
    }

    #[test]
    fn arrows_walk_the_cards_and_the_columns() {
        let mut m = local();
        m.step_card(1);
        assert_eq!(m.sel_number, Some(2));
        m.step_card(5);
        assert_eq!(m.sel_number, Some(2), "clamped to the column");
        m.step_column(1);
        assert_eq!(m.sel_number, Some(3));
        m.step_column(-9);
        assert_eq!(m.sel_col, 0);
    }

    #[test]
    fn a_source_that_cannot_move_says_so() {
        let mut m = local();
        m.spec.source = BoardSource::ProviderStatus;
        assert!(m.begin_move(1, 1).is_err());
        assert!(!m.avail(true, false).can_move);
    }
}
