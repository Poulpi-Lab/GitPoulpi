//! The Kanban board's model: which columns a source has, which card sits in
//! which column after the filters, the selection and the scroll window, the
//! moves in flight, and the workers that read the cards and move one.
//!
//! What a frontend adds is the painting, the pointer and the popups. Which
//! columns a source has and what a move changes is `gitpoulpi_hosting::board`
//! (pure); this is the state around it that every frontend would otherwise
//! restate. Nothing here blocks: a load and a move run on a plain thread
//! over a one-shot channel the frontend drains with `try_recv`.

use std::sync::{mpsc, Arc};
use std::time::Instant;

use gitpoulpi_config::Integration;
use gitpoulpi_hosting::board::{
    self, BoardColumn, BoardFilter, BoardSource, BoardSpec, ColumnRole, FilterChoices, MovePlan,
};
use gitpoulpi_hosting::{HostingClient, IssueFilter, IssueSummary, StateFilter};
use gitpoulpi_i18n::msg::board as msg;

use crate::hosting_task::{error_text, request_task_failed, ClientFactory};
use crate::redraw::NotifySend as _;

/// How many closed issues a host board lists at most: the Closed column is a
/// recent history, not the whole archive.
pub const CLOSED_LIMIT: usize = 60;

/// What a board reads from: the provider profile and the project (an
/// absolute folder for a local source).
#[derive(Debug, Clone)]
pub struct BoardQuery {
    pub integration: Integration,
    /// Every configured profile (the token source reads them all).
    pub all: Vec<Integration>,
    pub project: String,
    /// The ISSUES section's extra query (Jira JQL, Azure WIQL, Trello lists).
    pub query: Option<String>,
}

/// What a load brings back.
pub struct Loaded {
    pub issues: Vec<IssueSummary>,
    /// The provider's declared column names (`issue_statuses`).
    pub statuses: Vec<String>,
    pub source: BoardSource,
}

/// The source a board starts as, before the provider declared its own.
pub fn initial_source(integration: &Integration) -> BoardSource {
    if integration.kind.capabilities().local_folder {
        BoardSource::LocalStatus
    } else {
        BoardSource::OpenClosed
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(request_task_failed)
}

fn client(factory: &dyn ClientFactory, q: &BoardQuery) -> Result<Box<dyn HostingClient>, String> {
    factory
        .client(&q.integration, &q.all)
        .map_err(|e| error_text(&e))
}

/// Starts reading the issues (every state) and the declared columns.
pub fn start_load(
    factory: Arc<dyn ClientFactory>,
    q: &BoardQuery,
) -> mpsc::Receiver<Result<Loaded, String>> {
    let (tx, rx) = mpsc::channel();
    let q = q.clone();
    std::thread::spawn(move || {
        let result = runtime().and_then(|rt| rt.block_on(load(&*factory, &q)));
        let _ = tx.send_notify(result);
    });
    rx
}

async fn load(factory: &dyn ClientFactory, q: &BoardQuery) -> Result<Loaded, String> {
    let client = client(factory, q)?;
    let project = q.project.as_str();
    let source = client.board_source();
    let mut filter = IssueFilter {
        query: q.query.clone(),
        ..IssueFilter::default()
    };
    // A notes folder is cheap to read whole; a host is asked for the open
    // issues and the recently closed ones.
    let local = q.integration.kind.capabilities().local_folder;
    filter.state = if local {
        StateFilter::All
    } else {
        StateFilter::Open
    };
    let mut issues = client
        .list_issues(project, &filter)
        .await
        .map_err(|e| error_text(&e))?;
    if !local {
        filter.state = StateFilter::Closed;
        // Nice to have: a board without its Closed column is still a board.
        if let Ok(mut closed) = client.list_issues(project, &filter).await {
            closed.truncate(CLOSED_LIMIT);
            issues.extend(closed);
        }
    }
    let statuses = client.issue_statuses(project).await.unwrap_or_default();
    Ok(Loaded {
        issues,
        statuses,
        source,
    })
}

/// Starts moving `issue` to `to`; the answer is `Ok(())` once the provider
/// took it (and the daemon was told).
pub fn start_move(
    factory: Arc<dyn ClientFactory>,
    q: &BoardQuery,
    issue: IssueSummary,
    spec: BoardSpec,
    to: BoardColumn,
) -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    let q = q.clone();
    std::thread::spawn(move || {
        let result = runtime().and_then(|rt| {
            rt.block_on(async {
                let client = client(&*factory, &q)?;
                client
                    .move_issue(&q.project, &issue, &spec, &to)
                    .await
                    .map_err(|e| error_text(&e))?;
                crate::hosting_notify::notify(
                    &q.integration.id,
                    &q.project,
                    gitpoulpi_ipc::HostingItemKind::Issue,
                    issue.number,
                    "",
                    gitpoulpi_ipc::HostingChange::StateChanged,
                );
                Ok(())
            })
        });
        let _ = tx.send_notify(result);
    });
    rx
}

