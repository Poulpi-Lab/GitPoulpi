//! The Log: GitPoulpi's centre pane. Columns Ref | Graph | Message | Author | Date | SHA, one row per
//! commit with the WIP row on top and stash rows among the commits, ref pills in the Ref column joined
//! to their commit's node by a one-pixel connector, lanes drawn by the `graph` module.
//!
//! Built on `uniform_list` rather than the kit's `DataTable`: the pill connector has to cross from the
//! Ref cell into the Graph cell, the Message column must flex, and every column needs header-edge drag
//! resize with double-click auto-fit and persistence.
//!
//! Split by concern: `data` (what is loaded), `load` (fetching and paging), `search` (find bar),
//! `columns` (widths, header, resize), `rows` (one row's cells), `pills` (ref pills).

mod author_popup;
pub use author_popup::AuthorPopupFocus;
mod authors;
pub mod avatar;
pub(crate) mod cell_text;
mod chooser;
mod cols_ops;
mod columns;
mod cool;
pub use columns::CHANGES_W;
pub mod compare;
mod data;
mod history;
pub mod inline_name;
mod lit;
mod load;
pub use load::{FirstLoad, LoadCounts};
pub mod menu;
pub mod menu_items;
mod mermaid;
pub mod notice;
pub mod wip_field;
pub use mermaid::current_preview as mermaid_preview;
mod ops;
pub mod order;
mod pick;
pub mod pictures;
mod pill_menu;
mod pills;
mod ref_menu;
mod rows;
pub use rows::Tint;
mod search;
mod stats;
pub mod tips;

use std::collections::HashSet;
use std::sync::Arc;

use gitpoulpi_app::graph::{LazyLog, LogLoadSettings, TotalShown};
use gitpoulpi_config::CommitCountMethod;
use gitpoulpi_core::domain::{Oid, RefFilter, StatusEntry};
use gitpoulpi_i18n::msg;
use gpui_kit::component::{scroll::Scrollbar, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    actions, div, uniform_list, App, Context, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, Render, ScrollStrategy,
    Styled as _, Subscription, Task, UniformListScrollHandle, Window,
};

use crate::daemon::Shared;
use crate::graph::Palette;
use crate::theme::Skin;

use columns::ColumnState;
use data::LogData;
pub use data::Selection;
use gitpoulpi_app::log_multiselect::LogSelection;
use gpui_kit::Entity;
use search::SearchState;

actions!(
    gp_log,
    [
        RowUp,
        RowDown,
        PageUp,
        PageDown,
        RowHome,
        RowEnd,
        CloseSearch,
        ToggleMark,
        ExtendUp,
        ExtendDown,
        NextPill,
        PrevPill
    ]
);

mod ref_popup;
pub use ref_popup::{PopupOpened, RefPopup, POPUP_ANCHOR, POPUP_CONTEXT, POPUP_ROW_BASE};

/// Key context of the Log; shortcuts below only apply while it has focus.
const CONTEXT: &str = "GpLog";

/// How long a revealed row stays highlighted (the terminal UI's `ref_reveal::FLASH_FOR`).
pub const FLASH_FOR: std::time::Duration = std::time::Duration::from_millis(1500);

/// The Log's context while no text box (the find bar, whose own context is `Input`) has the keyboard.
const KEYS_OUTSIDE_TEXT: &str = "GpLog && !Input";

