//! The Kanban board of an issue source: columns by status, list or label, cards you move with the mouse
//! (drag a card onto a column) or the keyboard (`Shift+Left` / `Shift+Right`, `m` "Move card to..."), filters
//! and a live reload. It takes the centre of the window in place of the Log, like the conversation.
//!
//! Which columns a source has and what a move changes is the shared `gitpoulpi_hosting::board`; the board's
//! model (cards per column, selection, filters, the moves in flight) is [`model`]; the provider calls are
//! [`load`]. The terminal UI's `board_view` is the reference.
//!
//! Keys (the context `GpBoard`; the same commands are in the palette as `Board:` rows): Left / Right
//! columns, Up / Down cards, Shift+Left / Shift+Right move the card, `m` Move to..., Enter opens the card,
//! `e` the metadata menu, `.` the card menu, `n` a new issue in the column, `/` the text filter, `a` / `l` /
//! `M` the filters, `x` clears them, `c` the column labels, `r` refreshes, Esc closes.

pub mod load;
pub mod model;
mod render;

use std::sync::{mpsc, Arc};

use gitpoulpi_app::palette::vocab::board::{BoardAvail, BoardCmd};
use gitpoulpi_hosting::IssueSummary;
use gitpoulpi_i18n::msg::board as msg;
use gitpoulpi_link::hosting_task::ClientFactory;
use gitpoulpi_link::item_target::ItemTarget;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    actions, App, AppContext as _, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable,
    KeyBinding, Pixels, Point, ScrollHandle, Subscription, Task, Window,
};

use self::model::{BoardModel, FilterKind, NewIn};
use crate::hosting::board::BoardTarget;
use crate::meta::{self, MetaField, MetaTarget};

actions!(
    gp_board,
    [
        Up,
        Down,
        Left,
        Right,
        PageUp,
        PageDown,
        Home,
        End,
        MoveLeft,
        MoveRight,
        MoveTo,
        Open,
        Menu,
        EditMenu,
        NewCard,
        Search,
        FilterAssignee,
        FilterLabel,
        FilterMilestone,
        Clear,
        Columns,
        Refresh,
        Close,
        MenuUp,
        MenuDown,
        MenuRun
    ]
);

/// Key context of the board; the filter field sits inside it, so a letter typed there stays typing.
pub const CONTEXT: &str = "GpBoard";
/// Key context while a card menu is open: its own Up / Down / Enter / Esc.
const MENU_CONTEXT: &str = "GpBoardMenu";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", Up, Some(CONTEXT)),
        KeyBinding::new("down", Down, Some(CONTEXT)),
        KeyBinding::new("left", Left, Some(CONTEXT)),
        KeyBinding::new("right", Right, Some(CONTEXT)),
        KeyBinding::new("pageup", PageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(CONTEXT)),
        KeyBinding::new("home", Home, Some(CONTEXT)),
        KeyBinding::new("end", End, Some(CONTEXT)),
        KeyBinding::new("shift-left", MoveLeft, Some(CONTEXT)),
        KeyBinding::new("shift-right", MoveRight, Some(CONTEXT)),
        KeyBinding::new("m", MoveTo, Some(CONTEXT)),
        KeyBinding::new("enter", Open, Some(CONTEXT)),
        KeyBinding::new(".", Menu, Some(CONTEXT)),
        KeyBinding::new("e", EditMenu, Some(CONTEXT)),
        KeyBinding::new("n", NewCard, Some(CONTEXT)),
        KeyBinding::new("/", Search, Some(CONTEXT)),
        KeyBinding::new("a", FilterAssignee, Some(CONTEXT)),
        KeyBinding::new("l", FilterLabel, Some(CONTEXT)),
        KeyBinding::new("shift-m", FilterMilestone, Some(CONTEXT)),
        KeyBinding::new("x", Clear, Some(CONTEXT)),
        KeyBinding::new("c", Columns, Some(CONTEXT)),
        KeyBinding::new("r", Refresh, Some(CONTEXT)),
        KeyBinding::new("escape", Close, Some(CONTEXT)),
        KeyBinding::new("up", MenuUp, Some(MENU_CONTEXT)),
        KeyBinding::new("down", MenuDown, Some(MENU_CONTEXT)),
        KeyBinding::new("enter", MenuRun, Some(MENU_CONTEXT)),
        KeyBinding::new("escape", Close, Some(MENU_CONTEXT)),
    ]);
}

