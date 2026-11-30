//! The Workspaces tab of the window and the workspace the window is in. The tab sits after the Radar,
//! closable like it (its cross, a middle click, `Workspace: Close Tab`) and opens again from the tab menu,
//! `Alt+J` or `Workspace: Manage...`. The window follows a workspace by swapping its tab list
//! (`gitpoulpi_link::workspaces_store::switch_in`): the chip in the tab bar, `Alt+W`, the tab's Open button
//! and `Workspace: Close` all end in [`Shell::switch_workspace`].

use std::path::{Path, PathBuf};

use gitpoulpi_app::features::{self, Feature};
use gitpoulpi_app::palette::vocab::repo_menu::{RepoMenuAction, WsMenu};
use gitpoulpi_app::palette::WorkspaceCommand as C;
use gitpoulpi_app::workspace_switcher::{self as switcher, ChipLook, SwitcherEntry};
use gitpoulpi_i18n::msg::workspaces as m;
use gitpoulpi_link::workspaces_store as store;
use gpui_kit::{AppContext as _, Context, Entity, Window};

use super::menu::MenuRow;
use super::model::Which;
use super::store::{is_repository, SessionStore};
use super::Shell;
use crate::commands::context::WsFacts;
use crate::commands::status;
use crate::panels::workspaces::{data, Bulk, WorkspacesView, WsEvent};

/// What the chip in the tab bar shows: the workspaces there are and the one the window is in (the shared
/// `gitpoulpi_app::workspace_switcher` decides how it reads).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chip {
    pub known: Vec<SwitcherEntry>,
    pub active: Option<String>,
}

impl Chip {
    pub fn load(store: &SessionStore) -> Self {
        let Some(dir) = store.config_dir() else {
            return Self::default();
        };
        let all = store::load_in(dir);
        Self {
            known: all
                .workspaces
                .iter()
                .map(|w| SwitcherEntry {
                    id: w.id.clone(),
                    name: w.name.clone(),
                    color: w.color.clone(),
                })
                .collect(),
            active: store::active_in(dir, store.session()).map(|w| w.id),
        }
    }

    /// Worth drawing: a workspace exists or one is active.
    pub fn visible(&self) -> bool {
        switcher::visible(&self.known, self.active.as_deref())
    }

    /// How the chip looks (`None`: it is not drawn).
    pub fn look(&self) -> Option<ChipLook> {
        switcher::look(&self.known, self.active.as_deref())
    }
}

/// The rows of a workspace's menu (`repo: None`) or of one of its repositories' (`(present, has a
/// recorded remote)`), the terminal UI's list and order.
pub fn ws_menu_rows(has_missing: bool, repo: Option<(bool, bool)>) -> Vec<MenuRow> {
    use WsMenu as W;
    let row = |label: &str, w: W| MenuRow::act(label, RepoMenuAction::Ws(w));
    match repo {
        None => {
            let mut rows = vec![
                row(m::MENU_OPEN.get(), W::Open),
                row(m::MENU_EDIT.get(), W::Edit),
                MenuRow::separator(),
                row(m::MENU_FETCH_ALL.get(), W::FetchAll),
                row(m::MENU_PULL_ALL.get(), W::PullAll),
            ];
            if has_missing {
                rows.push(row(m::MENU_CLONE_MISSING.get(), W::CloneMissing));
            }
            rows.push(MenuRow::separator());
            rows.push(row(m::MENU_DELETE.get(), W::Delete));
            rows
        }
        Some((present, has_remote)) => {
            let mut rows = Vec::new();
            if present {
                rows.push(row(gitpoulpi_i18n::msg::home::ROW_OPEN.get(), W::OpenRepo));
            } else {
                rows.push(row(m::MENU_LOCATE.get(), W::Locate));
                if has_remote {
                    rows.push(row(m::MENU_CLONE_REPO.get(), W::CloneRepo));
                }
            }
            rows.push(MenuRow::separator());
            rows.push(row(m::MENU_REMOVE_FROM.get(), W::RemoveRepo));
            rows
        }
    }
}

impl Shell {
    // ---- the tab -----------------------------------------------------------------------------------------

    /// Whether this build and configuration offer workspaces at all.
    pub fn workspaces_offered(&self) -> bool {
        features::offered(Some(Feature::Workspaces))
    }