pub fn init(cx: &mut App) {
    menu::init(cx);
    chooser::init(cx);
    author_popup::init(cx);
    inline_name::init(cx);
    wip_field::init(cx);
    cx.bind_keys([
        KeyBinding::new("up", RowUp, Some(CONTEXT)),
        KeyBinding::new("down", RowDown, Some(CONTEXT)),
        // Letters and the space bar are only the Log's while no text box has the keyboard: the find bar
        // sits inside the Log, and typing a `j`, a `k` or a space there must type it.
        KeyBinding::new("k", RowUp, Some(KEYS_OUTSIDE_TEXT)),
        KeyBinding::new("j", RowDown, Some(KEYS_OUTSIDE_TEXT)),
        KeyBinding::new("pageup", PageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(CONTEXT)),
        KeyBinding::new("home", RowHome, Some(CONTEXT)),
        KeyBinding::new("end", RowEnd, Some(CONTEXT)),
        KeyBinding::new("escape", CloseSearch, Some(CONTEXT)),
        KeyBinding::new("space", ToggleMark, Some(KEYS_OUTSIDE_TEXT)),
        KeyBinding::new("shift-up", ExtendUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", ExtendDown, Some(CONTEXT)),
        // The pill cursor on the selected commit's refs: keys the shared keymap leaves free.
        KeyBinding::new("]", NextPill, Some(KEYS_OUTSIDE_TEXT)),
        KeyBinding::new("[", PrevPill, Some(KEYS_OUTSIDE_TEXT)),
    ]);
    ref_popup::init(cx);
}

/// What the status line shows about the loaded history.
pub struct Summary {
    pub loaded: usize,
    pub total: TotalShown,
    pub branch: Option<String>,
    pub ms: u128,
    pub status: Vec<StatusEntry>,
}

pub enum LogEvent {
    Selected(Selection),
    /// Two or more rows are selected: the right pane compares them.
    Compare(compare::CompareSpec),
    Loaded(Summary),
    /// A line for the status line (what an operation started, why it did nothing).
    Say(String),
    /// Enter in the inline name box: the name to check and create (`inline_name.rs`).
    NameRef {
        kind: inline_name::NameKind,
        at: Oid,
        at_commit: bool,
        /// The branch renamed ([`inline_name::NameKind::Rename`]).
        old: Option<String>,
        name: String,
    },
    /// The summary was typed in the WIP row's field: the commit form's Summary takes it (`wip_field.rs`).
    WipSummaryTyped(String),
    /// Enter (`secondary`: `Ctrl+Enter`) in the WIP row's field, as in the commit form's Summary.
    WipEnter {
        secondary: bool,
    },
}

/// [`LogPanel::graph`]'s copies, process-wide.
static GRAPH_COPIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub struct LogPanel {
    backend: Shared,
    data: LogData,
    /// The refs as the daemon last read them; `data.refs` is them with the ref actions shown in advance
    /// applied (`general.optimistic_display`, [`crate::pending_refs`]).
    refs_real: Arc<Vec<gitpoulpi_core::domain::Ref>>,
    selected: usize,
    /// The commit a menu row acts on while its command runs, when the menu was opened on a row other than
    /// the selection (a right click): the terminal UI's menu carries its commit and never moves the
    /// selection. `None` the rest of the time.
    acting: Option<Oid>,
    /// Several rows selected next to the cursor (Ctrl/Shift+click, Space), and the display rows they are.
    marks: LogSelection,
    marked_rows: Arc<HashSet<usize>>,
    /// The two ends of a two-row comparison were traded.
    swapped: bool,
    /// The ref pill last clicked, with its display row: the menu key then opens the ref menu for it
    /// (the keyboard twin of a right click on a pill). Any other row selection drops it.
    pill: Option<(Oid, crate::ref_target::RefTarget)>,
    /// Which pill of the selected commit the pill cursor is on (the order the Ref column lists them in).
    pill_ix: Option<usize>,
    /// The popup of the `+N` chip's other refs, while it is open (`ref_popup.rs`).
    ref_popup: Option<RefPopup>,
    /// The popup a press outside it just closed, and where that press was: the click on its own chip
    /// (the same spot) must not open it again.
    ref_popup_closed: Option<(Oid, gpui_kit::Point<gpui_kit::Pixels>)>,
    /// Where the popup was last drawn (`None` until it is): a ref carried inside it keeps it open.
    ref_popup_bounds: std::rc::Rc<std::cell::Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    /// Where each multi-ref commit's Ref cell and pill were last drawn: the `+N` popup starts there.
    ref_cells: ref_popup::RefCells,
    /// Where the rows' list was last drawn: a hover popup stays while the pointer is on its row there.
    list_bounds: std::rc::Rc<std::cell::Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    /// The row under the pointer (the ghost pill shows on it).
    hovered_row: Option<usize>,
    /// The open commit menu.
    menu: Option<Entity<menu::CommitMenu>>,
    _menu_sub: Option<Subscription>,
    scroll: UniformListScrollHandle,
    columns: ColumnState,
    /// The Changes column's numbers.
    stats: stats::Stats,
    search: SearchState,
    /// The chosen authors (`authors.rs`): their commits are the hits, every other row dims.
    authors: std::collections::BTreeSet<String>,
    focus: FocusHandle,
    /// The authors' pictures (`pictures.rs`).
    pictures: Arc<pictures::Pictures>,
    /// The remotes as last read, for the ref rows that depend on them (the pull request row's reason).
    remotes: Vec<gitpoulpi_core::domain::Remote>,
    /// Paging: page size, ceiling, lazy on/off (shared with the terminal UI).
    lazy: LazyLog,
    /// The hidden and soloed refs, as the Refs sidebar edits them.
    hidden: HashSet<String>,
    solo: HashSet<String>,
    /// `ui.graph_show_stashes` as the graph was last laid out with (a change lays it out again).
    stash_setting: bool,
    /// What the hidden set means to the daemon's walk.
    filter: RefFilter,
    total: load::CommitCount,
    count_method: CommitCountMethod,
    last_ms: u128,
    /// Bumped by every reload so a layout computed for an older list is dropped.
    generation: u64,
    _subs: Vec<Subscription>,
    _load: Option<Task<()>>,
    /// The row a reveal brought into view, highlighted for [`FLASH_FOR`] (the terminal UI's
    /// `RevealState::flash`), and the timer that ends it.
    flash: Option<usize>,
    /// The commit form's summary as typed: the WIP row shows it in place of `// WIP` (the terminal UI's
    /// `wip_message_line`, whose field is the composer's summary).
    wip_summary: String,
    _flash: Option<Task<()>>,
    /// The first load has landed: until then the Log says it is loading, since `load_started`
    /// (`notice.rs`).
    loaded_once: bool,
    load_started: std::time::Instant,
    /// Why the newest load could not read the history (the daemon's own message).
    load_error: Option<String>,
    /// The timer that moves the loading dots on.
    _dots: Option<Task<()>>,
    /// The page fetch in flight: its own slot, so a page never cancels a reload.
    _page: Option<Task<()>>,
    /// A reload is in flight: no page is asked for the list it is replacing.
    reloading: bool,
    /// The commits were dropped while the tab is out of sight (`cool.rs`), with the selected row's
    /// identity; `None` while they are held.
    cold: Option<Option<data::RowKey>>,
    _layout: Option<Task<()>>,
    /// How the loads that reached the panel were read (see [`LogPanel::load_counts`]).
    counts: LoadCounts,
    /// The columns chooser, while it is open (`chooser.rs`).
    chooser: Option<chooser::Chooser>,
    /// The author filter popup, while it is open (`author_popup.rs`), and where its funnel was painted.
    author_popup: Option<author_popup::AuthorPopup>,
    funnel_at: author_popup::FunnelAt,
    /// The chooser's target and cursor across a box flip (the chooser opens again where it was).
    chooser_kept: Option<(Option<order::LogColumn>, usize)>,
    /// The inline name box, while a new branch or tag is named in the Ref column (`inline_name.rs`).
    inline_name: Option<inline_name::InlineName>,
    /// The WIP row's Message cell, a field holding the commit form's summary (`wip_field.rs`).
    wip_field: wip_field::WipField,
}

/// The status line's commit count: `500 commits`, `500 / 48213` or `500 / ...` while it is counted.
pub fn commit_count_text(loaded: usize, total: TotalShown) -> String {
    match total {
        TotalShown::Whole => msg::footer::commit_count(loaded as u64),
        TotalShown::Counting => msg::footer::commit_total_pending(loaded),
        TotalShown::Of(t) => msg::footer::commit_total(t, loaded),
    }
}

/// The log settings of the common config (`config.toml`).
fn load_settings(cx: &gpui_kit::App) -> (LogLoadSettings, CommitCountMethod) {
    let config = crate::prefs::PrefsStore::get(cx).common();
    (
        LogLoadSettings::from_config(&config.general),
        config.log.commit_count,
    )
}

/// How much of the lane colour a row's band keeps (the terminal UI's levels), `None` with the tints off.
fn tint_share(store: &crate::prefs::PrefsStore) -> Option<f32> {
    use gitpoulpi_config::{GraphLaneBackground, GraphRowTintStrength as S};
    let (background, strength) = store.row_tints();
    (background == GraphLaneBackground::RowTint).then_some(match strength {
        S::Strong => 0.22,
        S::Medium => 0.14,
        S::Subtle => 0.09,
    })
}

impl EventEmitter<LogEvent> for LogPanel {}

impl LogPanel {
    /// The settings files changed: the column widths and the date patterns are taken again.
    pub fn settings_changed(&mut self, cx: &mut Context<Self>) {
        self.take_stored_widths(cx);
        self.columns.read_layout(cx);
        let stashes = crate::prefs::PrefsStore::get(cx).ui().graph_show_stashes;
        if stashes != self.stash_setting {
            self.stash_setting = stashes;
            self.relayout(cx);
        }
        cx.notify();
    }

    pub fn new(backend: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::unloaded(backend, window, cx);
        this.reload(cx);
        this
    }

    /// A Log that reads nothing yet: the window feeds it the link's first refresh (`LogPanel::load_first`),
    /// or reads it the ordinary way (`LogPanel::reload`) when that cannot stand in.
    pub fn new_awaiting_first_load(
        backend: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::unloaded(backend, window, cx)
    }

    fn unloaded(backend: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (search, subs) = SearchState::new(window, cx);
        let columns = ColumnState::for_repo(&backend.repo_root().to_string_lossy(), cx);
        let root = backend.repo_root();
        let (hidden, solo) = gitpoulpi_app::refs_tree::load_ref_visibility(&root);
        let (settings, count_method) = load_settings(cx);
        let this = Self {
            backend,
            data: LogData::default(),
            refs_real: Arc::default(),
            selected: 0,
            marks: LogSelection::default(),
            marked_rows: Arc::default(),
            swapped: false,
            pill: None,
            pill_ix: None,
            ref_popup: None,
            ref_popup_closed: None,
            ref_popup_bounds: Default::default(),
            ref_cells: Default::default(),
            list_bounds: Default::default(),
            hovered_row: None,
            menu: None,
            _menu_sub: None,
            acting: None,
            scroll: UniformListScrollHandle::new(),
            columns,
            stats: stats::Stats::default(),
            search,
            chooser: None,
            author_popup: None,
            funnel_at: Default::default(),
            chooser_kept: None,
            inline_name: None,
            authors: authors::load(&root),
            focus: cx.focus_handle(),
            remotes: Vec::new(),
            pictures: Arc::new(pictures::Pictures::new(
                cx.try_global::<pictures::AvatarSetup>().cloned(),
                pictures::Pictures::shared_cache_dir(crate::prefs::PrefsStore::get(cx).paths()),
                &crate::prefs::PrefsStore::get(cx).common().integrations,
            )),
            lazy: LazyLog::new(settings),
            filter: gitpoulpi_app::graph::walk_filter(&hidden, &solo),
            hidden,
            solo,
            stash_setting: crate::prefs::PrefsStore::get(cx).ui().graph_show_stashes,
            total: load::CommitCount::default(),
            count_method,
            last_ms: 0,
            generation: 0,
            _subs: subs,
            _load: None,
            flash: None,
            _flash: None,
            wip_summary: String::new(),
            wip_field: wip_field::WipField::new(window, cx),
            loaded_once: false,
            load_started: std::time::Instant::now(),
            load_error: None,
            _dots: None,
            _page: None,
            reloading: false,
            cold: None,
            _layout: None,
            counts: LoadCounts::default(),
        };
        this
    }

    /// The window's pictures, with the settings read now (`ui.avatar_sources`).
    fn sync_pictures(&self, cx: &App) -> Arc<pictures::Pictures> {
        self.pictures
            .set_sources(crate::prefs::PrefsStore::get(cx).common().ui.avatar_sources);
        self.pictures.clone()
    }

    /// The authors' pictures: what the Log draws and what the tests look at.
    pub fn pictures(&self) -> Arc<pictures::Pictures> {
        self.pictures.clone()
    }

    fn repo_key(&self) -> String {
        self.backend.repo_root().to_string_lossy().into_owned()
    }

    fn palette_len(cx: &App) -> usize {
        cx.global::<Skin>().lanes.len()
    }

    /// Number of commits held (stash and WIP rows excluded).
    pub fn loaded_commits(&self) -> usize {
        self.data.nodes.len()
    }

    /// Whether the held list has the commit `oid`.
    pub fn holds_commit(&self, oid: gitpoulpi_core::domain::Oid) -> bool {
        self.data.nodes.iter().any(|n| n.id == oid)
    }

    /// What the status line says about the total (`Whole`, `Counting` or `Of(total)`).
    pub fn commit_total(&self) -> TotalShown {
        self.total
            .shown(self.data.held.len(), self.lazy.is_exhausted())
    }

    /// Whether the whole history is held (the walk was read to its root).
    pub fn is_exhausted(&self) -> bool {
        self.lazy.is_exhausted()
    }

    /// Whether the first row is the working changes.
    pub fn has_wip_row(&self) -> bool {
        matches!(self.data.key_at(0), Some(data::RowKey::Wip))
    }

    /// The display row of the first stash row, if the Log shows one.
    pub fn stash_row(&self) -> Option<usize> {
        (0..self.data.entry_count())
            .find(|ix| matches!(self.data.key_at(*ix), Some(data::RowKey::Stash(..))))
    }

    /// The display rows that are commits (not the working changes nor a stash), in order: what the commit
    /// column beside a file's view lists, as the terminal UI's does.
    pub fn commit_rows(&self) -> Vec<usize> {
        self.data
            .layout
            .entries()
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, crate::graph::Entry::Commit(_)))
            .map(|(ix, _)| ix)
            .collect()
    }

    /// How many times [`LogPanel::graph`] copied the loaded commits, in this process (tests).
    pub fn graph_copies() -> u64 {
        GRAPH_COPIES.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The selected row.
    pub fn selected_row(&self) -> usize {
        self.selected
    }

    /// The commits the Log has loaded, as the graph the shared rules read. A copy of every loaded commit:
    /// counted ([`LogPanel::graph_copies`]) so a path that runs often (a link wake) is kept off it.
    pub fn graph(&self) -> gitpoulpi_core::domain::CommitGraph {
        GRAPH_COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        gitpoulpi_core::domain::CommitGraph {
            nodes: self.data.nodes.as_ref().clone(),
        }
    }

    /// The commit of the selected row (`None` on the WIP, a stash or an empty Log).
    pub fn selected_commit(&self) -> Option<Oid> {
        if let Some(oid) = self.acting {
            return Some(oid);
        }
        match self.data.key_at(self.selected)? {
            data::RowKey::Commit(oid) => Some(oid),
            _ => None,
        }
    }

    /// The first parent of a loaded commit.
    pub fn first_parent_of(&self, oid: Oid) -> Option<Oid> {
        self.data
            .nodes
            .iter()
            .find(|n| n.id == oid)
            .and_then(|n| n.parents.first().copied())
    }

    /// The full message of the selected commit.
    pub fn selected_message(&self) -> Option<String> {
        let oid = self.selected_commit()?;
        self.data
            .nodes
            .iter()
            .find(|n| n.id == oid)
            .map(|n| n.message.clone())
    }

    /// Number of rows shown, WIP and stash rows included.
    /// The search field's hint (it follows the interface language).
    pub fn search_hint(&self, cx: &App) -> String {
        self.search
            .input
            .read(cx)
            .presentation()
            .placeholder()
            .to_string()
    }

    pub fn row_count(&self) -> usize {
        self.data.entry_count()
    }

    /// The graph cells of row `ix` as they are painted (tests).
    pub fn row_graphic(&self, ix: usize) -> Option<crate::graph::RowGraphic> {
        let entry = *self.data.layout.entries().get(ix)?;
        self.data.layout.graphic(entry)
    }

    /// The row tint of row `ix` inside its Graph cell (band and edge bar), as the row draws it.
    pub fn row_band(&self, ix: usize, cx: &App) -> Option<rows::Tint> {
        let skin = cx.global::<Skin>();
        let palette = crate::graph::Palette {
            lanes: skin.lanes.clone(),
            wip: skin.wip,
            stash: skin.stash,
        };
        let entry = *self.data.layout.entries().get(ix)?;
        let graphic = self.data.layout.graphic(entry);
        rows::band_of(
            tint_share(crate::prefs::PrefsStore::get(cx)),
            graphic.as_ref(),
            &palette,
            self.columns.layout().graph_w,
        )
    }

    /// The column widths drawn for the pane as last measured.
    /// The preferred widths (before the pane squeezes them), at 100 % zoom.
    pub fn column_prefs(&self) -> crate::prefs::ColumnWidths {
        self.columns.widths
    }

    /// Sets the preferred widths for this frame only, not stored (tests: widths that end between device
    /// pixels, which no drag gives since a dragged edge lands on a device pixel).
    pub fn set_column_prefs(&mut self, widths: crate::prefs::ColumnWidths, cx: &mut Context<Self>) {
        self.columns.widths = widths;
        cx.notify();
    }

    pub fn column_layout(&self) -> crate::prefs::ColumnLayout {
        self.columns.layout()
    }

    /// Whether a column edge or a header is held (a resize or a carry in flight, started or not).
    pub fn column_gesture_held(&self) -> bool {
        self.columns.dragging()
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.select_row(ix, true, cx);
    }

    /// Moves the cursor to row `ix`; `tell` false keeps the right pane where it is (the terminal UI's
    /// inline name box selects its commit's row in the Log only: the pane beside it does not follow).
    pub(super) fn select_row(&mut self, ix: usize, tell: bool, cx: &mut Context<Self>) {
        let total = self.data.entry_count();
        if total == 0 {
            return;
        }
        let ix = ix.min(total - 1);
        self.selected = ix;
        if self
            .pill
            .as_ref()
            .is_some_and(|(oid, _)| self.data.key_at(ix) != Some(data::RowKey::Commit(*oid)))
        {
            self.pill = None;
            self.pill_ix = None;
        }
        self.ref_popup = None;
        self.drop_marks();
        self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        if let Some(sel) = self.data.selection_at(ix).filter(|_| tell) {
            cx.emit(LogEvent::Selected(sel));
        }
        cx.notify();
    }

    /// The display row of a commit, if it is loaded.
    pub fn row_of(&self, oid: Oid) -> Option<usize> {
        self.data.position_of(oid)
    }

    /// How many rows are selected next to the cursor.
    pub fn marked_count(&self) -> usize {
        self.marks.len()
    }

    /// The open commit menu, if any.
    pub fn menu(&self) -> Option<&Entity<menu::CommitMenu>> {
        self.menu.as_ref()
    }

    /// Reveals the loaded commit whose id starts with `prefix`; `false` (and it says so) when the Log
    /// has no such commit (the terminal's `DialogEffect::ShowCommitPrefix`).
    pub fn show_commit_prefix(&mut self, prefix: &str, cx: &mut Context<Self>) -> bool {
        match self.data.oid_with_prefix(prefix) {
            Some(oid) if self.data.position_of(oid).is_some() => {
                self.select_oid(oid, cx);
                true
            }
            _ => {
                let short: String = prefix.chars().take(8).collect();
                self.say(msg::input::not_in_loaded_log(short), cx);
                false
            }
        }
    }

    /// Reveal in graph (the terminal UI's `ref_reveal`): scrolls the Log to the row of `oid` (a commit, or
    /// a stash's own row) and flashes it, leaving the selection where it is. A commit not loaded is said
    /// in the status line.
    pub fn reveal_oid(&mut self, oid: Oid, cx: &mut Context<Self>) {
        let row = self
            .data
            .position_of(oid)
            .or_else(|| self.data.stash_row_of(oid));
        let Some(row) = row else {
            self.say(
                msg::menu_log::not_loaded(crate::daemon::commit_ops::short(oid)),
                cx,
            );
            return;
        };
        self.scroll.scroll_to_item(row, ScrollStrategy::Center);
        self.flash = Some(row);
        self._flash = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH_FOR).await;
            let _ = this.update(cx, |this, cx| {
                this.flash = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The row a reveal is flashing, if any.
    pub fn flashing(&self) -> Option<usize> {
        self.flash
    }

    /// Where the rows' list was last drawn (the perf bench points the mouse there: a release build
    /// records no `debug_selector`).
    pub fn list_bounds(&self) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
        self.list_bounds.get()
    }

    pub fn select_oid(&mut self, oid: Oid, cx: &mut Context<Self>) {
        match self.data.position_of(oid) {
            Some(ix) => self.select(ix, cx),
            None => self.say(
                msg::menu_log::not_loaded(crate::daemon::commit_ops::short(oid)),
                cx,
            ),
        }
    }
}

impl Focusable for LogPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for LogPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The column edges are snapped to this window's device pixels (`ColumnState::layout`).
        crate::util::render_count::note(crate::util::render_count::Pane::Log);
        crate::zoom::sync_device(window);
        self.fit_defaults(window, cx);
        let skin = cx.global::<Skin>().clone();
        let total = self.data.entry_count();
        let layout = self.columns.layout();

        let rows = self.rows_context(
            cx.entity().downgrade(),
            layout,
            self.columns.drawn(),
            self.columns
                .content_width()
                .map(|w| (w, self.columns.hscroll())),
            None,
            cx,
        );
        let mut rows = rows;
        rows.wip = Some(self.wip_field_cell(window, cx));
        // The Ref cells are noted again as the rows paint: a row scrolled away leaves none behind.
        self.ref_cells.borrow_mut().clear();
        rows.ref_cells = Some(self.ref_cells.clone());
        rows.expanded = self.ref_popup.as_ref().map(|p| (p.commit, p.shown));
        rows.hovered = self.hovered_row;
        rows.changes_w = self.columns.changes_width();
        let list = uniform_list("log-rows", total, move |range, _window, cx| {
            rows.render(range, cx)
        })
        .size_full()
        .track_scroll(&self.scroll);

        let focus_ring = self.focus.is_focused(window);
        v_flex()
            .size_full()
            .key_context(if self.ref_popup.is_some() {
                "GpLog GpLogRefPopup"
            } else {
                CONTEXT
            })
            .track_focus(&self.focus)
            // A popup a carried ref opened closes once the drag has left its chip and itself.
            .on_drag_move::<crate::panels::refs::DraggedRef>(cx.listener(
                |this, ev: &gpui_kit::DragMoveEvent<crate::panels::refs::DraggedRef>, _, cx| {
                    this.drag_moved(ev.event.position, cx)
                },
            ))
            .on_action(cx.listener(|this, _: &ref_popup::OpenRefPopup, _, cx| {
                this.open_ref_popup_selected(cx)
            }))
            .on_action(
                cx.listener(|this, _: &ref_popup::PopupUp, _, cx| this.move_ref_popup(-1, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ref_popup::PopupDown, _, cx| this.move_ref_popup(1, cx)),
            )
            .on_action(cx.listener(|this, _: &ref_popup::PopupRun, window, cx| {
                this.run_ref_popup(window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &ref_popup::PopupClose, _, cx| this.close_ref_popup(cx)),
            )
            .on_action(cx.listener(|this, _: &RowUp, _, cx| {
                let n = crate::commands::count::take(cx);
                this.step_rows(-n, false, cx)
            }))
            .on_action(cx.listener(|this, _: &RowDown, _, cx| {
                let n = crate::commands::count::take(cx);
                this.step_rows(n, false, cx)
            }))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| {
                let n = crate::commands::count::take(cx);
                this.step_rows(-n, true, cx)
            }))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| {
                let n = crate::commands::count::take(cx);
                this.step_rows(n, true, cx)
            }))
            .on_action(cx.listener(|this, _: &RowHome, _, cx| this.jump_rows(false, cx)))
            .on_action(cx.listener(|this, _: &RowEnd, _, cx| this.jump_rows(true, cx)))
            .on_action(cx.listener(|this, _: &CloseSearch, window, cx| {
                if this.cancel_header_drag(cx) {
                    return;
                }
                if this.search.open {
                    this.close_search(window, cx);
                } else if !this.marks.is_empty() {
                    this.clear_marks(cx);
                } else if this.pill_ix.is_some() {
                    this.clear_pill_cursor(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleMark, _, cx| this.toggle_mark(cx)))
            .on_action(cx.listener(|this, _: &ExtendUp, _, cx| this.extend_by(-1, cx)))
            .on_action(cx.listener(|this, _: &ExtendDown, _, cx| this.extend_by(1, cx)))
            .on_action(cx.listener(|this, _: &NextPill, _, cx| this.step_pill(true, cx)))
            .on_action(cx.listener(|this, _: &PrevPill, _, cx| this.step_pill(false, cx)))
            // No frame: the table takes the centre whole, the pane dividers are its only edges. The
            // keyboard lights those edges (`util::focus_mark`).
            .relative()
            // While a column edge or a header is held, the pointer is followed window-wide.
            .when(self.columns.dragging(), |d| d.child(self.drag_tracker(cx)))
            // The header and the list in one box, so the column edges' grab bands run over both.
            .child(
                gpui_kit::component::v_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    // A sideways wheel, or Shift + the wheel, over the header or the rows scrolls the columns.
                    .child(self.wheel_catcher(cx))
                    .child(self.header(&skin, cx))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            // Where the list is drawn: a hover popup stays while the pointer is on its row.
                            .child({
                                let at = self.list_bounds.clone();
                                gpui_kit::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full()
                            })
                            .child(list)
                            .child(Scrollbar::vertical(&self.scroll))
                            .child(self.side_bar())
                            .children(self.notice_overlay(&skin, cx)),
                    )
                    .children(self.edge_grips(&skin, cx)),
            )
            // With the keyboard, the lines around the Log light up (`util::focus_mark`); nothing is drawn
            // over the Log itself.
            .when(focus_ring, |d| {
                d.child(crate::util::focus_mark::area("log"))
            })
            // The find bar, floating over the top of the Log (`search_bar`): drawn after the header and the
            // rows, so it is on top of them.
            .when(self.search.open, |d| d.child(self.search_bar(&skin, cx)))
            .children(self.menu.clone())
            .children(self.ref_popup_overlay(&skin, cx))
            .children(self.chooser_overlay(&skin, cx))
            .children(self.author_popup_overlay(&skin, window, cx))
    }
}

