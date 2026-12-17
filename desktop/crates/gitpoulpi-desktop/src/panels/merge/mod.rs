//! The merge conflict view: three-way resolution of one conflicted file in the centre of the window, on the
//! shared model (`gitpoulpi_app::merge_view::model::MergeModel`: picks per conflict and line, the Output
//! document with an anchor per conflict region, one undo stack for picks and typing, the checks before a
//! save). The window talks to the daemon (`app/workspace/views.rs`): this panel is pure state and events.
//!
//! | File       | Role |
//! |------------|------|
//! | `mod.rs`   | the panel: state, the commands (`MergeCmd`), save and leave questions, the Output's text host |
//! | `rows.rs`  | the aligned A / B (/ Base) panes: conflict headers, line marks, syntax colours |
//! | `view.rs`  | the frame: header, strip, panes or card, the Output |
//! | `cards.rs` | what replaces the panes when the conflict is not text (binary, deleted on one side, ...) |
//! | `labels.rs`| the side labels and the operation's description in the UI language |

#[cfg(feature = "ai")]
mod ai;
pub mod cards;
mod commands;
mod hints;
mod keys;
pub mod labels;
mod menu;
mod propose;
mod rows;
mod save;
pub mod thumbs;
mod toolbar;
mod view;

use crate::zoom::zpx;
use std::cell::Cell;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gitpoulpi_app::highlight::{Highlight, Run};
use gitpoulpi_app::merge_view::model::{MergeModel, Origin};
use gitpoulpi_app::palette::vocab::merge_view::MergePane;
use gitpoulpi_app::text::doc::Doc;
use gitpoulpi_core::domain::{
    aligned_rows, AlignedRows, ConflictResolution, ConflictSide, MergeDocument, Oid,
};
use gpui_kit::{
    Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla, ListAlignment, ListOffset,
    ListState, Pixels, Subscription, Window,
};

use crate::panels::diff::syntax::Syntax;
use crate::panels::editor::surface::{Surface, TextHost};
use crate::theme::Skin;
use cards::Card;
use rows::TopRows;

/// How long one frame may spend highlighting the Output before the rest is drawn plain.
const HIGHLIGHT_BUDGET: Duration = Duration::from_millis(8);
/// The Output's share of the height in percent: the terminal UI's default, and what `z` cycles
/// through (40, 65, 25).
const DEFAULT_OUT_PCT: u16 = 40;
/// The least and the most a drag of the splitter leaves the Output.
const OUT_PCT_RANGE: (u16, u16) = (10, 85);
/// The narrowest a top pane may be dragged to, in pixels.
const MIN_PANE_PX: f32 = 80.0;

/// `merge.side_by_side_min_width` (clamped), published by the settings store like the terminal UI's
/// `merge_view::layout::install`.
static SIDE_BY_SIDE_MIN: std::sync::atomic::AtomicU16 =
    std::sync::atomic::AtomicU16::new(gitpoulpi_config::DEFAULT_MERGE_SIDE_BY_SIDE_MIN_WIDTH);

/// Publishes the `[merge]` settings (at start, and after a settings change).
pub fn install(config: &gitpoulpi_config::MergeConfig) {
    SIDE_BY_SIDE_MIN.store(
        config.side_by_side_min_width_clamped(),
        std::sync::atomic::Ordering::Relaxed,
    );
}

fn side_by_side_min() -> u16 {
    SIDE_BY_SIDE_MIN.load(std::sync::atomic::Ordering::Relaxed)
}

/// A drag the body started with the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    /// The rule above the Output: its height follows the pointer.
    Splitter,
    /// The separator after top pane `n` (0 = between the first two).
    Divider(usize),
}
/// Columns one sideways scroll step moves.
const H_STEP: usize = 8;

/// Previous / next conflicted file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Next,
    Prev,
}

/// What to do once a save (or a discard) has gone through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Stay,
    Close,
    File(Step),
}

/// The strip that replaces the key hints when something outside moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Strip {
    /// The file on disk was edited by something else.
    EditedOutside { disk: Option<String> },
    /// The path stopped being conflicted behind the editor's back.
    Resolved,
    /// The stages changed (another frontend re-conflicted the file, or a save was refused as stale).
    Changed,
}

