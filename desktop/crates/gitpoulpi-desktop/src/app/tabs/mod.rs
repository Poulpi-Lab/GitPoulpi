//! The window's tabs: the Home tab and one tab per open repository, as in the terminal UI.
//!
//! [`Shell`] is the window's root view. It owns the tab list, the Home view and a [`Workspace`] per
//! repository tab (each with its own link to the session daemon, built the first time its tab is shown),
//! draws the title bar, the menu bar and the tab bar, and shows the one tab that is on screen. An inactive
//! tab keeps its state (selection, panes, open diff) and does nothing: it is not drawn, its link's news is
//! folded into a small record applied when it comes back (`live.rs`), and nothing polls.
//!
//! | Module        | Role |
//! |---------------|------|
//! | `model`       | the pure rules: which tab closes where, next / previous, the close questions |
//! | `store`       | the session file of `gitpoulpi-session`, persisted as the terminal UI persists it |
//! | `startup`     | which tab a start opens on (`general.startup_tab_*`) |
//! | `bar`         | the tab bar (top, bottom or left column), scrolling, drag to reorder |
//! | `menu`        | the repository menu of a tab and of a Home row |
//! | `make`        | the clone and init forms |
//! | `radar`       | the Radar tab, right after the Home: opening, closing, the view's events |
//! | `worktree_gone` | a removed worktree closes its tabs and shows the repository's |
//! | `warm`        | which tabs keep their data out of sight; the others give it back and read it again |

mod actions;
mod agent;
mod agent_look;
mod agent_propose;
pub mod bar;
mod external;
mod make;
pub mod menu;
pub mod model;
mod notes;
mod radar;
pub mod warm;
use warm::{THAW_POLL, THAW_WAIT};
mod workspaces;
pub use workspaces::Chip;
pub mod startup;
pub use startup::{Launch, Plan};
pub mod store;
mod worktree_gone;
pub use worktree_gone::note_worktrees;

use std::path::{Path, PathBuf};

use gitpoulpi_config::TabsPosition;
use gitpoulpi_i18n::msg;
use gitpoulpi_session::same_repo_path;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    div, AnyWindowHandle, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _,
    Global, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, WeakEntity, Window,
};

use super::actions::WorkspaceHandle;
use super::workspace::{TabNote, Workspace};
use crate::commands::context::WindowState;
use crate::commands::status;
use crate::daemon::{find_root, Backend, Shared};
use crate::dialogs::{self, Choice, Spec};
use crate::menu::MenuBar;
use crate::panels::home::{HomeEvent, HomeView};
use crate::panels::radar::RadarView;
use crate::panels::workspaces::WorkspacesView;
use crate::prefs::PrefsStore;
use crate::theme::Skin;
use bar::BarState;
use menu::PopMenu;
use model::CloseKind;
pub use model::Which;
use store::SessionStore;

/// Weak handle to the window's shell.
struct ShellHandle(WeakEntity<Shell>);
impl Global for ShellHandle {}

/// The shell of the main window, once it exists.
pub fn shell_of(cx: &App) -> Option<Entity<Shell>> {
    cx.try_global::<ShellHandle>().and_then(|h| h.0.upgrade())
}

/// Opens the repository enclosing `path` in its own tab, or focuses the tab it already has. Callable from
/// anywhere (a menu, a form's answer, a finished action): the work runs on the window once the current
/// update is over.
pub fn open_in_tab(path: PathBuf, cx: &mut App) {
    let Some(shell) = shell_of(cx) else { return };
    let window = shell.read(cx).window;
    cx.defer(move |cx| {
        let _ = window.update(cx, move |_, window, cx| {
            shell.update(cx, |s, cx| s.open_path(&path, window, cx));
        });
    });
}

/// What a tab is: a repository path, its name, and its workspace once it was shown.
pub struct RepoTab {
    pub path: PathBuf,
    pub name: String,
    pub ws: Option<Entity<Workspace>>,
    _note: Option<Subscription>,
}

struct OpenMenu {
    view: Entity<PopMenu>,
    back_to: Option<FocusHandle>,
    _sub: Subscription,
}