/// Which filter combobox.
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

    pub fn index(self) -> usize {
        match self {
            FilterKind::Assignee => 0,
            FilterKind::Label => 1,
            FilterKind::Milestone => 2,
        }
    }

    /// What the dropdown says while nothing is chosen.
    pub fn placeholder(self) -> &'static str {
        match self {
            FilterKind::Assignee => msg::ALL_ASSIGNEES.get(),
            FilterKind::Label => msg::ALL_LABELS.get(),
            FilterKind::Milestone => msg::ALL_MILESTONES.get(),
        }
    }
}

/// The column a New issue form should start in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewIn {
    /// The status / list the new issue starts in (local Markdown, Trello).
    pub column: Option<String>,
    /// The label to add (a host board's status label).
    pub label: Option<String>,
}

/// A move waiting for the provider.
pub struct PendingMove {
    pub number: u64,
    /// The column the card shows in meanwhile.
    pub to: usize,
    pub caption: String,
    pub column_title: String,
    pub plan: MovePlan,
    pub since: Instant,
    pub rx: mpsc::Receiver<Result<(), String>>,
    /// A further column asked for while this move was in flight (key
    /// repeat): sent once this one landed.
    pub queued: Option<usize>,
}

/// What asking for a move came to.
pub enum MoveRequest {
    /// The source cannot move a card.
    ReadOnly,
    /// Nothing to do (no such card or column, or the card is there).
    Nothing,
    /// A move for this card is in flight: the new column follows it, and the
    /// board shows it now.
    Queued,
    /// Send this to the provider, then [`BoardModel::add_move`] it.
    Start(Box<MoveStart>),
}

/// A move ready to be sent.
pub struct MoveStart {
    pub number: u64,
    pub to: usize,
    pub issue: IssueSummary,
    pub column: BoardColumn,
    pub plan: MovePlan,
    pub caption: String,
    pub column_title: String,
}

/// The board's state, without a frontend's popups and painting.
pub struct BoardModel {
    /// What the provider said.
    pub issues: Vec<IssueSummary>,
    pub spec: BoardSpec,
    pub columns: Vec<BoardColumn>,
    pub loaded: bool,
    /// What is shown: issue indexes per column, after the filters.
    pub cards: Vec<Vec<usize>>,
    pub filter: BoardFilter,
    pub choices: FilterChoices,
    pub sel_col: usize,
    pub sel_number: Option<u64>,
    pub first_col: usize,
    /// Columns / cards the last paint fit.
    pub visible_cols: usize,
    pub rows_per_col: usize,
    pub offsets: Vec<usize>,
    pub moves: Vec<PendingMove>,
}

impl BoardModel {
    /// An empty board over `source`, whose label columns are `labels`.
    pub fn new(source: BoardSource, labels: Vec<String>) -> Self {
        let mut model = Self {
            issues: Vec::new(),
            spec: BoardSpec {
                source,
                declared: Vec::new(),
                labels,
            },
            columns: Vec::new(),
            loaded: false,
            cards: Vec::new(),
            filter: BoardFilter::default(),
            choices: FilterChoices::default(),
            sel_col: 0,
            sel_number: None,
            first_col: 0,
            visible_cols: 3,
            rows_per_col: 4,
            offsets: Vec::new(),
            moves: Vec::new(),
        };
        model.relayout();
        model
    }

    /// Takes a finished load in (the caller lays the cards out again).
    pub fn apply_loaded(&mut self, data: Loaded) {
        self.spec.source = data.source;
        self.spec.declared = data.statuses;
        self.issues = data.issues;
        self.loaded = true;
    }

