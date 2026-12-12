//! The File View and Blame: the file as it was at a revision (or on disk, for the working changes) with
//! line numbers and syntax colours; in Blame an annotation column (author, age, summary of the commit
//! that last touched the line) grouped per hunk, an age heat strip, and the detail card of a hunk.
//!
//! The reads are the link's `FileInsightRequest` (`Content` / `Blame`), answered through
//! [`InsightPanel::offer`]; the hunks, heat and moves are [`super::blame::BlameState`].

use crate::zoom::zpx;
use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_app::palette::vocab::blame::BlameOp;
use gitpoulpi_config::{BlameSide, MAX_BLAME_WIDTH, MIN_BLAME_WIDTH};
use gitpoulpi_core::domain::{short, BlameContent, BlobContent, Oid};
use gitpoulpi_i18n::msg::{blame_view as bv, file_view as fv};
use gitpoulpi_link::{FileInsightKind, FileInsightOutcome, FileInsightPayload, FileInsightRequest};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    h_flex,
    scroll::{Scrollbar, ScrollbarMode},
    v_flex,
};
use gpui_kit::{
    div, list, AnyElement, AppContext as _, ClipboardItem, Context, Entity, EventEmitter,
    FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, ListAlignment,
    ListState, ParentElement as _, Pixels, Point, Render, Styled as _, Subscription, Window,
};

use super::avatars::Avatars;
use super::blame::{BlameState, Hunk};
use super::look::{char_width, line_h, now_secs, syntax_for};
use super::{ViewEvent, INSIGHT_CONTEXT};
use crate::daemon::Shared;

gpui_kit::actions!(gp_insight, [KeepKeys]);

/// Tab in a File View or a Blame: the view keeps the keys (it wins over the framework's focus walk).
pub fn init(cx: &mut gpui_kit::App) {
    cx.bind_keys([gpui_kit::KeyBinding::new(
        "tab",
        KeepKeys,
        Some(INSIGHT_CONTEXT),
    )]);
}
use crate::panels::diff::syntax::Syntax;
use crate::panels::log::menu::CommitMenu;
use crate::panels::log::menu_items::{Item, Kind};
use crate::theme::Skin;

/// How long the pointer rests on a hunk before its card opens (the terminal UI's).
const HOVER_DELAY: std::time::Duration = std::time::Duration::from_millis(500);

/// What file the view reads and at which revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub path: PathBuf,
    /// The revision (the zero oid while HEAD is unborn).
    pub at: Oid,
    /// The working changes' copy (the disk, or the index with `staged`) instead of a committed revision.
    pub worktree: bool,
    pub staged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    File,
    Blame,
}

pub(super) enum Body {
    Loading,
    Notice(String),
    Text(Arc<Vec<String>>),
    Blame(BlameState),
}

/// Characters one Left / Right press scrolls the code sideways (the terminal UI's 4).
const SIDE_STEP: f32 = 4.0;

