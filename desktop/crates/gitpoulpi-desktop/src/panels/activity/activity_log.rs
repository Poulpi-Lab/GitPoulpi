//! The Activity Log, the terminal UI's `activity_log::panel` in a dialog: two tabs, **Git operations** (what
//! the link reported: operations with their duration, failures, messages; each entry expandable, copyable,
//! with the remedy buttons of a failure) and **Application** (the lines of `gitpoulpi-log`, the same data the
//! terminal UI reads: a Level box, a filter, the level toggles with their counts), under one **Scope** box
//! that applies to both.
//!
//! The Git tab is live: the link host appends to its feed and wakes the window, the view re-reads it. The
//! Application tab is read from the log files off the main thread, when it is opened, refreshed or changed
//! scope, and while it stays open at most once a second.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::activity_log as m;
use gitpoulpi_log::{Level, Record};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::WindowExt as _;
use gpui_kit::Focusable as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ClipboardItem, Context, Entity, FocusHandle, Global,
    ListAlignment, ListOffset, ListState, Subscription, Task, WeakEntity, Window,
};

use super::log_model::{
    app_records, entry_header, git_entries, level_counts, level_name, level_value, next_problem,
    record_line, scope_of_value, scope_options, Levels, LogTab, Scope, Scoping,
};
use crate::commands::status;
use crate::daemon::activity::{clear_app_log, FeedEntry, APP_RECORDS};
use crate::daemon::Shared;
use crate::dialogs::{self, Choice, Spec};

/// The open Activity Log, for the commands.
pub(super) struct OpenLog(pub WeakEntity<ActivityView>);
impl Global for OpenLog {}

/// How often the Application tab re-reads the files while it is open and the link keeps waking.
const REREAD: Duration = Duration::from_secs(1);

/// How many frames in a row a reveal asks again with the list not moving, while the rows on the way are
/// measured. A frame that moves the list starts the count again: a row far down (a long Application log)
/// takes a frame per screenful of rows never laid out.
pub(super) const REVEAL_FRAMES: u8 = 4;

/// The most frames one reveal asks again, moving or not.
pub(super) const REVEAL_MAX_FRAMES: u16 = 512;

/// A row being brought into view ([`ActivityView::reveal`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct Revealing {
    pub(super) row: usize,
    /// How many more frames may ask with the list not moving.
    pub(super) left: u8,
    /// How many more frames may ask at all.
    pub(super) total: u16,
    /// The list's top when it last asked.
    pub(super) top: ListOffset,
}

/// An open list: its box, its rows `(label, value)` and the highlighted row.
pub type OpenList = (Popup, Vec<(String, String)>, usize);

/// The box whose list is open: it owns the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Scope,
    Level,
}