pub struct Shell {
    pub(crate) session: String,
    pub(crate) store: SessionStore,
    pub(crate) tabs: Vec<RepoTab>,
    pub(crate) active: Which,
    /// The repository tab that was on screen before the Home (`Esc` goes back to it); `None`: nothing.
    previous: Option<PathBuf>,
    /// The Home shows as the transient "New tab" (`+`, Alt+T): a tab of its own after the repository tabs,
    /// the Home tab not lit; gone as soon as another tab (the Home one included) is shown.
    pub(crate) new_tab: bool,
    pub(crate) home: Entity<HomeView>,
    /// The Radar view, while its tab is open and has been shown.
    pub(crate) radar: Option<(Entity<RadarView>, Subscription)>,
    /// The user closed the Radar tab (kept in the session file).
    pub(crate) radar_closed: bool,
    /// The Workspaces view, while its tab is open and has been shown.
    pub(crate) workspaces: Option<(Entity<WorkspacesView>, Subscription)>,
    /// The Workspaces tab is open (kept in the session file).
    pub(crate) workspaces_open: bool,
    /// The Release notes view, while its tab is open.
    pub(crate) notes: Option<Entity<crate::updates::notes::NotesView>>,
    /// What the tab bar's workspace chip shows: the workspaces and the session's active one.
    pub(crate) ws_chip: workspaces::Chip,
    /// The workspace the open row menu is about.
    pub(crate) ws_menu_target: Option<String>,
    pub(crate) home_backend: Shared,
    home_menu: Entity<MenuBar>,
    pub(crate) window: AnyWindowHandle,
    pub(crate) bar: BarState,
    menu: Option<OpenMenu>,
    /// The workspace chip's open list (`workspaces.rs`).
    pub(crate) ws_combo: Option<crate::combo_popup::Open<()>>,
    /// The title bar's "Open in" list (`Alt+O`), for the folder it was opened on.
    pub(crate) open_in_combo: Option<crate::combo_popup::Open<PathBuf>>,
    group_seen: bool,
    /// Clones in flight (destination folders), so a second one into the same folder is refused.
    pub(crate) cloning: Vec<PathBuf>,
    /// What the Radar wants run in the tab of the repository the open Clone dialog makes.
    pub(crate) clone_then: Option<gitpoulpi_link::radar::pending::Pending>,
    /// The same, once its clone started: by destination folder.
    pub(crate) clone_carry: Vec<(PathBuf, gitpoulpi_link::radar::pending::Pending)>,
    /// The linked worktrees the tabs' Refs panes listed (`worktree_gone.rs`): a gone one closes its tabs.
    known_worktrees: Vec<worktree_gone::Known>,
    _subs: Vec<Subscription>,
    /// The window as a viewer of an AI agent's view intents (`agent.rs`).
    pub(crate) agent: crate::agent_view::AgentView,
    /// A commit an agent asked for, on its way to the Log.
    agent_reveal: Option<Box<agent::Reveal>>,
    agent_look: Option<Box<agent_look::Look>>,
    /// Settings, Help or the palette was opened by an intent (Back closes it).
    agent_overlay: bool,
    _agent_pump: Option<gpui_kit::Task<()>>,
    _agent_timer: Option<gpui_kit::Task<()>>,
    _agent_keys: Option<Subscription>,
    _agent_focus: Option<Subscription>,
    /// The session file as last seen, and the timer that looks at it (`external.rs`).
    session_stamp: external::Stamp,
    _external_tabs: Option<gpui_kit::Task<()>>,
    /// How many frames the window drew (every frame draws the shell).
    renders: std::cell::Cell<u64>,
    /// The repository tabs that keep their data out of sight (`warm.rs`).
    warm: warm::Warm,
    /// A tab whose Log is read again before it is shown: its path and the wait.
    thawing: Option<(PathBuf, gpui_kit::Task<()>)>,
}

impl Shell {
    /// How many frames the window drew.
    pub fn renders(&self) -> u64 {
        self.renders.get()
    }

    pub fn new(
        session: String,
        store: SessionStore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let home_backend = Backend::start_home(session.clone());
        let home = {
            let (store, backend) = (store.clone(), home_backend.clone());
            cx.new(|cx| HomeView::new(store, backend, Vec::new(), window, cx))
        };
        let home_menu = cx.new(MenuBar::new);
        let subs = vec![
            cx.subscribe_in(&home, window, |this, _, ev: &HomeEvent, window, cx| {
                this.on_home_event(ev.clone(), window, cx)
            }),
        ];
        let weak = cx.weak_entity();
        cx.set_global(ShellHandle(weak));
        let group_seen = PrefsStore::get(cx).common().general.group_worktree_tabs;
        let radar_closed = store.radar_closed();
        let workspaces_open = store.workspaces_open();
        let ws_chip = workspaces::Chip::load(&store);
        Self {
            session,
            store,
            tabs: Vec::new(),
            active: Which::Home,
            previous: None,
            new_tab: false,
            home,
            radar: None,
            radar_closed,
            workspaces: None,
            workspaces_open,
            notes: None,
            ws_chip,
            ws_menu_target: None,
            home_backend,
            home_menu,
            window: window.window_handle(),
            bar: BarState::default(),
            menu: None,
            ws_combo: None,
            open_in_combo: None,
            group_seen,
            cloning: Vec::new(),
            clone_then: None,
            clone_carry: Vec::new(),
            known_worktrees: Vec::new(),
            _subs: subs,
            agent: crate::agent_view::AgentView::new(
                PrefsStore::get(cx).ui().allow_agent_view_control,
            ),
            agent_reveal: None,
            agent_look: None,
            agent_overlay: false,
            _agent_pump: None,
            _agent_timer: None,
            _agent_keys: None,
            _agent_focus: None,
            session_stamp: None,
            _external_tabs: None,
            renders: std::cell::Cell::new(0),
            warm: warm::Warm::default(),
            thawing: None,
        }
    }

