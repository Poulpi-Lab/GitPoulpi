//! The centre pane when a file is open: GitPoulpi swaps the Log for the diff of the clicked file
//! (Esc goes back).
//!
//! What the rows are (which hunks the whitespace toggle keeps, line numbers, Split pairing, changed
//! words, the binary notice and the LFS card) is the shared `gitpoulpi_app::diff` model (`rows`); this
//! file is the desktop's own layout: a virtualised list (`gpui::list`, so a huge diff paints only the
//! rows in view), word wrap with the line numbers kept in their own column, or one line per row with a
//! horizontal scroll, and the theme's diff colours.

mod agent;
mod conflict_card;
mod gap;
pub mod menu;
mod minimap;
mod paint;
pub mod review;
mod rows;
pub use rows::{WS_EOL, WS_SPACE, WS_TAB};
pub mod ruler;
mod scroll;
mod select;
mod source;
mod stage;
pub(crate) mod syntax;

use crate::zoom::zpx;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

pub use agent::Band;
use gitpoulpi_core::domain::FileDiff;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    h_flex,
    scroll::{Scrollbar, ScrollbarMode},
    spinner::Spinner,
    v_flex, Icon,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    actions, div, list, px, AnyElement, App, AppContext as _, Context, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyBinding, ListAlignment, ListOffset,
    ListState, ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, Subscription, Task, Window,
};
use paint::{char_width, Paint};
use rows::{Opts, Rows};
pub use select::{CopyWhat, TextSel};
pub use stage::{DiffSource, PartRequest};

use crate::theme::Skin;

actions!(
    gp_diff,
    [
        CloseDiff,
        CursorUp,
        CursorDown,
        PageUp,
        PageDown,
        CursorTop,
        CursorBottom,
        ScrollLeft,
        ScrollRight,
        ExtendUp,
        ExtendDown
    ]
);

/// Key context of the pane. Escape (the palette's close key) and the terminal UI's own movement keys are bound
/// here: the cursor row (arrows, `j` / `k`, page keys, Home / End) and the sideways scroll (`h` / `l`, Left /
/// Right). The registry's diff keys (`n`, `p`, `m`, `w`, `s`, `q`) are resolved by the shared keymap and run
/// through `commands::run`.
const CONTEXT: &str = "GpDiffPane";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseDiff, Some(CONTEXT)),
        // The cursor row (the hunk and lines a stage acts on); `j` / `k` are the terminal UI's spelling.
        KeyBinding::new("up", CursorUp, Some(CONTEXT)),
        KeyBinding::new("k", CursorUp, Some(CONTEXT)),
        KeyBinding::new("down", CursorDown, Some(CONTEXT)),
        KeyBinding::new("j", CursorDown, Some(CONTEXT)),
        KeyBinding::new("pageup", PageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", PageDown, Some(CONTEXT)),
        KeyBinding::new("home", CursorTop, Some(CONTEXT)),
        KeyBinding::new("end", CursorBottom, Some(CONTEXT)),
        KeyBinding::new("left", ScrollLeft, Some(CONTEXT)),
        KeyBinding::new("h", ScrollLeft, Some(CONTEXT)),
        KeyBinding::new("right", ScrollRight, Some(CONTEXT)),
        KeyBinding::new("l", ScrollRight, Some(CONTEXT)),
        KeyBinding::new("shift-up", ExtendUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", ExtendDown, Some(CONTEXT)),
    ]);
}