    /// Whether the tab bar shows the Workspaces tab.
    pub fn workspaces_tab_visible(&self) -> bool {
        self.workspaces_offered() && self.workspaces_open
    }

    /// The Workspaces view, once it was shown.
    pub fn workspaces(&self) -> Option<&Entity<WorkspacesView>> {
        self.workspaces.as_ref().map(|w| &w.0)
    }

    /// Builds the view the first time the tab is shown.
    pub(super) fn ensure_workspaces(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspaces.is_some() {
            return;
        }
        let profiles = store::profiles();
        let (session, store, tabs) = (self.session.clone(), self.store.clone(), self.tab_paths());
        let view = cx.new(|cx| WorkspacesView::new(&session, store, tabs, profiles, cx));
        let sub = cx.subscribe_in(&view, window, |this, _, ev: &WsEvent, window, cx| {
            this.on_workspaces_event(ev.clone(), window, cx)
        });
        self.workspaces = Some((view, sub));
    }

    /// `Alt+J`, `Workspace: Manage...`, the tab menu's row: shows the tab (reopening a closed one).
    pub fn open_workspaces(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.workspaces_offered() {
            return status::set(cx, m::WHY_NONE_YET.get());
        }
        if !self.workspaces_open {
            self.workspaces_open = true;
            self.store.set_workspaces_open(true);
        }
        self.activate(Which::Workspaces, window, cx);
    }

    /// The tab's cross, a middle click, `Workspace: Close Tab`: the view goes, the tab stays closed.
    pub fn close_workspaces(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.workspaces_open {
            return;
        }
        let was_active = self.active == Which::Workspaces;
        if let Some((view, _)) = self.workspaces.take() {
            view.update(cx, |v, cx| v.set_active(false, cx));
        }
        self.workspaces_open = false;
        self.store.set_workspaces_open(false);
        if was_active {
            self.activate(Which::Home, window, cx);
        }
        cx.notify();
    }