    // ---- reading ---------------------------------------------------------------------------------------

    /// The repository tab on screen, if one is.
    pub fn active_workspace(&self) -> Option<Entity<Workspace>> {
        self.workspace_at(self.active.index()?)
    }

    pub fn workspace_at(&self, ix: usize) -> Option<Entity<Workspace>> {
        self.tabs.get(ix)?.ws.clone()
    }

    /// Where the tab bar sits (`ui.tabs_position`): a row at the top or the bottom, or a column at the
    /// left edge. Every position the setting has is honoured.
    pub fn tabs_position(cx: &App) -> TabsPosition {
        PrefsStore::get(cx).ui().tabs_position
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn active_tab(&self) -> Which {
        self.active
    }

    /// The names of the repository tabs in order.
    pub fn tab_names(&self) -> Vec<String> {
        self.tabs.iter().map(|t| t.name.clone()).collect()
    }

    pub fn tab_paths(&self) -> Vec<PathBuf> {
        self.tabs.iter().map(|t| t.path.clone()).collect()
    }

    pub fn index_of(&self, path: &Path) -> Option<usize> {
        self.tabs.iter().position(|t| same_repo_path(&t.path, path))
    }

    /// The transient New tab is open (`new_tab`).
    pub fn new_tab_open(&self) -> bool {
        self.new_tab
    }

    pub fn home(&self) -> &Entity<HomeView> {
        &self.home
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    /// The tab menu, while one is open.
    pub fn tab_menu(&self) -> Option<&Entity<PopMenu>> {
        self.menu.as_ref().map(|m| &m.view)
    }

    pub(crate) fn active_path(&self) -> Option<PathBuf> {
        self.tabs.get(self.active.index()?).map(|t| t.path.clone())
    }

    /// What the command layer needs besides the workspace's own facts.
    pub(crate) fn fill_state(&self, st: &mut WindowState, cx: &App) {
        st.open_tabs = self.tabs.len();
        st.tab_index = self.active.index().unwrap_or(0);
        st.in_home = self.active == Which::Home;
        st.in_radar = self.active == Which::Radar;
        st.radar_row = st.in_radar
            && self
                .radar
                .as_ref()
                .is_some_and(|r| r.0.read(cx).model.has_row_selected());
        if st.in_radar {
            // A conversation the Radar shows answers the `Conversation:` commands, as the workspace's does.
            st.item = self
                .radar
                .as_ref()
                .and_then(|r| r.0.read(cx).item().map(|v| v.read(cx).avail(cx)));
            // So does a review the Radar shows with the `Review:` commands.
            st.review = self
                .radar
                .as_ref()
                .and_then(|r| r.0.read(cx).review().map(|v| v.read(cx).avail(cx)));
        }
        st.in_workspaces = self.active == Which::Workspaces;
        st.workspaces = self.workspace_facts(cx);
        st.agent_pending = self.agent_pending();
        st.agent_back = self.agent_can_back();
        if st.in_home || st.in_workspaces {
            st.pane = gitpoulpi_app::keymap::Ctx::Home;
        }
    }

    // ---- building tabs ---------------------------------------------------------------------------------

    fn wrap(
        &mut self,
        backend: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<Workspace>, Subscription) {
        let ws = cx.new(|cx| Workspace::new(backend, window, cx));
        let note = cx.subscribe(&ws, |_, _, _: &TabNote, cx| cx.notify());
        (ws, note)
    }

    fn push_tab(&mut self, path: PathBuf, ws: Option<(Entity<Workspace>, Subscription)>) -> usize {
        let (ws, note) = match ws {
            Some((w, n)) => (Some(w), Some(n)),
            None => (None, None),
        };
        self.tabs.push(RepoTab {
            name: store::name_for(&path),
            path,
            ws,
            _note: note,
        });
        self.tabs.len() - 1
    }

    /// Starts the window with a repository whose link is already running (the first tab of a start).
    pub fn add_backend(
        &mut self,
        backend: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        let root = backend.repo_root();
        PrefsStore::remember_recent(cx, &root.to_string_lossy());
        let group = PrefsStore::get(cx).common().general.group_worktree_tabs;
        self.store.open(&root, group);
        let ws = self.wrap(backend, window, cx);
        let ix = self.push_tab(root.clone(), Some(ws));
        self.sync_order();
        let ix = self.index_of(&root).unwrap_or(ix);
        self.activate(Which::Repo(ix), window, cx);
        self.refresh_home(cx);
        ix
    }

    /// Fills the tab list with remembered repositories (their workspaces are built when first shown) and
    /// shows `start`.
    pub fn restore(
        &mut self,
        paths: Vec<PathBuf>,
        start: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for p in paths {
            if self.index_of(&p).is_none() {
                self.push_tab(p, None);
            }
        }
        self.refresh_home(cx);
        match start.and_then(|p| self.index_of(&p)) {
            Some(i) => self.activate(Which::Repo(i), window, cx),
            None => self.activate_home(window, cx),
        }
    }

    fn refresh_home(&mut self, cx: &mut Context<Self>) {
        let paths = self.tab_paths();
        if let Some((view, _)) = &self.workspaces {
            let paths = paths.clone();
            view.update(cx, |v, cx| v.set_tabs(paths, cx));
        }
        self.home.update(cx, |h, cx| h.set_tabs(paths, cx));
    }

    /// Orders the tabs as the session file does (it groups worktree tabs behind their repository).
    fn sync_order(&mut self) {
        let stored = self.store.tabs();
        self.sync_order_to(&stored);
    }

    /// Orders the tabs as `stored` does.
    fn sync_order_to(&mut self, stored: &[store::Stored]) {
        if stored.is_empty() {
            return;
        }
        let keep = self.active_path();
        self.tabs.sort_by_key(|t| {
            stored
                .iter()
                .position(|s| same_repo_path(&s.path, &t.path))
                .unwrap_or(usize::MAX)
        });
        if let Some(p) = keep {
            if let Some(i) = self.index_of(&p) {
                self.active = Which::Repo(i);
            }
        }
    }

    // ---- showing a tab ---------------------------------------------------------------------------------

    /// Opens the repository enclosing `path` in a tab and shows it, or shows the tab it already has.
    pub fn open_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.open_path_as(path, false, window, cx);
    }

    /// [`Shell::open_path`]; `at_once`: a tab that gave its data back is shown right away (loading its
    /// Log) rather than once its Log is back, for a caller that acts on the tab next (an agent's intent).
    fn open_path_as(
        &mut self,
        path: &Path,
        at_once: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = find_root(path) else {
            status::set(cx, msg::tabs::not_in_repo(path.display()));
            return;
        };
        if let Some(i) = self.index_of(&root) {
            return if at_once {
                self.activate_now(Which::Repo(i), window, cx)
            } else {
                self.activate(Which::Repo(i), window, cx)
            };
        }
        match Backend::start_in(self.session.clone(), &root) {
            Ok(backend) => {
                self.add_backend(backend, window, cx);
            }
            Err(e) => status::set_error(cx, e.to_string()),
        }
    }

    pub fn activate_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(Which::Home, window, cx);
    }