pub struct ActivityView {
    pub(super) backend: Shared,
    window: AnyWindowHandle,
    pub tab: LogTab,
    /// Which levels the Application list shows (the toggles).
    pub levels: Levels,
    pub scope: Scope,
    /// The window in front is the Home tab: no "This repository", and it opens on "All repositories".
    pub home: bool,
    /// The repository of the tab in front.
    pub active: Option<PathBuf>,
    /// The workspaces and their repositories, read when the window opens.
    pub ws_cache: Vec<(String, Vec<PathBuf>)>,
    /// The level the application log records (the Level box): the list follows it.
    pub view_level: Level,
    /// The Git operations tab's entries under the scope, newest first.
    pub git: Vec<FeedEntry>,
    /// Entry ids whose details are open.
    pub expanded: Vec<u64>,
    /// Every application line read, oldest first; `app` is the filtered list, newest first.
    pub(super) app_all: Vec<Record>,
    pub app: Vec<Record>,
    /// The log files' folder (`None`: the log is kept in memory only).
    pub dir: Option<PathBuf>,
    pub selected: usize,
    /// How far the one-line rows (the Git operations headers, the Application lines) are scrolled sideways,
    /// in pixels. The wrapped details of an open entry never scroll sideways.
    pub hscroll: f32,
    /// The widest one-line row painted since the rows last changed, padding included: how far `hscroll`
    /// may go (the terminal UI's `longest`).
    pub(super) widest: std::rc::Rc<std::cell::Cell<f32>>,
    /// The list's width as last laid out, read before its rows are (for their ellipsis).
    pub(super) room: f32,
    /// A row being brought into view ([`Self::reveal`]).
    pub(super) revealing: Option<Revealing>,
    /// The notice row (a copy said, why a level is gray, ...).
    pub note: Option<String>,
    /// The open list of the Scope or the Level box, its rows `(label, value)` and the highlighted one.
    pub popup: Option<OpenList>,
    pub filter: Entity<InputState>,
    /// The filter box's text as of the last change.
    pub filter_cache: String,
    pub(super) focus: FocusHandle,
    /// The list's rows have their own heights (an open entry's details wrap), so it is a `list`, not a
    /// `uniform_list`; `row_keys` is what it was last told it holds, so a change splices only the rows that
    /// moved and the scroll stays where it was.
    pub(super) scroll: ListState,
    pub(super) row_keys: Vec<u64>,
    /// The zoom the rows were measured at: another zoom measures them again.
    pub(super) measured_zoom: f32,
    last_read: Option<Instant>,
    reading: bool,
    /// A read was asked while one ran: it may have started before the lines it is asked for were written, so
    /// another follows it.
    read_again: bool,
    read_task: Option<Task<()>>,
    clear_task: Option<Task<()>>,
    _watch: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl ActivityView {
    pub fn new(
        backend: Shared,
        tab: LogTab,
        scope: Scope,
        home: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter =
            cx.new(|cx| InputState::new(window, cx).placeholder(m::FILTER_PLACEHOLDER.get()));
        crate::hints::follow(&filter, || m::FILTER_PLACEHOLDER.get().to_string(), cx);
        let subs = vec![cx.subscribe_in(
            &filter,
            window,
            |this: &mut ActivityView, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    this.filter_cache = this.filter.read(cx).value().to_string();
                    this.selected = 0;
                    this.refilter();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.focus_list(window, cx),
                _ => {}
            },
        )];
        // The recording level of the application log: the Level box starts there.
        let view_level = gitpoulpi_log::global().map_or(Level::Info, |l| l.level());
        let active = (!home).then(|| backend.repo_root());
        backend.host().mark_feed_read();
        let mut this = Self {
            backend: backend.clone(),
            window: window.window_handle(),
            tab,
            levels: Levels::default(),
            scope,
            home,
            active,
            ws_cache: workspaces(),
            view_level,
            git: Vec::new(),
            expanded: Vec::new(),
            app_all: Vec::new(),
            app: Vec::new(),
            dir: None,
            selected: 0,
            hscroll: 0.0,
            widest: Default::default(),
            room: 0.0,
            revealing: None,
            note: None,
            popup: None,
            filter,
            filter_cache: String::new(),
            focus: cx.focus_handle(),
            scroll: ListState::new(0, ListAlignment::Top, crate::zoom::zpx(200.0)),
            row_keys: Vec::new(),
            measured_zoom: crate::zoom::live_factor(),
            last_read: None,
            reading: false,
            read_again: false,
            read_task: None,
            clear_task: None,
            _watch: None,
            _subs: subs,
        };
        this.refilter();
        this.read_app(cx);
        let notifier = backend.notifier().clone();
        let mut epoch = notifier.epoch();
        this._watch = Some(cx.spawn(async move |this, cx| loop {
            notifier.changed(&mut epoch).await;
            if this.update(cx, |this, cx| this.on_wake(cx)).is_err() {
                break;
            }
        }));
        this
    }

    pub fn scoping(&self) -> Scoping {
        Scoping {
            scope: self.scope.clone(),
            active: self.active.clone(),
            cache: self.ws_cache.clone(),
        }
    }

    fn on_wake(&mut self, cx: &mut Context<Self>) {
        // New errors while it is open are looked at.
        self.backend.host().mark_feed_read();
        self.refilter();
        let due = self.last_read.is_none_or(|t| t.elapsed() >= REREAD);
        if self.tab == LogTab::App && due {
            self.read_app(cx);
        }
        cx.notify();
    }

