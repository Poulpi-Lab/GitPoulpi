//! The File History split view: the file's commits (renames followed) on the left, on the right the
//! selected commit's diff of the file (the window's ordinary diff pane), or the file or the blame as of
//! that commit. The model is `gitpoulpi_link::history_model` (pages, selection and range, which diff the
//! selection stands for, the cache of visited diffs, the debounce); this file paints it and carries the
//! reads out.

use crate::zoom::zpx;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gitpoulpi_app::palette::vocab::history::HistoryAction;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_core::domain::{short, FileDiff, Oid};
use gitpoulpi_i18n::msg::history_view as hv;
use gitpoulpi_link::history_model::{DiffSync, HistoryModel, Pane, ViewMode, DEBOUNCE, SPLIT_STEP};
use gitpoulpi_link::{
    FileDiffRequest, FileInsightKind, FileInsightOutcome, FileInsightPayload, FileInsightRequest,
    WorkingDiffOutcome,
};
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, list, px, relative, AnyElement, AppContext as _, Bounds, ClipboardItem, Context,
    Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    KeyDownEvent, ListAlignment, ListState, MouseButton, ParentElement as _, Pixels, Point, Render,
    Styled as _, Subscription, Task, Window,
};

use super::insight::{InsightPanel, Mode, Target};
use super::{ViewEvent, HISTORY_CONTEXT};
use crate::commands::Command;
use crate::daemon::Shared;
use crate::panels::diff::{DiffPane, DiffSource};
use crate::panels::log::menu::CommitMenu;
use crate::panels::log::menu_items::{Item, Kind};
use crate::theme::Skin;

pub struct HistoryPanel {
    pub(super) backend: Shared,
    pub(super) model: HistoryModel,
    pub(super) list: ListState,
    /// The window's diff pane: the right side in [`ViewMode::Diff`].
    pub(super) diff: Entity<DiffPane>,
    /// The right side in the File and Blame modes.
    pub(super) insight: Option<Entity<InsightPanel>>,
    pub(super) focus: FocusHandle,
    pub(super) column: Rc<Cell<Bounds<Pixels>>>,
    /// The diff the link was asked for and has not answered yet (latest wins).
    pub(super) waiting: Option<FileDiffRequest>,
    pub(super) _timer: Option<Task<()>>,
    pub(super) menu: Option<Entity<CommitMenu>>,
    pub(super) _menu_sub: Option<Subscription>,
    pub(super) _subs: Vec<Subscription>,
    /// The window's Log: where the authors' pictures come from.
    pub(super) log: Entity<crate::panels::log::LogPanel>,
    /// Whether the title was last painted dimmed (the keyboard elsewhere), for tests.
    pub(super) title_dimmed: Cell<bool>,
    /// When the selection last moved (a key, a click), until the right side shows that row: the step is
    /// timed to its first paint (`util/step_timer.rs`).
    pub(super) stepped_at: Option<Instant>,
    /// This History's request generation: a page answer carries the generation it was asked under and
    /// is taken only by the History of that generation, so a late answer never lands in a newer view.
    pub(super) generation: u64,
    /// The page reads in flight, owned here: a History closed or replaced drops them, and their answers
    /// with them.
    pub(super) _pages: Vec<Task<()>>,
}

/// The list's width as the session saved it, read from the session file once per process and kept
/// beside it after: opening a History (every file switch) never reads a file on the render thread.
mod split {
    use std::sync::Mutex;

    static HELD: Mutex<Vec<(String, u16)>> = Mutex::new(Vec::new());

    pub(super) fn get(session: &str) -> u16 {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, pct)) = held.iter().find(|(s, _)| s == session) {
            return *pct;
        }
        let pct = gitpoulpi_link::session_store::layout(session).history_split_pct;
        held.push((session.to_string(), pct));
        pct
    }

    pub(super) fn save(session: &str, pct: u16) {
        gitpoulpi_link::session_store::save_history_split(session, pct);
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|(s, _)| s != session);
        held.push((session.to_string(), pct));
    }
}

/// The next History's generation (process-wide, so two Histories never share one).
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl EventEmitter<ViewEvent> for HistoryPanel {}