    /// Shows `which`: the one that was on screen goes quiet, the new one catches up and takes the
    /// keyboard. A tab that gave its data back (`warm.rs`) reads its Log first and is shown once it is
    /// back (at most [`THAW_WAIT`] later), so it never shows a loading Log in between.
    pub fn activate(&mut self, which: Which, window: &mut Window, cx: &mut Context<Self>) {
        if let Which::Repo(i) = which {
            let cold = self
                .workspace_at(i)
                .filter(|ws| which != self.active && ws.read(cx).is_cold(cx));
            if let Some(ws) = cold {
                return self.activate_when_thawed(i, ws, window, cx);
            }
        }
        self.activate_now(which, window, cx);
    }

    /// The tab at `i` reads its Log again; it is shown when the Log is back or [`THAW_WAIT`] passed,
    /// unless another tab was asked for meanwhile.
    fn activate_when_thawed(
        &mut self,
        i: usize,
        ws: Entity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = self.tabs[i].path.clone();
        if self
            .thawing
            .as_ref()
            .is_some_and(|(p, _)| same_repo_path(p, &path))
        {
            return;
        }
        ws.update(cx, |w, cx| w.thaw(cx));
        let wait_for = path.clone();
        let ws = ws.downgrade();
        let task = cx.spawn_in(window, async move |this, cx| {
            // Counted in polls rather than read off a clock, so the wait is the same under a test's clock.
            let polls = (THAW_WAIT.as_millis() / THAW_POLL.as_millis()).max(1);
            for _ in 0..polls {
                cx.background_executor().timer(THAW_POLL).await;
                if ws.read_with(cx, |w, cx| !w.is_cold(cx)).unwrap_or(true) {
                    break;
                }
            }
            let _ = this.update_in(cx, |this, window, cx| {
                this.thawing = None;
                if let Some(i) = this.index_of(&wait_for) {
                    this.activate_now(Which::Repo(i), window, cx);
                }
            });
        });
        self.thawing = Some((path, task));
    }

