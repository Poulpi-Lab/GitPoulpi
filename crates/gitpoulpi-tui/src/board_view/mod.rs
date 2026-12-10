//! The Kanban board of an issue source (slice L2): columns by status, list
//! or label, cards you move with the mouse (drag) or the keyboard
//! (`Shift+Left/Right`, "Move card to..."), filters, live refresh.
//!
//! Which columns a source has and what a move changes is
//! `gitpoulpi_hosting::board` (pure, shared with whatever frontend comes
//! next); this module is the view. It is a full-window modal owned by
//! `RepoDialogs` (`RepoDialog::Board`), like the review view: keys, mouse,
//! paste and the per-frame poll all arrive there, so popups and hit rects
//! follow the same rules as the other dialogs. It never waits: the load and
//! every move run on a worker, a move shows on the board at once (optimistic),
//! carries a spinner after 150 ms, and snaps back with the error when the
//! provider refuses it.
//!
//! The cards come from a load of their own (every state, the declared
//! columns); the sidebar's refreshes (a notes folder changed, the host's
//! cadence) bump `hosting_ui::issues_generation`, which makes the board read
//! again.

mod draw;
mod input;
mod prompt;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use gitpoulpi_hosting::board;
use gitpoulpi_hosting::{Integration, MetaKind};
use gitpoulpi_i18n::msg::board as msg;
use gitpoulpi_link::board_model::{self as model, BoardModel, BoardQuery, MoveRequest};
use ratatui::layout::Rect;

use crate::board_cmd::BoardAvail;
use crate::combo::{Combo, ComboOption};
use crate::hosting_task::ClientFactory;
use crate::issue_form::IssueSeed;
use crate::meta_picker::{MetaEdit, MetaEditOutcome, MetaField, MetaTarget};
use crate::text_edit::FieldEditor;
use prompt::LabelsPrompt;

/// A move in flight for longer than this shows a spinner on its card (maintainer
/// rule 9).
pub(super) const SPIN_AFTER: Duration = Duration::from_millis(150);

/// What the board opens on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BoardTarget {
    /// The provider profile, its display name and the project (an absolute
    /// folder for a local source): also what the New issue form opens with.
    pub(crate) seed: IssueSeed,
    /// Every configured profile (the token source reads them all).
    pub(crate) all: Vec<Integration>,
    /// The ISSUES section's extra query (Jira JQL, Azure WIQL, Trello lists).
    pub(crate) query: Option<String>,
    /// The repository the work tree belongs to (the saved label set lives in
    /// its state file).
    pub(crate) repo_root: PathBuf,
    /// The labels that are the columns of a host board, in order.
    pub(crate) labels: Vec<String>,
    /// The repository's linked sources: what `#N` means in a card's
    /// conversation.
    pub(crate) bases: gitpoulpi_hosting::refs::RefContext,
}

impl BoardTarget {
    /// What the title and the info line call the source: the project, or
    /// for a notes folder its last two path components.
    /// What the board's workers read from.
    pub(crate) fn query(&self) -> BoardQuery {
        BoardQuery {
            integration: self.seed.integration.clone(),
            all: self.all.clone(),
            project: self.seed.project.clone(),
            query: self.query.clone(),
        }
    }

    pub(crate) fn project_label(&self) -> String {
        if self.seed.integration.kind.capabilities().local_folder {
            let path = std::path::Path::new(&self.seed.project);
            let parts: Vec<String> = path
                .components()
                .filter_map(|c| match c {
                    std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect();
            let from = parts.len().saturating_sub(2);
            parts[from..].join("/")
        } else {
            self.seed.project.clone()
        }
    }
}

pub(crate) use model::NewIn;

/// What the owner of the view has to do after it handled something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BoardEffect {
    None,
    /// Leave the view.
    Close,
    Message(String),
    /// Hand this URL to the system (a note, or the issue's page).
    OpenUrl(String),
    /// Park the board and open the New issue form for it.
    NewIssue(Box<IssueSeed>, NewIn),
    /// Park the board and open the card's conversation.
    #[cfg_attr(not(feature = "conversation"), allow(dead_code))]
    Item(Box<crate::item_view::ItemTarget>),
}

pub(super) use model::FilterKind;

/// What the small card menu is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuKind {
    /// The whole card menu (right click, `.`).
    Card,
    /// Only the metadata edits (`e`).
    Edit,
}