    /// Whether the source can move a card at all.
    pub fn can_move(&self) -> bool {
        self.spec.source.movable()
    }

    pub fn label_columns(&self) -> bool {
        self.spec.source == BoardSource::Labels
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

    /// The column `issue` shows in: where a move in flight put it, else its
    /// own.
    fn column_of(&self, issue: &IssueSummary) -> usize {
        match self.moves.iter().find(|m| m.number == issue.number) {
            Some(m) => m.to.min(self.columns.len().saturating_sub(1)),
            None => board::column_index(&self.spec, &self.columns, issue),
        }
    }

    /// Lays the cards out in their columns again (after a load, a move, a
    /// filter change) and keeps the selection on its card when it can.
    pub fn relayout(&mut self) {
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
        self.offsets.resize(self.columns.len(), 0);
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
        self.ensure_visible();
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
        self.ensure_visible();
    }

    /// Scrolls so the selected card and its column are on screen.
    pub fn ensure_visible(&mut self) {
        let n = self.columns.len();
        let vis = self.visible_cols.max(1);
        if self.sel_col < self.first_col {
            self.first_col = self.sel_col;
        } else if self.sel_col >= self.first_col + vis {
            self.first_col = self.sel_col + 1 - vis;
        }
        self.first_col = self.first_col.min(n.saturating_sub(vis));
        if let Some(row) = self.sel_row() {
            let rows = self.rows_per_col.max(1);
            if let Some(off) = self.offsets.get_mut(self.sel_col) {
                if row < *off {
                    *off = row;
                } else if row >= *off + rows {
                    *off = row + 1 - rows;
                }
            }
        }
    }

    /// Sets one filter and scrolls every column back to its top (the caller
    /// lays the cards out again).
    pub fn set_filter_value(&mut self, kind: FilterKind, value: Option<String>) {
        match kind {
            FilterKind::Assignee => self.filter.assignee = value,
            FilterKind::Label => self.filter.label = value,
            FilterKind::Milestone => self.filter.milestone = value,
        }
        self.offsets.fill(0);
    }

    /// Drops every filter (the caller clears its text box and lays out
    /// again).
    pub fn clear_filter_values(&mut self) {
        self.filter = BoardFilter::default();
        self.offsets.fill(0);
    }

    /// The current value of one filter.
    pub fn filter_value(&self, kind: FilterKind) -> Option<&String> {
        match kind {
            FilterKind::Assignee => self.filter.assignee.as_ref(),
            FilterKind::Label => self.filter.label.as_ref(),
            FilterKind::Milestone => self.filter.milestone.as_ref(),
        }
    }

    /// The values a filter dropdown offers.
    pub fn filter_choices(&self, kind: FilterKind) -> &[String] {
        match kind {
            FilterKind::Assignee => &self.choices.assignees,
            FilterKind::Label => &self.choices.labels,
            FilterKind::Milestone => &self.choices.milestones,
        }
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
            _ => NewIn {
                column: None,
                label: None,
            },
        }
    }

    /// The pending move of card `number`, for the card's spinner.
    pub fn pending(&self, number: u64) -> Option<&PendingMove> {
        self.moves.iter().find(|m| m.number == number)
    }

    /// Asks to move card `number` to column `to`. See [`MoveRequest`]; for
    /// `Queued` and `Start` the card is selected and the caller lays the
    /// cards out again.
    pub fn request_move(&mut self, number: u64, to: usize) -> MoveRequest {
        if !self.can_move() {
            return MoveRequest::ReadOnly;
        }
        let Some(issue) = self.issues.iter().find(|i| i.number == number).cloned() else {
            return MoveRequest::Nothing;
        };
        let Some(column) = self.columns.get(to).cloned() else {
            return MoveRequest::Nothing;
        };
        // Asked again while the provider is still busy with this card (key
        // repeat): the board shows the new column now, the call follows.
        if let Some(m) = self.moves.iter_mut().find(|m| m.number == number) {
            m.queued = Some(to);
            m.to = to;
            self.sel_number = Some(number);
            return MoveRequest::Queued;
        }
        let plan = match board::plan_move(&self.spec, &issue, &column) {
            Ok(plan) => plan,
            Err(_) => return MoveRequest::ReadOnly,
        };
        if plan.is_empty() {
            return MoveRequest::Nothing;
        }
        let caption = format!("{} {}", issue.iid_label, issue.title);
        let column_title = self.column_title(to);
        MoveRequest::Start(Box::new(MoveStart {
            number,
            to,
            issue,
            column,
            plan,
            caption,
            column_title,
        }))
    }