    fn activate_now(&mut self, which: Which, window: &mut Window, cx: &mut Context<Self>) {
        // What was asked last wins over a tab still reading its Log.
        self.thawing = None;
        if let Which::Repo(i) = which {
            if i >= self.tabs.len() {
                return;
            }
            if self.tabs[i].ws.is_none() {
                let path = self.tabs[i].path.clone();
                match Backend::start_in(self.session.clone(), &path) {
                    Ok(backend) => {
                        PrefsStore::remember_recent(cx, &path.to_string_lossy());
                        let ws = self.wrap(backend, window, cx);
                        self.tabs[i]._note = Some(ws.1);
                        self.tabs[i].ws = Some(ws.0);
                    }
                    Err(e) => return status::set_error(cx, format!("{}: {e}", path.display())),
                }
            }
        }
        if which == Which::Radar {
            if !crate::panels::radar::offered() {
                return status::set(cx, msg::palette::WHY_RADAR_CLOSED.get());
            }
            self.ensure_radar(window, cx);
        }
        if which == Which::Workspaces {
            if !self.workspaces_offered() {
                return status::set(cx, msg::workspaces::WHY_NONE_YET.get());
            }
            self.ensure_workspaces(window, cx);
        }
        let old = self.active;
        // Settings takes the main area: another tab shows its own content, so the panel closes first
        // (and may ask about unsaved work).
        if old != which && !crate::settings::request_close(window, cx) {
            return;
        }
        if old != which {
            self.leave(old, cx);
            self.previous = self.active_path_of(old);
        }
        if self.new_tab {
            self.new_tab = false;
            self.home.update(cx, |h, cx| h.set_new_tab(false, cx));
        }
        self.active = which;
        self.close_menu_quietly(cx);
        self.enter(which, window, cx);
        // The daemon routes an agent's request by what this window shows.
        self.publish_agent_presence();
        cx.notify();
    }

    fn active_path_of(&self, which: Which) -> Option<PathBuf> {
        self.tabs.get(which.index()?).map(|t| t.path.clone())
    }

    fn leave(&mut self, old: Which, cx: &mut Context<Self>) {
        match old {
            Which::Home => self.home.update(cx, |h, cx| h.set_active(false, cx)),
            Which::Radar => {
                if let Some((view, _)) = &self.radar {
                    view.update(cx, |v, cx| v.set_active(false, cx));
                }
            }
            Which::Workspaces => {
                if let Some((view, _)) = &self.workspaces {
                    view.update(cx, |v, cx| v.set_active(false, cx));
                }
            }
            Which::Notes => {}
            Which::Repo(i) => {
                if let Some(ws) = self.workspace_at(i) {
                    ws.update(cx, |w, cx| w.set_active(false, cx));
                }
            }
        }
    }

    fn enter(&mut self, which: Which, window: &mut Window, cx: &mut Context<Self>) {
        match which {
            Which::Home => {
                if cx.has_global::<WorkspaceHandle>() {
                    cx.remove_global::<WorkspaceHandle>();
                }
                crate::menu::register(&self.home_menu, cx);
                self.home.update(cx, |h, cx| h.set_active(true, cx));
                let focus = self.home.read(cx).focus_handle(cx);
                window.defer(cx, move |window, cx| focus.focus(window, cx));
            }
            Which::Radar => {
                if cx.has_global::<WorkspaceHandle>() {
                    cx.remove_global::<WorkspaceHandle>();
                }
                crate::menu::register(&self.home_menu, cx);
                if let Some((view, _)) = &self.radar {
                    view.update(cx, |v, cx| v.set_active(true, cx));
                    let focus = view.read(cx).focus_handle(cx);
                    window.defer(cx, move |window, cx| focus.focus(window, cx));
                }
            }
            Which::Workspaces => {
                if cx.has_global::<WorkspaceHandle>() {
                    cx.remove_global::<WorkspaceHandle>();
                }
                crate::menu::register(&self.home_menu, cx);
                if let Some((view, _)) = &self.workspaces {
                    view.update(cx, |v, cx| v.set_active(true, cx));
                    let focus = view.read(cx).focus_handle(cx);
                    window.defer(cx, move |window, cx| focus.focus(window, cx));
                }
            }
            Which::Notes => {
                if cx.has_global::<WorkspaceHandle>() {
                    cx.remove_global::<WorkspaceHandle>();
                }
                crate::menu::register(&self.home_menu, cx);
                if let Some(view) = &self.notes {
                    let focus = view.read(cx).focus();
                    window.defer(cx, move |window, cx| focus.focus(window, cx));
                }
            }
            Which::Repo(i) => {
                let Some(ws) = self.workspace_at(i) else {
                    return;
                };
                cx.set_global(WorkspaceHandle(ws.downgrade()));
                let bar = ws.read(cx).menu_bar().clone();
                crate::menu::register(&bar, cx);
                // Shown without the wait of `activate` (the tab on screen was closed): the Log says it is
                // loading until its commits are back.
                ws.update(cx, |w, cx| {
                    if w.is_cold(cx) {
                        w.thaw(cx);
                    }
                    w.set_active(true, cx);
                });
                self.store.activate(i);
                self.bar.follow = Some(i);
                self.cool_beyond_warm(i, cx);
                let focus = {
                    let w = ws.read(cx);
                    if w.diff_is_open() {
                        w.diff.read(cx).focus_handle(cx)
                    } else {
                        w.log.read(cx).focus_handle(cx)
                    }
                };
                window.defer(cx, move |window, cx| focus.focus(window, cx));
            }
        }
        if let Some(i) = which.index() {
            self.bar.follow = Some(i);
        }
    }

