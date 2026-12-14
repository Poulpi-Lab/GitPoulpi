//! The Home tab: the repository manager. Four sections (open repositories, favorites, recent, all)
//! over the session's tabs and the favorites and recent lists, one search box that filters all of
//! them, the Browse, Clone and Init buttons, and a row per repository with its branch, ahead and
//! behind, changes and path. The terminal UI's `repo_manager`, with a desktop's mouse and menus.
//!
//! The view owns its data (`model.rs`) and the probe that fills the rows in (`facts.rs`, only while it is
//! on screen); everything that touches tabs or the daemon is an event the window's shell carries out
//! ([`HomeEvent`]), so the Home never reaches into another tab.

pub mod facts;
pub mod model;
pub mod view;
pub use view::short_path;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use facts::RepoFacts;
use gitpoulpi_app::keymap::Action;
use gitpoulpi_i18n::msg;
use gitpoulpi_session::repo_path_key;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels,
    Point, ScrollHandle, Subscription, Task, Window,
};

use crate::app::tabs::store::SessionStore;
use crate::daemon::Shared;
use model::{build_known, HomeModel, Row, RowAct};

/// What the Home asks the window to do.
#[derive(Debug, Clone)]
pub enum HomeEvent {
    /// Open the repository as a tab, or switch to its tab.
    Open(PathBuf),
    CloseTab(usize),
    CloseAllTabs,
    Browse,
    Clone,
    Init,
    /// The repository's menu at a point.
    Menu {
        path: PathBuf,
        at: Point<Pixels>,
    },
    /// Run the default "Open in" entry on the folder.
    OpenIn(PathBuf),
    /// A line for the status line.
    Say(String),
    /// Back to the tab that was on screen before the Home (`Esc`).
    Back,
}

/// What a command does on the Home (the registry's `Management` commands and the `home.*` keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeOp {
    OpenSelected,
    ToggleFavorite,
    CloseOrRemove,
    Menu,
    CopyPath,
    OpenIn,
    Search,
    CollapseAll,
    ExpandAll,
    CloseAllTabs,
    RemoveFromList,
    RemoveAllRecent,
}

impl EventEmitter<HomeEvent> for HomeView {}

pub struct HomeView {
    pub model: HomeModel,
    store: SessionStore,
    tabs: Vec<PathBuf>,
    facts: HashMap<String, RepoFacts>,
    input: Entity<InputState>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    pub(crate) backend: Shared,
    /// The one-line message at the bottom: what just happened, or why it did not.
    pub message: Option<String>,
    active: bool,
    /// The repository the pointer is over (its row shows the buttons).
    hover: Option<usize>,
    follow: bool,
    probe: Option<Task<()>>,
    pump: Option<Task<()>>,
    /// How many times the rows were probed (tests).
    pub probes: u64,
    /// Shown as the transient New tab (`+`, Alt+T): the title says so.
    pub(crate) new_tab: bool,
    _subs: Vec<Subscription>,
}