/// A card being dragged.
#[derive(Debug, Clone, Copy)]
pub(super) struct Drag {
    pub(super) number: u64,
    pub(super) from: usize,
    pub(super) start: (u16, u16),
    /// The pointer left the cell it went down on.
    pub(super) moved: bool,
    /// The column under the pointer.
    pub(super) over: Option<usize>,
}

pub(crate) struct BoardView {
    pub(super) target: BoardTarget,
    factory: Arc<dyn ClientFactory>,
    started: Instant,

    /// What the provider said and what is shown: the columns, the cards
    /// after the filters, the selection and scroll window, the moves.
    model: BoardModel,
    load_rx: Option<mpsc::Receiver<Result<model::Loaded, String>>>,
    pub(super) load_err: Option<String>,
    seen_generation: u64,

    // the filter widgets
    pub(super) combos: [Combo; 3],
    pub(super) search: String,
    pub(super) searching: bool,
    pub(super) search_edit: FieldEditor<()>,

    // selection and scrolling (the model keeps the selection and window)
    pub(super) hbar: Option<crate::scrollbar::Track>,
    pub(super) hgrab: Option<i32>,
    /// Each overflowing column's vertical bar as last painted, and the thumb
    /// held (column, where on the thumb).
    pub(super) col_bars: Vec<(usize, crate::scrollbar::Track)>,
    pub(super) vgrab: Option<(usize, i32)>,
    /// What the last paint scrolled the selection into view for: the column,
    /// the card and the room. A wheel turn or a bar drag moves the window
    /// away from the selection and it stays until this changes.
    pub(super) followed: (usize, Option<usize>, usize, usize),
    /// Where the columns were painted, and the selected card's rect.
    pub(super) body_rect: Rect,
    /// A column and its gap, in cells (the horizontal bar's unit).
    pub(super) col_stride: u16,
    pub(super) sel_rect: Option<Rect>,
    /// When the drag last scrolled the columns at an edge.
    pub(super) edge_scroll: Option<Instant>,

    // moves
    pub(super) drag: Option<Drag>,

    // popups
    pub(super) menu: Option<(MenuKind, Combo)>,
    pub(super) move_combo: Option<Combo>,
    meta: Option<MetaEdit>,
    prompt: Option<LabelsPrompt>,

    pub(super) message: Option<String>,
    pub(super) hits: Vec<(Rect, draw::Hit)>,
    pub(super) hover: Option<draw::Hit>,
    pub(super) last_click: Option<(Instant, u16, u16)>,
}

impl BoardView {
    /// Opens the view and starts the load.
    pub(crate) fn open(target: BoardTarget, factory: Arc<dyn ClientFactory>) -> Self {
        let model = BoardModel::new(
            model::initial_source(&target.seed.integration),
            target.labels.clone(),
        );
        let mut view = Self {
            target,
            factory,
            started: Instant::now(),
            model,
            load_rx: None,
            load_err: None,
            seen_generation: crate::hosting_ui::issues_generation(),
            combos: FilterKind::ALL.map(|k| Combo::new(k.placeholder()).with_search()),
            search: String::new(),
            searching: false,
            search_edit: FieldEditor::default(),
            hbar: None,
            hgrab: None,
            col_bars: Vec::new(),
            vgrab: None,
            followed: (usize::MAX, None, 0, 0),
            body_rect: Rect::default(),
            col_stride: 1,
            sel_rect: None,
            edge_scroll: None,
            drag: None,
            menu: None,
            move_combo: None,
            meta: None,
            prompt: None,
            message: None,
            hits: Vec::new(),
            hover: None,
            last_click: None,
        };
        view.rebuild();
        view.start_load();
        view
    }

    fn start_load(&mut self) {
        self.started = Instant::now();
        self.load_err = None;
        self.seen_generation = crate::hosting_ui::issues_generation();
        self.load_rx = Some(model::start_load(
            self.factory.clone(),
            &self.target.query(),
        ));
    }

    /// Reads the cards again (the notes folder or the host).
    pub(crate) fn refresh(&mut self) {
        if self.load_rx.is_none() {
            self.start_load();
        }
    }

    /// Whether a card is being carried to another column (the closed hand).
    pub(crate) fn carrying(&self) -> bool {
        self.drag.is_some_and(|d| d.moved)
    }

    /// Something is moving: the spinner needs frames.
    pub(crate) fn busy(&self) -> bool {
        self.load_rx.is_some()
            || !self.moves.is_empty()
            || self.meta.as_ref().is_some_and(MetaEdit::busy)
    }