/// What the panel asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum MergeEvent {
    /// Leave the view.
    Close,
    /// A line for the status line.
    Say(String),
    /// Write the Output (`ResolveConflict`); the answer comes back through [`MergePanel::on_saved`].
    Save {
        path: PathBuf,
        resolution: ConflictResolution,
        stage: bool,
        expected: [Option<Oid>; 3],
    },
    /// Resolve the whole file at once: a side as it is, or the deletion.
    Whole {
        path: PathBuf,
        resolution: ConflictResolution,
        expected: [Option<Oid>; 3],
    },
    /// Open the previous / next conflicted file.
    Goto(Step),
    /// Put this file's conflict back, then open it again.
    Unresolve,
    /// Read the file again.
    Reload,
    /// Hand the file to the external merge tool.
    ExternalTool,
    /// Show or hide the Refs and Status panels.
    TogglePanes,
    /// Ask the AI for a resolution of the current conflict.
    AiSuggest,
}

/// What a finished save means for the window.
#[derive(Debug, PartialEq)]
pub enum Saved {
    /// Written and staged: the path is resolved.
    Staged,
    /// Written, still conflicted; what to do next.
    Kept(Then),
    /// The stages changed under the editor: nothing was written.
    Stale,
    Failed(String),
}

pub struct MergePanel {
    model: MergeModel,
    merge: Arc<MergeDocument>,
    aligned: Arc<AlignedRows>,
    top: Arc<TopRows>,
    syn: Arc<[Option<Arc<Syntax>>; 3]>,
    card: Option<Card>,
    /// The pictures of a picture conflict (`thumbs.rs`).
    thumbs: thumbs::Thumbs,
    path: PathBuf,
    /// `(k, n)` for the header's "file k of N" (1-based).
    pub file_pos: (usize, usize),
    show_base: bool,
    full_file: bool,
    /// Each side diffed against the base (slot 0), for `Full file`: computed on first use (the terminal
    /// UI's `side_diffs`).
    side_diffs: Option<Arc<rows::SideDiffs>>,
    /// The narrow layout's tab.
    tab: ConflictSide,
    focus_pane: MergePane,
    sides_focus: FocusHandle,
    surface: Surface,
    hl_out: Option<Highlight>,
    hl_pending: bool,
    list: ListState,
    /// The widths of the panes, by slot `[base, ours, theirs]`.
    weights: [f32; 3],
    out_pct: u16,
    /// The session whose file remembers the sizes (the terminal UI's `merge_cols` and
    /// `merge_output_pct`), and what it holds now.
    sizes_session: Option<String>,
    sizes_saved: (Option<[u16; 3]>, u16),
    drag: Option<Drag>,
    /// The context menu of a conflict (right click), and what closes it.
    menu: Option<Entity<crate::panels::log::menu::CommitMenu>>,
    _menu_sub: Option<Subscription>,
    /// Where the panes' title row was last painted (its width is the panes' width), and the body.
    panes_area: Rc<Cell<Bounds<Pixels>>>,
    body_area: Rc<Cell<Bounds<Pixels>>>,
    h_scroll: usize,
    strip: Option<Strip>,
    note: Option<String>,
    saving: Option<Then>,
    /// The line of the current conflict's block the keyboard is on.
    cursor: usize,
    /// The vim count typed ahead of a motion (`3j`), spent by the key that uses it.
    pending_count: Option<u32>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    line_numbers: bool,
    /// An agent's proposal filled the Output in: it hears what the user saves (`propose.rs`).
    proposal: Option<crate::agent_view::proposal::Mark>,
}

impl EventEmitter<MergeEvent> for MergePanel {}

impl MergePanel {
    pub fn new(model: MergeModel, cx: &mut Context<Self>) -> Self {
        let merge = Arc::new(model.merge().clone());
        let card = Card::detect(&merge);
        let aligned = if card.is_some() {
            AlignedRows::default()
        } else {
            aligned_rows(&merge.regions, merge.side_lines())
        };
        let top = rows::build(&aligned);
        let ed = crate::prefs::PrefsStore::get(cx).common().editor.clone();
        gitpoulpi_app::editor_prefs::install(&ed);
        let path = merge.entry.path.clone();
        let sides = merge.side_lines();
        let syn: [Option<Arc<Syntax>>; 3] = std::array::from_fn(|s| {
            sides[s]
                .filter(|_| ed.syntax_highlighting && card.is_none())
                .and_then(|l| Syntax::new(&path, l.to_vec(), Vec::new()))
                .map(Arc::new)
        });
        let hl_out = (ed.syntax_highlighting && card.is_none()).then(|| {
            Highlight::for_file(
                &path,
                model.output().line(0),
                crate::theme::syntax::theme_source,
            )
        });
        let list = ListState::new(top.rows.len(), ListAlignment::Top, zpx(400.0));
        let mut panel = Self {
            model,
            merge,
            aligned: Arc::new(aligned),
            top: Arc::new(top),
            syn: Arc::new(syn),
            card,
            thumbs: Default::default(),
            path,
            file_pos: (1, 1),
            show_base: false,
            full_file: false,
            side_diffs: None,
            tab: ConflictSide::Ours,
            focus_pane: MergePane::A,
            sides_focus: cx.focus_handle(),
            surface: Surface::new(cx.focus_handle()),
            hl_out,
            hl_pending: false,
            list,
            weights: [1.0; 3],
            out_pct: DEFAULT_OUT_PCT,
            sizes_session: None,
            sizes_saved: (None, 0),
            drag: None,
            menu: None,
            _menu_sub: None,
            panes_area: Rc::default(),
            body_area: Rc::default(),
            h_scroll: 0,
            strip: None,
            note: None,
            saving: None,
            cursor: 0,
            pending_count: None,
            bounds: Rc::default(),
            line_numbers: ed.line_numbers,
            proposal: None,
        };
        panel.reveal_current();
        panel
    }