pub enum DiffPaneEvent {
    Close,
    /// The cross over the diff inside the File History: back to the graph.
    CloseToGraph,
    /// The rows were built again (a file, a layout or a toggle changed): a host that hangs notes on lines
    /// places them again.
    Rebuilt,
    /// Stage, unstage or discard a hunk or some lines: the window carries it out.
    Part(PartRequest),
    /// A line for the status line (why a request did nothing).
    Say(String),
    /// The conflicted file's card (or its Enter key) asked for the merge editor.
    MergeEditor,
    /// The hunk menu of `row` was asked for (right click) at `at`: the window shows it.
    Menu {
        row: usize,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A read the pane needs (the file's whole text, or its two sides for another encoding): the window
    /// sends it to the link and hands the answer back to [`DiffPane::offer`].
    Read(gitpoulpi_link::FileInsightRequest),
    /// The whole-file layout needs `path`'s new side at `at`, and the owner reads the files
    /// ([`DiffPane::read_whole_from_owner`]): it answers through [`DiffPane::give_whole`].
    WantWhole {
        at: String,
        path: String,
    },
    /// A chosen encoding needs both sides of `path` (its new side at `at`) read in `charset`, and the owner
    /// reads the files: it answers through [`DiffPane::give_recoded`].
    WantRecoded {
        at: String,
        path: String,
        charset: gitpoulpi_core::textconv::Charset,
    },
}

/// Height of one text row.
const LINE_H: f32 = 18.0;
/// Text size of the diff.
const TEXT_PX: f32 = 12.0;
/// The row and text sizes at the window's zoom.
fn line_h() -> f32 {
    // The Code font's size scales the row with the text (`fonts::code_scale`).
    crate::zoom::scale((LINE_H * crate::fonts::code_scale()).round())
}
fn text_px() -> f32 {
    crate::zoom::scale(TEXT_PX * crate::fonts::code_scale())
}

/// Makes row `k` of a [`Trailer`].
pub type TrailerRow = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// What follows the last row of the file: `count` rows, each made by `render`.
#[derive(Clone)]
pub struct Trailer {
    pub count: usize,
    pub render: TrailerRow,
}

/// Notes the host hangs under the lines they are about (the review's threads, pending comments and
/// suggestions, drawn under their line like the terminal UI's annotation rows): `anchors[k]` is the side and
/// number of the line note `k` sits under, `render` makes note `k`'s card. A note whose line is not in the
/// rows shown is not drawn (the host lists it after the hunks, [`Trailer`]).
#[derive(Clone)]
pub struct InlineNotes {
    pub anchors: Vec<(gitpoulpi_hosting::DiffSide, u32)>,
    pub render: TrailerRow,
}

/// What one item of the pane's list is.
enum Item {
    /// Row `r` of the file.
    Row(usize),
    /// The `j`th placed note (in `inline_at`).
    Note(usize),
}

/// Which item of the list is item `ix`, given where the notes sit (`(row, note)` by row).
fn locate(at: &[(usize, usize)], ix: usize) -> Item {
    // Entry `j` is the item right after its row: after `row + 1` rows and `j` earlier notes.
    for (j, (row, _)) in at.iter().enumerate() {
        let pos = row + 1 + j;
        if ix == pos {
            return Item::Note(j);
        }
        if ix < pos {
            return Item::Row(ix - j);
        }
    }
    Item::Row(ix - at.len())
}

/// A whole file as its owner read it, or why it could not be read.
type OwnerText = Result<Arc<Vec<String>>, String>;
/// `(at, path, encoding)` of a file the owner reads again in another encoding.
type RecodeKey = (String, String, gitpoulpi_core::textconv::Charset);
/// A file read again in another encoding by its owner: its diff and new side, or why it could not be.
type OwnerRecoded = Result<(FileDiff, Arc<Vec<String>>), String>;

pub struct DiffPane {
    files: Arc<Vec<FileDiff>>,
    selected: usize,
    opts: Opts,
    wrap: bool,
    /// What the settings said last (`diff_layout`, the two whitespace toggles, `diff_word_wrap`).
    defaults: Opts,
    wrap_default: bool,
    rows: Arc<Rows>,
    list: ListState,
    hscroll: ScrollHandle,
    loading: bool,
    revision: u64,
    source: DiffSource,
    /// The row the keyboard is on, and where a line selection started (`v`).
    cursor: usize,
    anchor: Option<usize>,
    /// The rows the open hunk menu acts on (`menu.rs`).
    menu_rows: Option<(usize, usize)>,
    /// The file is conflicted: a card offers the merge editor in place of its diff (`conflict_card.rs`).
    conflicted: bool,
    /// Set by a refresh after a stage: the cursor row to restore once the rows are rebuilt.
    keep_cursor: Option<usize>,
    /// The file on show left this half of the working-tree diff (its last hunk was staged or unstaged):
    /// the view stays on it and says nothing is left, as the terminal UI's ("nothing left to show here").
    gone: Option<std::path::PathBuf>,
    /// The row the pointer is on: its hunk shows the hunk's buttons, a changed row its own (`paint.rs`).
    hovered: Option<usize>,
    /// The mouse text selection (`select.rs`) and whether the button is down.
    text_sel: Option<TextSel>,
    selecting: bool,
    /// The row a press went down on, while the button is held: a drag from it selects lines.
    line_drag: Option<usize>,
    /// Where the body was painted, the monospace cell width and the widest content, for mapping the
    /// pointer to a text column.
    body_bounds: Rc<Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    cell_w: Rc<Cell<f32>>,
    /// The commit (or the comparison's ends) the diff is about, for reads of the file's sides.
    commit: Option<gitpoulpi_core::domain::Oid>,
    compare: Option<gitpoulpi_core::domain::DiffTarget>,
    /// The encoding the file is read in (`None` is Auto-detect), and whether that read is still out.
    encoding: Option<gitpoulpi_core::textconv::Charset>,
    reading: bool,
    /// The whole-file layout's new side: what was asked, the text that came, the diff it was asked for.
    full_key: Option<gitpoulpi_link::FileInsightRequest>,
    full_lines: Option<Arc<Vec<String>>>,
    full_diff: Option<FileDiff>,
    /// Why the link could not read `full_key`'s text (the hunks stay, under a notice).
    full_failed: Option<String>,
    /// The notice over the rows: the whole file on its way, or why it cannot be read (the terminal UI's
    /// `with_notice_on_top`). Set each time the rows are built.
    top_note: Option<String>,
    /// The whole-file layout's new sides when the owner reads them (`source.rs`): where they are read,
    /// what came (or why it did not), what was asked.
    owner_at: Option<String>,
    owner_held: std::collections::HashMap<(String, String), OwnerText>,
    owner_asked: std::collections::HashSet<(String, String)>,
    /// The files the owner read again in a chosen encoding: what came (or why not), what was asked.
    owner_recoded: std::collections::HashMap<RecodeKey, OwnerRecoded>,
    owner_recode_asked: std::collections::HashSet<RecodeKey>,
    /// Where the minimap was painted, and whether the button is down on it (`minimap.rs`).
    minimap_at: minimap::Placed,
    minimap_cache: Rc<minimap::Cache>,
    /// Where the body (the text and the minimap) was painted: the minimap needs room for itself.
    outer_bounds: Rc<Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    minimap_drag: bool,
    /// The changed rows the scrollbar's overview ruler marks (`ruler.rs`).
    ruler_cache: ruler::Cache,
    /// The band an agent tinted.
    agent_band: Option<Band>,
    focus: FocusHandle,
    /// Shown inside the File History: the History has the close control and the file buttons.
    embedded: bool,
    /// Inside the File History, the pane still carries its path and a close cross over it, as the
    /// terminal UI's diff frame does there (`set_history_title`).
    history_title: bool,
    /// The bar's toggles are saved in `desktop.toml` (the window's diff); a pane of its own (the review's,
    /// the safety list's) keeps them to itself, as the terminal UI's review keeps its own `diff_opts`.
    keeps_choices: bool,
    /// Rows after the file's last row, supplied by the host (the review's notes that have no line:
    /// the terminal draws them in the diff's own row list, after the hunks).
    trailer: Option<Trailer>,
    /// Notes drawn under their line, and where each one landed: `(row, note)` by row.
    inline: Option<InlineNotes>,
    inline_at: Vec<(usize, usize)>,
    /// Drawn inside a host's box (the review, the Lost and found): a margin from that box's frame.
    bare: bool,
    /// The File History step this diff is showing, timed until its rows are painted (`util/step_timer.rs`).
    step: Option<crate::util::step_timer::StepTimer>,
    _task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<DiffPaneEvent> for DiffPane {}

impl DiffPane {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ui = crate::prefs::PrefsStore::get(cx).ui();
        Self {
            files: Arc::default(),
            selected: 0,
            opts: Opts::of(ui),
            wrap: ui.diff_word_wrap,
            defaults: Opts::of(ui),
            wrap_default: ui.diff_word_wrap,
            rows: Arc::default(),
            list: ListState::new(0, ListAlignment::Top, zpx(400.0)),
            hscroll: ScrollHandle::new(),
            loading: false,
            revision: 0,
            source: DiffSource::Commit,
            cursor: 0,
            anchor: None,
            menu_rows: None,
            conflicted: false,
            keep_cursor: None,
            gone: None,
            hovered: None,
            text_sel: None,
            selecting: false,
            line_drag: None,
            body_bounds: Rc::default(),
            cell_w: Rc::new(Cell::new(7.0)),
            commit: None,
            compare: None,
            encoding: None,
            reading: false,
            full_key: None,
            full_lines: None,
            full_diff: None,
            full_failed: None,
            top_note: None,
            owner_at: None,
            owner_held: Default::default(),
            owner_asked: Default::default(),
            owner_recoded: Default::default(),
            owner_recode_asked: Default::default(),
            minimap_at: Rc::default(),
            minimap_cache: Rc::default(),
            outer_bounds: Rc::default(),
            minimap_drag: false,
            ruler_cache: Default::default(),
            agent_band: None,
            focus: cx.focus_handle(),
            embedded: false,
            history_title: false,
            keeps_choices: true,
            trailer: None,
            inline: None,
            inline_at: Vec::new(),
            bare: false,
            step: None,
            _task: None,
            _subs: Vec::new(),
        }
    }

    /// The pane sits inside a box of its host: a margin from the box's frame.
    pub fn set_bare(&mut self, bare: bool, cx: &mut Context<Self>) {
        if self.bare != bare {
            self.bare = bare;
            cx.notify();
        }
    }

    /// Gives the pane rows to draw after the file's last one (or takes them away with `None`).
    pub fn set_trailer(&mut self, trailer: Option<Trailer>, cx: &mut Context<Self>) {
        let rows = self.rows.lines.len() + self.inline_at.len();
        let (old, new) = (
            self.trailer.as_ref().map_or(0, |t| t.count),
            trailer.as_ref().map_or(0, |t| t.count),
        );
        if !self.loading && old != new {
            self.list.splice(rows..rows + old, new);
        }
        self.trailer = trailer;
        cx.notify();
    }

    /// Gives the pane notes to draw under the lines they are about (or takes them away with `None`).
    pub fn set_inline(&mut self, inline: Option<InlineNotes>, cx: &mut Context<Self>) {
        let same = match (&self.inline, &inline) {
            (None, None) => true,
            (Some(a), Some(b)) => a.anchors == b.anchors,
            _ => false,
        };
        self.inline = inline;
        if !same {
            self.place_inline();
            self.reset_list();
        }
        cx.notify();
    }

    /// Where each note sits: under the first row that shows its line (the terminal UI places a note once,
    /// after the first row that carries the line).
    fn place_inline(&mut self) {
        self.inline_at.clear();
        let Some(inline) = &self.inline else { return };
        for (k, (side, line)) in inline.anchors.iter().enumerate() {
            let slot = usize::from(*side == gitpoulpi_hosting::DiffSide::New);
            let row = self
                .rows
                .meta
                .iter()
                .position(|m| !m.header && m.numbers[slot] == Some(*line));
            if let Some(row) = row {
                self.inline_at.push((row, k));
            }
        }
        self.inline_at.sort();
    }

    /// Whether the rows shown carry `line` of `side` (true while the rows are still being built: the
    /// host asks again when they are).
    pub fn shows_line(&self, side: gitpoulpi_hosting::DiffSide, line: u32) -> bool {
        if self.loading {
            return true;
        }
        let slot = usize::from(side == gitpoulpi_hosting::DiffSide::New);
        self.rows
            .meta
            .iter()
            .any(|m| !m.header && m.numbers[slot] == Some(line))
    }

    /// The items of the list: the rows, the notes under them, the trailer.
    fn item_count(&self) -> usize {
        self.rows.lines.len() + self.inline_at.len() + self.trailer.as_ref().map_or(0, |t| t.count)
    }

    /// Starts the list over for a changed set of items, on the same place.
    fn reset_list(&mut self) {
        if self.loading {
            return;
        }
        let top = self.list.logical_scroll_top();
        let n = self.item_count();
        self.list.reset(n);
        self.list.scroll_to(ListOffset {
            item_ix: top.item_ix.min(n.saturating_sub(1)),
            offset_in_item: top.offset_in_item,
        });
    }

    /// The list item that shows row `row`.
    pub(super) fn item_of_row(&self, row: usize) -> usize {
        row + self.inline_at.partition_point(|(r, _)| *r < row)
    }

    /// The row list item `ix` is, or is under.
    pub(super) fn row_of_item(&self, ix: usize) -> usize {
        match locate(&self.inline_at, ix) {
            Item::Row(r) => r,
            Item::Note(j) => self.inline_at[j].0,
        }
    }

    /// The pane is the right half of the File History (no close control and no file buttons of its own).
    pub fn set_embedded(&mut self, embedded: bool, cx: &mut Context<Self>) {
        if self.embedded != embedded {
            self.embedded = embedded;
            if !embedded {
                self.history_title = false;
            }
            cx.notify();
        }
    }

    /// A pane of its own (not the window's diff): its toggles are not saved.
    pub fn keeping_choices_to_itself(mut self) -> Self {
        self.keeps_choices = false;
        self
    }

    /// Inside the File History: the path and the close cross stay over the diff.
    pub fn set_history_title(&mut self, on: bool, cx: &mut Context<Self>) {
        self.history_title = on;
        cx.notify();
    }

    /// Shows file `ix` of `files`; the arrows and `[` / `]` move through the rest. Without a commit the
    /// file's other sides cannot be read: the whole-file layout and the encodings fall back to the hunks.
    pub fn show(
        &mut self,
        files: Arc<Vec<FileDiff>>,
        ix: usize,
        source: DiffSource,
        cx: &mut Context<Self>,
    ) {
        self.commit = None;
        self.compare = None;
        self.open(files, ix, source, cx);
    }

    fn open(
        &mut self,
        files: Arc<Vec<FileDiff>>,
        ix: usize,
        source: DiffSource,
        cx: &mut Context<Self>,
    ) {
        self.files = files;
        self.source = source;
        self.keep_cursor = None;
        self.select(ix, cx);
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.gone = None;
        self.selected = ix.min(self.files.len().saturating_sub(1));
        self.anchor = None;
        self.agent_band = None;
        // A fresh file: its pointer as the card, and the encoding it was last read in this session.
        self.opts.lfs_raw = false;
        self.encoding = self
            .files
            .get(self.selected)
            .and_then(|f| gitpoulpi_link::diff_recode::remembered(&f.path));
        self.rebuild(cx);
    }

    /// Builds the rows of the selected file off the UI thread: a diff of tens of thousands of lines
    /// must not stall a frame.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        let rev = self.revision;
        let shown = self
            .files
            .get(self.selected)
            .filter(|_| self.gone.is_none())
            .cloned();
        let Some(orig) = shown else {
            self.rows = Arc::default();
            self.inline_at.clear();
            self.list.reset(0);
            self.loading = false;
            cx.notify();
            return;
        };
        let opts = Opts {
            syntax: crate::prefs::PrefsStore::get(cx)
                .common()
                .editor
                .syntax_highlighting,
            ..self.opts
        };
        self.top_note = None;
        let (file, full) = self.resolve_source(orig, cx);
        let note = self.top_note.clone();
        // The cursor and the selection are row numbers of that layout: a new layout starts them over.
        self.anchor = None;
        self.text_sel = None;
        self.loading = true;
        self._task = Some(cx.spawn(async move |this, cx| {
            let built = cx
                .background_spawn(async move {
                    let built = rows::build_with(&file, opts, full.as_deref().map(Vec::as_slice));
                    match note {
                        Some(note) => rows::with_notice_on_top(built, note),
                        None => built,
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.revision != rev {
                    return;
                }
                this.loading = false;
                if let Some(step) = this.step.as_mut() {
                    step.built_now();
                }
                this.rows = Arc::new(built);
                this.place_inline();
                this.list.reset(this.item_count());
                cx.emit(DiffPaneEvent::Rebuilt);
                this.cursor = match this.keep_cursor.take() {
                    Some(row) => row.min(this.rows.lines.len().saturating_sub(1)),
                    None => this.home_row(),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn step(&mut self, d: isize, cx: &mut Context<Self>) {
        if self.files.is_empty() {
            return;
        }
        let ix = self
            .selected
            .saturating_add_signed(d)
            .min(self.files.len() - 1);
        self.select(ix, cx);
    }

    /// The settings files changed: the layout, hunks, whitespace and wrap defaults are taken again when one
    /// of them moved (a toggle made in this window stays until then). What is not a setting (a pointer
    /// shown raw) stays as it is.
    pub fn apply_settings(
        &mut self,
        ui: &gitpoulpi_config::DesktopUiConfig,
        cx: &mut Context<Self>,
    ) {
        let (opts, wrap) = (Opts::of(ui), ui.diff_word_wrap);
        if opts != self.defaults || wrap != self.wrap_default {
            self.defaults = opts;
            self.wrap_default = wrap;
            let opts = Opts {
                lfs_raw: self.opts.lfs_raw,
                ..opts
            };
            self.wrap = wrap;
            // A toggle of this pane saved its own choice: the rows already follow it, and building a big
            // file twice for one click doubled the wait.
            if opts != self.opts {
                self.opts = opts;
                self.rebuild(cx);
            }
            cx.notify();
        }
    }

    /// One of the bar's toggles changed: it is kept in `desktop.toml` (the terminal UI writes the same key
    /// of its own file), and the view starts over at the top (the terminal UI's `reset_position`). The
    /// write runs once this update is done: saving a setting reapplies the settings to this pane.
    pub(super) fn toggled(&mut self, key: &'static str, value: String, cx: &mut Context<Self>) {
        self.keep_cursor = Some(0);
        self.cursor = 0;
        self.anchor = None;
        self.text_sel = None;
        self.list.scroll_to(gpui_kit::ListOffset::default());
        let mut at = self.hscroll.offset();
        at.x = px(0.0);
        self.hscroll.set_offset(at);
        self.keep_choice(key, value, cx);
    }

    /// Keeps a toggle's choice in `desktop.toml`, once this update is done.
    fn keep_choice(&mut self, key: &'static str, value: String, cx: &mut Context<Self>) {
        if !self.keeps_choices {
            return;
        }
        cx.defer(move |cx| {
            let _ = crate::prefs::PrefsStore::set_setting(cx, &format!("desktop.{key}"), &value);
        });
    }

    /// `m`: Side by side or Inline.
    pub fn toggle_layout(&mut self, cx: &mut Context<Self>) {
        self.opts.split = !self.opts.split;
        let layout = if self.opts.split { "split" } else { "inline" };
        self.toggled("ui.diff_layout", layout.into(), cx);
        self.rebuild(cx);
    }

    /// `s` (WS): draw the whitespace as glyphs, or not. The rows stay as they are, so the view keeps its
    /// place (the terminal UI's WS keeps the cursor too).
    pub fn toggle_whitespace(&mut self, cx: &mut Context<Self>) {
        self.opts.glyphs = !self.opts.glyphs;
        let on = self.opts.glyphs.to_string();
        self.keep_choice("ui.diff_whitespace_glyphs", on, cx);
        cx.notify();
    }

    /// `Shift+S`, the bar's `...` menu: Ignore whitespace, folding whitespace-only changes into context.
    pub fn toggle_ignore_whitespace(&mut self, cx: &mut Context<Self>) {
        self.opts.ignore_whitespace = !self.opts.ignore_whitespace;
        let on = self.opts.ignore_whitespace.to_string();
        self.toggled("ui.diff_ignore_whitespace", on, cx);
        self.rebuild(cx);
    }

    /// `w`: word wrap, or one line per row with a horizontal scroll.
    pub fn toggle_wrap(&mut self, cx: &mut Context<Self>) {
        self.wrap = !self.wrap;
        let on = self.wrap.to_string();
        self.toggled("ui.diff_word_wrap", on, cx);
        cx.notify();
    }

    /// Left / Right: scrolls the unwrapped lines sideways by `dx` pixels (negative: left), within the
    /// content. With word wrap on there is nothing to scroll.
    pub fn scroll_x(&mut self, dx: f32, cx: &mut Context<Self>) {
        let mut at = self.hscroll.offset();
        let reach = self.hscroll.max_offset().x.as_f32();
        // The offset runs from 0 (the start of the lines) to minus the overflow.
        at.x = px((at.x.as_f32() - dx).clamp(-reach.max(0.0), 0.0));
        self.hscroll.set_offset(at);
        cx.notify();
    }

    /// The sideways scroll of the unwrapped lines, in pixels from the start.
    pub fn scrolled_x(&self) -> f32 {
        -self.hscroll.offset().x.as_f32()
    }

    /// `n` / `p`: the next or previous hunk header at the top of the pane.
    pub fn step_hunk(&mut self, forward: bool, cx: &mut Context<Self>) {
        // The terminal UI's `jump_to_hunk`: measured from the cursor while it is on screen, else from the top
        // of the view; the cursor lands on the header (so the next Space stages that hunk) and the view
        // scrolls to it; at the ends it says so.
        let top = self.top_row();
        let visible = top..top + self.page_rows() as usize;
        let from = if visible.contains(&self.cursor) {
            self.cursor
        } else {
            top
        };
        let starts = &self.rows.hunk_starts;
        let target = if forward {
            starts.iter().copied().find(|s| *s > from)
        } else {
            starts.iter().copied().rev().find(|s| *s < from)
        };
        match target {
            Some(ix) => {
                self.cursor = ix;
                self.list.scroll_to(ListOffset {
                    item_ix: self.item_of_row(ix),
                    offset_in_item: zpx(0.0),
                });
            }
            None => {
                let why = if forward {
                    gitpoulpi_i18n::msg::diff_view::NO_FURTHER_HUNK.get()
                } else {
                    gitpoulpi_i18n::msg::diff_view::FIRST_HUNK.get()
                };
                cx.emit(DiffPaneEvent::Say(why.to_string()));
            }
        }
        cx.notify();
    }

    /// The pieces of half `half` of row `row` as painted with the current theme: `(text, colour, the
    /// background it sits on)`, the code's own text (the whitespace glyphs left out: see
    /// [`Self::shown_row_pieces`]). Asking also advances the lazy syntax colours, so repeated asks converge.
    pub fn row_pieces(
        &self,
        row: usize,
        half: u8,
        cx: &App,
    ) -> Vec<(String, gpui_kit::Hsla, gpui_kit::Hsla)> {
        self.pieces_drawn(row, half, false, cx)
    }

    /// [`Self::row_pieces`] as drawn: with the whitespace glyphs when the toggle is on.
    pub fn shown_row_pieces(
        &self,
        row: usize,
        half: u8,
        cx: &App,
    ) -> Vec<(String, gpui_kit::Hsla, gpui_kit::Hsla)> {
        self.pieces_drawn(row, half, self.opts.glyphs, cx)
    }

    fn pieces_drawn(
        &self,
        row: usize,
        half: u8,
        whitespace: bool,
        cx: &App,
    ) -> Vec<(String, gpui_kit::Hsla, gpui_kit::Hsla)> {
        let skin = cx.global::<Skin>();
        let line = match self.rows.lines.get(row) {
            Some(rows::Line::Full(l)) => Some(l),
            Some(rows::Line::Split(l, r)) => if half == 0 { l } else { r }.as_ref(),
            None => None,
        };
        let Some(line) = line else { return Vec::new() };
        let (spans, code) = paint::painted_spans(&self.rows, row, half, line);
        let row_bg = paint::body_bg(line, &skin.diff);
        let mut pieces = paint::pieces_of(&spans, &skin.diff, skin.bg);
        if code && !pieces.is_empty() {
            // The code after the marker, with its whitespace made visible as the painter shows it.
            let text = pieces.split_off(1);
            let glyph = whitespace.then_some(skin.diff.muted);
            pieces.extend(paint::shown_code(&self.rows, row, half, text, None, glyph).0);
        }
        pieces
            .into_iter()
            .map(|p| {
                let behind = p.bg.or(row_bg).unwrap_or(skin.bg);
                (p.text, p.fg, behind)
            })
            .collect()
    }

    /// The border title the terminal UI draws over the diff: the path, and for a working-tree half which half
    /// it is (that decides whether a hunk button stages or unstages).
    pub fn title(&self) -> String {
        let (path, pre, post) = self.title_parts();
        format!("{pre}{path}{post}")
    }

    /// [`Self::title`] in three: the path (what is cut to fit) and the words before and after it.
    pub fn title_parts(&self) -> (String, String, String) {
        let path = match &self.gone {
            Some(gone) => gone.to_string_lossy().into_owned(),
            None => self
                .files
                .get(self.selected)
                .map(|f| f.path.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        use crate::util::path_label::around;
        let (pre, post) = match self.source {
            DiffSource::Commit => (String::new(), String::new()),
            DiffSource::Unstaged => around(|p| gitpoulpi_i18n::msg::central::diff_unstaged(p)),
            DiffSource::Staged => around(|p| gitpoulpi_i18n::msg::central::diff_staged(p)),
        };
        (path, pre, post)
    }

    pub fn is_split(&self) -> bool {
        self.opts.split
    }

    /// WS: the whitespace drawn as glyphs.
    pub fn shows_whitespace(&self) -> bool {
        self.opts.glyphs
    }

    /// Ignore whitespace: whitespace-only changes folded into context.
    pub fn ignores_whitespace(&self) -> bool {
        self.opts.ignore_whitespace
    }

    pub fn wraps(&self) -> bool {
        self.wrap
    }

    /// Whether the file on show left its half of the working-tree diff ("nothing left to show here").
    pub fn nothing_left(&self) -> bool {
        self.gone.is_some()
    }

    /// Rows of the file as built (header, notice and code rows), for tests and the status line.
    /// How many rows the host put after the file's last one.
    pub fn trailer_count(&self) -> usize {
        self.trailer.as_ref().map_or(0, |t| t.count)
    }

    pub fn row_count(&self) -> usize {
        self.rows.lines.len()
    }

    /// How many times the rows were laid out, for tests: one click must not lay a big file out twice.
    pub fn builds(&self) -> u64 {
        self.revision
    }

    /// The File History stepped to the diff about to be shown (`started`: the key or the click): the step is
    /// timed until the frame that paints its rows.
    pub fn time_step(&mut self, started: std::time::Instant) {
        let mut step = crate::util::step_timer::StepTimer::new(started, "File History");
        step.read_now();
        self.step = Some(step);
    }

    /// The rows are being laid out off the UI thread (the spinner shows).
    pub fn is_loading(&self) -> bool {
        self.loading
    }

    /// Where the body was last painted (the perf bench points the wheel there: a release build records
    /// no `debug_selector`).
    pub fn body_bounds(&self) -> gpui_kit::Bounds<gpui_kit::Pixels> {
        self.body_bounds.get()
    }

    pub fn focus_diff(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }
}

impl Focusable for DiffPane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DiffPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let focused = self.focus.contains_focused(window, cx);
        let (border, text, hover) = (skin.border, skin.text, skin.hover);
        let (title_path, title_pre, title_post) = self.title_parts();
        let btn = |id: &'static str, icon: AssetIcon| {
            div()
                .debug_selector(move || format!("diff-bar-{id}"))
                .id(id)
                .p(zpx(4.0))
                .rounded(zpx(3.0))
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .child(Icon::new(icon).size(zpx(14.0)).text_color(text))
        };
        // Over the Diff proper the view carries its path and a close cross, as the terminal UI's border
        // title does; its controls are on the one bar over the commit column and the view
        // (`app/workspace/view_bar.rs`). Inside the File History the pane has no header at all: the list's
        // title names the file, as in the terminal UI.
        let slim = h_flex()
            .debug_selector(|| "diff-title".to_string())
            .flex_none()
            .min_h(zpx(26.0))
            .px(zpx(8.0))
            .gap(zpx(8.0))
            .items_center()
            .border_b_1()
            .border_color(border)
            // The terminal UI's view title is on the border: plain, in the focused border's colour.
            .child(
                crate::weight::set(div(), "diff-title-weight", false)
                    .flex_1()
                    .min_w_0()
                    .h(zpx(26.0))
                    .flex()
                    .child(crate::util::path_label::path_label(
                        crate::util::path_label::PathLook::title(
                            "diff-title-text".into(),
                            title_path,
                            title_pre,
                            title_post,
                            crate::weight::note_color("diff-title-text", skin.border_focused),
                        ),
                    )),
            )
            .child(
                btn("close", AssetIcon::Close).on_click(cx.listener(|this, _, _, cx| {
                    // Inside the File History the cross leaves both for the graph, as the Diff's does
                    // (Esc there only gives the keyboard back to the list).
                    cx.emit(if this.embedded {
                        DiffPaneEvent::CloseToGraph
                    } else {
                        DiffPaneEvent::Close
                    })
                })),
            );
        let cw = char_width(window);
        let paint = Paint {
            rows: self.rows.clone(),
            colors: skin.diff,
            wrap: self.wrap,
            whitespace: self.opts.glyphs,
            frame: None,
            text_w: (self.rows.max_chars as f32 + 2.0) * cw,
            cw,
            cursor: self.cursor,
            band: self.agent_band,
            selection: self.selection(),
            text_sel: self.text_sel,
            source: self.source,
            hovered: self.hovered,
            buttons_header: self.buttons_header(),
            right_pad: 0.0,
            skin: skin.clone(),
            me: cx.entity().downgrade(),
        };
        // One line per row, the gutters stay and only the text scrolls, as far as the longest line overflows
        // the text column it is drawn in: Inline, the pane less its gutter (12) and marker; Side by side,
        // half of the pane less its gutter (6) and marker (the terminal UI's `h_scroll_max`).
        let view_w = (self.body_bounds.get().size.width.as_f32() - 2.0).max(0.0);
        let column = if self.opts.split {
            (view_w - 1.0) / 2.0 - 7.0 * cw
        } else {
            view_w - 13.0 * cw
        };
        let overflow = (paint.text_w - column.max(cw)).max(0.0);
        let content_w = if self.wrap || view_w <= 0.0 {
            0.0
        } else {
            view_w + overflow
        };
        let mut paint = paint;
        if !self.wrap && view_w > 0.0 {
            paint.frame = Some((view_w, self.scrolled_x().clamp(0.0, overflow)));
        }
        // The buttons keep to the right edge of the part in view.
        paint.right_pad = if self.wrap {
            0.0
        } else {
            (content_w.max(view_w) - (self.scrolled_x() + view_w)).max(0.0)
        };
        let body: AnyElement = if self.gone.is_some() {
            div()
                .debug_selector(|| "diff-nothing-left".to_string())
                .size_full()
                .p(zpx(8.0))
                .text_color(skin.muted)
                .child(gitpoulpi_i18n::msg::central::NOTHING_LEFT.get())
                .into_any_element()
        } else if self.card_shown() {
            self.conflict_card(&skin, cx)
        } else if self.loading {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(Spinner::new())
                .into_any_element()
        } else {
            let leave = cx.entity().downgrade();
            let trailer = self.trailer.clone();
            let notes = self.inline.as_ref().map(|i| i.render.clone());
            let at = self.inline_at.clone();
            let nrows = self.rows.lines.len() + at.len();
            let items = list(self.list.clone(), move |ix, w, cx| {
                if let (true, Some(t)) = (ix >= nrows, trailer.as_ref()) {
                    return (t.render)(ix - nrows, w, cx);
                }
                let ix = match locate(&at, ix) {
                    Item::Row(row) => row,
                    Item::Note(j) => {
                        return match &notes {
                            Some(render) => render(at[j].1, w, cx),
                            None => div().into_any_element(),
                        };
                    }
                };
                let row = paint.row(ix);
                if paint.syntax_wants_repaint() {
                    paint.schedule_repaint(cx);
                }
                row
            })
            .size_full()
            .into_any_element();
            let scroller = if self.wrap {
                div().size_full().child(items).into_any_element()
            } else {
                div()
                    .id("diff-x")
                    .size_full()
                    .overflow_x_scroll()
                    // A vertical wheel scrolls the rows only: unrestricted, the toolkit also spent it on
                    // this sideways scroll and the text slid out of view.
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.hscroll)
                    .child(div().h_full().w_full().min_w(px(content_w)).child(items))
                    .into_any_element()
            };
            let bounds = self.body_bounds.clone();
            let me = cx.entity().downgrade();
            self.cell_w.set(cw);
            let text = div()
                .id("diff-body")
                .debug_selector(|| "diff-body".to_string())
                .relative()
                .on_hover(move |over, _, cx| {
                    if !*over {
                        let _ = leave.update(cx, |d, cx| d.hover_row(None, cx));
                    }
                })
                .h_full()
                .flex_1()
                .min_w_0()
                .child(
                    gpui_kit::canvas(
                        move |b, _, cx| {
                            // The rows are laid out in the pane's width: a new width paints them again.
                            let was = bounds.replace(b).size.width.as_f32();
                            if (was - b.size.width.as_f32()).abs() > 0.5 {
                                let me = me.clone();
                                cx.defer(move |cx| {
                                    let _ = me.update(cx, |_, cx| cx.notify());
                                });
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(scroller)
                // Always on screen, as the terminal UI's (the toolkit's default shows them only while
                // scrolling, which read as no scrollbar at all).
                // Over this body, not over the list's own bounds: the list sits in the sideways scroll's
                // content, as wide as the longest line, so a bar placed on the list's right edge was off
                // screen as soon as a line overflowed its column (Side by side, where a column is half the
                // pane, nearly always). The bar takes its layer's box, pinned over the body's corner (an
                // absolute box left where the flow put it would start below the rows).
                .child(
                    div().absolute().top_0().left_0().size_full().child(
                        Scrollbar::vertical(&scroll::StableScroll::new(&self.list, line_h()))
                            .mode(ScrollbarMode::Always)
                            .viewport_from_layout(),
                    ),
                )
                .when(!self.wrap, |d| {
                    d.child(Scrollbar::horizontal(&self.hscroll).mode(ScrollbarMode::Always))
                });
            let ruler = self.ruler_shown().then(|| self.ruler(skin.minimap));
            // A timed File History step: its line is written once this frame, the first with its rows, is
            // painted.
            let step = self.step.take_if(|s| s.is_built()).map(|s| s.probe());
            let text = text.children(ruler).children(step);
            let outer = self.outer_bounds.clone();
            h_flex()
                .relative()
                .size_full()
                .child(
                    gpui_kit::canvas(move |b, _, _| outer.set(b), |_, _, _, _| {})
                        .absolute()
                        .size_full(),
                )
                .child(text)
                .when(self.minimap_shown(cx), |d| d.child(self.minimap(&skin, cx)))
                .into_any_element()
        };
        v_flex()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &CloseDiff, _, cx| this.leave(true, cx)))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| {
                let page = this.page_rows();
                this.move_cursor(-page, false, cx)
            }))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| {
                let page = this.page_rows();
                this.move_cursor(page, false, cx)
            }))
            .on_action(cx.listener(|this, _: &CursorTop, _, cx| this.set_cursor(0, false, cx)))
            .on_action(
                cx.listener(|this, _: &CursorBottom, _, cx| this.set_cursor(usize::MAX, false, cx)),
            )
            .on_action(cx.listener(|this, _: &ScrollLeft, _, cx| {
                let step = 4.0 * this.cell_w.get();
                this.scroll_x(-step, cx)
            }))
            .on_action(cx.listener(|this, _: &ScrollRight, _, cx| {
                let step = 4.0 * this.cell_w.get();
                this.scroll_x(step, cx)
            }))
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.move_cursor(-1, false, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.move_cursor(1, false, cx)))
            .on_action(cx.listener(|this, _: &ExtendUp, _, cx| this.move_cursor(-1, true, cx)))
            .on_action(cx.listener(|this, _: &ExtendDown, _, cx| this.move_cursor(1, true, cx)))
            // No frame of its own: the diff takes its area whole, as the Blame and the File View do, the
            // title's hairline the only line. Inside a host's box it keeps a margin from that box's frame.
            .debug_selector(|| "diff-pane".to_string())
            .when(!self.embedded || self.history_title, |d| d.child(slim))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(self.bare, |d| d.p(zpx(4.0)))
                    .child(body),
            )
            // With the keyboard, the lines around the diff light up (`util::focus_mark`).
            .relative()
            .when(focused, |d| {
                d.child(crate::util::focus_mark::area_yielding("diff"))
            })
    }
}