    fn on_workspaces_event(&mut self, ev: WsEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            WsEvent::Switch { target, go_to_tabs } => {
                self.switch_workspace(target, go_to_tabs, window, cx)
            }
            WsEvent::OpenRepo(path) => self.open_path(&path, window, cx),
            WsEvent::Menu { id, repo, at } => {
                let Some(view) = self.workspaces().cloned() else {
                    return;
                };
                let rows = {
                    let page = &view.read(cx).page;
                    let Some(entry) = page.entries.iter().find(|e| e.id == id) else {
                        return;
                    };
                    let repo_facts = repo.as_ref().map(|p| {
                        let r = entry.repos.iter().find(|r| r.path == *p);
                        (
                            r.is_some_and(|r| r.present),
                            r.is_some_and(|r| r.remote.is_some()),
                        )
                    });
                    ws_menu_rows(entry.missing().next().is_some(), repo_facts)
                };
                self.ws_menu_target = Some(id);
                self.open_rows(repo.unwrap_or_default(), rows, at, window, cx);
            }
            WsEvent::Left => {
                self.replace_tabs(false, window, cx);
                self.refresh_ws_chip(cx);
            }
            WsEvent::Changed => self.refresh_ws_chip(cx),
            WsEvent::Say(text) => status::set(cx, text),
            WsEvent::Back => self.go_back(window, cx),
            WsEvent::CloseTab => self.close_workspaces(window, cx),
        }
    }

    /// A row of a workspace's menu, on the workspace the menu was opened for.
    pub(super) fn run_ws_menu(
        &mut self,
        w: WsMenu,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_app::home_workspaces::WsAction as A;
        let (Some(id), Some(view)) = (self.ws_menu_target.take(), self.workspaces().cloned())
        else {
            return;
        };
        let action = match w {
            WsMenu::Open => A::Open(id),
            WsMenu::Edit => A::Edit(id),
            WsMenu::Delete => A::Delete(id),
            WsMenu::FetchAll => A::FetchAll(id),
            WsMenu::PullAll => A::PullAll(id),
            WsMenu::CloneMissing => A::CloneMissing(id),
            WsMenu::OpenRepo => A::OpenRepo(path),
            WsMenu::Locate => A::Locate { id, path },
            WsMenu::CloneRepo => A::CloneRepo { id, path },
            WsMenu::RemoveRepo => A::RemoveRepo { id, path },
        };
        let at = window.mouse_position();
        view.update(cx, |v, cx| v.run_action(action, at, window, cx));
    }

    // ---- what the window knows of the workspaces ----------------------------------------------------------

    /// What the tab bar's workspace chip shows.
    pub fn chip(&self) -> &Chip {
        &self.ws_chip
    }

    /// Re-reads the chip's data (after anything that changed `workspaces.toml` or the active workspace).
    pub fn refresh_ws_chip(&mut self, cx: &mut Context<Self>) {
        self.ws_chip = Chip::load(&self.store);
        cx.notify();
    }

    /// Whether `path` is in the active workspace (`None`: no workspace is active).
    pub(super) fn membership_of(&self, path: &Path) -> Option<bool> {
        if !self.workspaces_offered() {
            return None;
        }
        let id = self.ws_chip.active.as_deref()?;
        let dir = self.store.config_dir()?;
        store::load_in(dir).get(id).map(|w| w.contains(path))
    }

    /// The facts the palette's availability rules read.
    pub fn workspace_facts(&self, cx: &gpui_kit::App) -> WsFacts {
        let view = self.workspaces.as_ref().map(|w| w.0.read(cx));
        let on_tab = self.active == Which::Workspaces;
        WsFacts {
            active: self.ws_chip.active.is_some(),
            known: self.ws_chip.visible(),
            selected: on_tab && view.is_some_and(|v| v.selected_id().is_some()),
            row: on_tab && view.is_some_and(|v| v.row_selected()),
        }
    }

    /// `Add to workspace` / `Remove from workspace`: the active workspace gets (or loses) `path`. Adding
    /// records the repository's origin, which the shared task asks the daemon for; its line comes when it
    /// has finished.
    pub(super) fn membership(&mut self, add: bool, path: &Path, cx: &mut Context<Self>) {
        let (Some(id), Some(dir)) = (
            self.ws_chip.active.clone(),
            self.store.config_dir().map(Path::to_path_buf),
        ) else {
            return status::set(cx, m::NO_WORKSPACE_ACTIVE.get());
        };
        if !add {
            let text = crate::panels::workspaces::remove_member(&dir, &id, path);
            return self.membership_done(text, cx);
        }
        let rx = gitpoulpi_link::workspace_task::add_with_origin(
            self.session.clone(),
            id,
            path.to_path_buf(),
        );
        cx.spawn(async move |this, cx| {
            if let Some(text) = crate::panels::workspaces::ended(&rx).await {
                let _ = this.update(cx, |s, cx| s.membership_done(text, cx));
            }
        })
        .detach();
    }

    /// A membership change is on disk: the page and the chip follow, the line is said.
    fn membership_done(&mut self, text: String, cx: &mut Context<Self>) {
        if let Some(view) = self.workspaces() {
            view.update(cx, |v, cx| v.reload(cx));
        }
        self.refresh_ws_chip(cx);
        status::set(cx, text);
    }

    // ---- switching ---------------------------------------------------------------------------------------

    /// Moves the window to workspace `target` (`None`: no workspace): the tab list swaps and the window
    /// follows it like a tab switch. `go_to_tabs`: leave this tab for the workspace's active tab.
    pub fn switch_workspace(
        &mut self,
        target: Option<String>,
        go_to_tabs: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.workspaces_offered() {
            return status::set(cx, m::WHY_NONE_YET.get());
        }
        let Some(dir) = self.store.config_dir().map(Path::to_path_buf) else {
            return status::set(cx, m::SAVE_NO_CONFIG.get());
        };
        let moved = store::switch_in(&dir, &self.session, target.as_deref());
        self.replace_tabs(go_to_tabs, window, cx);
        self.refresh_ws_chip(cx);
        if let Some(view) = self.workspaces() {
            view.update(cx, |v, cx| v.reload(cx));
        }
        let text = match moved.now {
            Some(id) => m::switched(
                self.ws_chip
                    .known
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| e.name.clone())
                    .unwrap_or(id),
            ),
            None => m::LEFT.get().to_string(),
        };
        status::set(cx, text);
    }

    /// Takes the session file's tab list as the window's: the old tabs end (the repositories are
    /// untouched), the stored ones are listed, and the window goes to the stored active tab when it was
    /// on a repository tab or `go_to_tabs`.
    fn replace_tabs(&mut self, go_to_tabs: bool, window: &mut Window, cx: &mut Context<Self>) {
        let was_repo = self.active.index().is_some();
        for tab in std::mem::take(&mut self.tabs) {
            if let Some(ws) = tab.ws {
                ws.update(cx, |w, cx| w.set_active(false, cx));
            }
        }
        if was_repo {
            self.active = Which::Home;
        }
        self.previous = None;
        self.close_menu_quietly(cx);
        let stored: Vec<PathBuf> = self
            .store
            .tabs()
            .into_iter()
            .map(|t| t.path)
            .filter(|p| is_repository(p))
            .collect();
        for path in stored {
            if self.index_of(&path).is_none() {
                self.push_tab(path, None);
            }
        }
        let target = self
            .store
            .active_path()
            .and_then(|p| self.index_of(&p))
            .or((!self.tabs.is_empty()).then_some(0));
        self.refresh_home(cx);
        match target {
            Some(i) if go_to_tabs || was_repo => self.activate(Which::Repo(i), window, cx),
            _ if was_repo => self.activate(Which::Home, window, cx),
            _ => cx.notify(),
        }
    }

    /// `Alt+W`, the chip, `Workspace: Switch...`: the searchable list of the workspaces.
    pub fn workspace_switcher(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<crate::commands::picker::Picker> {
        use crate::commands::picker::{self, PickRow, Provider, Texts};
        use gitpoulpi_core::fuzzy::{score, Anchor as FuzzyAnchor};
        use std::rc::Rc;
        let (me, win) = (cx.weak_entity(), self.window);
        let chip = self.ws_chip.clone();
        // The shared rows: "No workspace", every workspace, "Manage workspaces...".
        let rows: Vec<(String, String, switcher::Pick)> = switcher::rows(&chip.known)
            .into_iter()
            .map(|row| {
                let on = match switcher::pick_of(&row.value) {
                    switcher::Pick::Switch(target) => target == chip.active,
                    switcher::Pick::Manage => false,
                };
                (row.label, active_mark(on), switcher::pick_of(&row.value))
            })
            .collect();
        let provider: Provider = Rc::new(move |query: &str, _: &gpui_kit::App| {
            let q = query.trim().to_lowercase();
            let mut scored: Vec<(i32, PickRow)> = rows
                .iter()
                .filter_map(|(label, shown, pick)| {
                    let s = if q.is_empty() {
                        Some(0)
                    } else {
                        score(label, &q, FuzzyAnchor::Whole)
                    }?;
                    let (me, pick) = (me.clone(), pick.clone());
                    Some((
                        s,
                        PickRow {
                            label: label.clone().into(),
                            shortcut: shown.clone().into(),
                            reason: None,
                            dim: false,
                            rule_above: false,
                            run: Rc::new(move |_, cx| {
                                let (me, pick) = (me.clone(), pick.clone());
                                cx.defer(move |cx| {
                                    let _ = win.update(cx, |_, window, cx| {
                                        let _ = me.update(cx, |s, cx| match pick {
                                            switcher::Pick::Switch(target) => {
                                                s.switch_workspace(target, false, window, cx)
                                            }
                                            switcher::Pick::Manage => s.open_workspaces(window, cx),
                                        });
                                    });
                                });
                            }),
                        },
                    ))
                })
                .collect();
            if !q.is_empty() {
                scored.sort_by_key(|(s, _)| -*s);
            }
            scored.into_iter().map(|(_, r)| r).collect()
        });
        let title = m::PALETTE_SWITCH.get().to_string();
        let texts = Texts {
            title: Rc::new(move |_, total| format!("{title} ({total})")),
            placeholder: m::CHIP_TOOLTIP.get().into(),
            empty: gitpoulpi_i18n::msg::palette::NO_MATCH.get().into(),
        };
        picker::open(window, cx, texts, provider)
    }

    // ---- the search --------------------------------------------------------------------------------------

    /// `Ctrl+Alt+F`, `Search: Workspace...`: the search over the active workspace's repositories, else
    /// the open tabs.
    pub fn open_workspace_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::panels::workspaces::search::{self, SearchEvent};
        if !features::offered(Some(Feature::GlobalSearch)) {
            return status::set(
                cx,
                crate::commands::exec::why_no_op(crate::commands::Command::Palette(
                    gitpoulpi_app::palette::PaletteCommand::WorkspaceSearch,
                )),
            );
        }
        let Some(dir) = self.store.config_dir().map(Path::to_path_buf) else {
            return status::set(cx, m::SAVE_NO_CONFIG.get());
        };
        let session_file = gitpoulpi_config::ConfigPaths::for_dir(&dir).session_file(&self.session);
        let scope = gitpoulpi_link::workspace_search::scope::search_scope_in(
            &dir,
            &session_file,
            &self.tab_paths(),
        );
        let state_dir = crate::prefs::PrefsStore::get(cx)
            .common()
            .session
            .per_repo_state_dir
            .clone();
        let view = search::open(window, cx, self.home_backend.clone(), scope, state_dir);
        cx.subscribe_in(&view, window, |this, _, ev: &SearchEvent, window, cx| {
            let SearchEvent::Go { target, repo } = ev;
            this.show_search_result(target.clone(), repo.clone(), window, cx);
        })
        .detach();
    }

    /// Enter on a result: its repository's tab, and the ref, stash or commit in it.
    fn show_search_result(
        &mut self,
        target: gitpoulpi_core::domain::SearchTarget,
        repo: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_core::domain::SearchTarget as T;
        use gpui_kit::component::WindowExt as _;
        window.close_dialog(cx);
        self.open_path(&repo, window, cx);
        let Some(ws) = self.index_of(&repo).and_then(|i| self.workspace_at(i)) else {
            return;
        };
        match target {
            T::Repo { .. } | T::Worktree { .. } => {}
            T::Ref { name } => match ref_target_of(&name) {
                Some(t) => reveal_ref(ws, t, cx),
                None => status::set(cx, name),
            },
            T::Stash { index, .. } => {
                reveal_ref(ws, crate::ref_target::RefTarget::Stash(index), cx)
            }
            T::Commit { id } => {
                ws.update(cx, |w, cx| w.log.update(cx, |l, cx| l.select_oid(id, cx)))
            }
            // The hosting caches only say which request: its tab is shown, the list is the sidebar's.
            T::PullRequest { number } | T::Issue { number } => {
                status::set(cx, format!("#{number} - {}", data::label(&repo)))
            }
        }
    }

    // ---- the commands ------------------------------------------------------------------------------------

    /// The workspace a command acts on: the Workspaces tab's selection while it is on screen, else the
    /// window's active workspace.
    fn ws_target(&self, cx: &gpui_kit::App) -> Option<String> {
        if self.active == Which::Workspaces {
            if let Some(id) = self.workspaces().and_then(|v| v.read(cx).selected_id()) {
                return Some(id);
            }
        }
        self.ws_chip.active.clone()
    }

    /// A `Workspace: ...` palette command (and the keys that share it).
    pub fn run_ws_command(&mut self, cmd: C, window: &mut Window, cx: &mut Context<Self>) {
        use gitpoulpi_app::home_workspaces::WsAction as A;
        if !self.workspaces_offered() {
            return status::set(cx, m::WHY_NONE_YET.get());
        }
        match cmd {
            C::Switch => {
                self.workspace_switcher(window, cx);
            }
            C::Close => self.switch_workspace(None, false, window, cx),
            C::Manage => self.open_workspaces(window, cx),
            C::CloseTab => self.close_workspaces(window, cx),
            C::AddTab | C::RemoveTab => {
                let path = self.active_path().or_else(|| self.selected_home_path(cx));
                match path {
                    Some(p) => self.membership(cmd == C::AddTab, &p, cx),
                    None => status::set(cx, gitpoulpi_i18n::msg::tabs::NO_REPO_SELECTED.get()),
                }
            }
            C::New | C::FromTabs | C::Locate => {
                if self.active != Which::Workspaces {
                    self.open_workspaces(window, cx);
                }
                let Some(view) = self.workspaces().cloned() else {
                    return;
                };
                view.update(cx, |v, cx| match cmd {
                    C::New => v.form_new(window, cx),
                    C::FromTabs => v.form_from_tabs(window, cx),
                    _ => v.locate_selected(window, cx),
                });
            }
            C::Edit | C::Delete | C::FetchAll | C::PullAll | C::CloneMissing => {
                let Some(id) = self.ws_target(cx) else {
                    return status::set(cx, m::WHY_NO_TARGET.get());
                };
                self.ws_ensure_view(window, cx);
                let Some(view) = self.workspaces().cloned() else {
                    return;
                };
                let at = window.mouse_position();
                view.update(cx, |v, cx| match cmd {
                    C::Edit => v.run_action(A::Edit(id), at, window, cx),
                    C::Delete => v.run_action(A::Delete(id), at, window, cx),
                    C::FetchAll => v.start_bulk(&id, Bulk::Fetch, cx),
                    C::PullAll => v.start_bulk(&id, Bulk::Pull, cx),
                    _ => v.clone_selected_in(&id, cx),
                });
            }
        }
    }

    /// The commands that need the view run against one even while another tab is on screen.
    fn ws_ensure_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_workspaces(window, cx);
    }
}