/// What the view tells the window.
pub enum BoardEvent {
    /// Leave the view.
    Close,
    Say(String),
    /// Park the board and open the card's conversation.
    Item(Box<ItemTarget>),
    /// The New issue form, starting in this column.
    NewIssue(Box<crate::hosting::forms::IssueSeed>, NewIn),
}

/// One row of the card menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRow {
    pub label: String,
    /// `None`: shown dimmed, with the reason.
    pub cmd: Option<MenuCmd>,
    pub why: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCmd {
    Board(BoardCmd),
    Copy,
}

/// The open card menu.
pub struct CardMenu {
    pub rows: Vec<MenuRow>,
    pub selected: usize,
    pub at: Point<Pixels>,
    pub focus: FocusHandle,
}

pub struct BoardView {
    target: BoardTarget,
    factory: Arc<dyn ClientFactory>,
    pub(crate) model: BoardModel,
    load_rx: Option<mpsc::Receiver<Result<load::Loaded, String>>>,
    load_err: Option<String>,
    move_rxs: Vec<(u64, mpsc::Receiver<Result<(), String>>)>,
    message: Option<String>,
    search: gpui_kit::Entity<InputState>,
    menu: Option<CardMenu>,
    h_scroll: ScrollHandle,
    col_scrolls: Vec<ScrollHandle>,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
    _pump: Option<Task<()>>,
}

impl EventEmitter<BoardEvent> for BoardView {}

