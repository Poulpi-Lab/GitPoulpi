//! The shell's menus, pickers and the Home's events: the repository menu of a tab and of a Home row and what
//! its rows do, the searchable tab list, Browse and the settings change.

use crate::zoom::zpx;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use gitpoulpi_i18n::msg;
use gitpoulpi_session::same_repo_path;
use gpui_kit::{
    anchored, deferred, div, Anchor, AnyElement, App, AppContext as _, Context, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, Window,
};

use super::menu::{repo_menu_rows, MenuCtx, PopEvent, PopMenu};
use super::model::{self, CloseKind, Which};
use super::{open_in_tab, store, OpenMenu, Shell};
use crate::commands::file_ops;
use crate::commands::status;
use crate::panels::home::HomeEvent;
use crate::prefs::PrefsStore;

/// The row of the tab menu's "Open in" entries that opens Settings (after the entries).
const CONFIGURE_ROW: usize = usize::MAX;
/// The value of the "Open in" list's last row, "Configure..." (the terminal UI's `open_in_bar::CONFIGURE`).
const CONFIGURE_VALUE: &str = "configure";
/// The selector prefix of the "Open in" list: `open-in-list`, `open-in-row-{n}`.
pub const OPEN_IN_PREFIX: &str = "open-in";
/// The entry run last from the "Open in" list, for the session (the list's starting highlight, the
/// terminal UI's `LAST_USED`); `usize::MAX` until one is run.
static OPEN_IN_LAST: AtomicUsize = AtomicUsize::new(usize::MAX);

impl Shell {
    // ---- menus and pickers -----------------------------------------------------------------------------

    pub(super) fn close_menu_quietly(&mut self, _cx: &mut Context<Self>) {
        self.menu = None;
    }