impl HomeView {
    pub fn new(
        store: SessionStore,
        backend: Shared,
        tabs: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let km = gitpoulpi_app::keymap::current();
        let hint = msg::home::search_prompt(format!(" ({})", km.shown(Action::HomeSearch)));
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        crate::hints::follow(
            &input,
            || {
                let km = gitpoulpi_app::keymap::current();
                msg::home::search_prompt(format!(" ({})", km.shown(Action::HomeSearch)))
            },
            cx,
        );
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut HomeView, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    this.model.set_query(&text);
                    this.follow = true;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.open_selected(window, cx);
                }
                _ => {}
            },
        )];
        let mut this = Self {
            model: HomeModel::default(),
            store,
            tabs,
            facts: HashMap::new(),
            input,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            backend,
            message: None,
            active: false,
            hover: None,
            follow: true,
            probe: None,
            pump: None,
            probes: 0,
            new_tab: false,
            _subs: subs,
        };
        this.reload(cx);
        this.start_pump(cx);
        this
    }

    /// Re-reads the three lists (a tab opened or closed, a star, a forgotten entry). The probe's answers
    /// are kept.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (favorites, recents) = self.store.tidy_lists();
        let facts = &self.facts;
        let repos = build_known(&self.tabs, &favorites, &recents, &|p| {
            facts.get(&repo_path_key(p)).cloned()
        });
        if self.model.repos.is_empty() && self.model.query.is_empty() {
            self.model = HomeModel::new(repos);
        } else {
            self.model.set_repos(repos);
        }
        cx.notify();
    }

    /// The window's tabs changed.
    pub fn set_tabs(&mut self, tabs: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.tabs = tabs;
        self.reload(cx);
    }

    /// The Home came on screen or went away. Only while it is shown are the rows probed and the jobs
    /// of its link redrawn.
    /// Whether the view shows as the transient New tab (its title says so).
    pub fn is_new_tab(&self) -> bool {
        self.new_tab
    }

    /// The view is (or stops being) the transient New tab.
    pub fn set_new_tab(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.new_tab != on {
            self.new_tab = on;
            cx.notify();
        }
    }

    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.active = active;
        if active {
            self.reload(cx);
            self.start_probe(cx);
        } else {
            self.probe = None;
        }
    }

    /// Clears the search and puts the keyboard on it (a "New tab": typing filters at once).
    pub fn fresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.model.set_query("");
        self.focus_search(window, cx);
    }

    /// Types `text` into the search: the list filters at once (an agent's `show home`).
    pub fn set_filter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        self.model.set_query(text);
        cx.notify();
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.read(cx).focus_handle(cx).focus(window, cx);
    }

    pub fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    /// Whether the search field has the keyboard.
    pub fn search_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.input.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Whether anything of the Home has the keyboard.
    pub fn has_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.contains_focused(window, cx) || self.search_focused(window, cx)
    }

    // ---- the probe and the jobs pump -------------------------------------------------------------------

    fn start_probe(&mut self, cx: &mut Context<Self>) {
        let paths: Vec<PathBuf> = self
            .model
            .repos
            .iter()
            .filter(|r| r.available())
            .map(|r| r.path.clone())
            .take(80)
            .collect();
        self.probes += 1;
        self.probe = Some(cx.spawn(async move |this, cx| {
            for path in paths {
                let p = path.clone();
                let found = cx
                    .background_executor()
                    .spawn(async move { facts::probe(&p) })
                    .await;
                let Some(found) = found else { continue };
                let done = this.update(cx, |this, cx| {
                    this.facts.insert(repo_path_key(&path), found.clone());
                    for r in this.model.repos.iter_mut() {
                        if repo_path_key(&r.path) == repo_path_key(&path) {
                            r.facts = Some(found.clone());
                        }
                    }
                    cx.notify();
                });
                if done.is_err() {
                    return;
                }
            }
        }));
    }

    /// The Home's own link only shows the session's jobs: what it queues is taken and dropped, and the
    /// view redrawn while it is on screen. No wake, no work.
    fn start_pump(&mut self, cx: &mut Context<Self>) {
        let notifier = self.backend.notifier().clone();
        let backend = self.backend.clone();
        let mut seen = notifier.epoch();
        self.pump = Some(cx.spawn(async move |this, cx| loop {
            notifier.changed(&mut seen).await;
            drop(backend.with_link(|l| l.drain()));
            if this
                .update(cx, |this, cx| {
                    if this.active {
                        cx.notify();
                    }
                })
                .is_err()
            {
                break;
            }
        }));
    }

    // ---- commands ---------------------------------------------------------------------------------------

    fn say(&mut self, text: String, cx: &mut Context<Self>) {
        self.message = Some(text.clone());
        cx.emit(HomeEvent::Say(text));
        cx.notify();
    }

    fn open_selected(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.model.selected_row() {
            self.activate_row(row, cx);
        }
    }

    /// Enter, a double click or the Open / Switch button on a row.
    pub fn activate_row(&mut self, row: Row, cx: &mut Context<Self>) {
        match row {
            Row::Header(s) => {
                self.model.toggle_section(s);
                cx.notify();
            }
            Row::Empty(_) => {}
            Row::Repo { .. } => {
                let key = gitpoulpi_app::keymap::current()
                    .shown(Action::HomeCloseRepo)
                    .to_string();
                let act = self.model.activate(row, &key);
                self.carry_out(act, cx);
            }
        }
    }

    pub fn close_or_remove(&mut self, row: Row, cx: &mut Context<Self>) {
        let act = self.model.close_or_remove(row);
        self.carry_out(act, cx);
    }

    fn carry_out(&mut self, act: RowAct, cx: &mut Context<Self>) {
        match act {
            RowAct::Nothing => {}
            RowAct::Open(path) => cx.emit(HomeEvent::Open(path)),
            RowAct::Gone(text) => self.say(text, cx),
            RowAct::CloseTab(i) => cx.emit(HomeEvent::CloseTab(i)),
            RowAct::RemoveRecent(path) => {
                self.store.forget_recent(&path);
                let name = crate::app::tabs::store::name_for(&path);
                self.reload(cx);
                self.say(msg::tabs::removed_from_recent(&name), cx);
            }
            RowAct::ToggleFavorite(path) => self.toggle_favorite(&path, cx),
            RowAct::RemoveFromList(path) => {
                self.store.forget_everywhere(&path);
                let name = crate::app::tabs::store::name_for(&path);
                self.reload(cx);
                self.say(msg::tabs::removed_from_lists_kept(&name), cx);
            }
        }
    }

    pub fn toggle_favorite(&mut self, path: &Path, cx: &mut Context<Self>) {
        let name = crate::app::tabs::store::name_for(path);
        let now = self.store.toggle_favorite(path);
        self.reload(cx);
        let text = if now {
            msg::tabs::favorite_added(&name)
        } else {
            msg::tabs::favorite_removed(&name)
        };
        self.say(text, cx);
    }

    /// Runs a command on the Home.
    pub fn run(&mut self, op: HomeOp, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.model.selected_row();
        match op {
            HomeOp::OpenSelected => self.open_selected(window, cx),
            HomeOp::ToggleFavorite => match self.model.selected_repo().map(|r| r.path.clone()) {
                Some(path) => self.toggle_favorite(&path, cx),
                None => self.say(msg::tabs::NO_REPO_SELECTED.get().to_string(), cx),
            },
            HomeOp::CloseOrRemove => match selected {
                Some(row) => self.close_or_remove(row, cx),
                None => self.say(msg::tabs::NO_REPO_SELECTED.get().to_string(), cx),
            },
            HomeOp::Menu => match self.model.selected_repo().map(|r| r.path.clone()) {
                Some(path) => {
                    let at = window.mouse_position();
                    cx.emit(HomeEvent::Menu { path, at });
                }
                None => self.say(msg::tabs::NO_REPO_SELECTED.get().to_string(), cx),
            },
            HomeOp::CopyPath => match self.model.selected_repo().map(|r| r.path.clone()) {
                Some(path) => self.copy_path(&path, cx),
                None => self.say(msg::tabs::NO_REPO_SELECTED.get().to_string(), cx),
            },
            HomeOp::OpenIn => match self.model.selected_repo().map(|r| r.path.clone()) {
                Some(path) => cx.emit(HomeEvent::OpenIn(path)),
                None => self.say(msg::tabs::NO_REPO_SELECTED.get().to_string(), cx),
            },
            HomeOp::Search => self.focus_search(window, cx),
            HomeOp::CollapseAll => {
                self.model.set_collapsed_all(true);
                cx.notify();
            }
            HomeOp::ExpandAll => {
                self.model.set_collapsed_all(false);
                cx.notify();
            }
            HomeOp::CloseAllTabs => cx.emit(HomeEvent::CloseAllTabs),
            HomeOp::RemoveFromList => match self.model.selected_repo().map(|r| r.path.clone()) {
                Some(path) => self.carry_out(RowAct::RemoveFromList(path), cx),
                None => self.say(msg::tabs::NO_REPO_SELECTED.get().to_string(), cx),
            },
            HomeOp::RemoveAllRecent => {
                self.store.clear_recent();
                self.reload(cx);
                self.say(msg::tabs::CLEARED_RECENT.get().to_string(), cx);
            }
        }
    }

    pub fn copy_path(&mut self, path: &Path, cx: &mut Context<Self>) {
        // As the user would type it: this platform's separators only (the system backend names a repository
        // `D:/src/repo` on Windows).
        let text = gitpoulpi_core::paths::native_separators(path);
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.say(
            msg::input::copied(msg::tabs::REPOSITORY_PATH.get(), text),
            cx,
        );
    }

    /// Keys of the list (Up / Down, paging, Enter, folding, Escape); the letters (`f`, `x`, `y`, `o`,
    /// `b`, `c`, `i`, `/`, `-`, `+`) are registry commands resolved by the window's keymap.
    pub fn key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let page = 10;
        match key {
            // Up on the list's first row goes back to the search above it, its text selected so typing
            // replaces it.
            "up" if self.model.selected == 0 && !self.search_focused(window, cx) => {
                self.input.update(cx, |i, cx| {
                    i.focus_handle(cx).focus(window, cx);
                    i.select_all(window, cx);
                });
            }
            "up" | "k" => self.model.move_selection(-1),
            "down" | "j" => self.model.move_selection(1),
            "pageup" => self.model.move_selection(-page),
            "pagedown" => self.model.move_selection(page),
            "home" => self.model.move_selection(isize::MIN / 2),
            "end" => self.model.move_selection(isize::MAX / 2),
            "enter" => self.open_selected(window, cx),
            "space" => {
                let s = self.model.section_of(self.model.selected);
                self.model.toggle_section(s);
            }
            "left" => {
                let s = self.model.section_of(self.model.selected);
                if !self.model.collapsed.contains(&s) {
                    self.model.toggle_section(s);
                }
            }
            "right" => {
                let s = self.model.section_of(self.model.selected);
                if self.model.collapsed.contains(&s) {
                    self.model.toggle_section(s);
                }
            }
            "escape" => {
                cx.emit(HomeEvent::Back);
                return true;
            }
            _ => return false,
        }
        self.follow = true;
        cx.notify();
        true
    }
}

impl Focusable for HomeView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}