pub struct InsightPanel {
    pub(super) backend: Shared,
    pub(super) target: Target,
    pub(super) mode: Mode,
    pub(super) body: Body,
    /// The request whose answer this panel waits for.
    pub(super) asked: Option<FileInsightRequest>,
    pub(super) cursor: usize,
    pub(super) list: ListState,
    pub(super) syntax: Option<Arc<Syntax>>,
    pub(super) focus: FocusHandle,
    /// The detail card of the cursor line's hunk is shown.
    pub(super) card: bool,
    pub(super) goto: Option<Entity<InputState>>,
    /// The lines (0-based, inclusive) an agent's `ui show file` / `ui highlight` tinted.
    pub(super) highlight: Option<(usize, usize)>,
    /// The annotation column's width in columns, and the side it is on.
    pub(super) ann_cols: u16,
    pub(super) ann_left: bool,
    /// The border of the annotation column is held: the pointer sets its width.
    pub(super) dragging_handle: bool,
    /// The pointer is on the border of the annotation column (it is lit).
    pub(super) handle_hot: bool,
    /// Where the lines were last painted (the drag's reference).
    pub(super) body_area: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<Pixels>>>,
    pub(super) menu: Option<Entity<CommitMenu>>,
    pub(super) _menu_sub: Option<Subscription>,
    /// Shown inside the File History: no close cross of its own.
    pub(super) embedded: bool,
    pub(super) _subs: Vec<Subscription>,
    /// The window's Log: where the authors' pictures come from.
    pub(super) log: Entity<crate::panels::log::LogPanel>,
    /// The hunk the pointer is over in the annotation column (it is tinted).
    pub(super) hover_hunk: Option<usize>,
    /// The hunk whose card opened after the pointer rested on it.
    pub(super) hover_card: Option<usize>,
    pub(super) _hover_task: Option<gpui_kit::Task<()>>,
    /// How many times the file was asked of the link (a view handed over to a History is not read again).
    pub(super) reads: usize,
    /// The text selection (row, char column of the code), and a press is sweeping it.
    pub(super) text_sel: Option<crate::panels::diff::TextSel>,
    pub(super) selecting: bool,
    /// The char the press that started the selection was on (row, column).
    pub(super) press_at: (usize, usize),
    /// The layouts of the code painted last, by row.
    pub(super) painted: super::insight_select::Painted,
    /// How far the code is scrolled sideways, in pixels (the terminal UI's `h_offset`: a sideways wheel,
    /// Shift + the wheel, Left / Right and `h` / `l`), and the width of a character it was last painted with.
    pub(super) hscroll: f32,
    pub(super) cw: std::rc::Rc<std::cell::Cell<f32>>,
    /// The File History step this view is reading for, timed until its lines are painted.
    pub(super) step: Option<crate::util::step_timer::StepTimer>,
}

impl EventEmitter<ViewEvent> for InsightPanel {}

impl InsightPanel {
    pub fn new(
        backend: Shared,
        target: Target,
        mode: Mode,
        embedded: bool,
        log: Entity<crate::panels::log::LogPanel>,
        cx: &mut Context<Self>,
    ) -> Self {
        let ui = &crate::prefs::PrefsStore::get(cx).common().ui;
        let (ann_cols, ann_left) = (ui.blame_width_clamped(), ui.blame_side == BlameSide::Left);
        let mut this = Self {
            backend,
            target,
            mode,
            body: Body::Loading,
            asked: None,
            cursor: 0,
            list: ListState::new(0, ListAlignment::Top, zpx(400.0)),
            syntax: None,
            focus: cx.focus_handle(),
            card: false,
            goto: None,
            highlight: None,
            ann_cols,
            ann_left,
            dragging_handle: false,
            handle_hot: false,
            body_area: Default::default(),
            menu: None,
            _menu_sub: None,
            embedded,
            // An answered avatar lookup repaints the Log; the annotation repaints with it.
            _subs: vec![cx.observe(&log, |_, _, cx| cx.notify())],
            log,
            hover_hunk: None,
            hover_card: None,
            _hover_task: None,
            reads: 0,
            text_sel: None,
            selecting: false,
            press_at: (0, 0),
            painted: Default::default(),
            hscroll: 0.0,
            cw: std::rc::Rc::new(std::cell::Cell::new(8.0)),
            step: None,
        };
        this.load(cx);
        this
    }

    // -- reading ---------------------------------------------------------------------------------------

    /// The read this view stands for (its file, revision and mode).
    pub fn request(&self) -> FileInsightRequest {
        FileInsightRequest {
            path: self.target.path.clone(),
            at: self.target.at,
            kind: match self.mode {
                Mode::File => FileInsightKind::Content,
                Mode::Blame => FileInsightKind::Blame,
            },
            worktree: self.target.worktree,
            staged: self.target.staged,
        }
    }

    pub(super) fn load(&mut self, cx: &mut Context<Self>) {
        let request = self.request();
        self.body = Body::Loading;
        self.syntax = None;
        self.cursor = 0;
        self.highlight = None;
        self.list.reset(0);
        self.asked = Some(request.clone());
        self.reads += 1;
        self.backend.with_link(|l| l.request_file_insight(request));
        cx.notify();
    }

    /// How many times this view asked the link for its file.
    pub fn reads(&self) -> usize {
        self.reads
    }

    /// Shown inside the File History (no close cross, Esc does not close it), or on its own.
    pub fn set_embedded(&mut self, embedded: bool, cx: &mut Context<Self>) {
        self.embedded = embedded;
        cx.notify();
    }