    /// Esc on the Home: back to the tab that was on screen before it.
    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self
            .previous
            .clone()
            .and_then(|p| self.index_of(&p))
            .or_else(|| {
                self.store
                    .active_path()
                    .and_then(|p| self.index_of(&p))
                    .or((!self.tabs.is_empty()).then_some(0))
            });
        if let Some(i) = target {
            self.activate(Which::Repo(i), window, cx);
        }
    }

    /// `+`, `Alt+T`: the terminal UI's transient "New tab" (a tab of its own after the repository tabs) on the
    /// repository list, the search empty with the keyboard in it; `Esc` on the empty search, its cross or a
    /// middle click close it and return to the tab that was on screen.
    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.active_path();
        self.activate(Which::Home, window, cx);
        if self.active != Which::Home {
            return;
        }
        if before.is_some() {
            self.previous = before;
        }
        self.new_tab = true;
        self.home.update(cx, |h, cx| h.set_new_tab(true, cx));
        // After the Home's own focus (`enter` defers it to the list): the search has the keyboard.
        let home = self.home.clone();
        window.defer(cx, move |window, cx| {
            home.update(cx, |h, cx| h.fresh(window, cx));
        });
        cx.notify();
    }

    /// The New tab's cross (or a middle click on it): back to the tab that was on screen before it, or, with
    /// no repository tab to go back to, the plain Home tab.
    pub fn close_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tabs.is_empty() {
            self.go_back(window, cx);
        }
        if self.new_tab {
            self.new_tab = false;
            self.home.update(cx, |h, cx| h.set_new_tab(false, cx));
            cx.notify();
        }
    }

    /// Next (`forward`) or previous repository tab, wrapping.
    pub fn cycle(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        match model::cycle(self.active, self.tabs.len(), if forward { 1 } else { -1 }) {
            Some(i) => self.activate(Which::Repo(i), window, cx),
            None => status::set(cx, msg::tabs::NO_TAB.get()),
        }
    }

    // ---- closing and moving ----------------------------------------------------------------------------

    /// Asks before closing `indices`: the repositories are untouched on disk, and work running on a tab
    /// (jobs, a stopped operation) is named.
    pub fn request_close(
        &mut self,
        mut indices: Vec<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        indices.sort_unstable();
        indices.dedup();
        indices.retain(|&i| i < self.tabs.len());
        if indices.is_empty() {
            return status::set(cx, msg::tabs::NO_TAB_TO_CLOSE.get());
        }
        let busy = indices.iter().any(|&i| {
            self.tabs[i].ws.as_ref().is_some_and(|w| {
                let m = w.read(cx).marks();
                m.busy || m.operation
            })
        });
        let names: Vec<String> = indices.iter().map(|&i| self.tabs[i].name.clone()).collect();
        let prompt = match names.as_slice() {
            [one] => model::close_prompt(one, self.tabs.len() == 1, busy),
            many => model::close_many_prompt(many, busy),
        };
        let (me, win) = (cx.weak_entity(), self.window);
        dialogs::open(
            window,
            cx,
            Spec {
                title: msg::overlays::CONFIRM_TITLE.get().to_string(),
                lines: prompt.lines().map(str::to_string).collect(),
                choices: vec![
                    Choice::new(msg::menu_repo::CLOSE_TAB.get()),
                    Choice::new(msg::dialog::CANCEL.get()),
                ],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: true,
            },
            move |answer, cx| {
                if answer == 0 {
                    cx.defer(move |cx| {
                        let _ = win.update(cx, |_, window, cx| {
                            let _ = me.update(cx, |s, cx| s.close_now(indices, window, cx));
                        });
                    });
                }
            },
            || {},
        );
    }

    /// Closes the tabs at `indices` (ascending, valid) without asking. The repositories are untouched;
    /// their links end, which stops everything that tab showed. Work the daemon already runs for them
    /// continues there.
    pub fn close_now(&mut self, indices: Vec<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let closed = self.close_quietly(indices, window, cx);
        status::set(cx, msg::tabs::closed_tabs(closed as u64));
    }

    /// The workspaces of the tabs showing the repository at `path` (a worktree about to be removed).
    pub(crate) fn workspaces_on(&self, path: &Path) -> Vec<Entity<Workspace>> {
        self.tabs
            .iter()
            .filter(|t| same_repo_path(&t.path, path))
            .filter_map(|t| t.ws.clone())
            .collect()
    }

    /// [`Shell::close_now`] without the status line; how many tabs closed.
    fn close_quietly(
        &mut self,
        indices: Vec<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        let count = self.tabs.len();
        let after = model::after_close(self.active, &indices, count);
        let was_closed = self.active.index().is_some_and(|i| indices.contains(&i));
        let paths: Vec<PathBuf> = indices
            .iter()
            .filter_map(|&i| self.tabs.get(i).map(|t| t.path.clone()))
            .collect();
        for &i in indices.iter().rev() {
            if i < self.tabs.len() {
                let tab = self.tabs.remove(i);
                self.warm.closed(&tab.path);
                if let Some(ws) = tab.ws {
                    ws.update(cx, |w, cx| w.set_active(false, cx));
                }
            }
        }
        if self
            .thawing
            .as_ref()
            .is_some_and(|(p, _)| paths.iter().any(|c| same_repo_path(c, p)))
        {
            self.thawing = None;
        }
        // The closed tabs' workspaces and links are dropped with this update: their memory goes back.
        crate::memory::trim_soon(cx);
        self.store.close(&paths);
        self.close_menu_quietly(cx);
        if self
            .previous
            .as_ref()
            .is_some_and(|p| paths.iter().any(|c| same_repo_path(c, p)))
        {
            self.previous = None;
        }
        self.refresh_home(cx);
        if was_closed {
            self.active = after;
            self.enter(after, window, cx);
        } else {
            self.active = after;
            if let Which::Repo(i) = after {
                self.store.activate(i);
            }
        }
        self.publish_agent_presence();
        cx.notify();
        paths.len()
    }

    /// Moves the tab at `from` so it ends at `to`. The order is saved with the session; with worktree
    /// grouping on, a worktree tab dropped away from its repository snaps back beside it.
    pub fn move_tab(
        &mut self,
        from: usize,
        to: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.tabs.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let keep = self.active_path();
        let moved = self.tabs[from].path.clone();
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        let group = PrefsStore::get(cx).common().general.group_worktree_tabs;
        self.store.move_tab(from, to, group);
        self.sync_order();
        if let Some(p) = keep {
            if let Some(i) = self.index_of(&p) {
                self.active = Which::Repo(i);
            }
        }
        self.bar.follow = self.index_of(&moved);
        self.refresh_home(cx);
        cx.notify();
    }

    /// `Tab: Move Left` / `Move Right` on the current tab.
    pub fn move_current(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.active.index() else {
            return status::set(cx, msg::palette::WHY_NO_REPOSITORY_TAB_IS_OPEN.get());
        };
        match model::step(i, self.tabs.len(), forward) {
            Some(to) => {
                self.move_tab(i, to, window, cx);
                if let Some(ix) = self.active.index() {
                    let name = self.tabs[ix].name.clone();
                    status::set(
                        cx,
                        msg::tabs::moved(name, (ix + 1) as u64, self.tabs.len() as u64),
                    );
                }
            }
            None => status::set(
                cx,
                if forward {
                    msg::palette::WHY_TAB_ALREADY_LAST.get()
                } else {
                    msg::palette::WHY_TAB_ALREADY_FIRST.get()
                },
            ),
        }
    }

    /// The close rows of the tab menu and the commands: `kind` relative to `index`.
    pub fn close_kind(
        &mut self,
        kind: CloseKind,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let indices = model::tabs_to_close(kind, index, self.tabs.len());
        self.request_close(indices, window, cx);
    }
}