/// The Refs row a search result's full ref name stands for.
pub fn ref_target_of(name: &str) -> Option<crate::ref_target::RefTarget> {
    use crate::ref_target::RefTarget as T;
    if let Some(b) = name.strip_prefix("refs/heads/") {
        Some(T::Local(b.to_string()))
    } else if let Some(r) = name.strip_prefix("refs/remotes/") {
        Some(T::Remote(r.to_string()))
    } else {
        name.strip_prefix("refs/tags/")
            .map(|t| T::Tag(t.to_string()))
    }
}

/// Selects `target` in the tab's Refs and shows its commit. A tab that was just opened has no refs yet:
/// it is tried again while they load.
fn reveal_ref(
    ws: Entity<crate::app::Workspace>,
    target: crate::ref_target::RefTarget,
    cx: &mut Context<Shell>,
) {
    let try_once = |ws: &Entity<crate::app::Workspace>,
                    target: &crate::ref_target::RefTarget,
                    cx: &mut gpui_kit::App| {
        ws.update(cx, |w, cx| {
            w.refs.update(cx, |r, cx| {
                let found = r.select_target(target, cx);
                if found {
                    r.reveal(target, cx);
                }
                found
            })
        })
    };
    if try_once(&ws, &target, cx) {
        return;
    }
    cx.spawn(async move |_, cx| {
        for _ in 0..20 {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(150))
                .await;
            if cx.update(|cx| try_once(&ws, &target, cx)) {
                break;
            }
        }
    })
    .detach();
}