    pub(super) fn spinner(&self) -> char {
        crate::activity::spinner_frame(self.started.elapsed())
    }

    /// Whether the repository blocks assignment.
    pub(super) fn assignment_blocked(&self) -> bool {
        gitpoulpi_hosting::scope::assignment_blocked(
            &self.target.seed.integration.id,
            &self.target.seed.project,
        )
    }

    pub(super) fn can_edit_meta(&self) -> bool {
        crate::meta_picker::supports(self.target.seed.integration.kind)
    }

    // -- the model ---------------------------------------------------------------

    /// Lays the cards out in their columns again (after a load, a move, a
    /// filter change) and keeps the selection on its card when it can.
    pub(super) fn rebuild(&mut self) {
        self.model.relayout();
        self.sync_combos();
    }

    /// Fills the filter dropdowns with the values the cards carry.
    fn sync_combos(&mut self) {
        for kind in FilterKind::ALL {
            let current = self.model.filter_value(kind).cloned();
            let combo = &mut self.combos[kind.index()];
            let mut options = vec![ComboOption::new(kind.placeholder(), "")];
            options.extend(
                self.model
                    .filter_choices(kind)
                    .iter()
                    .map(|v| ComboOption::plain(v.clone())),
            );
            combo.set_options(options);
            if !combo.is_open() {
                combo.select(Some(current.unwrap_or_default()));
            }
        }
    }

    pub(super) fn set_filter(&mut self, kind: FilterKind, value: Option<String>) {
        self.model.set_filter_value(kind, value);
        self.rebuild();
    }

    pub(super) fn clear_filters(&mut self) {
        self.model.clear_filter_values();
        self.search.clear();
        self.searching = false;
        self.rebuild();
    }

    // -- polling -------------------------------------------------------------------