impl HistoryPanel {
    /// The history of `path` walking from `at` (the zero oid while HEAD is unborn).
    pub fn new(
        backend: Shared,
        path: std::path::PathBuf,
        at: Oid,
        want: Option<Oid>,
        diff: Entity<DiffPane>,
        log: Entity<crate::panels::log::LogPanel>,
        cx: &mut Context<Self>,
    ) -> Self {
        let request = FileInsightRequest {
            path,
            at,
            kind: FileInsightKind::History,
            worktree: false,
            staged: false,
        };
        let pct = split::get(backend.session());
        let mut model = HistoryModel::promote(&request, pct);
        model.want = want;
        diff.update(cx, |d, cx| {
            d.set_embedded(true, cx);
            d.set_history_title(true, cx);
        });
        // The pages are asked by `start` once the History is built (its mode set): a page the cache holds
        // is shown at once, and the right side follows it in the mode the History opens in.
        Self {
            backend,
            model,
            list: ListState::new(0, ListAlignment::Top, px(row_h())),
            diff,
            insight: None,
            focus: cx.focus_handle(),
            column: Rc::default(),
            waiting: None,
            _timer: None,
            menu: None,
            _menu_sub: None,
            // An answered avatar lookup repaints the Log; the list repaints with it.
            _subs: vec![cx.observe(&log, |_, _, cx| cx.notify())],
            log,
            title_dimmed: Cell::new(false),
            stepped_at: None,
            generation: GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            _pages: Vec::new(),
        }
    }

    /// Asks for the first page: from the cache in the same frame when it holds it, else from the daemon
    /// in the background. Called once the History is built (`starting_in`, `adopting`).
    pub fn start(&mut self, cx: &mut Context<Self>) {
        self.pump(cx);
    }

    /// Whether the History stands for `path` as changed by `commit`: the row under the cursor, or while
    /// the rows are still read (or the wanted row not reached yet), the commit and file it was opened on.
    pub fn stands_for(&self, commit: Oid, path: &std::path::Path) -> bool {
        match (self.model.want, self.model.current()) {
            (Some(want), _) => want == commit && self.model.path == path,
            (None, Some(e)) => e.commit == commit && e.path == path,
            (None, None) => self.model.start == commit && self.model.path == path,
        }
    }

    /// Starts on `mode` (the File View or Blame a file was opened in) instead of the diff.
    pub fn starting_in(mut self, mode: ViewMode) -> Self {
        self.model.mode = mode;
        self
    }

    /// Takes over `panel`, the File View or Blame the History was opened from (the remembered File list),
    /// as its right side: its read in flight or the lines it shows stay, the file is not read a second time
    /// (the terminal UI's `handed_over`).
    pub fn adopting(mut self, panel: Entity<InsightPanel>, cx: &mut Context<Self>) -> Self {
        panel.update(cx, |p, cx| p.set_embedded(true, cx));
        self._subs
            .push(cx.subscribe(&panel, |_, _, ev: &ViewEvent, cx| {
                cx.emit(ev.clone());
            }));
        self.insight = Some(panel);
        self
    }

    pub fn model(&self) -> &HistoryModel {
        &self.model
    }

    pub fn mode(&self) -> ViewMode {
        self.model.mode
    }

    pub fn insight(&self) -> Option<&Entity<InsightPanel>> {
        self.insight.as_ref()
    }

    pub fn focus_list(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        self.focus.focus(window, cx);
    }

    pub fn contains_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// The pane that has the keyboard: the list, or the right side.
    /// Whether the list's title was last painted dimmed, as the terminal UI's border title is while the
    /// keyboard is on the right half.
    pub fn title_dimmed(&self) -> bool {
        self.title_dimmed.get()
    }

    pub fn list_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    pub fn menu(&self) -> Option<&Entity<CommitMenu>> {
        self.menu.as_ref()
    }

    // -- reading ---------------------------------------------------------------------------------------

    pub(super) fn viewport(&self) -> usize {
        ((self.list.viewport_bounds().size.height.as_f32() / row_h()) as usize).max(1)
    }

    /// Asks for the pages the model wants (the first one, then one near the end): a page the shared cache
    /// holds is taken at once, any other is read on a task this History owns, never on the render thread.
    pub(super) fn pump(&mut self, cx: &mut Context<Self>) {
        let viewport = self.viewport();
        while let Some(request) = self.model.next_request(viewport) {
            let FileInsightKind::HistoryPage(skip) = request.kind else {
                continue;
            };
            let key = self
                .backend
                .history_page_key(&request.path, request.at, skip);
            if let Some(page) = gitpoulpi_link::file_history_cache::get(&key) {
                self.take_page(
                    FileInsightOutcome {
                        request,
                        result: Ok(FileInsightPayload::HistoryPage(page)),
                    },
                    cx,
                );
                continue;
            }
            let read = self.backend.file_history_page(key);
            let generation = self.generation;
            self._pages.push(cx.spawn(async move |this, cx| {
                let page = read.await;
                let _ = this.update(cx, |this, cx| {
                    // Asked by another History (this one was replaced meanwhile): dropped.
                    if this.generation != generation {
                        return;
                    }
                    let result = page
                        .map(FileInsightPayload::HistoryPage)
                        .map_err(gitpoulpi_core::Error::Backend);
                    this.take_page(FileInsightOutcome { request, result }, cx);
                    this.pump(cx);
                });
            }));
        }
        cx.notify();
    }