impl Shell {
    /// The name of the section on screen when it is no repository (the title bar shows it in place of a
    /// path): the tab bar's own words for it.
    fn section_name(&self) -> &'static str {
        match self.active {
            Which::Home if self.new_tab => msg::tab_bar::NEW_TAB.get(),
            Which::Home => msg::settings_value::STARTUP_HOME.get(),
            Which::Radar => msg::radar::TITLE.get(),
            Which::Workspaces => msg::workspaces::PAGE_WORKSPACES.get(),
            Which::Notes => msg::updates::TAB_TITLE.get(),
            Which::Repo(_) => gitpoulpi_link::no_repository::NO_REPOSITORY,
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        crate::zoom::sync_window(window, cx);
        crate::util::focus_mark::new_frame(window);
        // The tabs may have changed: the daemon routes an agent's request by what this window shows.
        self.publish_agent_presence();
        let chip = self.agent_chip(cx);
        let proposal_banner = self.agent_proposal_banner(cx);
        let skin = cx.global::<Skin>().clone();
        let position = Self::tabs_position(cx);
        // `ui.pr_terminology = auto` follows the shown repository's host; a tab with no repository (Home,
        // Radar, Workspaces, Notes) has none, so it says "pull request" as the terminal UI does there.
        if !matches!(self.active, Which::Repo(_)) && crate::terminology::set_host(false) {
            window.refresh();
        }
        let (content, menu_bar, path) = match self.active {
            Which::Home => (
                self.home.clone().into_any_element(),
                self.home_menu.clone(),
                String::new(),
            ),
            Which::Radar => (
                match &self.radar {
                    Some((view, _)) => view.clone().into_any_element(),
                    None => div().into_any_element(),
                },
                self.home_menu.clone(),
                String::new(),
            ),
            Which::Workspaces => (
                match &self.workspaces {
                    Some((view, _)) => view.clone().into_any_element(),
                    None => div().into_any_element(),
                },
                self.home_menu.clone(),
                String::new(),
            ),
            Which::Notes => (
                match &self.notes {
                    Some(view) => view.clone().into_any_element(),
                    None => div().into_any_element(),
                },
                self.home_menu.clone(),
                String::new(),
            ),
            Which::Repo(i) => match self.workspace_at(i) {
                Some(ws) => {
                    let w = ws.read(cx);
                    (
                        ws.clone().into_any_element(),
                        w.menu_bar().clone(),
                        w.backend().repo_root().to_string_lossy().into_owned(),
                    )
                }
                None => (
                    div().into_any_element(),
                    self.home_menu.clone(),
                    String::new(),
                ),
            },
        };
        // The menu bar shows by `ui.menu_bar`: by default while Alt is held, a menu is open (F10, a
        // mnemonic) or Alt was tapped; else the window's content gets the row.
        let menu_bar = menu_bar
            .read(cx)
            .is_shown(window.modifiers().alt, cx)
            .then_some(menu_bar);
        let title = super::chrome::title_bar(path, self.section_name(), window, cx);
        let vertical = position == TabsPosition::Left;
        let mut bar = Some(self.tab_bar(vertical, cx));
        let top = if position == TabsPosition::Top {
            bar.take()
        } else {
            None
        };
        let left = if vertical { bar.take() } else { None };
        let bottom = bar.take();
        // Settings is a panel over the main area, whichever tab is active.
        let content = match crate::settings::current(cx) {
            Some(panel) => panel.into_any_element(),
            None => content,
        };
        // As in the terminal UI, Settings covers everything below the window's own title bar: the tab
        // bar, the menu bar and the banners are hidden while it is open.
        // A conversation or a review of the repository tab covers them the same way.
        let covered = crate::settings::current(cx).is_some()
            || match self.active {
                Which::Repo(i) => self
                    .workspace_at(i)
                    .is_some_and(|ws| ws.read(cx).full_window()),
                Which::Radar => self
                    .radar
                    .as_ref()
                    .is_some_and(|(r, _)| r.read(cx).review().is_some()),
                _ => false,
            };
        let (menu_bar, chip, proposal_banner, top, left, bottom) = if covered {
            (None, None, None, None, None, None)
        } else {
            (menu_bar, chip, proposal_banner, top, left, bottom)
        };
        // `ui.statusbar_position = top` with the tabs on top: the status line is the first row, above the
        // tab bar (the terminal UI's `chrome::split`). Home and the other management tabs paint their own.
        let status_above_tabs = match self.active {
            Which::Repo(i)
                if !covered
                    && position == TabsPosition::Top
                    && PrefsStore::get(cx).ui().statusbar_position
                        == gitpoulpi_config::StatusbarPosition::Top =>
            {
                self.workspace_at(i)
            }
            _ => None,
        };
        let status_above_tabs =
            status_above_tabs.map(|ws| ws.update(cx, |ws, cx| ws.status_line(true, window, cx)));
        // The agent's chip sits over the bottom right of the window (the status line's row), as in the terminal UI.
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(content)
            .children(chip);
        let ui_font = crate::fonts::area(gitpoulpi_config::FontArea::Ui);
        v_flex()
            .id("workspace")
            .size_full()
            .bg(skin.bg)
            .text_color(skin.text)
            // The Interface font: its family and weight (its size is the window's rem, `zoom::sync_window`).
            .font_family(ui_font.family)
            .font_weight(ui_font.weight)
            .children(crate::weight::text_probe("font-area-ui"))
            .on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
            .child(title)
            .children(menu_bar)
            .children(proposal_banner)
            .children(status_above_tabs)
            .children(top.map(|b| {
                div()
                    .relative()
                    .flex_none()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(b)
                    .child(crate::util::focus_mark::border_in(
                        crate::util::focus_mark::Side::Bottom,
                        "tabs-top",
                    ))
            }))
            // The top tab row's line, lit along the sub-pane with the keyboard under it (`util::focus_mark`).
            .child(crate::util::focus_mark::painter("tabs-top"))
            .child(match left {
                // The column and the tab's content take the whole height (a row centres its children).
                Some(b) => h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(b)
                    .child(body.h_full())
                    .into_any_element(),
                None => v_flex().flex_1().min_h_0().child(body).into_any_element(),
            })
            .children(bottom.map(|b| {
                div()
                    .relative()
                    .flex_none()
                    .border_t_1()
                    .border_color(skin.border)
                    .child(b)
                    .child(crate::util::focus_mark::border_in(
                        crate::util::focus_mark::Side::Top,
                        "tabs-bottom",
                    ))
            }))
            // The bottom tab row's line, lit along the sub-pane with the keyboard over it (`util::focus_mark`).
            .child(crate::util::focus_mark::painter("tabs-bottom"))
            .children(self.menu_overlay(cx))
            .children(
                self.ws_combo
                    .as_ref()
                    .map(|o| crate::combo_popup::overlay(&o.view, window, cx)),
            )
            .children(
                self.open_in_combo
                    .as_ref()
                    .map(|o| crate::combo_popup::overlay(&o.view, window, cx)),
            )
    }
}