impl LogPanel {
    /// The commit form's summary changed: the WIP row and its field follow it.
    pub fn set_wip_summary(
        &mut self,
        summary: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.wip_summary != summary {
            self.wip_summary = summary;
            cx.notify();
        }
        self.copy_into_wip_field(window, cx);
    }

    /// What the WIP row's message shows: the typed summary, else `// WIP`.
    pub fn wip_text(&self) -> &str {
        if self.wip_summary.is_empty() {
            crate::strings::WIP_PLACEHOLDER
        } else {
            &self.wip_summary
        }
    }

    /// What the rows of a list of this Log need, for the Log's own list (`None`) and for the
    /// commit column's (its focus handle: the same rows with that column's own widths and parts, and a menu that
    /// adds the column's rows).
    fn rows_context(
        &self,
        me: gpui_kit::WeakEntity<LogPanel>,
        layout: crate::prefs::ColumnLayout,
        order: Vec<order::LogColumn>,
        content: Option<(f32, f32)>,
        in_column: Option<FocusHandle>,
        cx: &App,
    ) -> rows::RowsContext {
        let skin = cx.global::<Skin>();
        rows::RowsContext {
            me,
            data: self.data.clone(),
            selected: self.selected,
            layout,
            content,
            palette: Palette {
                lanes: skin.lanes.clone(),
                wip: skin.wip,
                stash: skin.stash,
            },
            pill_cursor: self.pill_cursor(),
            stats: self.stats.held.clone(),
            marked: self.marked_rows.clone(),
            matches: self.search.match_set(),
            query_active: self.search.active() || self.author_filter_on(),
            more: !self.lazy.is_exhausted() && !self.lazy.is_at_ceiling(),
            total: self.data.entry_count(),
            dates: crate::prefs::PrefsStore::get(cx).dates().clone(),
            tint: tint_share(crate::prefs::PrefsStore::get(cx)),
            wip_counts_in_message: crate::prefs::PrefsStore::get(cx)
                .ui()
                .log_wip_counts_in_message,
            wip_summary: self.wip_summary.clone(),
            wip: None,
            avatars: avatar::placement(crate::prefs::PrefsStore::get(cx).ui()),
            avatar_fallback: crate::prefs::PrefsStore::get(cx).ui().avatar_fallback,
            node_style: crate::prefs::PrefsStore::get(cx).ui().log_node_style,
            commit_style: crate::prefs::PrefsStore::get(cx).ui().log_commit_style,
            author_tooltip_avatar: crate::prefs::PrefsStore::get(cx).ui().author_tooltip_avatar,
            pictures: self.sync_pictures(cx),
            inline: self.inline_cell(),
            connector: gitpoulpi_app::graph::ref_connector_applies(
                crate::prefs::PrefsStore::get(cx).ui().ref_connector,
                &order,
            ),
            ghost_ref: crate::prefs::PrefsStore::get(cx).ui().graph_ghost_ref,
            flash: self.flash.filter(|_| in_column.is_none()),
            hovered: None,
            ref_cells: None,
            expanded: None,
            changes_w: crate::zoom::scale(CHANGES_W),
            order,
            in_column,
        }
    }