    /// Reads another file or revision (the History's cursor moved, Blame at the parent).
    pub fn retarget(&mut self, target: Target, mode: Mode, cx: &mut Context<Self>) {
        if self.target == target && self.mode == mode {
            return;
        }
        self.target = target;
        self.hscroll = 0.0;
        self.mode = mode;
        self.load(cx);
    }

    /// The File History stepped to the file this view now reads (`started`: the key or the click): timed
    /// until the frame that paints it.
    pub fn time_step(&mut self, started: std::time::Instant) {
        self.step = Some(crate::util::step_timer::StepTimer::new(
            started,
            "File History (file)",
        ));
    }

    pub fn target(&self) -> &Target {
        &self.target
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether the Blame result (hunks to move between) is what is on show.
    pub fn blame_shown(&self) -> bool {
        matches!(self.body, Body::Blame(_))
    }

    /// Takes the answer to this panel's read; hands anything else back.
    pub fn offer(
        &mut self,
        outcome: FileInsightOutcome,
        cx: &mut Context<Self>,
    ) -> Option<FileInsightOutcome> {
        if self.asked.as_ref() != Some(&outcome.request) {
            return Some(outcome);
        }
        self.asked = None;
        self.cursor = 0;
        self.text_sel = None;
        self.selecting = false;
        let path = self.target.path.clone();
        self.body = match outcome.result {
            Err(e) => Body::Notice(e.to_string()),
            Ok(FileInsightPayload::Notice(why)) => Body::Notice(why),
            Ok(FileInsightPayload::Content(blob)) => match blob.content {
                BlobContent::Text { lines, .. } => {
                    self.syntax = syntax_for(&path, &lines);
                    Body::Text(Arc::new(lines))
                }
                BlobContent::Binary => Body::Notice(fv::binary_show(blob.size)),
                BlobContent::TooLarge => Body::Notice(fv::too_large(blob.size)),
                BlobContent::LfsPointer(_) => Body::Notice(format!(
                    "{} {}",
                    fv::binary_show(blob.size),
                    fv::LFS_PULL_HINT.get()
                )),
            },
            Ok(FileInsightPayload::Blame(blame)) => match blame.content {
                BlameContent::Lines(lines) => {
                    let texts: Vec<String> = lines.iter().map(|l| l.content.clone()).collect();
                    self.syntax = syntax_for(&path, &texts);
                    Body::Blame(BlameState::new(lines))
                }
                BlameContent::Binary => Body::Notice(fv::binary_blame(blame.size)),
                BlameContent::TooLarge => Body::Notice(fv::too_large_blame(blame.size)),
                BlameContent::LfsPointer(_) => Body::Notice(fv::binary_blame(blame.size)),
            },
            Ok(_) => Body::Notice(String::new()),
        };
        self.list.reset(self.rows());
        if let Some(step) = self.step.as_mut() {
            step.built_now();
        }
        cx.notify();
        None
    }

    // -- the lines -------------------------------------------------------------------------------------

    pub fn rows(&self) -> usize {
        match &self.body {
            Body::Text(lines) => lines.len(),
            Body::Blame(b) => b.lines.len(),
            _ => 0,
        }
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn select(&mut self, line: usize, cx: &mut Context<Self>) {
        let last = self.rows().saturating_sub(1);
        self.cursor = line.min(last);
        self.list.scroll_to_reveal_item(self.cursor);
        cx.notify();
    }

    pub fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let next = (self.cursor as isize + delta).max(0) as usize;
        self.select(next, cx);
    }

    /// The text of line `ix`.
    pub(super) fn line_text(&self, ix: usize) -> Option<String> {
        match &self.body {
            Body::Text(lines) => lines.get(ix).cloned(),
            Body::Blame(b) => b.lines.get(ix).map(|l| l.content.clone()),
            _ => None,
        }
    }

    pub fn last_row(&mut self, cx: &mut Context<Self>) {
        self.select(self.rows().saturating_sub(1), cx);
    }

    // -- blame operations --------------------------------------------------------------------------------

    pub(super) fn blame(&self) -> Option<&BlameState> {
        match &self.body {
            Body::Blame(b) => Some(b),
            _ => None,
        }
    }

    pub(super) fn say(&self, text: impl Into<String>, cx: &mut Context<Self>) {
        cx.emit(ViewEvent::Say(text.into()));
    }

    /// The commit a command on the cursor line acts on: the hunk's in Blame, the file's own in the File
    /// View. `None` (and the reason said) when the lines are not committed.
    pub(super) fn commit_here(&self, cx: &mut Context<Self>) -> Option<Oid> {
        let commit = match self.blame() {
            Some(b) => b.commit_at(self.cursor),
            None if !self.target.worktree && self.target.at != Oid([0; 20]) => Some(self.target.at),
            None => None,
        };
        if commit.is_none() {
            self.say(bv::NOT_COMMITTED_YET.get(), cx);
        }
        commit
    }

    /// Enter: the cursor line's commit in the Log. Silent on lines not committed yet, as the terminal UI's
    /// Enter (`FileInsightOpenCommit`); the card's and the palette's Show in Log say why.
    pub fn open_commit(&mut self, cx: &mut Context<Self>) {
        let commit = match self.blame() {
            Some(b) => b.commit_at(self.cursor),
            None if !self.target.worktree && self.target.at != Oid([0; 20]) => Some(self.target.at),
            None => None,
        };
        if let Some(c) = commit {
            cx.emit(ViewEvent::ShowInLog(c));
        }
    }

    /// Edit the working copy in the built-in editor. Refused while Blame is shown (the terminal UI's
    /// `edit_target`): Edit opens the file's own bytes, not that view.
    pub fn edit(&mut self, cx: &mut Context<Self>) {
        if self.mode != Mode::File {
            return self.say(gitpoulpi_i18n::msg::file_panel::EDIT_OVERLAY.get(), cx);
        }
        cx.emit(ViewEvent::Edit(self.target.path.clone()));
    }

    /// Runs one of the Blame view's commands (also the card's and the menu's rows).
    pub fn run_blame(&mut self, op: BlameOp, window: &mut Window, cx: &mut Context<Self>) {
        // Go to the commit also works in the File View: it is the file's own revision.
        if op == BlameOp::ShowInLog {
            if let Some(c) = self.commit_here(cx) {
                cx.emit(ViewEvent::ShowInLog(c));
            }
            return;
        }
        let Some(blame) = self.blame() else {
            return self.say(bv::WHY_NO_BLAME.get(), cx);
        };
        match op {
            BlameOp::ShowInLog => {
                if let Some(c) = self.commit_here(cx) {
                    cx.emit(ViewEvent::ShowInLog(c));
                }
            }
            BlameOp::CopySha => {
                if let Some(c) = self.commit_here(cx) {
                    cx.write_to_clipboard(ClipboardItem::new_string(c.to_hex()));
                    self.say(
                        gitpoulpi_i18n::msg::input::copied(bv::WHAT_SHA.get(), c.to_hex()),
                        cx,
                    );
                }
            }
            BlameOp::ShowDiff => {
                if let Some(c) = self.commit_here(cx) {
                    let path = blame
                        .lines
                        .get(self.cursor)
                        .map(|l| l.orig_path.clone())
                        .filter(|p| !p.as_os_str().is_empty())
                        .unwrap_or_else(|| self.target.path.clone());
                    cx.emit(ViewEvent::ShowDiff { commit: c, path });
                }
            }
            BlameOp::BlameParent => match blame.parent_target(self.cursor) {
                Ok((at, path)) => {
                    self.card = false;
                    let target = Target {
                        at,
                        path,
                        worktree: false,
                        staged: false,
                    };
                    self.retarget(target, Mode::Blame, cx);
                }
                Err(why) => self.say(why.get(), cx),
            },
            BlameOp::OpenHistory => cx.emit(ViewEvent::OpenHistory {
                path: self.target.path.clone(),
                at: self.target.at,
            }),
            BlameOp::ToggleCard => {
                self.card = !self.card;
                cx.notify();
            }
            BlameOp::NextHunk | BlameOp::PrevHunk | BlameOp::NextSame | BlameOp::PrevSame => {
                match blame.step(op, self.cursor) {
                    Ok(line) => self.select(line, cx),
                    Err(why) => self.say(why.get(), cx),
                }
            }
            BlameOp::Goto => self.open_goto(window, cx),
            BlameOp::Wider => self.widen(4, cx),
            BlameOp::Narrower => self.widen(-4, cx),
        }
    }

    /// The pointer is over a line of the annotation column: its hunk is tinted, and its card opens once
    /// the pointer has rested a moment.
    pub(super) fn hover_ann(&mut self, line: usize, cx: &mut Context<Self>) {
        let hunk = self.blame().and_then(|b| b.hunk_index(line));
        if hunk == self.hover_hunk {
            return;
        }
        self.hover_hunk = hunk;
        self.hover_card = None;
        self._hover_task = hunk.map(|h| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(HOVER_DELAY).await;
                let _ = this.update(cx, |this, cx| {
                    if this.hover_hunk == Some(h) {
                        this.hover_card = Some(h);
                        cx.notify();
                    }
                });
            })
        });
        cx.notify();
    }

    /// The pointer left the annotation cell of `line`.
    pub(super) fn leave_ann(&mut self, line: usize, cx: &mut Context<Self>) {
        let hunk = self.blame().and_then(|b| b.hunk_index(line));
        if hunk.is_some() && self.hover_hunk == hunk {
            self.hover_hunk = None;
            self.hover_card = None;
            self._hover_task = None;
            cx.notify();
        }
    }

    /// The hunk whose card is on show: the pinned one (the cursor line's), else the hovered one.
    pub fn card_hunk(&self) -> Option<usize> {
        if self.card {
            self.blame().and_then(|b| b.hunk_index(self.cursor))
        } else {
            self.hover_card
        }
    }

    /// The border of the annotation column is pressed (`BlameHit::Handle`): the pointer sets the width.
    pub(super) fn begin_handle_drag(&mut self, cx: &mut Context<Self>) {
        self.dragging_handle = true;
        cx.notify();
    }

    /// The pointer moved at `at` (`held`: the button is down): while the border is dragged the width is
    /// the pointer's distance from the column's outer edge (the terminal UI's `width_for_pointer`).
    pub(super) fn drag_handle(
        &mut self,
        at: Point<Pixels>,
        held: bool,
        cw: f32,
        cx: &mut Context<Self>,
    ) {
        if !self.dragging_handle {
            return;
        }
        if !held {
            self.dragging_handle = false;
            return;
        }
        let area = self.body_area.get();
        if cw <= 0.0 || area.size.width.as_f32() <= 0.0 {
            return;
        }
        // A 2 column margin on the left side, 3 on the right: the border is the pointer's column.
        let cols = if self.ann_left {
            ((at.x - area.left()).as_f32() / cw - 2.0).round()
        } else {
            ((area.right() - at.x).as_f32() / cw - 3.0).round()
        };
        self.ann_cols =
            (cols as i32).clamp(i32::from(MIN_BLAME_WIDTH), i32::from(MAX_BLAME_WIDTH)) as u16;
        cx.notify();
    }

    pub(super) fn widen(&mut self, by: i32, cx: &mut Context<Self>) {
        self.ann_cols = (i32::from(self.ann_cols) + by)
            .clamp(i32::from(MIN_BLAME_WIDTH), i32::from(MAX_BLAME_WIDTH))
            as u16;
        self.save_width(cx);
        cx.notify();
    }

    /// The button is released: the border is let go, and the width it was left at is kept
    /// (`ui.blame_width`, as the terminal UI keeps it).
    pub(super) fn end_handle_drag(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.dragging_handle) {
            self.save_width(cx);
            cx.notify();
        }
    }

    fn save_width(&self, cx: &mut Context<Self>) {
        if crate::prefs::PrefsStore::get(cx)
            .common()
            .ui
            .blame_width_clamped()
            == self.ann_cols
        {
            return;
        }
        // After the current update: the settings are applied to the whole window.
        let width = self.ann_cols.to_string();
        cx.defer(move |cx| {
            let _ = crate::prefs::PrefsStore::set_setting(cx, "ui.blame_width", &width);
        });
    }

    pub(super) fn open_goto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(bv::GOTO_PROMPT.get()));
        crate::hints::follow(&input, || bv::GOTO_PROMPT.get().to_string(), cx);
        // A paste into the prompt keeps its digits (at most nine, like the terminal UI's).
        crate::paste::set_rule(&input, crate::paste::Rule::Digits(9), cx);
        self._subs.push(cx.subscribe_in(
            &input,
            window,
            |this: &mut Self, input, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    let line = input.read(cx).value().trim().parse::<usize>().ok();
                    this.close_goto(window, cx);
                    if let Some(n) = line.filter(|n| *n > 0) {
                        this.select(n - 1, cx);
                    }
                }
            },
        ));
        input.read(cx).focus_handle(cx).focus(window, cx);
        self.goto = Some(input);
        cx.notify();
    }

    /// What the Go to line field holds (`None` while the prompt is closed).
    pub fn goto_text(&self, cx: &gpui_kit::App) -> Option<String> {
        self.goto.as_ref().map(|i| i.read(cx).value().to_string())
    }

    /// Puts `text` in the Go to line field (the prompt must be open).
    pub fn goto_set(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = self.goto.clone() {
            input.update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        }
    }

    pub(super) fn close_goto(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.goto = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    // -- keys ------------------------------------------------------------------------------------------

    pub fn focus_handle_of(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn contains_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.contains_focused(window, cx)
            || self
                .goto
                .as_ref()
                .is_some_and(|g| g.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    /// Esc: drops the text selection, closes the prompt, the card, then the view.
    pub fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.clear_text_selection(cx) {
            return;
        }
        if self.goto.is_some() {
            return self.close_goto(window, cx);
        }
        if self.card || self.hover_card.is_some() {
            self.card = false;
            self.hover_card = None;
            self.hover_hunk = None;
            return cx.notify();
        }
        if !self.embedded {
            cx.emit(ViewEvent::Close);
        }
    }

    pub(super) fn on_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let page = (self.list.viewport_bounds().size.height.as_f32() / line_h()) as isize;
        match ks.key.as_str() {
            "up" | "k" => self.step(-1, cx),
            "down" | "j" => self.step(1, cx),
            "pageup" => self.step(-page.max(1), cx),
            "pagedown" => self.step(page.max(1), cx),
            "home" => self.select(0, cx),
            "end" => self.last_row(cx),
            // The code sideways, four characters a press (the terminal UI's File Insight keys).
            "left" | "h" => {
                let step = SIDE_STEP * self.cw.get();
                self.scroll_sideways(-step, cx);
            }
            "right" | "l" => {
                let step = SIDE_STEP * self.cw.get();
                self.scroll_sideways(step, cx);
            }
            "escape" => self.escape(window, cx),
            // The terminal UI's Enter on a hunk: its commit in the Log.
            "enter" if self.blame().is_some() && self.goto.is_none() => {
                self.run_blame(BlameOp::ShowInLog, window, cx)
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Scrolls the code sideways by `dx` pixels, never before its start nor past the longest line's last
    /// character (the terminal UI's `scroll_h`).
    pub fn scroll_sideways(&mut self, dx: f32, cx: &mut Context<Self>) {
        let longest = match &self.body {
            Body::Text(lines) => lines.iter().map(|l| l.chars().count()).max(),
            Body::Blame(b) => b.lines.iter().map(|l| l.content.chars().count()).max(),
            _ => None,
        }
        .unwrap_or(0);
        let max = longest.saturating_sub(1) as f32 * self.cw.get();
        let next = (self.hscroll + dx).clamp(0.0, max.max(0.0));
        if next != self.hscroll {
            self.hscroll = next;
            cx.notify();
        }
    }

    /// How far the code is scrolled sideways, in pixels.
    pub fn side_scrolled(&self) -> f32 {
        self.hscroll
    }

    // -- the menu --------------------------------------------------------------------------------------

    pub fn open_menu(
        &mut self,
        line: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select(line, cx);
        let Some(hunk) = self.blame().and_then(|b| b.hunk_at(line)).cloned() else {
            return;
        };
        if hunk.uncommitted {
            return self.say(bv::NOT_COMMITTED_YET.get(), cx);
        }
        let items = BlameOp::POPUP
            .iter()
            .map(|op| Item {
                label: op.popup_label().get().to_string(),
                kind: Kind::Run(crate::commands::Command::Action(op.action())),
                danger: false,
                disabled: None,
                shortcut: String::new(),
                glyph: None,
            })
            .collect();
        let title = format!("{} {}", short(hunk.commit), self.summary_of(&hunk));
        let back_to = self.focus.clone();
        let menu = cx.new(|cx| CommitMenu::new(title, items, at, back_to, window, cx));
        self._menu_sub = Some(cx.subscribe(
            &menu,
            |this, _, _: &crate::panels::log::menu::Closed, cx| {
                this.menu = None;
                this._menu_sub = None;
                cx.notify();
            },
        ));
        self.menu = Some(menu);
        cx.notify();
    }

    pub(super) fn summary_of(&self, hunk: &Hunk) -> String {
        self.blame()
            .and_then(|b| b.lines.get(hunk.start))
            .map(|l| l.summary.clone())
            .unwrap_or_default()
    }

    /// The blame result on show: hunks, heat, colours.
    pub fn blame_state(&self) -> Option<&BlameState> {
        self.blame()
    }

    /// The open menu, for tests.
    pub fn menu(&self) -> Option<&Entity<CommitMenu>> {
        self.menu.as_ref()
    }

    pub fn card_open(&self) -> bool {
        self.card
    }

    pub fn goto_open(&self) -> bool {
        self.goto.is_some()
    }

    pub fn annotation_cols(&self) -> u16 {
        self.ann_cols
    }

    /// The annotation's width as drawn: the saved width, capped to what the pane leaves it, 0 when the pane
    /// is too narrow to show it (the terminal UI's `effective_ann`). The saved width is not touched.
    pub fn shown_ann_cols(&self, cw: f32) -> u16 {
        let width = self.body_area.get().size.width.as_f32();
        if width <= 0.0 || cw <= 0.0 {
            // Not laid out yet: the saved width until the first paint says how wide the pane is.
            return self.ann_cols;
        }
        super::blame::effective_ann((width / cw) as u16, self.rows(), self.ann_cols)
    }

    /// The annotation column is on the left of the code (`ui.blame_side`).
    pub fn annotation_on_left(&self) -> bool {
        self.ann_left
    }

    /// The file's title: `File View - path @ rev`.
    /// The header's text: the title, and for a Blame the key that goes to the commit, as the terminal UI's
    /// border title does (`file_panel::goto_commit`).
    pub fn header_title(&self) -> String {
        if self.mode == Mode::Blame {
            format!(
                "{}{}",
                self.title(),
                gitpoulpi_i18n::msg::file_panel::GOTO_COMMIT.get()
            )
        } else {
            self.title()
        }
    }

    pub(super) fn title(&self) -> String {
        let what = match self.mode {
            Mode::File => fv::TITLE_CONTENT.get(),
            Mode::Blame => fv::TITLE_BLAME.get(),
        };
        let rev = if self.target.worktree {
            if self.target.staged {
                fv::WIP_STAGED.get().to_string()
            } else {
                fv::WIP.get().to_string()
            }
        } else {
            self.target.at.to_hex()[..8].to_string()
        };
        format!("{what} - {} @ {rev}", self.target.path.display())
    }
}

impl Focusable for InsightPanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

use super::insight_paint::{notice, Rows};

impl Render for InsightPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let focused = self.focus.contains_focused(window, cx);
        let cw = char_width(window);
        let body: AnyElement = match &self.body {
            Body::Loading => notice(&skin, fv::READING.get().to_string()),
            Body::Notice(text) => notice(&skin, text.clone()),
            Body::Text(_) | Body::Blame(_) => {
                let lines = match &self.body {
                    Body::Text(l) => l.clone(),
                    Body::Blame(b) => Arc::new(b.lines.iter().map(|l| l.content.clone()).collect()),
                    _ => Arc::default(),
                };
                let rows = Rows {
                    lines,
                    blame: self.blame().cloned(),
                    syntax: self.syntax.clone(),
                    skin: skin.clone(),
                    cw,
                    cursor: self.cursor,
                    highlight: self.highlight,
                    ann_px: self.shown_ann_cols(cw) as f32 * cw,
                    ann_left: self.ann_left,
                    digits: self.rows().to_string().len(),
                    now: now_secs(),
                    dates: crate::prefs::PrefsStore::get(cx).dates().clone(),
                    avatars: Avatars::of(&self.log, cx),
                    hover_hunk: self.hover_hunk,
                    selected_hunk: self.blame().and_then(|b| b.hunk_index(self.cursor)),
                    handle_lit: self.dragging_handle || self.handle_hot,
                    text_sel: self.text_sel,
                    painted: self.painted.clone(),
                    h_off: self.hscroll,
                    me: cx.weak_entity(),
                };
                self.cw.set(cw);
                let items = list(self.list.clone(), move |ix, _w, cx| rows.row(ix, cx)).size_full();
                // A timed File History step: its line is written once this frame is painted.
                let step = self.step.take_if(|s| s.is_built()).map(|s| s.probe());
                let area = self.body_area.clone();
                let me = cx.weak_entity();
                let me_up = me.clone();
                let resized = me.clone();
                div()
                    .debug_selector(|| "insight-body".to_string())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        gpui_kit::canvas(
                            move |b, _, cx| {
                                // A new width can show or hide the annotation: paint again with it.
                                if area.get().size.width != b.size.width {
                                    area.set(b);
                                    let me = resized.clone();
                                    cx.defer(move |cx| {
                                        let _ = me.update(cx, |_, cx| cx.notify());
                                    });
                                } else {
                                    area.set(b);
                                }
                            },
                            move |_, _, window, _| {
                                let me = me.clone();
                                window.on_mouse_event(
                                    move |e: &gpui_kit::MouseMoveEvent, phase, _, cx| {
                                        if phase.bubble() {
                                            let _ = me.update(cx, |p, cx| {
                                                p.drag_handle(
                                                    e.position,
                                                    e.pressed_button.is_some(),
                                                    cw,
                                                    cx,
                                                )
                                            });
                                        }
                                    },
                                );
                                let me = me_up.clone();
                                window.on_mouse_event(
                                    move |_: &gpui_kit::MouseUpEvent, phase, _, cx| {
                                        if phase.bubble() {
                                            let _ = me.update(cx, |p, cx| {
                                                p.end_handle_drag(cx);
                                                // A release anywhere ends a text drag.
                                                p.release_text(cx);
                                            });
                                        }
                                    },
                                );
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
                    // A sideways wheel or Shift + the wheel scrolls the code sideways (taken even at an end:
                    // the list under it must not read it as a vertical scroll).
                    .child({
                        let me = cx.weak_entity();
                        crate::util::side_wheel::catcher(move |dx, _, cx| {
                            me.update(cx, |p, cx| p.scroll_sideways(-dx, cx)).is_ok()
                        })
                    })
                    .child(items)
                    .children(step)
                    .child(Scrollbar::vertical(&self.list).mode(ScrollbarMode::Always))
                    .children(self.card_view(&skin, cx))
                    .into_any_element()
            }
        };
        v_flex()
            .id("file-insight")
            .size_full()
            .key_context(INSIGHT_CONTEXT)
            .track_focus(&self.focus)
            // The File View and the Blame keep the keyboard on Tab, as the terminal UI's do (its pane focus
            // moves underneath, but the open view still takes every key); the File History's half passes
            // it on to the History.
            .on_action(cx.listener(|this, _: &KeepKeys, _, cx| {
                if this.embedded {
                    cx.propagate();
                }
            }))
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.on_key(ev, window, cx)),
            )
            .child(self.header(&skin, cw, window, cx))
            .children(self.goto.as_ref().map(|g| {
                h_flex()
                    .flex_none()
                    .px(zpx(8.0))
                    .py(zpx(3.0))
                    .gap(zpx(8.0))
                    .items_center()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(div().text_sm().child(bv::GOTO_PROMPT.get()))
                    .child(div().w(zpx(120.0)).child(Input::new(g)))
            }))
            .child(body)
            // With the keyboard, the lines around the File View or the Blame light up
            // (`util::focus_mark`), under its menu.
            .relative()
            .children(focused.then(|| crate::util::focus_mark::area_yielding("insight")))
            .children(self.menu.clone())
    }
}
