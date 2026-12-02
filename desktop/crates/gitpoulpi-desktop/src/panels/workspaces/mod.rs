//! The Workspaces tab: named groups of repositories, each with its own tab list and an optional default
//! profile. The terminal UI's Home page `Workspaces` (`repo_manager::workspaces`, `workspace_ui`) with a
//! desktop's mouse and menus: the list over the shared page model
//! (`gitpoulpi_app::home_workspaces::WorkspacesPage`), the New / Edit form ([`form`]), the walks over a
//! workspace (Fetch all, Pull all, Clone missing) and the rows' menus.
//!
//! What touches the window's tab list (switching to a workspace) is an event the shell carries out
//! ([`WsEvent`]); everything else (the file, the forms, the walks) is done here, over the shared
//! `gitpoulpi_link::workspace_task` (the save, the walks Fetch all / Pull all / Clone missing: threads of
//! their own that report on a channel) and `workspaces_store`. A walk is also a job of the Jobs list.

pub mod ai_box;
pub mod data;
pub mod form;
pub mod search;
pub mod view;

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use gitpoulpi_app::home_workspaces::{WorkspacesPage, WsAction, WsRow};
use gitpoulpi_i18n::msg::workspaces as m;
use gitpoulpi_ipc::JobState;
use gitpoulpi_link::workspace_task::{self as task, Draft, Missing, Receiver};
use gitpoulpi_link::workspaces_store as store;
use gpui_kit::{
    Context, EventEmitter, FocusHandle, Focusable, Pixels, Point, ScrollHandle, Task, Window,
};

use crate::app::tabs::store::{is_repository, SessionStore};
use crate::daemon::local_jobs;

pub const CONTEXT: &str = "GpWorkspaces";

/// What the tab asks the window to do.
#[derive(Debug, Clone)]
pub enum WsEvent {
    /// Make the workspace the window's (`None`: no workspace); `go_to_tabs` leaves this tab for its tabs.
    Switch {
        target: Option<String>,
        go_to_tabs: bool,
    },
    /// Open the repository as a tab.
    OpenRepo(PathBuf),
    /// A row's menu at a point.
    Menu {
        id: String,
        repo: Option<PathBuf>,
        at: Point<Pixels>,
    },
    /// The workspace the window was in is gone: the tab list is the session's again.
    Left,
    /// `workspaces.toml` changed (the chip and the palette read it).
    Changed,
    /// A line for the status line.
    Say(String),
    /// Back to the tab that was on screen before.
    Back,
    CloseTab,
}

impl EventEmitter<WsEvent> for WorkspacesView {}

/// A walk over a workspace's repositories (the shared task's).
pub use gitpoulpi_link::workspace_task::Bulk;

/// A running walk: the entry in the Jobs list and the task that follows its reports. Dropping it (the tab
/// closes) stops the walk before its next repository.
struct Job {
    stop: Arc<std::sync::atomic::AtomicBool>,
    local: u64,
    _task: Task<()>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        local_jobs::finish(self.local, JobState::Canceled, None);
    }
}

/// What a command does on the tab (the registry's `Management` commands and the `home.*` keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsOp {
    OpenSelected,
    CloseOrRemove,
    Menu,
    CollapseAll,
    ExpandAll,
}

pub struct WorkspacesView {
    pub page: WorkspacesPage,
    session: String,
    config_dir: Option<PathBuf>,
    store: SessionStore,
    profiles: Vec<(String, String)>,
    tabs: Vec<PathBuf>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// The one-line message at the bottom: what just happened, or why it did not.
    pub message: Option<String>,
    job: Option<Job>,
    /// The save in flight (it asks the daemon for each new repository's origin).
    saving: Option<Task<()>>,
    hover: Option<usize>,
}