    /// One page of the rows came in: the list grows and the right side follows the cursor.
    fn take_page(&mut self, outcome: FileInsightOutcome, cx: &mut Context<Self>) {
        let before = self.model.entries.len();
        let _ = self.model.offer(outcome);
        if self.model.entries.len() != before {
            self.list.reset(self.model.rows());
            self.model.clamp(self.viewport());
            self.sync(cx);
        }
        cx.notify();
    }

    /// Takes the answer to one of the File / Blame side's reads; hands anything else back. The History's
    /// own pages never come this way: its tasks take them (`pump`), so a page the link answers for someone
    /// else is never taken for this History's.
    pub fn offer(
        &mut self,
        outcome: FileInsightOutcome,
        cx: &mut Context<Self>,
    ) -> Option<FileInsightOutcome> {
        if matches!(outcome.request.kind, FileInsightKind::HistoryPage(_)) {
            return Some(outcome);
        }
        match self.insight.clone() {
            Some(panel) => panel.update(cx, |p, cx| p.offer(outcome, cx)),
            None => Some(outcome),
        }
    }

    /// Points the right side at the selection (after the debounce).
    pub(super) fn sync(&mut self, cx: &mut Context<Self>) {
        match self.model.mode {
            ViewMode::Diff => self.sync_diff(cx),
            mode => self.sync_insight(mode, cx),
        }
    }