    /// The rows of the commit column's list: this Log's own rows (same commits, order, lanes and
    /// selection; a click picks the Log's selection) laid out with the column's widths and parts.
    pub(crate) fn column_rows(
        &self,
        me: gpui_kit::WeakEntity<LogPanel>,
        layout: crate::prefs::ColumnLayout,
        order: Vec<order::LogColumn>,
        content: Option<(f32, f32)>,
        focus: FocusHandle,
        cx: &App,
    ) -> impl Fn(std::ops::Range<usize>, &mut Window, &mut App) -> Vec<gpui_kit::AnyElement> + 'static
    {
        let rows = self.rows_context(me, layout, order, content, Some(focus), cx);
        move |range, _window, cx| rows.render(range, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commit_count_reads_like_the_terminal_uis() {
        assert_eq!(
            commit_count_text(500, TotalShown::Of(48213)),
            msg::footer::commit_total(48213, 500)
        );
        assert_eq!(
            commit_count_text(500, TotalShown::Counting),
            msg::footer::commit_total_pending(500)
        );
        assert_eq!(
            commit_count_text(2500, TotalShown::Whole),
            msg::footer::commit_count(2500)
        );
        assert_ne!(
            commit_count_text(500, TotalShown::Of(48213)),
            commit_count_text(500, TotalShown::Counting)
        );
    }
}