impl WorkspacesView {
    pub fn new(
        session: &str,
        store: SessionStore,
        tabs: Vec<PathBuf>,
        profiles: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            page: WorkspacesPage::default(),
            session: session.to_string(),
            config_dir: store.config_dir().map(Path::to_path_buf),
            store,
            profiles,
            tabs,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            message: None,
            job: None,
            saving: None,
            hover: None,
        };
        this.reload(cx);
        this
    }

    // ---- data ------------------------------------------------------------------------------------------

    /// Re-reads `workspaces.toml` and the session's active workspace; the selection and the folds stay.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = &self.config_dir {
            let (entries, active) = data::load_page(dir, &self.session, &self.profiles);
            self.page.set_entries(entries, active);
        }
        cx.notify();
    }

    pub fn set_tabs(&mut self, tabs: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.tabs = tabs;
        cx.notify();
    }

    pub fn set_profiles(&mut self, profiles: Vec<(String, String)>) {
        self.profiles = profiles;
    }

    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if active {
            self.reload(cx);
        }
    }

    pub fn has_focus(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// The id of the workspace the cursor is in.
    pub fn selected_id(&self) -> Option<String> {
        self.page.selected_workspace().map(|e| e.id.clone())
    }

    /// Whether a row is selected.
    pub fn row_selected(&self) -> bool {
        self.page.selected_row().is_some()
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn say(&mut self, text: String, cx: &mut Context<Self>) {
        self.message = Some(text.clone());
        cx.emit(WsEvent::Say(text));
        cx.notify();
    }

    fn dir(&mut self, cx: &mut Context<Self>) -> Option<PathBuf> {
        if self.config_dir.is_none() {
            self.say(m::SAVE_NO_CONFIG.get().to_string(), cx);
        }
        self.config_dir.clone()
    }

    fn name_of(&self, id: &str) -> String {
        self.page
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    /// Every repository the session knows (tabs, favorites, recent) that is there to be grouped.
    fn known_repos(&self) -> Vec<(PathBuf, String)> {
        let (favorites, recents) = self.store.tidy_lists();
        crate::panels::home::model::build_known(&self.tabs, &favorites, &recents, &|_| None)
            .into_iter()
            .filter(|r| r.available())
            .map(|r| (r.path, r.name))
            .collect()
    }

    // ---- forms -----------------------------------------------------------------------------------------

    fn seed(&self, id: Option<&str>, from_tabs: bool) -> Option<form::Seed> {
        let dir = self.config_dir.as_ref()?;
        let all = store::load_in(dir);
        let others = |keep: Option<&str>| -> Vec<String> {
            all.workspaces
                .iter()
                .filter(|w| Some(w.id.as_str()) != keep)
                .map(|w| w.name.clone())
                .collect()
        };
        let mut seed = form::Seed {
            known: self.known_repos(),
            profiles: self.profiles.clone(),
            taken_names: others(id),
            ..form::Seed::default()
        };
        match id {
            Some(id) => {
                let w = all.get(id)?;
                seed.id = Some(w.id.clone());
                seed.name = w.name.clone();
                seed.color = w.color.clone();
                seed.description = w.description.clone();
                seed.profile = w.profile.clone();
                seed.members = w.repos.clone();
                seed.ai = ai_on().then(|| w.ai());
            }
            None if from_tabs => seed.members = self.tabs.clone(),
            None => {}
        }
        if id.is_none() {
            seed.ai = ai_on().then(Default::default);
        }
        Some(seed)
    }

    fn open_form(&mut self, seed: Option<form::Seed>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(seed) = seed else {
            return self.say(m::SELECT_FIRST.get().to_string(), cx);
        };
        if self.dir(cx).is_none() {
            return;
        }
        let me = cx.weak_entity();
        form::open(window, cx, seed, move |draft, _, cx| {
            let _ = me.update(cx, |this, cx| this.save_draft(draft, cx));
        });
    }

    pub fn form_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seed = self.seed(None, false);
        self.open_form(seed, window, cx);
    }

    pub fn form_from_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return self.say(m::NO_TABS.get().to_string(), cx);
        }
        let seed = self.seed(None, true);
        self.open_form(seed, window, cx);
    }

    pub fn form_edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let seed = self.seed(Some(id), false);
        self.open_form(seed, window, cx);
    }

    /// The form's answer: written to `workspaces.toml` by the shared task (which asks the daemon for the
    /// origin of each repository the workspace does not know one for yet).
    pub fn save_draft(&mut self, draft: Draft, cx: &mut Context<Self>) {
        if self.dir(cx).is_none() {
            return;
        }
        let rx = task::save(self.session.clone(), draft);
        self.saving = Some(self.follow(rx, None, cx));
    }

    // ---- delete, remove, locate --------------------------------------------------------------------------

    /// Asks before deleting workspace `id` (its repositories are never touched).
    pub fn confirm_delete(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .page
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.name.clone())
        else {
            return self.say(m::SELECT_FIRST.get().to_string(), cx);
        };
        use crate::dialogs::{self, Choice, Spec};
        let (me, id) = (cx.weak_entity(), id.to_string());
        let yes = m::MENU_DELETE.get().trim_end_matches("...").to_string();
        dialogs::open(
            window,
            cx,
            Spec {
                title: yes.clone(),
                lines: m::delete_prompt(&name)
                    .lines()
                    .map(str::to_string)
                    .collect(),
                choices: vec![
                    Choice::destructive(yes),
                    Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
                ],
                hint: String::new(),
                highlight_first: false,
                yes_no_keys: true,
            },
            move |answer, cx| {
                if answer == 0 {
                    let _ = me.update(cx, |this, cx| this.delete_now(&id, cx));
                }
            },
            || {},
        );
    }

    /// Leaves the workspace first when the window is in it, then removes it from the file.
    pub fn delete_now(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(dir) = self.dir(cx) else { return };
        let name = self.name_of(id);
        let left = store::delete_in(&dir, &self.session, id);
        self.reload(cx);
        if left {
            cx.emit(WsEvent::Left);
        }
        cx.emit(WsEvent::Changed);
        self.say(m::deleted(name), cx);
    }

    /// Takes `path` out of workspace `id` (it stays on disk).
    pub fn remove_repo(&mut self, id: &str, path: &Path, cx: &mut Context<Self>) {
        let Some(dir) = self.dir(cx) else { return };
        let name = self.name_of(id);
        let shown = data::label(path);
        let was = match store::remove_repo_in(&dir, id, path) {
            Some(was) => was,
            None => return self.say(m::save_failed(path.display()), cx),
        };
        self.reload(cx);
        cx.emit(WsEvent::Changed);
        self.say(
            if was {
                m::removed_from(shown, name)
            } else {
                m::not_in(shown, name)
            },
            cx,
        );
    }

    /// Locate...: asks for the folder the repository `old` of workspace `id` moved to.
    pub fn locate(&mut self, id: &str, old: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let (me, id, old_path) = (cx.weak_entity(), id.to_string(), old.to_path_buf());
        let start = old
            .parent()
            .map(|p| format!("{}/", p.display()))
            .unwrap_or_default();
        crate::folder_picker::open(
            window,
            cx,
            // The terminal UI's picker: "Locate <name>", confirmed with "Select".
            crate::folder_picker::Spec::select_folder(m::locate_title(
                old.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| old.display().to_string()),
            )),
            &start,
            move |chosen, _, cx| match crate::daemon::find_root(&chosen) {
                Some(root) => {
                    let _ = me.update(cx, |this, cx| this.locate_now(&id, &old_path, &root, cx));
                }
                None => crate::commands::status::set(
                    cx,
                    gitpoulpi_i18n::msg::repo_dialogs::not_a_repo(chosen.display()),
                ),
            },
        );
    }

    /// Points workspace `id`'s entry for `old` at `new`.
    pub fn locate_now(&mut self, id: &str, old: &Path, new: &Path, cx: &mut Context<Self>) {
        let Some(dir) = self.dir(cx) else { return };
        match store::replace_repo_in(&dir, id, old, new) {
            Some(true) => {
                self.reload(cx);
                cx.emit(WsEvent::Changed);
                self.say(m::located(new.display()), cx);
            }
            _ => self.say(m::save_failed(old.display()), cx),
        }
    }

    // ---- the walks ---------------------------------------------------------------------------------------

    /// Cancels the running walk (before the next repository).
    pub fn cancel_job(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &self.job {
            job.stop.store(true, Ordering::SeqCst);
            cx.notify();
        }
    }

    fn finish_job(&mut self, text: String, cx: &mut Context<Self>) {
        self.job = None;
        self.page.progress = None;
        self.reload(cx);
        self.say(text, cx);
    }

    fn repos_of(&self, id: &str) -> Option<(String, Vec<PathBuf>)> {
        let all = store::load_in(self.config_dir.as_ref()?);
        let w = all.get(id)?;
        Some((w.name.clone(), w.repos.clone()))
    }

    /// Follows what a shared task reports until it ends: progress lines go to the page (and the walk's
    /// entry in the Jobs list), the end says how it went. The task's threads wake the window through the
    /// redraw poke, so nothing here polls on a timer.
    fn follow(&mut self, rx: Receiver, job: Option<u64>, cx: &mut Context<Self>) -> Task<()> {
        let notifier = crate::hosting::wake::notifier();
        cx.spawn(async move |this, cx| loop {
            let mut seen = notifier.epoch();
            let mut ended = false;
            while let Some(event) = rx.try_recv() {
                let stopped = rx.stopped();
                match this.update(cx, |t, cx| t.on_task_event(event, job, stopped, cx)) {
                    Ok(end) => ended |= end,
                    Err(_) => return,
                }
            }
            if ended {
                return;
            }
            notifier.changed(&mut seen).await;
        })
    }

    /// One report of a shared task; `true` when it was the last.
    fn on_task_event(
        &mut self,
        event: task::Event,
        job: Option<u64>,
        stopped: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        use task::Event as E;
        match event {
            E::Progress(line) => {
                if let Some(id) = job {
                    local_jobs::relabel(id, line.clone());
                }
                self.page.progress = Some(line);
                cx.notify();
                false
            }
            E::Done(text) => {
                if let Some(id) = job {
                    let state = if stopped {
                        JobState::Canceled
                    } else {
                        JobState::Done
                    };
                    local_jobs::finish(id, state, None);
                }
                self.finish_job(text, cx);
                true
            }
            E::Saved { id, name, created } => {
                self.saving = None;
                self.reload(cx);
                if let Some(i) = self.page.rows().iter().position(
                    |r| matches!(r, WsRow::Workspace(w) if self.page.entries[*w].id == id),
                ) {
                    self.page.selected = i;
                }
                cx.emit(WsEvent::Changed);
                self.say(
                    if created {
                        m::created(name)
                    } else {
                        m::saved(name)
                    },
                    cx,
                );
                true
            }
            E::Failed(why) => {
                if let Some(id) = job {
                    local_jobs::finish(id, JobState::Failed, Some(why.clone()));
                }
                self.saving = None;
                self.say(why, cx);
                true
            }
        }
    }

    /// Lists a walk in the Jobs list and follows it; its Cancel is the task's own.
    fn start_walk(&mut self, mut rx: Receiver, first: String, cx: &mut Context<Self>) {
        let stop = rx.stopper();
        let flag = stop.clone();
        let local = local_jobs::start(
            first.clone(),
            Arc::new(move || flag.store(true, Ordering::SeqCst)),
        );
        rx.job = local;
        self.page.progress = Some(first);
        let task = self.follow(rx, Some(local), cx);
        self.job = Some(Job {
            stop,
            local,
            _task: task,
        });
        cx.notify();
    }

    /// Fetch all / Pull all in workspace `id`: the shared task walks its repositories one after the
    /// other, each failing one listed at the end. A pull only fast-forwards.
    pub fn start_bulk(&mut self, id: &str, kind: Bulk, cx: &mut Context<Self>) {
        let Some((name, repos)) = self.repos_of(id) else {
            return self.say(m::SELECT_FIRST.get().to_string(), cx);
        };
        if repos.is_empty() {
            return self.say(m::no_repositories(name), cx);
        }
        if self.job.is_some() {
            return self.say(m::BUSY.get().to_string(), cx);
        }
        let total = repos.len() as u64;
        let first = match kind {
            Bulk::Fetch => m::fetching_progress(&name, 0, total),
            Bulk::Pull => m::pulling_progress(&name, 0, total),
        };
        let mut rx = task::bulk(self.session.clone(), kind, name.clone(), repos);
        rx.workspace = name;
        self.start_walk(rx, first, cx);
    }

    /// Clone missing (`only`: just that repository): each missing repository again from its recorded
    /// remote.
    pub fn start_clone(&mut self, id: &str, only: Option<&Path>, cx: &mut Context<Self>) {
        let Some(dir) = self.dir(cx) else { return };
        let all = store::load_in(&dir);
        let Some(ws) = all.get(id) else {
            return self.say(m::SELECT_FIRST.get().to_string(), cx);
        };
        let missing: Vec<Missing> = ws
            .repos
            .iter()
            .filter(|p| !is_repository(p))
            .filter(|p| only.is_none_or(|o| gitpoulpi_session::same_repo_path(o, p)))
            .map(|p| Missing {
                path: p.clone(),
                url: ws.remote_of(p).map(str::to_string),
            })
            .collect();
        let name = ws.name.clone();
        if missing.is_empty() {
            return self.say(m::NOTHING_TO_CLONE.get().to_string(), cx);
        }
        if self.job.is_some() {
            return self.say(m::BUSY.get().to_string(), cx);
        }
        let first = m::cloning_progress(&name, 0, missing.len() as u64);
        let mut rx = task::clone_missing(self.session.clone(), name.clone(), missing);
        rx.workspace = name;
        self.start_walk(rx, first, cx);
    }

    // ---- what a row or a command asks ------------------------------------------------------------------

    /// Carries out what the page asks (Enter, a button, a menu row, a command).
    pub fn run_action(
        &mut self,
        action: WsAction,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            WsAction::Open(id) => cx.emit(WsEvent::Switch {
                target: Some(id),
                go_to_tabs: true,
            }),
            WsAction::New => self.form_new(window, cx),
            WsAction::FromTabs => self.form_from_tabs(window, cx),
            WsAction::Edit(id) => self.form_edit(&id, window, cx),
            WsAction::Delete(id) => self.confirm_delete(&id, window, cx),
            WsAction::FetchAll(id) => self.start_bulk(&id, Bulk::Fetch, cx),
            WsAction::PullAll(id) => self.start_bulk(&id, Bulk::Pull, cx),
            WsAction::CloneMissing(id) => self.start_clone(&id, None, cx),
            WsAction::CloneRepo { id, path } => self.start_clone(&id, Some(&path), cx),
            WsAction::OpenRepo(path) => cx.emit(WsEvent::OpenRepo(path)),
            WsAction::Locate { id, path } => self.locate(&id, &path, window, cx),
            WsAction::RemoveRepo { id, path } => self.remove_repo(&id, &path, cx),
            WsAction::Menu { id, repo } => cx.emit(WsEvent::Menu { id, repo, at }),
        }
    }

    /// The action for the selected workspace made by `make`, or the reason there is none.
    pub fn on_selected(
        &mut self,
        make: impl FnOnce(String) -> WsAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.selected_id() {
            Some(id) => self.run_action(make(id), window.mouse_position(), window, cx),
            None => self.say(m::SELECT_FIRST.get().to_string(), cx),
        }
    }

    /// Locate... on the selected repository.
    pub fn locate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self
            .page
            .selected_repo()
            .map(|(e, r)| (e.id.clone(), r.path.clone()));
        match target {
            Some((id, path)) => self.locate(&id, &path, window, cx),
            None => self.say(m::SELECT_REPOSITORY_FIRST.get().to_string(), cx),
        }
    }

    /// Clone missing: on a selected missing repository of workspace `id` just that one, else all of
    /// the workspace's.
    pub fn clone_selected_in(&mut self, id: &str, cx: &mut Context<Self>) {
        let one = self
            .page
            .selected_repo()
            .filter(|(e, r)| e.id == id && !r.present)
            .map(|(_, r)| r.path.clone());
        self.start_clone(id, one.as_deref(), cx);
    }

    /// `x` / Delete: a workspace asks to be deleted, a repository leaves its workspace.
    pub fn close_or_remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let action = match self.page.selected_row() {
            Some(WsRow::Repo { ws, repo }) => Some(WsAction::RemoveRepo {
                id: self.page.entries[ws].id.clone(),
                path: self.page.entries[ws].repos[repo].path.clone(),
            }),
            Some(WsRow::Workspace(i) | WsRow::Empty(i)) => {
                Some(WsAction::Delete(self.page.entries[i].id.clone()))
            }
            None => None,
        };
        match action {
            Some(a) => self.run_action(a, window.mouse_position(), window, cx),
            None => self.say(m::SELECT_FIRST.get().to_string(), cx),
        }
    }

    /// The selected row's menu (the menu key), or the reason there is none.
    pub fn menu_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.page.selected_row() {
            Some(row) => {
                let action = self.page.menu_for(row);
                self.run_action(action, window.mouse_position(), window, cx);
            }
            None => self.say(m::SELECT_FIRST.get().to_string(), cx),
        }
    }

    pub fn activate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self
            .page
            .selected_row()
            .and_then(|r| self.page.row_action(r))
        {
            Some(a) => self.run_action(a, window.mouse_position(), window, cx),
            None => self.say(m::SELECT_FIRST.get().to_string(), cx),
        }
    }

    /// Runs a command of the Home list on this tab.
    pub fn run(&mut self, op: WsOp, window: &mut Window, cx: &mut Context<Self>) {
        match op {
            WsOp::OpenSelected => self.activate_selected(window, cx),
            WsOp::CloseOrRemove => self.close_or_remove(window, cx),
            WsOp::Menu => self.menu_selected(window, cx),
            WsOp::CollapseAll => {
                self.page.set_all(false);
                cx.notify();
            }
            WsOp::ExpandAll => {
                self.page.set_all(true);
                cx.notify();
            }
        }
    }

    /// Keys of the list; the letters (`n`, `e`, `a`, `Shift+F`, ...) are registry commands the window's
    /// keymap resolves.
    pub fn key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let page = self.page.list_height.max(1) as isize;
        match key {
            "up" | "k" => self.page.move_selection(-1),
            "down" | "j" => self.page.move_selection(1),
            "pageup" => self.page.move_selection(-page),
            "pagedown" => self.page.move_selection(page),
            "home" => self.page.move_selection(isize::MIN / 2),
            "end" => self.page.move_selection(isize::MAX / 2),
            "enter" => self.activate_selected(window, cx),
            "space" => {
                if let Some(id) = self.selected_id() {
                    self.page.toggle(&id);
                }
            }
            "right" => {
                if let Some(id) = self.selected_id() {
                    if !self.page.expanded.contains(&id) {
                        self.page.toggle(&id);
                    }
                }
            }
            // Left folds the workspace the cursor is in; on a repository it first goes up to the
            // workspace's own row.
            "left" => {
                if let Some(id) = self.selected_id() {
                    let on_workspace = matches!(
                        self.page.selected_row(),
                        Some(WsRow::Workspace(_) | WsRow::Empty(_))
                    );
                    if on_workspace && self.page.expanded.contains(&id) {
                        self.page.toggle(&id);
                    } else if let Some(i) = self.page.rows().iter().position(
                        |r| matches!(r, WsRow::Workspace(w) if self.page.entries[*w].id == id),
                    ) {
                        self.page.selected = i;
                        self.page.follow = true;
                    }
                }
            }
            "escape" => {
                cx.emit(WsEvent::Back);
                return true;
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}

impl Focusable for WorkspacesView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Whether the AI instructions row belongs in the form (AI is on).
fn ai_on() -> bool {
    #[cfg(feature = "ai")]
    {
        crate::ai::enabled()
    }
    #[cfg(not(feature = "ai"))]
    {
        false
    }
}

/// `Remove from workspace` on a tab or a row: workspace `id` loses the repository at `path` (it stays on
/// disk). The line to say.
pub fn remove_member(config_dir: &Path, id: &str, path: &Path) -> String {
    let Some(name) = store::load_in(config_dir).get(id).map(|w| w.name.clone()) else {
        return m::NO_WORKSPACE_ACTIVE.get().to_string();
    };
    let repo = data::label(path);
    match store::remove_repo_in(config_dir, id, path) {
        Some(true) => m::removed_from(repo, name),
        Some(false) => m::not_in(repo, name),
        None => m::save_failed(path.display()),
    }
}

/// How a shared task ended: the line it ended with (its last report), waiting on the window's wake-ups.
pub async fn ended(rx: &Receiver) -> Option<String> {
    let notifier = crate::hosting::wake::notifier();
    loop {
        let mut seen = notifier.epoch();
        while let Some(event) = rx.try_recv() {
            match event {
                task::Event::Done(text) | task::Event::Failed(text) => return Some(text),
                task::Event::Saved { name, created, .. } => {
                    return Some(if created {
                        m::created(name)
                    } else {
                        m::saved(name)
                    })
                }
                task::Event::Progress(_) => {}
            }
        }
        notifier.changed(&mut seen).await;
    }
}