    /// Re-reads the Git operations feed and applies the scope, the levels and the filter to both tabs.
    pub fn refilter(&mut self) {
        let feed = self.backend.host().feed();
        let sc = self.scoping();
        // The selection follows its entry: a new operation lands on top and must not move it to another.
        let kept = self.git.get(self.selected).map(|e| e.id);
        self.git = git_entries(&feed, &sc);
        if let Some(ix) = kept
            .filter(|_| self.tab == LogTab::Git)
            .and_then(|id| self.git.iter().position(|e| e.id == id))
        {
            self.selected = ix;
        }
        let filter = self.filter_cache.clone();
        self.app = app_records(&self.app_all, &sc, self.view_level, &self.levels, &filter);
        let len = self.len();
        self.selected = self.selected.min(len.saturating_sub(1));
    }

    /// Reads the application log's files on the background executor.
    pub fn read_app(&mut self, cx: &mut Context<Self>) {
        if self.reading {
            self.read_again = true;
            return;
        }
        self.reading = true;
        self.last_read = Some(Instant::now());
        self.read_task = Some(cx.spawn(async move |this, cx| {
            let (records, dir) = cx
                .background_spawn(async move { crate::daemon::activity::app_records(APP_RECORDS) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.reading = false;
                this.app_all = records;
                this.dir = dir;
                this.refilter();
                if std::mem::take(&mut this.read_again) {
                    this.read_app(cx);
                }
                cx.notify();
            });
        }));
    }