    // -- facts the window and the tests read -----------------------------------------------------------

    /// The Output's share of the height, in percent.
    pub fn out_pct(&self) -> u16 {
        self.out_pct
    }

    /// Adopts the sizes session `session` remembers and saves there the ones changed from now on (the
    /// terminal UI's `persist_sizes`).
    pub fn remember_sizes_in(&mut self, session: &str) {
        let layout = gitpoulpi_link::session_store::layout(session);
        self.apply_layout_pref(&layout.merge_cols, layout.merge_output_pct);
        self.sizes_saved = self.layout_pref();
        self.sizes_session = Some(session.to_string());
    }

    /// The sizes worth remembering, in the terminal UI's terms: the weights `[A, Base, B]` (`None` while
    /// they are equal) and the Output's share (`0` = the default).
    fn layout_pref(&self) -> (Option<[u16; 3]>, u16) {
        let w = self.weights;
        let cols = (w != [1.0; 3]).then(|| {
            let of =
                |s: ConflictSide| (w[rows::slot(s)] * 5000.0).round().clamp(1.0, 10_000.0) as u16;
            [
                of(ConflictSide::Ours),
                of(ConflictSide::Base),
                of(ConflictSide::Theirs),
            ]
        });
        let pct = if self.out_pct == DEFAULT_OUT_PCT {
            0
        } else {
            self.out_pct
        };
        (cols, pct)
    }

    fn apply_layout_pref(&mut self, cols: &[u16], pct: u16) {
        self.weights = match cols {
            [a, base, b] => {
                let w = |v: u16| f32::from(v.clamp(1, 10_000)) / 5000.0;
                let mut out = [1.0; 3];
                out[rows::slot(ConflictSide::Ours)] = w(*a);
                out[rows::slot(ConflictSide::Base)] = w(*base);
                out[rows::slot(ConflictSide::Theirs)] = w(*b);
                out
            }
            _ => [1.0; 3],
        };
        self.out_pct = if pct == 0 {
            DEFAULT_OUT_PCT
        } else {
            pct.clamp(OUT_PCT_RANGE.0, OUT_PCT_RANGE.1)
        };
    }

    /// Writes the sizes when they changed, never mid-drag.
    pub(super) fn save_sizes(&mut self) {
        if self.drag.is_some() {
            return;
        }
        let now = self.layout_pref();
        if now != self.sizes_saved {
            if let Some(session) = &self.sizes_session {
                gitpoulpi_link::session_store::save_merge_layout(session, now.0, now.1);
            }
            self.sizes_saved = now;
        }
    }

    /// The panes' width weights `[A, Base, B]`.
    pub fn weights(&self) -> [f32; 3] {
        self.weights
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn model(&self) -> &MergeModel {
        &self.model
    }

    /// The Output text now.
    pub fn output_text(&self) -> String {
        self.model.output_text()
    }

    /// The letter the Output's gutter shows on `line` (the terminal UI's): the side it came from (A, B, O),
    /// a pencil for a typed line, none for a line both sides share.
    pub fn output_line_letter(&self, line: usize) -> Option<&'static str> {
        match self.model.origin_of_line(line) {
            Origin::Side(ConflictSide::Ours) => Some("A"),
            Origin::Side(ConflictSide::Theirs) => Some("B"),
            Origin::Side(ConflictSide::Base) => Some("O"),
            Origin::Edited => Some("\u{270e}"),
            Origin::Common => None,
        }
    }