    pub fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.take() {
            if let Some(handle) = menu.back_to {
                handle.focus(window, cx);
            }
            cx.notify();
        }
    }

    fn open_menu(
        &mut self,
        path: PathBuf,
        ctx: MenuCtx,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open_in: Vec<String> = file_ops::tab_open_in_entries(&PrefsStore::get(cx).common().ui)
            .into_iter()
            .map(|e| e.label)
            .collect();
        let rows = repo_menu_rows(ctx, &open_in);
        // The menu is titled with the repository's name, as the terminal UI's frame is.
        let title = store::name_for(&path);
        self.open_rows_titled(path, rows, Some(title), at, window, cx);
    }

    pub(super) fn open_rows(
        &mut self,
        path: PathBuf,
        rows: Vec<super::menu::MenuRow>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_rows_titled(path, rows, None, at, window, cx);
    }

    /// The `+` of the tab bar (and `Tab: New...`): the small menu of what can be created, under `at`.
    pub fn open_new_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = super::menu::new_menu_rows(
            crate::panels::radar::offered() && self.radar_closed,
            self.workspaces_offered() && !self.workspaces_open,
        );
        let title = msg::tab_bar::PLUS_MENU_TITLE.get().to_string();
        self.open_rows_titled(PathBuf::new(), rows, Some(title), at, window, cx);
    }

    fn open_rows_titled(
        &mut self,
        path: PathBuf,
        rows: Vec<super::menu::MenuRow>,
        title: Option<String>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let back_to = window.focused(cx);
        let view = cx.new(|cx| {
            let menu = PopMenu::new(path, rows, at, cx);
            match title {
                Some(t) => menu.with_title(t),
                None => menu,
            }
        });
        let sub = cx.subscribe_in(&view, window, |this, _, ev: &PopEvent, window, cx| {
            this.on_menu_event(ev, window, cx)
        });
        let focus = view.read(cx).focus_handle(cx);
        self.menu = Some(OpenMenu {
            view,
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    fn ctx_for(&self, path: &Path, from_tab_bar: bool) -> MenuCtx {
        let favorites = self.store.favorites();
        let recent = self
            .store
            .recents()
            .iter()
            .any(|r| same_repo_path(&r.path, path));
        MenuCtx {
            from_tab_bar,
            tab: self.index_of(path),
            tab_count: self.tabs.len(),
            favorite: favorites.contains(path),
            recent,
            workspace: self.membership_of(path),
        }
    }

    /// The tab menu of the tab at `ix`, at `at` (a right click, or under the tab for the menu key).
    pub fn open_tab_menu(
        &mut self,
        ix: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.tabs.get(ix).map(|t| t.path.clone()) else {
            return;
        };
        let ctx = self.ctx_for(&path, true);
        self.open_menu(path, ctx, at, window, cx);
    }

    /// `Ctrl+T`: the menu of the current tab. The Home has none.
    pub fn open_current_tab_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active.index() {
            // Under its tab (the terminal UI's rule); a tab scrolled out of view leaves it at the pointer.
            Some(i) => {
                let at = self
                    .bar
                    .drawn
                    .borrow()
                    .get(&i)
                    .map(|b| b.bottom_left())
                    .unwrap_or_else(|| window.mouse_position());
                self.open_tab_menu(i, at, window, cx)
            }
            None => status::set(cx, msg::home::HOME_TAB_FIXED.get()),
        }
    }

    fn on_menu_event(&mut self, ev: &PopEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            PopEvent::Close => self.close_menu(window, cx),
            PopEvent::Refused(text) => status::set(cx, text.clone()),
            PopEvent::Run(act, path) => {
                let (act, path) = (*act, path.clone());
                self.close_menu(window, cx);
                self.run_menu_action(act, path, window, cx);
            }
        }
    }

    /// One row of the repository menu, on the repository at `path`.
    pub fn run_menu_action(
        &mut self,
        act: gitpoulpi_app::palette::vocab::repo_menu::RepoMenuAction,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_app::palette::vocab::repo_menu::RepoMenuAction as A;
        let name = store::name_for(&path);
        let tab = self.index_of(&path);
        match act {
            A::Open => self.open_path(&path, window, cx),
            A::NewTab => self.new_tab(window, cx),
            A::OpenRadar => self.open_radar(window, cx),
            A::OpenWorkspaces => self.open_workspaces(window, cx),
            A::AddToWorkspace => self.membership(true, &path, cx),
            A::RemoveFromWorkspace => self.membership(false, &path, cx),
            A::Ws(w) => self.run_ws_menu(w, path, window, cx),
            A::Close | A::CloseOthers | A::CloseToTheRight => {
                let kind = match act {
                    A::Close => CloseKind::This,
                    A::CloseOthers => CloseKind::Others,
                    _ => CloseKind::ToTheRight,
                };
                match tab {
                    Some(i) => self.close_kind(kind, i, window, cx),
                    None => status::set(cx, msg::tabs::not_open_as_tab(&name)),
                }
            }
            A::ToggleFavorite => self.home.update(cx, |h, cx| h.toggle_favorite(&path, cx)),
            A::RemoveFromRecent => {
                self.store.forget_recent(&path);
                self.refresh_home(cx);
                status::set(cx, msg::tabs::removed_from_recent(&name));
            }
            A::RemoveFromList => {
                self.store.forget_everywhere(&path);
                self.refresh_home(cx);
                status::set(cx, msg::tabs::removed_from_lists_kept(&name));
            }
            A::CopyPath => self.home.update(cx, |h, cx| h.copy_path(&path, cx)),
            A::OpenInFileManager => self.open_with_default(&path, cx),
            A::OpenInTerminal => match crate::launch::terminal_here_now(&path, cx) {
                Ok(said) => status::set(cx, said),
                Err(why) => status::set_error(cx, why),
            },
            A::OpenIn(CONFIGURE_ROW) => {
                let _ =
                    crate::settings::open(Some(gitpoulpi_app::settings::Page::OpenIn), window, cx);
            }
            A::OpenIn(i) => self.open_in_entry(&path, Some(i), cx),
            // Both pages work on the window's own repository (the terminal UI's rule too): another
            // repository's row has to be switched to first.
            A::SshKey | A::Sparse => {
                if self.active_path().as_deref() == Some(path.as_path()) {
                    let page = if act == A::SshKey {
                        gitpoulpi_app::settings::Page::RepoAuth
                    } else {
                        gitpoulpi_app::settings::Page::SparseCheckout
                    };
                    let _ = crate::settings::open(Some(page), window, cx);
                } else {
                    status::set(cx, msg::tabs::switch_first(&name));
                }
            }
        }
    }

    fn open_with_default(&mut self, path: &Path, cx: &mut Context<Self>) {
        match file_ops::open_in_default(path) {
            Ok(_) => status::set(cx, msg::menu_repo::opened_in_file_manager(path.display())),
            Err(e) => crate::problem::report(
                cx,
                crate::problem::Source::Tool,
                &msg::menu_repo::start_failed("xdg-open", e),
                Some(path),
            ),
        }
    }

    /// Runs entry `i` of `ui.open_in` on the folder; without an index the first entry that mentions a
    /// terminal, else the first.
    fn open_in_entry(&mut self, path: &Path, i: Option<usize>, cx: &mut Context<Self>) {
        let ui = &PrefsStore::get(cx).common().ui;
        let entries = file_ops::tab_open_in_entries(ui);
        let pick = match i {
            Some(i) => entries.get(i),
            None => entries.get(file_ops::tab_default_index(ui, &entries)),
        };
        if let Some(i) = i.filter(|i| *i < entries.len()) {
            OPEN_IN_LAST.store(i, Ordering::Relaxed);
        }
        match pick {
            Some(e) => match file_ops::run_open_in(PrefsStore::get(cx).common(), e, path) {
                Ok(label) => status::set(cx, msg::open_in_run::opening(&label)),
                Err(why) => {
                    crate::problem::report(cx, crate::problem::Source::Tool, &why, Some(path))
                }
            },
            None => status::set(cx, msg::open_in_run::no_entry(i.map_or(1, |i| i + 1))),
        }
    }

    /// `Alt+O` on the Home tab and the tab menu's default entry: the first "Open in" entry.
    pub fn open_in_default_entry(&mut self, path: &Path, cx: &mut Context<Self>) {
        let ui = &PrefsStore::get(cx).common().ui;
        let entries = file_ops::tab_open_in_entries(ui);
        if entries.is_empty() {
            return status::set(cx, msg::open_in_bar::NO_ENTRIES.get());
        }
        let default = file_ops::tab_default_index(ui, &entries);
        self.open_in_entry(path, Some(default), cx);
    }

    // ---- the Home's events -----------------------------------------------------------------------------

    pub(super) fn on_home_event(
        &mut self,
        ev: HomeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            HomeEvent::Open(path) => self.open_path(&path, window, cx),
            HomeEvent::CloseTab(i) => self.request_close(vec![i], window, cx),
            HomeEvent::CloseAllTabs => {
                let all = model::tabs_to_close(CloseKind::All, 0, self.tabs.len());
                self.request_close(all, window, cx)
            }
            HomeEvent::Browse => self.browse(window, cx),
            HomeEvent::Clone => self.clone_dialog(window, cx),
            HomeEvent::Init => self.init_dialog(window, cx),
            HomeEvent::Menu { path, at } => {
                let ctx = self.ctx_for(&path, false);
                self.open_menu(path, ctx, at, window, cx)
            }
            HomeEvent::OpenIn(path) => self.open_in_default_entry(&path, cx),
            HomeEvent::Say(text) => status::set(cx, text),
            HomeEvent::Back => self.go_back(window, cx),
        }
    }

    /// Browse: a typed path with completion, and the folder chooser of the operating system behind its
    /// Browse button. The chosen repository opens in a tab.
    ///
    /// It opens where the terminal UI's Browse does: `repos.browse_root` when set, else the last folder
    /// chosen this run, else the home folder.
    pub fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let configured = PrefsStore::get(cx).common().repos.browse_root_override();
        let last = LAST_BROWSED.lock().ok().and_then(|g| g.clone());
        let start = browse_start(configured, last)
            .map(|d| format!("{}/", d.display()))
            .unwrap_or_default();
        crate::folder_picker::open(
            window,
            cx,
            crate::folder_picker::Spec::open_repository(),
            &start,
            |root, _, cx| {
                if let Ok(mut g) = LAST_BROWSED.lock() {
                    *g = root.parent().map(std::path::Path::to_path_buf);
                }
                open_in_tab(root, cx)
            },
        );
    }

    /// The terminal UI's tab picker (`t`, `Ctrl+N Tab`): "Select Tab (shown/total)", the tab names matched
    /// by the typed text, a dot on the tab on screen (highlighted as it opens), Alt+Up / Alt+Down reorder
    /// the highlighted tab, and its key line under the list. Choosing a row shows that tab.
    pub fn pick_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Entity<crate::commands::picker::Picker> {
        use crate::commands::picker::{self, PickRow, Provider, Texts};
        use std::rc::Rc;
        let me = cx.weak_entity();
        let win = self.window;
        // The tab names and the one on screen, kept here: the list is asked while this shell is being
        // updated (as the picker opens), and again after a reorder.
        let tabs: Rc<std::cell::RefCell<(Vec<String>, Option<usize>)>> =
            Rc::new(std::cell::RefCell::new((
                self.tabs.iter().map(|t| t.name.clone()).collect(),
                self.active.index(),
            )));
        let shown = |tabs: &std::cell::RefCell<(Vec<String>, Option<usize>)>, query: &str| {
            let (names, active) = tabs.borrow().clone();
            let order = tab_matches(&names, query);
            (names, order, active)
        };
        let provider: Provider = {
            let me = me.clone();
            let tabs = tabs.clone();
            Rc::new(move |query: &str, _: &App| {
                let (names, order, active) = shown(&tabs, query);
                order
                    .into_iter()
                    .map(|ix| {
                        let me = me.clone();
                        // The filled dot marks the tab on screen, as the tab row does.
                        let marker = if Some(ix) == active {
                            "\u{25cf} "
                        } else {
                            "  "
                        };
                        PickRow {
                            label: format!("{marker}{}", names[ix]).into(),
                            shortcut: "".into(),
                            reason: None,
                            dim: false,
                            rule_above: false,
                            run: Rc::new(move |_, cx| {
                                let me = me.clone();
                                cx.defer(move |cx| {
                                    let _ = win.update(cx, |_, window, cx| {
                                        let _ = me.update(cx, |s, cx| {
                                            s.activate(Which::Repo(ix), window, cx)
                                        });
                                    });
                                });
                            }),
                        }
                    })
                    .collect()
            })
        };
        let texts = Texts {
            title: Rc::new(msg::overlays::select_tab_title),
            placeholder: "".into(),
            empty: msg::overlays::NO_MATCHING_TAB.get().into(),
        };
        let reorder: picker::ReorderFn = {
            let me = me.clone();
            let tabs = tabs.clone();
            Rc::new(move |row, query, down, window, cx| {
                let (names, order, _) = shown(&tabs, query);
                let from = *order.get(row)?;
                let to = if down {
                    (from + 1 < names.len()).then_some(from + 1)
                } else {
                    from.checked_sub(1)
                }?;
                let shell = me.upgrade()?;
                let now = shell.update(cx, |s, cx| {
                    s.move_tab(from, to, window, cx);
                    status::set(
                        cx,
                        msg::tabs::moved(names[from].clone(), (to + 1) as u64, names.len() as u64),
                    );
                    (
                        s.tabs.iter().map(|t| t.name.clone()).collect::<Vec<_>>(),
                        s.active.index(),
                    )
                });
                *tabs.borrow_mut() = now;
                let (_, order, _) = shown(&tabs, query);
                order.iter().position(|i| *i == to)
            })
        };
        let active_row = self.active.index();
        let picker = picker::open(window, cx, texts, provider);
        picker.update(cx, |p, cx| {
            p.set_hint(msg::overlays::TAB_PICKER_HINT.get(), cx);
            p.set_reorder(reorder, cx);
            if let Some(ix) = active_row {
                p.select(ix, cx);
            }
        });
        picker
    }

    /// The settings files changed on disk: what the tab row keeps from them is taken again, and every
    /// workspace re-reads its own.
    pub fn settings_changed(&mut self, cx: &mut Context<Self>) {
        let group = PrefsStore::get(cx).common().general.group_worktree_tabs;
        if group && !self.group_seen {
            self.store.regroup();
            self.sync_order();
            self.refresh_home(cx);
        }
        self.group_seen = group;
        for tab in &self.tabs {
            if let Some(ws) = &tab.ws {
                ws.update(cx, |w, cx| w.settings_changed(cx));
            }
        }
        cx.notify();
    }

    /// The repository the Home's selection is on.
    pub fn selected_home_path(&self, cx: &App) -> Option<PathBuf> {
        if self.active != Which::Home {
            return None;
        }
        self.home
            .read(cx)
            .model
            .selected_repo()
            .map(|r| r.path.clone())
    }

    /// The answer of a tab command with no tab to act on.
    pub fn say_no_tab(&mut self, cx: &mut Context<Self>) {
        let text = if self.active == Which::Home {
            msg::home::HOME_TAB_FIXED.get()
        } else {
            msg::tabs::NO_TAB.get()
        };
        status::set(cx, text);
    }

    /// `Alt+O` and the title bar's button: the "Open in" entries (`ui.open_in`) for the current tab's folder,
    /// as the terminal UI's combobox (`open_in_bar::open`): every entry with the default marked `•`, then
    /// "Configure...", the highlight on the entry run last (else the default), a search line once the list
    /// is longer than the combobox's limit. A second press closes it.
    pub fn open_in_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::combo_popup::{ComboEvent, ComboPopup, ComboRow};
        if self.open_in_combo.take().is_some() {
            cx.notify();
            return;
        }
        let Some(path) = self.active_path().or_else(|| self.selected_home_path(cx)) else {
            return self.say_no_tab(cx);
        };
        let ui = &PrefsStore::get(cx).common().ui;
        let entries = file_ops::tab_open_in_entries(ui);
        let default = file_ops::tab_default_index(ui, &entries);
        let mut rows: Vec<ComboRow> = entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let mark = if i == default { "\u{2022} " } else { "  " };
                ComboRow::new(format!("{mark}{}", e.label), i.to_string(), false)
            })
            .collect();
        rows.push(ComboRow::new(
            format!("  {}", msg::open_in_bar::CONFIGURE.get()),
            CONFIGURE_VALUE,
            false,
        ));
        let last = OPEN_IN_LAST.load(Ordering::Relaxed);
        let start = if last < entries.len() { last } else { default };
        // Under the button, left edges aligned; when the button is not drawn (the Home tab, a narrow bar)
        // from the bar's right end, like the terminal UI.
        let field = match cx.try_global::<super::super::chrome::OpenInAnchor>() {
            Some(a) if self.active_path().is_some() => a.0,
            _ => gpui_kit::Bounds::new(
                gpui_kit::point(window.viewport_size().width - zpx(120.0), zpx(0.0)),
                gpui_kit::size(zpx(120.0), zpx(32.0)),
            ),
        };
        let back_to = window.focused(cx);
        let view = cx.new(|cx| {
            ComboPopup::new(rows, field, OPEN_IN_PREFIX, cx)
                .with_cursor_on(&start.to_string())
                .with_menu_pad()
        });
        let sub = cx.subscribe_in(&view, window, |this, _, ev: &ComboEvent, window, cx| {
            let ev = ev.clone();
            let Some(open) = this.open_in_combo.take() else {
                return;
            };
            if let Some(back) = open.back_to {
                window.focus(&back, cx);
            }
            cx.notify();
            if let ComboEvent::Picked(value) = ev {
                let path = open.target;
                let me = cx.weak_entity();
                window.defer(cx, move |window, cx| {
                    let _ = me.update(cx, |s, cx| {
                        if value == CONFIGURE_VALUE {
                            let _ = crate::settings::open(
                                Some(gitpoulpi_app::settings::Page::OpenIn),
                                window,
                                cx,
                            );
                        } else if let Ok(i) = value.parse::<usize>() {
                            s.open_in_entry(&path, Some(i), cx);
                        }
                    });
                });
            }
        });
        let focus = view.read(cx).focus_handle(cx);
        self.open_in_combo = Some(crate::combo_popup::Open {
            view,
            target: path,
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// The "Open in" list while it is open, for tests and the window.
    pub fn open_in_combo(&self) -> Option<&gpui_kit::Entity<crate::combo_popup::ComboPopup>> {
        self.open_in_combo.as_ref().map(|o| &o.view)
    }

    pub(super) fn menu_overlay(&self, cx: &App) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let at = menu.view.read(cx).position;
        Some(
            deferred(
                anchored()
                    .position(at)
                    .anchor(Anchor::TopLeft)
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(div().occlude().child(menu.view.clone())),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

/// The tabs whose name matches `query`, best first (ties in tab order), all of them in order for an empty
/// query: the terminal UI's `filter_tab_indices`.
fn tab_matches(names: &[String], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mut scored: Vec<(i32, usize)> = names
        .iter()
        .enumerate()
        .filter_map(|(i, n)| gitpoulpi_app::palette::score(n, &query).map(|s| (s, i)))
        .collect();
    scored.sort_by_key(|(s, i)| (-*s, *i));
    scored.into_iter().map(|(_, i)| i).collect()
}

/// The folder holding the last repository Browse opened this run.
static LAST_BROWSED: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Browse's start folder: the configured one wins, then the last one chosen this run; `None` lets the
/// picker fall back to the home folder.
fn browse_start(
    configured: Option<std::path::PathBuf>,
    last: Option<std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    configured.or(last)
}

#[cfg(test)]
mod browse_start_tests {
    use super::browse_start;
    use std::path::PathBuf;

    #[test]
    fn the_configured_browse_folder_wins_then_the_last_one_chosen() {
        let cfg = Some(PathBuf::from("/srv/projects"));
        let last = Some(PathBuf::from("/home/me/work"));
        assert_eq!(browse_start(cfg.clone(), last.clone()), cfg);
        assert_eq!(browse_start(None, last.clone()), last);
        assert_eq!(browse_start(None, None), None);
    }
}