/// The switcher's right-hand mark of the row the window is in.
fn active_mark(on: bool) -> String {
    if on {
        m::ACTIVE.get().to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(rows: &[MenuRow]) -> Vec<&str> {
        rows.iter()
            .filter(|r| !r.separator)
            .map(|r| r.label.as_str())
            .collect()
    }

    #[test]
    fn a_workspace_menu_offers_clone_missing_only_when_something_is_missing() {
        let with = ws_menu_rows(true, None);
        let without = ws_menu_rows(false, None);
        assert!(labels(&with).contains(&m::MENU_CLONE_MISSING.get()));
        assert!(!labels(&without).contains(&m::MENU_CLONE_MISSING.get()));
        assert_eq!(labels(&with).last().copied(), Some(m::MENU_DELETE.get()));
    }

    #[test]
    fn a_missing_repository_offers_locate_and_clone_only_with_a_recorded_remote() {
        let cloneable = ws_menu_rows(true, Some((false, true)));
        assert!(labels(&cloneable).contains(&m::MENU_LOCATE.get()));
        assert!(labels(&cloneable).contains(&m::MENU_CLONE_REPO.get()));
        let no_remote = ws_menu_rows(true, Some((false, false)));
        assert!(!labels(&no_remote).contains(&m::MENU_CLONE_REPO.get()));
        let present = ws_menu_rows(false, Some((true, true)));
        assert!(labels(&present).contains(&gitpoulpi_i18n::msg::home::ROW_OPEN.get()));
        assert!(!labels(&present).contains(&m::MENU_LOCATE.get()));
    }

    #[test]
    fn the_chip_shows_once_a_workspace_exists_and_names_the_active_one() {
        assert!(!Chip::default().visible());
        let chip = Chip {
            known: vec![SwitcherEntry {
                id: "acme".into(),
                name: "Acme".into(),
                color: Some("green".into()),
            }],
            active: Some("acme".into()),
        };
        assert!(chip.visible());
        let look = chip.look().unwrap();
        assert_eq!(
            (look.label.as_str(), look.color.as_deref()),
            ("Acme", Some("green"))
        );
        assert!(!look.none);
        let none = Chip {
            active: None,
            ..chip
        };
        assert!(none.visible() && none.look().unwrap().none);
    }
}