    /// Records a move sent with [`start_move`] and selects its card.
    pub fn add_move(&mut self, start: MoveStart, rx: mpsc::Receiver<Result<(), String>>) {
        self.moves.push(PendingMove {
            number: start.number,
            to: start.to,
            caption: start.caption,
            column_title: start.column_title,
            plan: start.plan,
            since: Instant::now(),
            rx,
            queued: None,
        });
        self.sel_number = Some(start.number);
    }

    /// Takes the moves the provider answered, in reverse order of sending.
    /// A move that went through is applied to its card here; the caller
    /// words each answer and follows up `queued` ones with
    /// [`BoardModel::request_move`].
    pub fn finish_moves(&mut self) -> Vec<(PendingMove, Result<(), String>)> {
        let mut done: Vec<(usize, Result<(), String>)> = Vec::new();
        for (i, m) in self.moves.iter().enumerate() {
            match m.rx.try_recv() {
                Ok(result) => done.push((i, result)),
                Err(mpsc::TryRecvError::Disconnected) => {
                    done.push((i, Err(msg::LOAD_STOPPED.get().to_string())))
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let mut finished = Vec::new();
        for (i, result) in done.into_iter().rev() {
            let m = self.moves.remove(i);
            if result.is_ok() {
                if let Some(issue) = self.issues.iter_mut().find(|x| x.number == m.number) {
                    board::apply_plan(issue, &m.plan);
                }
            }
            finished.push((m, result));
        }
        finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_hosting::IssueState;

    fn issue(n: u64, status: &str) -> IssueSummary {
        IssueSummary {
            number: n,
            id: n.to_string(),
            iid_label: format!("#{n}"),
            title: format!("Card {n}"),
            status_label: Some(status.into()),
            state: IssueState::Open,
            labels: vec!["bug".into()],
            ..IssueSummary::default()
        }
    }

    fn loaded() -> BoardModel {
        let mut m = BoardModel::new(BoardSource::LocalStatus, Vec::new());
        m.apply_loaded(Loaded {
            issues: vec![issue(1, "todo"), issue(2, "todo"), issue(3, "doing")],
            statuses: vec!["todo".into(), "doing".into(), "done".into()],
            source: BoardSource::LocalStatus,
        });
        m.relayout();
        m
    }

    #[test]
    fn cards_sit_in_their_status_column_and_the_first_is_selected() {
        let m = loaded();
        assert_eq!(m.columns.len(), 3);
        assert_eq!(m.cards[0].len(), 2);
        assert_eq!(m.cards[1].len(), 1);
        assert_eq!(m.sel_number, Some(1));
        assert_eq!(m.sel_row(), Some(0));
    }

    #[test]
    fn a_filter_hides_cards_and_clearing_it_brings_them_back() {
        let mut m = loaded();
        m.set_filter_value(FilterKind::Label, Some("nothing".into()));
        m.relayout();
        assert!(m.cards.iter().all(Vec::is_empty));
        assert_eq!(m.sel_number, None);
        m.clear_filter_values();
        m.relayout();
        assert_eq!(m.sel_number, Some(1));
    }

    #[test]
    fn a_move_shows_at_once_and_a_second_ask_queues_behind_it() {
        let mut m = loaded();
        let MoveRequest::Start(start) = m.request_move(1, 2) else {
            panic!("a local board moves cards");
        };
        let (tx, rx) = mpsc::channel();
        m.add_move(*start, rx);
        m.relayout();
        assert_eq!(m.sel_col, 2, "the card shows in its new column meanwhile");
        assert!(matches!(m.request_move(1, 1), MoveRequest::Queued));
        assert_eq!(m.pending(1).and_then(|p| p.queued), Some(1));
        tx.send(Ok(())).unwrap();
        let done = m.finish_moves();
        assert_eq!(done.len(), 1);
        assert!(done[0].1.is_ok());
        assert!(m.moves.is_empty());
    }

    #[test]
    fn the_new_issue_starts_in_the_selected_status() {
        let m = loaded();
        assert_eq!(m.new_in().column.as_deref(), Some("todo"));
    }
}