impl Focusable for BoardView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BoardView {
    pub fn new(
        target: BoardTarget,
        factory: Arc<dyn ClientFactory>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(msg::SEARCH_PLACEHOLDER.get()));
        crate::hints::follow(&search, || msg::SEARCH_PLACEHOLDER.get().to_string(), cx);
        let subs = vec![cx.subscribe_in(
            &search,
            window,
            |this: &mut BoardView, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    this.model.set_text(&text);
                    this.sync_scrolls();
                    cx.notify();
                }
                // Enter and Down leave the field for the cards.
                InputEvent::PressEnter { .. } => this.focus.focus(window, cx),
                _ => {}
            },
        )];
        let model = BoardModel::new(target.labels.clone(), target.local());
        let load_rx = Some(load::start_load(factory.clone(), &target));
        let mut this = Self {
            target,
            factory,
            model,
            load_rx,
            load_err: None,
            move_rxs: Vec::new(),
            message: None,
            search,
            menu: None,
            h_scroll: ScrollHandle::new(),
            col_scrolls: Vec::new(),
            focus: cx.focus_handle(),
            _subs: subs,
            _pump: None,
        };
        this.sync_scrolls();
        let notifier = crate::hosting::wake::notifier();
        let mut seen = notifier.epoch();
        this._pump = Some(cx.spawn(async move |this, cx| loop {
            notifier.changed(&mut seen).await;
            if this.update(cx, |this, cx| this.drain(cx)).is_err() {
                break;
            }
        }));
        this
    }

    // -- what is shown --------------------------------------------------------------------------------------

    pub fn target(&self) -> &BoardTarget {
        &self.target
    }

    pub fn model(&self) -> &BoardModel {
        &self.model
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub fn load_error(&self) -> Option<&str> {
        self.load_err.as_deref()
    }

    pub fn menu(&self) -> Option<&CardMenu> {
        self.menu.as_ref()
    }

    pub fn is_loading(&self) -> bool {
        self.load_rx.is_some()
    }

    /// Types into the text filter (tests).
    pub fn set_search(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
        self.model.set_text(text);
        self.sync_scrolls();
        cx.notify();
    }

    fn can_edit_meta(&self) -> bool {
        meta::supports(self.target.seed.integration.kind)
    }

    fn assignment_blocked(&self) -> bool {
        gitpoulpi_hosting::scope::assignment_blocked(
            &self.target.seed.integration.id,
            &self.target.seed.project,
        )
    }

    /// What the palette needs to gray a board command out.
    pub fn avail(&self) -> BoardAvail {
        self.model
            .avail(self.can_edit_meta(), self.assignment_blocked())
    }

    fn say(&mut self, text: String, cx: &mut Context<Self>) {
        self.message = Some(text.clone());
        cx.emit(BoardEvent::Say(text));
        cx.notify();
    }

    /// One scroll handle per column, kept in step with the columns.
    fn sync_scrolls(&mut self) {
        self.col_scrolls
            .resize_with(self.model.columns.len(), ScrollHandle::new);
    }

    /// Moves the selection with `f` and keeps it in view.
    fn nav(&mut self, f: impl FnOnce(&mut BoardModel), cx: &mut Context<Self>) {
        f(&mut self.model);
        self.follow_selection();
        cx.notify();
    }

    fn follow_selection(&self) {
        if let Some(row) = self.model.sel_row() {
            if let Some(h) = self.col_scrolls.get(self.model.sel_col) {
                h.scroll_to_item(row);
            }
        }
        self.h_scroll.scroll_to_item(self.model.sel_col);
    }

    // -- the host's answers ----------------------------------------------------------------------------------

    /// Reads the cards again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.load_rx.is_none() {
            self.load_err = None;
            self.load_rx = Some(load::start_load(self.factory.clone(), &self.target));
            cx.notify();
        }
    }

    /// Takes what the workers answered.
    pub fn drain(&mut self, cx: &mut Context<Self>) {
        if let Some(answer) = self.load_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.load_rx = None;
            match answer {
                Ok(data) => {
                    self.model.spec.source = data.source;
                    self.model.spec.declared = data.statuses;
                    self.model.issues = data.issues;
                    self.model.loaded = true;
                    self.model.rebuild();
                    self.sync_scrolls();
                }
                Err(why) => {
                    crate::problem::report_as(
                        cx,
                        crate::problem::Source::Hosting,
                        "Hosting request: load board issues", // i18n-english
                        "",
                        &why,
                        None,
                    );
                    self.load_err = Some(msg::load_failed(&why));
                }
            }
            cx.notify();
        }
        let mut done = Vec::new();
        self.move_rxs.retain(|(number, rx)| match rx.try_recv() {
            Ok(result) => {
                done.push((*number, result));
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => {
                done.push((*number, Err(msg::LOAD_STOPPED.get().to_string())));
                false
            }
        });
        for (number, result) in done {
            if let Err(why) = &result {
                crate::problem::report_as(
                    cx,
                    crate::problem::Source::Hosting,
                    "Hosting request: move issue", // i18n-english
                    "",
                    why,
                    None,
                );
            }
            if let Some((text, follow)) = self.model.finish_move(number, result) {
                self.say(text, cx);
                if let Some(next) = follow {
                    self.move_card(number, next, cx);
                }
            }
        }
        if !self.move_rxs.is_empty() || self.load_rx.is_some() {
            cx.notify();
        }
    }

    // -- moves -----------------------------------------------------------------------------------------------

    /// Moves card `number` to column `to`: at once on the board, then on the provider.
    pub fn move_card(&mut self, number: u64, to: usize, cx: &mut Context<Self>) {
        match self.model.begin_move(number, to) {
            Err(why) => self.say(why, cx),
            Ok(None) => cx.notify(),
            Ok(Some((issue, column))) => {
                let rx = load::start_move(
                    self.factory.clone(),
                    &self.target,
                    issue,
                    self.model.spec.clone(),
                    column,
                );
                self.move_rxs.push((number, rx));
                self.message = None;
                self.follow_selection();
                cx.notify();
            }
        }
    }

    /// `Shift+Left` / `Shift+Right`: the selected card one column over.
    fn step_move(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(number) = self.model.sel_number else {
            return;
        };
        let to = self.model.sel_col.saturating_add_signed(delta);
        if to >= self.model.columns.len() {
            return;
        }
        self.move_card(number, to, cx);
    }

    // -- the commands ----------------------------------------------------------------------------------------

    /// Runs a board command (the palette's and the keys'). Says why when it cannot run.
    pub fn run_cmd(&mut self, cmd: BoardCmd, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(why) = cmd.unavailable(Some(self.avail())) {
            return self.say(why.to_string(), cx);
        }
        self.menu = None;
        match cmd {
            BoardCmd::MoveTo => self.pick_column(window, cx),
            BoardCmd::MoveLeft => self.step_move(-1, cx),
            BoardCmd::MoveRight => self.step_move(1, cx),
            BoardCmd::OpenCard => self.open_card(cx),
            BoardCmd::EditAssignees => self.open_meta(MetaField::Assignees, window, cx),
            BoardCmd::EditLabels => self.open_meta(MetaField::Labels, window, cx),
            BoardCmd::SetMilestone => self.open_meta(MetaField::Milestone, window, cx),
            BoardCmd::NewCard => {
                let at = self.model.new_in();
                cx.emit(BoardEvent::NewIssue(Box::new(self.target.seed.clone()), at));
            }
            BoardCmd::FilterAssignee => self.pick_filter(FilterKind::Assignee, window, cx),
            BoardCmd::FilterLabel => self.pick_filter(FilterKind::Label, window, cx),
            BoardCmd::FilterMilestone => self.pick_filter(FilterKind::Milestone, window, cx),
            BoardCmd::FilterText => {
                let handle = self.search.read(cx).focus_handle(cx);
                handle.focus(window, cx);
            }
            BoardCmd::ClearFilters => {
                self.model.clear_filters();
                self.search
                    .update(cx, |s, cx| s.set_value(String::new(), window, cx));
                self.sync_scrolls();
                cx.notify();
            }
            BoardCmd::SetColumnLabels => self.columns_form(window, cx),
            BoardCmd::Refresh => {
                self.say(msg::REFRESHING.get().to_string(), cx);
                self.refresh(cx);
            }
            BoardCmd::Close => cx.emit(BoardEvent::Close),
        }
    }

    /// Enter / double click: the card's conversation, or its page for a source with none.
    pub fn open_card(&mut self, cx: &mut Context<Self>) {
        let Some(issue) = self.model.selected_issue().cloned() else {
            return self.say(msg::WHY_NO_CARD.get().to_string(), cx);
        };
        let integration = self.target.seed.integration.clone();
        if gitpoulpi_link::item_target::supports_issues(integration.kind) {
            let key = gitpoulpi_link::item_target::issue_key(integration.kind, &issue);
            let target = ItemTarget {
                key,
                integration,
                all: self.target.all.clone(),
                project: self.target.seed.project.clone(),
                reference: issue.iid_label.clone(),
                title: issue.title.clone(),
                web_url: issue.web_url.clone(),
                repo_root: Some(self.target.repo_root.clone()),
                bases: Default::default(),
            };
            cx.emit(BoardEvent::Item(Box::new(target)));
        } else if !issue.web_url.is_empty() {
            cx.open_url(&issue.web_url);
            self.say(
                gitpoulpi_i18n::msg::hosting_ui::opened_in_browser(&issue.web_url),
                cx,
            );
        }
    }

    fn open_meta(&mut self, field: MetaField, window: &mut Window, cx: &mut Context<Self>) {
        let Some(issue) = self.model.selected_issue().cloned() else {
            return self.say(msg::WHY_NO_CARD.get().to_string(), cx);
        };
        let target = MetaTarget {
            integration: self.target.seed.integration.clone(),
            all: self.target.all.clone(),
            project: self.target.seed.project.clone(),
            kind: gitpoulpi_hosting::MetaKind::Issue,
            number: issue.number,
            caption: format!("{} {}", issue.iid_label, issue.title),
        };
        let me = cx.entity().downgrade();
        meta::view::open(
            window,
            cx,
            self.factory.clone(),
            target,
            field,
            move |text, _, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.say(text, cx);
                    this.refresh(cx);
                });
            },
        );
    }

    /// Copies the selected card's reference.
    fn copy_reference(&mut self, cx: &mut Context<Self>) {
        let Some(reference) = self.model.selected_issue().map(card_reference) else {
            return self.say(msg::WHY_NO_CARD.get().to_string(), cx);
        };
        cx.write_to_clipboard(ClipboardItem::new_string(reference.clone()));
        self.say(
            gitpoulpi_i18n::msg::input::copied(msg::NOUN_REFERENCE.get(), reference),
            cx,
        );
    }

    // -- the column labels ---------------------------------------------------------------------------------------

    /// Saves the labels that are the columns of a host board.
    pub fn save_column_labels(&mut self, labels: Vec<String>, cx: &mut Context<Self>) {
        let path = gitpoulpi_link::repo_state_path::repo_state_path(&self.target.repo_root);
        let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
        state.board_labels = labels.clone();
        if let Err(e) = state.save(&path) {
            return self.say(msg::columns_not_saved(e), cx);
        }
        self.target.labels = labels.clone();
        self.model.spec.labels = labels;
        self.model.rebuild();
        self.sync_scrolls();
        self.say(msg::COLUMNS_SAVED.get().to_string(), cx);
    }
}

/// What copying a card puts on the clipboard.
pub fn card_reference(issue: &IssueSummary) -> String {
    if issue.reference.is_empty() {
        issue.iid_label.clone()
    } else {
        issue.reference.clone()
    }
}

mod ui;