    pub fn has_card(&self) -> bool {
        self.card.is_some()
    }

    pub fn card(&self) -> Option<&Card> {
        self.card.as_ref()
    }

    pub fn is_dirty(&self) -> bool {
        self.model.is_dirty()
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn strip(&self) -> Option<&Strip> {
        self.strip.as_ref()
    }

    pub fn set_strip(&mut self, strip: Option<Strip>, cx: &mut Context<Self>) {
        self.strip = strip;
        cx.notify();
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn show_base(&self) -> bool {
        self.show_base
    }

    pub fn full_file(&self) -> bool {
        self.full_file
    }

    pub fn set_full_file(&mut self, on: bool) {
        self.full_file = on;
    }

    /// The window is narrow: A, B and Base are tabs of one strip.
    pub fn is_narrow(&self) -> bool {
        self.narrow()
    }

    pub fn focused_pane(&self) -> MergePane {
        self.focus_pane
    }

    pub fn has_blocks(&self) -> bool {
        self.model.conflict_count() > 0
    }

    pub fn is_outside(&self) -> bool {
        self.model.is_outside()
    }

    /// The key context of what has the keyboard: a card's keys, the A / B / Base panes' keys, or the
    /// Output's (the editing keys and the file-level chords).
    pub fn key_ctx(&self) -> gitpoulpi_app::keymap::Ctx {
        use gitpoulpi_app::keymap::Ctx;
        if self.card.is_some() {
            Ctx::MergeCard
        } else if self.focus_pane == MergePane::Output {
            Ctx::Merge
        } else {
            Ctx::MergeSides
        }
    }

    pub fn focus_main(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        if self.focus_pane == MergePane::Output && self.card.is_none() {
            self.surface.focus.focus(window, cx);
        } else {
            self.sides_focus.focus(window, cx);
        }
    }

    pub fn contains_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.sides_focus.contains_focused(window, cx)
            || self.surface.focus.contains_focused(window, cx)
    }

    // -- the palette's availability ----------------------------------------------------------------

    pub fn palette_facts(&self) -> MergeFacts {
        MergeFacts {
            card: self.card.is_some(),
            picks_off: self.model.is_outside(),
            no_blocks: self.model.conflict_count() == 0,
            strip_edited: matches!(self.strip, Some(Strip::EditedOutside { .. })),
            strip_resolved: matches!(self.strip, Some(Strip::Resolved)),
            strip_changed: matches!(self.strip, Some(Strip::Changed)),
        }
    }

    // -- navigation --------------------------------------------------------------------------------

    pub fn model_go_to(&mut self, c: usize) {
        if self.model.go_to(c) {
            self.cursor = 0;
        }
    }

    /// The `merge` section of `ui state`.
    pub fn agent_state(&self) -> serde_json::Value {
        let counter = self.model.counter();
        serde_json::json!({
            "path": self.path().to_string_lossy().replace('\\', "/"),
            "card": self.card().map(|c| format!("{:?}", c.kind).to_lowercase()),
            "conflict": counter.current,
            "conflicts": counter.total,
            "left": counter.left,
            "dirty": self.model.is_dirty(),
            "proposed": self.proposal.is_some(),
        })
    }

    /// An agent's `ui show conflict`: conflict `c` (0-based) becomes the current one and comes into view.
    /// `false` when the file has no such conflict.
    pub fn agent_go_to(&mut self, c: usize, cx: &mut Context<Self>) -> bool {
        if !self.model.go_to(c) {
            return false;
        }
        self.cursor = 0;
        self.reveal_current();
        cx.notify();
        true
    }

    /// Brings the current conflict into view in the panes and the Output.
    fn reveal_current(&mut self) {
        let c = self.model.current();
        if let Some(&h) = self.top.header_at.get(c) {
            self.list.scroll_to(ListOffset {
                item_ix: h.saturating_sub(1),
                offset_in_item: zpx(0.0),
            });
        }
        if let Some((first, _)) = self.model.region_lines(c) {
            self.surface.top = first.saturating_sub(1);
            self.surface.follow = false;
        }
    }

    fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        // The status line says it; the key hints stay (the terminal UI's `Outcome::say`).
        cx.emit(MergeEvent::Say(text.into()));
        cx.notify();
    }

    /// The Output changed (a pick, undo, a typed edit): what was derived from it is dropped.
    fn output_changed(&mut self) {
        if let Some(hl) = self.hl_out.as_mut() {
            hl.invalidate_from(0);
        }
        self.model.output_for_caret().take_changed_from();
    }
}