    /// Drains every worker. Called once per frame by the dialog host.
    pub(crate) fn poll(&mut self) -> BoardEffect {
        let mut effect = BoardEffect::None;
        if let Some(rx) = &self.load_rx {
            match rx.try_recv() {
                Ok(Ok(data)) => {
                    self.load_rx = None;
                    self.load_err = None;
                    self.model.apply_loaded(data);
                    self.rebuild();
                }
                Ok(Err(why)) => {
                    self.load_rx = None;
                    crate::activity_log::report_problem_as(
                        crate::activity_log::ProblemSource::Hosting,
                        "Hosting request: load board issues", // i18n-english
                        "",
                        &why,
                    );
                    self.load_err = Some(why);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.load_rx = None;
                    self.load_err = Some(msg::LOAD_STOPPED.get().to_string());
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        self.poll_moves();
        if let Some(edit) = self.meta.as_mut() {
            if let Some(outcome) = edit.poll() {
                if let Some(e) = self.on_meta(outcome) {
                    effect = e;
                }
            }
        }
        // The sidebar read the issues again (a note changed, the cadence):
        // so does the board, once nothing of its own is in flight.
        if self.loaded
            && self.load_rx.is_none()
            && self.moves.is_empty()
            && crate::hosting_ui::issues_generation() != self.seen_generation
        {
            self.start_load();
        }
        effect
    }

    // -- moves ---------------------------------------------------------------------

    /// Moves card `number` to column `to`: at once on the board, then on the
    /// provider. A refusal puts the card back (`poll_moves`).
    pub(super) fn move_card(&mut self, number: u64, to: usize) {
        match self.model.request_move(number, to) {
            MoveRequest::ReadOnly => {
                self.message = Some(msg::READ_ONLY.get().to_string());
            }
            MoveRequest::Nothing => {}
            MoveRequest::Queued => self.rebuild(),
            MoveRequest::Start(start) => {
                let rx = model::start_move(
                    self.factory.clone(),
                    &self.target.query(),
                    start.issue.clone(),
                    self.model.spec.clone(),
                    start.column.clone(),
                );
                self.model.add_move(*start, rx);
                self.message = None;
                self.rebuild();
            }
        }
    }

    fn poll_moves(&mut self) {
        let done = self.model.finish_moves();
        if done.is_empty() {
            return;
        }
        let mut followups: Vec<(u64, usize)> = Vec::new();
        for (m, result) in done {
            match result {
                Ok(()) => {
                    self.message = Some(msg::moved(&m.caption, &m.column_title));
                    if let Some(next) = m.queued {
                        followups.push((m.number, next));
                    }
                    // The sidebar's list shows the new state too.
                    crate::hosting_ui::request_issues_refresh();
                }
                Err(why) => {
                    // The card snaps back: its column is its own again.
                    crate::activity_log::report_problem_as(
                        crate::activity_log::ProblemSource::Hosting,
                        "Hosting request: move issue", // i18n-english
                        "",
                        &why,
                    );
                    self.message = Some(msg::move_failed(&m.caption, &why));
                }
            }
        }
        self.rebuild();
        for (number, to) in followups {
            self.move_card(number, to);
        }
    }

    // -- metadata ------------------------------------------------------------------

    pub(super) fn open_meta(&mut self, field: MetaField) {
        let Some(issue) = self.selected_issue().cloned() else {
            self.message = Some(msg::WHY_NO_CARD.get().to_string());
            return;
        };
        if field == MetaField::Assignees && self.assignment_blocked() {
            self.message = Some(
                gitpoulpi_i18n::msg::hosting_ui::WHY_ASSIGNMENT_BLOCKED
                    .get()
                    .to_string(),
            );
            return;
        }
        if !self.can_edit_meta()
            || !crate::meta_picker::supports_field(self.target.seed.integration.kind, field)
        {
            self.message = Some(msg::WHY_NO_META.get().to_string());
            return;
        }
        let target = MetaTarget {
            integration: self.target.seed.integration.clone(),
            all: self.target.all.clone(),
            project: self.target.seed.project.clone(),
            kind: MetaKind::Issue,
            number: Some(issue.number),
            caption: format!("{} {}", issue.iid_label, issue.title),
        };
        self.meta = Some(MetaEdit::new(self.factory.clone(), target, field));
    }

    fn on_meta(&mut self, outcome: MetaEditOutcome) -> Option<BoardEffect> {
        match outcome {
            MetaEditOutcome::Stay => None,
            MetaEditOutcome::Cancel => {
                self.meta = None;
                None
            }
            MetaEditOutcome::Saved(message) => {
                self.meta = None;
                crate::hosting_ui::request_issues_refresh();
                if self.load_rx.is_none() {
                    self.start_load();
                }
                Some(BoardEffect::Message(message))
            }
        }
    }

    // -- the column labels --------------------------------------------------------

    pub(super) fn open_columns_prompt(&mut self) {
        let proposal = if self.target.labels.is_empty() {
            board::status_like_labels(&self.choices.labels)
        } else {
            Vec::new()
        };
        self.prompt = Some(LabelsPrompt::new(&self.target.labels, proposal));
    }

    fn save_column_labels(&mut self, labels: Vec<String>) {
        let path = crate::remotes_ui::repo_state_path(&self.target.repo_root);
        let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
        state.board_labels = labels.clone();
        if let Err(e) = state.save(&path) {
            self.message = Some(msg::columns_not_saved(e));
            return;
        }
        self.target.labels = labels.clone();
        self.model.spec.labels = labels;
        self.rebuild();
        self.message = Some(msg::COLUMNS_SAVED.get().to_string());
    }

    // -- the palette's view of the state ---------------------------------------------

    /// No popup is open over the view: the palette may take the keyboard.
    pub(crate) fn takes_palette(&self) -> bool {
        self.meta.is_none()
            && self.prompt.is_none()
            && self.menu.is_none()
            && self.move_combo.is_none()
            && !self.searching
            && !self.combos.iter().any(Combo::is_open)
    }

    pub(crate) fn avail(&self) -> BoardAvail {
        let row = self.sel_row();
        BoardAvail {
            loaded: self.loaded,
            has_card: self.selected_issue().is_some(),
            can_move: self.can_move(),
            has_left: row.is_some() && self.sel_col > 0,
            has_right: row.is_some() && self.sel_col + 1 < self.columns.len(),
            can_edit_meta: self.can_edit_meta(),
            assignment_blocked: self.assignment_blocked(),
            label_columns: self.label_columns(),
            filtered: !self.filter.is_empty(),
        }
    }

    /// The columns of the "Move card to..." dropdown.
    pub(super) fn column_options(&self) -> Vec<ComboOption> {
        (0..self.columns.len())
            .map(|i| ComboOption::new(self.column_title(i), i.to_string()))
            .collect()
    }
}

impl std::ops::Deref for BoardView {
    type Target = BoardModel;

    fn deref(&self) -> &BoardModel {
        &self.model
    }
}

impl std::ops::DerefMut for BoardView {
    fn deref_mut(&mut self) -> &mut BoardModel {
        &mut self.model
    }
}