    /// How many entries or lines the open tab lists.
    pub fn len(&self) -> usize {
        match self.tab {
            LogTab::Git => self.git.len(),
            LogTab::App => self.app.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The text of line `ix` of the open tab.
    pub fn line(&self, ix: usize) -> String {
        let sc = self.scoping();
        match self.tab {
            LogTab::Git => self
                .git
                .get(ix)
                .map(|e| entry_header(e, &sc))
                .unwrap_or_default(),
            LogTab::App => self
                .app
                .get(ix)
                .map(|r| record_line(r, &sc))
                .unwrap_or_default(),
        }
    }

    /// The level of line `ix`.
    pub fn level_of(&self, ix: usize) -> Level {
        match self.tab {
            LogTab::Git => self.git.get(ix).map_or(Level::Info, |e| e.level),
            LogTab::App => self.app.get(ix).map_or(Level::Info, |r| r.level),
        }
    }

    /// Records per level for the toggles' counts.
    pub fn counts(&self) -> [usize; 5] {
        level_counts(
            &self.app_all,
            &self.scoping(),
            self.view_level,
            &self.filter_cache,
        )
    }

    /// The Scope box's text now.
    pub fn scope_text(&self) -> String {
        super::log_model::scope_label(&self.scope, self.active.as_deref())
    }

    /// The text a copy of the selected entry puts on the clipboard.
    pub fn selected_text(&self) -> Option<String> {
        match self.tab {
            LogTab::Git => self.git.get(self.selected).map(FeedEntry::to_text),
            LogTab::App => self.app.get(self.selected).map(Record::to_line),
        }
    }

    /// Every line shown, oldest first, as text.
    pub fn all_text(&self) -> String {
        match self.tab {
            LogTab::Git => self
                .git
                .iter()
                .map(FeedEntry::to_text)
                .collect::<Vec<_>>()
                .join("\n\n"),
            LogTab::App => self
                .app
                .iter()
                .rev()
                .map(Record::to_line)
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    // ---- what the controls do ------------------------------------------------------------------

    pub fn set_tab(&mut self, tab: LogTab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            self.selected = 0;
            self.hscroll = 0.0;
            self.widest.set(0.0);
            self.note = None;
            self.popup = None;
            if tab == LogTab::App {
                self.read_app(cx);
            }
            self.refilter();
            cx.notify();
        }
    }

    /// A display toggle: a level above the recording level has nothing to show, so it only explains itself.
    pub fn toggle_level(&mut self, level: Level, cx: &mut Context<Self>) {
        if level > self.view_level {
            self.note = Some(m::why_level_off(level_name(self.view_level)));
        } else {
            self.levels.toggle(level);
        }
        self.refilter();
        cx.notify();
    }

    pub fn set_levels(&mut self, levels: Levels, cx: &mut Context<Self>) {
        self.levels = levels;
        self.refilter();
        cx.notify();
    }

    /// Opens the Scope box's list, as `s` and the palette do.
    pub fn open_scope_list(&mut self, cx: &mut Context<Self>) {
        self.ws_cache = workspaces();
        let sc = self.scoping();
        let options = scope_options(
            self.home,
            &self.scope,
            &sc,
            &self.backend.host().feed(),
            &self.app_all,
        );
        let at = options
            .iter()
            .position(|(_, v)| *v == super::log_model::scope_value(&self.scope))
            .unwrap_or(0);
        self.popup = Some((Popup::Scope, options, at));
        cx.notify();
    }

    /// Opens the Level box's list (`l`).
    pub fn open_level_list(&mut self, cx: &mut Context<Self>) {
        if self.tab != LogTab::App {
            return;
        }
        let options: Vec<(String, String)> = Level::ALL
            .iter()
            .map(|l| (level_name(*l).to_string(), level_value(*l).to_string()))
            .collect();
        let at = Level::ALL
            .iter()
            .position(|l| *l == self.view_level)
            .unwrap_or(0);
        self.popup = Some((Popup::Level, options, at));
        cx.notify();
    }

    /// Row `ix` of the open list was picked.
    pub fn pick(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some((which, options, _)) = self.popup.take() else {
            return;
        };
        let Some((_, value)) = options.get(ix).cloned() else {
            return;
        };
        match which {
            Popup::Scope => {
                if let Some(scope) = scope_of_value(&value) {
                    // An explicit choice applies to both tabs and is what this entry point opens on next time.
                    super::activity_log_render::remember(cx, self.home, scope.clone());
                    self.scope = scope;
                    self.selected = 0;
                }
            }
            Popup::Level => {
                if let Some(level) = Level::parse(&value) {
                    self.choose_level(level);
                }
            }
        }
        self.refilter();
        cx.notify();
    }

    pub fn move_popup(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some((_, options, at)) = self.popup.as_mut() {
            let last = options.len().saturating_sub(1) as isize;
            *at = (*at as isize + delta).clamp(0, last) as usize;
            cx.notify();
        }
    }

    /// The level box picked `level`: the view follows, and when the file only records less than that,
    /// recording is raised (and saved) so lines appear.
    fn choose_level(&mut self, level: Level) {
        self.view_level = level;
        let recording = gitpoulpi_log::global().map(|l| l.level());
        if recording.is_some_and(|r| level > r) {
            gitpoulpi_log::set_level(level);
            if let Some(path) = gitpoulpi_config::Settings::resolve_ambient()
                .ok()
                .and_then(|s| s.file().map(std::path::Path::to_path_buf))
            {
                let _ = gitpoulpi_config::set_in_file(&path, "log.level", level_value(level));
            }
            self.note = Some(m::recording_raised(level_name(level)));
        }
    }

    /// Back to the list after typing in the filter.
    pub fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// `/`: types in the filter.
    pub fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab == LogTab::App {
            let handle = self.filter.read(cx).focus_handle(cx);
            handle.focus(window, cx);
        }
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.selected = ix.min(self.len().saturating_sub(1));
        // Open entries take several rows: the row of the selection is its header's.
        self.sync_rows();
        let row = match self.tab {
            LogTab::Git => self.header_row(self.selected).unwrap_or(0),
            LogTab::App => self.app_row(self.selected),
        };
        self.reveal(row);
        cx.notify();
    }

    pub fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let at = self.selected.saturating_add_signed(delta);
        self.select(at, cx);
    }

    /// Scrolls the one-line rows sideways, from the start up to where the widest one ends.
    pub fn scroll_by(&mut self, dx: f32, cx: &mut Context<Self>) {
        self.hscroll = (self.hscroll + dx).clamp(0.0, self.hscroll_max());
        cx.notify();
    }

    /// How far the rows can scroll sideways: the widest painted one-line row less the list's width.
    pub fn hscroll_max(&self) -> f32 {
        let room = self.scroll.viewport_bounds().size.width.as_f32();
        (self.widest.get() - room).max(0.0)
    }

    /// The index in the list's rows of the first row of Application record `ix` (a record of several
    /// lines takes several rows).
    pub fn app_row(&self, ix: usize) -> usize {
        self.app
            .iter()
            .take(ix)
            .map(|r| r.message.lines().count().max(1))
            .sum()
    }

    /// Scrolls the list so row `row` shows whole. Rows not laid out yet count as no height, so the next
    /// frames ask again, once the rows on the way have been measured.
    pub(super) fn reveal(&mut self, row: usize) {
        let top = self.scroll.logical_scroll_top();
        self.scroll.scroll_to_reveal_item(row);
        self.revealing = Some(Revealing {
            row,
            left: REVEAL_FRAMES,
            total: REVEAL_MAX_FRAMES,
            top,
        });
    }

    /// The index in the list's rows of the header of the Git entry at `ix` (open entries take more rows).
    pub fn header_row(&self, ix: usize) -> Option<usize> {
        (ix < self.git.len()).then(|| {
            self.git[..ix]
                .iter()
                .map(|e| {
                    if self.expanded.contains(&e.id) {
                        2 + super::log_model::entry_details(e).len()
                    } else {
                        1
                    }
                })
                .sum()
        })
    }

    /// Scrolls to the Copy and remedy buttons under the open entry at `ix`.
    pub fn reveal_buttons(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let (Some(head), Some(e)) = (self.header_row(ix), self.git.get(ix)) {
            if self.expanded.contains(&e.id) {
                let at = head + 1 + super::log_model::entry_details(e).len();
                self.sync_rows();
                self.reveal(at);
                cx.notify();
            }
        }
    }

    /// Where the Git entry `id` is in the list now.
    pub fn git_index(&self, id: u64) -> Option<usize> {
        self.git.iter().position(|e| e.id == id)
    }

    /// Opens or closes the details of the Git entry at `ix` (a click on its header, Enter, Space).
    pub fn toggle_entry(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(id) = self.git.get(ix).map(|e| e.id) else {
            return;
        };
        match self.expanded.iter().position(|x| *x == id) {
            Some(at) => {
                self.expanded.remove(at);
            }
            None => self.expanded.push(id),
        }
        self.selected = ix;
        // An opened entry shows from its header down; its details are what was asked for. The list learns
        // of the new rows first, or the splice that follows would move the scroll back.
        self.sync_rows();
        if self.expanded.contains(&id) {
            if let Some(at) = self.header_row(ix) {
                self.scroll.scroll_to(ListOffset {
                    item_ix: at,
                    offset_in_item: gpui_kit::px(0.0),
                });
            }
        }
        cx.notify();
    }

    /// Selects the next (or previous) error or warning of the open tab.
    pub fn step_problem(&mut self, forward: bool, cx: &mut Context<Self>) {
        let levels: Vec<Level> = (0..self.len()).map(|i| self.level_of(i)).collect();
        // The lists run newest first, so "next" (further down) goes to older lines.
        match next_problem(&levels, Some(self.selected), forward) {
            Some(i) => self.select(i, cx),
            None => {
                self.note = Some(m::APP_EMPTY.get().to_string());
                cx.notify();
            }
        }
    }

    /// From a line of the Application tab: the Git operations entry of the operation it belongs to (the
    /// failed entry nearest in time).
    pub fn show_operation(&mut self, cx: &mut Context<Self>) {
        if self.tab != LogTab::App {
            return;
        }
        let Some(ts) = self.app.get(self.selected).map(|r| r.ts_ms) else {
            self.note = Some(m::APP_SELECT_FIRST.get().to_string());
            cx.notify();
            return;
        };
        let best = self
            .git
            .iter()
            .enumerate()
            .filter(|(_, e)| e.is_problem())
            .min_by_key(|(_, e)| (e.ts_ms - ts).abs())
            .map(|(i, _)| i);
        match best {
            Some(i) => {
                let id = self.git[i].id;
                self.set_tab(LogTab::Git, cx);
                if !self.expanded.contains(&id) {
                    self.expanded.push(id);
                }
                self.select(i, cx);
            }
            None => {
                self.note = Some(m::APP_NO_OPERATION.get().to_string());
                cx.notify();
            }
        }
    }

    fn copy(&mut self, what: &str, text: String, cx: &mut Context<Self>) {
        let preview: String = text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(40)
            .collect();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let said = msg::input::copied(what, preview.trim().to_string());
        status::set(cx, said.clone());
        self.note = Some(said);
        cx.notify();
    }

    /// Copies the selected entry (the Git tab's `c` and each entry's Copy button).
    pub fn copy_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            let what = match self.tab {
                LogTab::Git => m::WHAT_ERROR.get(),
                LogTab::App => m::WHAT_LOG.get(),
            };
            self.copy(what, text, cx);
        }
    }

    /// Copies entry `ix` of the Git tab.
    pub fn copy_entry(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(text) = self.git.get(ix).map(FeedEntry::to_text) {
            self.copy(m::WHAT_ERROR.get(), text, cx);
        }
    }

    /// Copies every line shown (what the scope, the levels and the filter let through).
    pub fn copy_all(&mut self, cx: &mut Context<Self>) {
        let text = gitpoulpi_core::redact(&self.all_text());
        if !text.is_empty() {
            self.copy(m::WHAT_LOG.get(), text, cx);
        }
    }

    /// Carries out remedy `nth` of entry `ix`: the window closes (Settings or the running action show
    /// behind it).
    pub fn run_remedy(
        &mut self,
        ix: usize,
        nth: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(remedy) = self
            .git
            .get(ix)
            .and_then(|e| e.remedies().into_iter().nth(nth))
        else {
            return;
        };
        use gitpoulpi_link::friendly::RemedyStep;
        let backend = self.backend.clone();
        window.close_dialog(cx);
        match remedy.step() {
            RemedyStep::Submit(action) => {
                backend.submit(action);
            }
            RemedyStep::OpenIntegrations => {
                crate::settings::open_integrations(None, false, window, cx);
            }
            RemedyStep::OpenRepoAuth => {
                crate::settings::open(Some(gitpoulpi_app::settings::Page::RepoAuth), window, cx);
            }
        }
    }

    /// Shows the log files' folder in the system's file manager.
    pub fn open_folder(&mut self, cx: &mut Context<Self>) {
        match self.dir.clone() {
            Some(dir) => cx.reveal_path(&dir),
            None => {
                self.note = Some(m::MEMORY_ONLY.get().to_string());
                cx.notify();
            }
        }
    }

    /// Asks before emptying the application log; the answer is never "clear" by default.
    pub fn ask_clear(&mut self, cx: &mut Context<Self>) {
        let me = cx.weak_entity();
        let window = self.window;
        let spec = Spec {
            title: m::CLEAR_TITLE.get().to_string(),
            lines: vec![m::CLEAR_QUESTION.get().to_string()],
            // The terminal UI's order: Cancel (focused), then Clear; `y` clears, `n` cancels.
            choices: vec![
                Choice::new(m::CLEAR_CANCEL.get()).key('n'),
                Choice::destructive(m::CLEAR_CONFIRM.get()).key('y'),
            ],
            hint: m::CLEAR_HINT.get().to_string(),
            highlight_first: true,
            yes_no_keys: false,
        };
        cx.defer(move |cx| {
            let _ = window.update(cx, move |_, window, cx| {
                dialogs::open_buttons(
                    window,
                    cx,
                    spec,
                    0,
                    move |ix, cx| {
                        if ix == 1 {
                            let _ = me.update(cx, |this, cx| this.clear_now(cx));
                        }
                    },
                    || {},
                );
            });
        });
    }

    fn clear_now(&mut self, cx: &mut Context<Self>) {
        self.clear_task = Some(cx.spawn(async move |this, cx| {
            cx.background_spawn(async { clear_app_log() }).await;
            let _ = this.update(cx, |this, cx| {
                this.app_all.clear();
                this.refilter();
                let said = m::CLEAR_DONE.get().to_string();
                status::set(cx, said.clone());
                this.note = Some(said);
                this.read_app(cx);
                cx.notify();
            });
        }));
    }
}

/// The workspaces and their repositories, for the Scope box (a file read on the user's action).
fn workspaces() -> Vec<(String, Vec<PathBuf>)> {
    gitpoulpi_link::workspaces_store::load()
        .workspaces
        .into_iter()
        .map(|w| (w.name, w.repos))
        .collect()
}

/// The open Activity Log, if any.
pub fn current(cx: &App) -> Option<Entity<ActivityView>> {
    cx.try_global::<OpenLog>().and_then(|o| o.0.upgrade())
}