    pub(super) fn later(&mut self, due: Instant, cx: &mut Context<Self>) {
        let wait = due.saturating_duration_since(Instant::now());
        self._timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.sync(cx));
        }));
    }

    pub(super) fn sync_diff(&mut self, cx: &mut Context<Self>) {
        let intact = true;
        match self.model.sync_diff(intact, Instant::now()) {
            DiffSync::Keep => {}
            DiffSync::Wait(due) => self.later(due, cx),
            DiffSync::Show(spec) => {
                let request = FileDiffRequest {
                    target: spec.target.clone(),
                    path: Some(spec.path.clone()),
                    also: spec.also.clone(),
                };
                if let Some(files) = self.model.cached(&request) {
                    return self.show_diff(files, request.target, cx);
                }
                // The link reads it (a renamed file's two names come back as one diff) and answers
                // through `offer_diff`; only the newest request is waited for.
                self.waiting = Some(request.clone());
                self.backend.with_link(|l| l.request_working_diff(request));
            }
        }
    }

    /// Takes the diff the link read for the selection; an answer for an older selection is dropped.
    pub fn offer_diff(&mut self, outcome: WorkingDiffOutcome, cx: &mut Context<Self>) {
        let Some(request) = self.waiting.clone() else {
            return;
        };
        if outcome.target != request.target || outcome.path != request.path {
            return;
        }
        self.waiting = None;
        match outcome.files {
            Ok(files) => {
                self.model.remember(&request, &files);
                self.show_diff(files, request.target, cx);
            }
            Err(e) => cx.emit(ViewEvent::Say(e.to_string())),
        }
    }

    /// Shows the diff read for `target`, which the pane keeps: the whole-file layout and another encoding
    /// read the file's sides from it (without it, the Hunks and encoding choices could do nothing).
    pub(super) fn show_diff(
        &mut self,
        files: Vec<FileDiff>,
        target: gitpoulpi_core::domain::DiffTarget,
        cx: &mut Context<Self>,
    ) {
        let stepped_at = self.stepped_at.take();
        self.diff.update(cx, |d, cx| {
            if let Some(at) = stepped_at {
                d.time_step(at);
            }
            d.show_at(
                Arc::new(files),
                0,
                DiffSource::Commit,
                None,
                Some(target),
                cx,
            )
        });
    }

    pub(super) fn sync_insight(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        let due = self.model.changed_at() + DEBOUNCE;
        if Instant::now() < due {
            return self.later(due, cx);
        }
        let Some(request) = self.model.insight_request(mode) else {
            return;
        };
        // A row the right side already shows is not read again: the file opened at a commit that did not
        // touch it is the newest row's file (`HistoryModel::stands_for_cursor`).
        if let Some(panel) = &self.insight {
            if self
                .model
                .stands_for_cursor(&panel.read(cx).request(), mode)
            {
                return;
            }
        }
        let target = Target {
            path: request.path,
            at: request.at,
            worktree: false,
            staged: false,
        };
        let mode = if mode == ViewMode::Blame {
            Mode::Blame
        } else {
            Mode::File
        };
        let stepped_at = self.stepped_at.take();
        match self.insight.clone() {
            Some(panel) => panel.update(cx, |p, cx| {
                p.retarget(target, mode, cx);
                if let Some(at) = stepped_at {
                    p.time_step(at);
                }
            }),
            None => {
                let backend = self.backend.clone();
                let log = self.log.clone();
                let panel = cx.new(|cx| InsightPanel::new(backend, target, mode, true, log, cx));
                self._subs
                    .push(cx.subscribe(&panel, |_, _, ev: &ViewEvent, cx| {
                        cx.emit(ev.clone());
                    }));
                self.insight = Some(panel);
            }
        }
        cx.notify();
    }

    // -- selection -------------------------------------------------------------------------------------

    pub fn set_cursor(&mut self, row: usize, extend: bool, cx: &mut Context<Self>) {
        self.stepped_at = Some(Instant::now());
        self.model.set_cursor(row, extend);
        self.model.clamp(self.viewport());
        self.list.scroll_to_reveal_item(self.model.cursor);
        self.sync(cx);
        self.pump(cx);
    }

    pub fn move_by(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        self.stepped_at = Some(Instant::now());
        self.model.move_by(delta, extend);
        self.model.clamp(self.viewport());
        self.list.scroll_to_reveal_item(self.model.cursor);
        self.sync(cx);
        self.pump(cx);
    }

    /// The right side shows `mode`; the File and Blame sides follow the selection.
    pub fn set_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        if self.model.current().is_none() && mode != ViewMode::Diff {
            return cx.emit(ViewEvent::Say(hv::NO_ROW.get().to_string()));
        }
        self.model.mode = mode;
        if mode == ViewMode::Diff {
            self.insight = None;
            self._subs.clear();
        }
        self.sync(cx);
        cx.notify();
    }

    // -- commands --------------------------------------------------------------------------------------

    /// Runs one History action on the row under the cursor (the keys, the menu and the palette).
    pub fn run(&mut self, action: HistoryAction, window: &mut Window, cx: &mut Context<Self>) {
        use HistoryAction as A;
        let say = |cx: &mut Context<Self>, t: String| cx.emit(ViewEvent::Say(t));
        match action {
            A::SwitchFocus => return self.switch_focus(window, cx),
            A::WidenList | A::NarrowList => return self.resize(action == A::WidenList, cx),
            A::ResetSplit => {
                self.model.set_split(0);
                split::save(self.backend.session(), 0);
                let pct = u64::from(self.model.split_pct);
                return say(cx, hv::split_width(pct));
            }
            _ => {}
        }
        let Some(entry) = self.model.current().cloned() else {
            return say(cx, hv::NO_ROW.get().to_string());
        };
        match action {
            A::ShowInLog => cx.emit(ViewEvent::ShowInLog(entry.commit)),
            A::CopySha => {
                cx.write_to_clipboard(ClipboardItem::new_string(entry.commit.to_hex()));
                say(
                    cx,
                    gitpoulpi_i18n::msg::input::copied(hv::WHAT_SHA.get(), entry.commit.to_hex()),
                );
            }
            A::CopySummary => {
                cx.write_to_clipboard(ClipboardItem::new_string(entry.summary.clone()));
                say(
                    cx,
                    gitpoulpi_i18n::msg::input::copied(hv::WHAT_SUMMARY.get(), entry.summary),
                );
            }
            A::ShowDiff => self.set_mode(ViewMode::Diff, cx),
            A::OpenFile => self.set_mode(ViewMode::File, cx),
            A::Blame => self.set_mode(ViewMode::Blame, cx),
            A::CompareWorkingTree => {
                let on = self.model.toggle_worktree();
                self.set_mode(ViewMode::Diff, cx);
                self.sync(cx);
                let sha = short(entry.commit);
                say(
                    cx,
                    if on {
                        hv::comparing_worktree(sha)
                    } else {
                        hv::compare_off(sha)
                    },
                );
            }
            A::Restore => cx.emit(ViewEvent::Restore {
                commit: HistoryModel::read_at(&entry),
                path: entry.path,
            }),
            A::RangeUp => self.move_by(-1, true, cx),
            A::RangeDown => self.move_by(1, true, cx),
            A::SwitchFocus | A::WidenList | A::NarrowList | A::ResetSplit => {}
        }
    }

    pub(super) fn switch_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.model.pane = match self.model.pane {
            Pane::List => Pane::Diff,
            Pane::Diff => Pane::List,
        };
        match (self.model.pane, self.insight.clone()) {
            (Pane::List, _) => self.focus.focus(window, cx),
            (Pane::Diff, Some(p)) if self.model.mode != ViewMode::Diff => {
                p.read(cx).focus_handle(cx).focus(window, cx)
            }
            (Pane::Diff, _) => {
                let focus = self.diff.read(cx).focus_handle(cx);
                focus.focus(window, cx)
            }
        }
        cx.notify();
    }

    pub(super) fn resize(&mut self, wider: bool, cx: &mut Context<Self>) {
        let step = i32::from(SPLIT_STEP);
        let pct =
            (i32::from(self.model.split_pct) + if wider { step } else { -step }).max(1) as u16;
        self.set_split(pct, cx);
    }

    pub(super) fn set_split(&mut self, pct: u16, cx: &mut Context<Self>) {
        self.model.set_split(pct);
        split::save(self.backend.session(), self.model.split_pct);
        cx.emit(ViewEvent::Say(hv::split_width(u64::from(
            self.model.split_pct,
        ))));
        cx.notify();
    }

    /// Esc in the right half: the File / Blame side goes back to the diff (`true`). On the diff it is `false`:
    /// the window goes straight back to the graph, as the terminal UI's Esc closes the diff and the History
    /// with it (one press, not one to give the list the keyboard and another to leave).
    pub fn escape_from_right(&mut self, cx: &mut Context<Self>) -> bool {
        if self.model.mode != ViewMode::Diff {
            self.set_mode(ViewMode::Diff, cx);
            return true;
        }
        false
    }

    /// Esc in the list: drops a range or a working-tree comparison, then goes back from File / Blame to the
    /// diff, then back to the graph (the terminal UI's Esc; the column keeps its pick, only the cross turns
    /// it off).
    pub fn escape(&mut self, cx: &mut Context<Self>) {
        if self.model.clear_extras() {
            self.sync(cx);
            return cx.notify();
        }
        if self.model.mode != ViewMode::Diff {
            return self.set_mode(ViewMode::Diff, cx);
        }
        cx.emit(ViewEvent::LeaveToGraph);
    }

    pub(super) fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform || ks.modifiers.shift {
            return;
        }
        let page = self.viewport() as isize;
        match ks.key.as_str() {
            "up" | "k" => self.move_by(-1, false, cx),
            "down" | "j" => self.move_by(1, false, cx),
            "pageup" => self.move_by(-page, false, cx),
            "pagedown" => self.move_by(page, false, cx),
            "home" => self.set_cursor(0, false, cx),
            "end" => self.set_cursor(usize::MAX, false, cx),
            "escape" => self.escape(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    // -- the row menu ----------------------------------------------------------------------------------

    pub(super) fn open_menu(
        &mut self,
        row: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.model.in_selection(row) {
            self.set_cursor(row, false, cx);
        }
        let Some(entry) = self.model.current().cloned() else {
            return;
        };
        let multi = self.model.is_range();
        let row_item = |a: HistoryAction, danger: bool| Item {
            label: a.label().to_string(),
            kind: Kind::Run(Command::Palette(PaletteCommand::HistoryView(a))),
            danger,
            disabled: None,
            shortcut: gitpoulpi_app::keymap::current().shown(a.bind()).to_string(),
            glyph: None,
        };
        let rule = || Item {
            label: String::new(),
            kind: Kind::Rule,
            danger: false,
            disabled: None,
            shortcut: String::new(),
            glyph: None,
        };
        use HistoryAction as A;
        let mut items = vec![
            row_item(A::ShowInLog, false),
            rule(),
            row_item(A::CopySha, false),
            row_item(A::CopySummary, false),
            rule(),
            row_item(A::ShowDiff, false),
            row_item(A::OpenFile, false),
            row_item(A::Blame, false),
            row_item(A::CompareWorkingTree, false),
        ];
        if !multi {
            items.push(rule());
            items.push(row_item(A::Restore, true));
        }
        // The caption is the commit's first eight hex digits, as the terminal UI's history menu.
        let title = entry.commit.to_hex()[..8].to_string();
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

    /// Opens the menu of the row under the cursor (the menu key).
    pub fn open_menu_at_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.column.get().origin + gpui_kit::point(zpx(24.0), zpx(60.0));
        self.open_menu(self.model.cursor, at, window, cx);
    }
}

impl Focusable for HistoryPanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

use super::history_paint::{message, row_h, RowEnv};

impl Render for HistoryPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let list_focused = self.focus.contains_focused(window, cx);
        let env = RowEnv {
            entries: Arc::new(self.model.entries.clone()),
            cursor: self.model.cursor,
            range: self.model.range(),
            more: self.model.more,
            loading: self.model.loading(),
            skin: skin.clone(),
            avatars: super::avatars::Avatars::of(&self.log, cx),
            width: self.column.get().size.width.as_f32() * f32::from(self.model.split_pct) / 100.0,
            now: super::look::now_secs(),
            me: cx.weak_entity(),
        };
        let _ = env.more;
        let items = list(self.list.clone(), move |ix, _w, cx| env.row(ix, cx)).size_full();
        let left: AnyElement = if let Some(why) = &self.model.error {
            message(&skin, hv::failed(why))
        } else if self.model.first_loaded && self.model.entries.is_empty() {
            message(&skin, hv::EMPTY.get().to_string())
        } else if self.model.entries.is_empty() {
            // The first page is still being read: the terminal UI's line, not an empty pane.
            message(&skin, hv::LOADING.get().to_string())
        } else {
            div()
                .relative()
                .size_full()
                .child(items)
                .child(Scrollbar::vertical(&self.list))
                .into_any_element()
        };
        let right: AnyElement = match (&self.insight, self.model.mode) {
            (Some(panel), ViewMode::File | ViewMode::Blame) => panel.clone().into_any_element(),
            _ => self.diff.clone().into_any_element(),
        };
        let pct = f32::from(self.model.split_pct) / 100.0;
        let bounds = self.column.clone();
        let (drag, up) = (cx.weak_entity(), cx.weak_entity());
        let handle = cx.weak_entity();
        let dragging = self.model.dragging_split;
        v_flex()
            .id("history")
            .size_full()
            .key_context(HISTORY_CONTEXT)
            .child(
                h_flex()
                    .id("history-body")
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .on_mouse_move(move |ev, _, cx| {
                        if dragging && ev.dragging() {
                            let x = ev.position.x;
                            let _ = drag.update(cx, |p, cx| {
                                let b = p.column.get();
                                let pct = ((x - b.origin.x).as_f32()
                                    / b.size.width.as_f32().max(1.0)
                                    * 100.0) as u16;
                                p.model.set_split(pct);
                                cx.notify();
                            });
                        }
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        let _ = up.update(cx, |p, cx| {
                            if p.model.dragging_split {
                                p.model.dragging_split = false;
                                split::save(p.backend.session(), p.model.split_pct);
                                cx.notify();
                            }
                        });
                    })
                    .child(
                        v_flex()
                            .id("history-list")
                            .w(relative(pct))
                            .h_full()
                            .flex_none()
                            .track_focus(&self.focus)
                            .on_key_down(
                                cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)),
                            )
                            .relative()
                            // The terminal UI's list, without its frame: the file in the title row,
                            // the close cross; the divider beside it is the only line. With the
                            // keyboard, the lines around it lit (`util::focus_mark`).
                            .child(self.header(&skin, list_focused, cx))
                            .child(div().flex_1().min_h_0().w_full().child(left))
                            .when(list_focused, |d| {
                                d.child(crate::util::focus_mark::area("history-list"))
                            }),
                    )
                    .child(
                        crate::util::splitter::grip_bounding(
                            "history-divider",
                            crate::util::splitter::Line::Vertical,
                            self.model.dragging_split,
                            Some(skin.border),
                            &skin,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            move |_, _, cx| {
                                let _ = handle.update(cx, |p, cx| {
                                    p.model.dragging_split = true;
                                    cx.notify();
                                });
                            },
                        ),
                    )
                    .child(
                        div()
                            .id("history-right")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(right),
                    ),
            )
            .children(self.menu.clone())
    }
}