/// What the palette's availability rules read of the open view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MergeFacts {
    pub card: bool,
    pub picks_off: bool,
    pub no_blocks: bool,
    pub strip_edited: bool,
    pub strip_resolved: bool,
    pub strip_changed: bool,
}

impl Focusable for MergePanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        if self.focus_pane == MergePane::Output && self.card.is_none() {
            self.surface.focus.clone()
        } else {
            self.sides_focus.clone()
        }
    }
}

crate::impl_text_input!(MergePanel);

/// The Output's row for an unpicked conflict, the terminal UI's `placeholder_text`.
pub fn placeholder_text(conflict: usize) -> String {
    format!(
        "\u{2039} {} \u{203a}",
        gitpoulpi_i18n::msg::merge::placeholder(conflict + 1)
    )
}

impl TextHost for MergePanel {
    fn doc(&self) -> &Doc {
        self.model.output()
    }
    fn edit<R>(&mut self, f: impl FnOnce(&mut Doc) -> R) -> R {
        self.model.edit(f)
    }
    fn caret_doc(&mut self) -> &mut Doc {
        self.model.output_for_caret()
    }
    fn surface(&self) -> &Surface {
        &self.surface
    }
    fn surface_mut(&mut self) -> &mut Surface {
        &mut self.surface
    }
    fn editable(&self) -> bool {
        self.card.is_none()
    }
    fn edited(&mut self, cx: &mut Context<Self>) {
        if let (Some(line), Some(hl)) = (
            self.model.output_for_caret().take_changed_from(),
            self.hl_out.as_mut(),
        ) {
            hl.invalidate_from(line);
        }
        self.model.follow_caret();
        self.note = None;
        cx.notify();
    }
    fn undo(&mut self, cx: &mut Context<Self>) {
        self.undo_model(cx);
    }
    fn redo(&mut self, cx: &mut Context<Self>) {
        self.redo_model(cx);
    }
    fn prepare_runs(&mut self, from: usize, to: usize) {
        let doc = self.model.output();
        if let Some(hl) = self.hl_out.as_mut() {
            let done = hl.advance_window(
                |i| doc.line(i),
                doc.line_count(),
                from,
                to,
                HIGHLIGHT_BUDGET,
            );
            self.hl_pending = !done;
        }
    }
    fn line_runs(&self, line: usize) -> Option<Vec<Run>> {
        self.hl_out.as_ref()?.line(line).map(<[Run]>::to_vec)
    }
    /// The terminal UI's `‹ Conflict n · nothing picked yet · ... ›` row where an unpicked conflict sits.
    fn virtual_rows(&self) -> Vec<crate::panels::editor::surface::VirtualRow> {
        if self.card.is_some() {
            return Vec::new();
        }
        let mut rows: Vec<_> = (0..self.model.conflict_count())
            .filter_map(|c| {
                self.model.placeholder_line(c).map(|line| {
                    crate::panels::editor::surface::VirtualRow {
                        before: line,
                        id: c,
                        text: placeholder_text(c),
                    }
                })
            })
            .collect();
        rows.sort_by_key(|r| (r.before, r.id));
        rows
    }
    /// A click on a placeholder: that conflict, in the Output (the terminal UI's).
    fn virtual_clicked(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.model.go_to(id);
        self.run_cmd(
            gitpoulpi_app::palette::vocab::merge_view::MergeCmd::EditInOutput,
            window,
            cx,
        );
    }
    fn line_tint(&self, line: usize, skin: &Skin) -> Option<Hsla> {
        match self.model.origin_of_line(line) {
            Origin::Side(side) => Some(rows::side_color(side, skin).opacity(0.14)),
            Origin::Edited => Some(skin.merge_edit.opacity(0.14)),
            Origin::Common => None,
        }
    }
    fn line_marks(&self) -> bool {
        true
    }
    /// The side an Output line came from (the terminal UI's gutter letter): A, B or O in the side's
    /// colour, a pencil for a typed line, nothing for a line both sides share.
    fn line_mark(&self, line: usize, skin: &Skin) -> Option<(&'static str, Hsla)> {
        let letter = self.output_line_letter(line)?;
        Some(match self.model.origin_of_line(line) {
            Origin::Side(side) => (letter, rows::side_color(side, skin)),
            _ => (letter, skin.merge_edit),
        })
    }
    fn matches(&self) -> (&[Range<usize>], Option<usize>) {
        (&[], None)
    }
    fn line_numbers(&self) -> bool {
        self.line_numbers
    }
}
