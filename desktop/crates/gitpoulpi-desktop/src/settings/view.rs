//! The Settings view: its state, the rows it lists (a page, or what the search finds), the selection,
//! and what an edit does. Drawing is `render.rs`, the Keybindings page's rows `keys_page.rs`.

use std::collections::HashMap;

use gitpoulpi_app::settings::{Control, Page, Target};
use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global, ScrollHandle,
    Subscription, WeakFocusHandle, Window,
};

use super::apply;
use super::edit::Edit;
use super::keys_page::{self, KeyRow};
use super::lists::ListKind;
use super::model::{self, Extras, Item, PageModel};
use crate::commands::status::Notice;
use crate::prefs::PrefsStore;

/// The key context of the view, for the keystroke interceptor.
pub const CONTEXT: &str = "GpSettings";

/// The open panel: the view (kept alive while the panel is up) and where the keyboard was, so closing
/// puts it back.
struct Open {
    view: Entity<SettingsView>,
    previous: Option<WeakFocusHandle>,
}
impl Global for Open {}

/// The open Settings view, if any. Settings is a panel that takes the main area of the window: the
/// shell draws it instead of the tab's content for as long as this is `Some`.
pub fn current(cx: &App) -> Option<Entity<SettingsView>> {
    cx.try_global::<Open>().map(|o| o.view.clone())
}

/// Which part of the screen has the keyboard: the section list, the list of a list page, or the
/// settings (the terminal's Tab walks the three; a page without a list has two stops).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Sections,
    List,
    Rows,
}

/// Which half of a page with sub-tabs is in front: the page's own settings (the default) or the list
/// (with the selected item's rows) / the keybindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubTab {
    #[default]
    General,
    List,
}

/// The pages whose list tab was in front, kept for the process like the terminal's `LAST_TABS`:
/// reopening Settings lands where the person was.
#[derive(Default)]
struct LastTabs(Vec<Page>);
impl Global for LastTabs {}

/// The section Settings was last left on, kept for the process like the terminal's `LAST_SECTION`
/// (`crates/gitpoulpi-tui/src/preferences/mod.rs`): opening Settings without naming a section lands there.
struct LastPage(Page);
impl Global for LastPage {}

/// What a line of the list is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vis {
    /// A row of the shared model: (page index, item index).
    Item(usize, usize),
    /// A shortcut of the Keybindings page: index into the binding rows.
    Binding(usize),
    /// The list of a list page (page index): the list's one stop for the keyboard (Up and Down move
    /// inside it).
    List(usize),
}

pub struct SettingsView {
    /// The typed rows whose field is empty and does not have the keyboard: they say what empty means
    /// ("(not set)", "own (default)") in the accent colour, as the terminal UI draws every value
    /// (`preferences/field_layout.rs`). Worked out at each frame.
    pub(super) blank_inputs: std::collections::HashSet<String>,
    pub(super) pages: Vec<PageModel>,
    pub(super) extras: Extras,
    /// The shortcut, alias and installation jobs and what they read.
    pub(super) host: super::host_page::HostJobs,
    pub(super) bindings: Vec<KeyRow>,
    pub(super) page: Page,
    /// Which part has the keyboard.
    pub(super) zone: Zone,
    /// The pages whose list tab is in front.
    pub(super) list_tabs: Vec<Page>,
    /// The row the keyboard was on when it moved to the list.
    pub(super) row_cursor: Option<usize>,
    /// The search popup: its results and the selected one (open while it is `Some`).
    pub(super) popup: Option<super::search_popup::Popup>,
    pub(super) popup_scroll: ScrollHandle,
    /// Where the search box was drawn (a click on it does not close the popup).
    pub(super) search_bounds: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    /// The open dropdown of a choice row.
    pub(super) dropdown: Option<super::dropdown::Dropdown>,
    pub(super) dropdown_scroll: ScrollHandle,
    /// Where each dropdown band was last drawn (by row key), and the window's height: a list opens above
    /// its band when there is no room below.
    pub(super) dropdown_anchor: DropdownAnchors,
    /// When a click away last closed a dropdown (the click that closes it must not reopen it).
    pub(super) dropdown_closed_at: Option<std::time::Instant>,
    pub(super) selected: usize,
    /// The Keybindings page's filters, search and clashes.
    pub(super) keys: super::keys_ui::KeysUi,
    /// The line a search jump (or a palette jump) landed on, lit until the next key or click (the
    /// terminal's `flash`; it shows on a line the keyboard is not on).
    pub(super) flash: Option<usize>,
    pub(super) search: Entity<InputState>,
    pub(super) query: String,
    pub(super) inputs: HashMap<String, Entity<InputState>>,
    /// The rows that hold several lines (the Radar's Namespaces): a text area each, as in the terminal.
    pub(super) areas: HashMap<String, Entity<TextareaState>>,
    pub(super) message: Option<Notice>,
    pub(super) scroll: ScrollHandle,
    /// A keyboard move inside a profile's block waits to be brought into view (`render::revealing`).
    pub(super) reveal: std::rc::Rc<std::cell::Cell<bool>>,
    pub(super) focus: FocusHandle,
    seen_epoch: u64,
    /// The Integrations page's connect form, drawn in the detail pane while it is open (the terminal
    /// UI's `Mode::Form`).
    pub(super) int_form: Option<Entity<crate::form_dialog::FormView>>,
    /// The pages were rebuilt since the text inputs were last matched to them.
    pub(super) inputs_stale: bool,
    _subs: Vec<Subscription>,
    input_subs: Vec<Subscription>,
    /// The WSL distributions this opening of Settings already looked at (`ask_wsl`).
    wsl_asked: std::collections::HashSet<String>,
}

impl SettingsView {
    fn new(page: Option<Page>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(screen::SEARCH_PLACEHOLDER.get()));
        let subs = vec![cx.subscribe_in(
            &search,
            window,
            |this: &mut SettingsView, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => this.query_changed(cx),
                InputEvent::PressEnter { .. } => this.leave_search(window, cx),
                _ => {}
            },
        )];
        let keys_search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(gitpoulpi_i18n::msg::keys_page::SEARCH_PLACEHOLDER.get())
        });
        let mut subs = subs;
        subs.push(cx.subscribe_in(
            &keys_search,
            window,
            |this: &mut SettingsView, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    this.set_keys_query(&text, cx);
                }
                InputEvent::PressEnter { .. } => this.focus.focus(window, cx),
                _ => {}
            },
        ));
        let extras = Extras {
            repo: super::active_root(cx).map(|root| super::repo_pages::RepoSnapshot::read(&root)),
            swatches: swatches_of(cx),
            ..Extras::default()
        };
        let pages = model::pages_with(PrefsStore::get(cx), &extras);
        let first = page
            .or_else(|| cx.try_global::<LastPage>().map(|l| l.0))
            .filter(|p| pages.iter().any(|m| m.page == *p))
            .or_else(|| pages.first().map(|m| m.page))
            .unwrap_or(Page::General);
        let mut this = Self {
            pages,
            extras,
            host: super::host_page::HostJobs::default(),
            bindings: Vec::new(),
            page: first,
            // As the terminal UI (`PrefFocus::Sections`): Settings opens with the keyboard on the page
            // list; opened on a named page (a command, a jump), on that page's rows.
            zone: if page.is_some() {
                Zone::Rows
            } else {
                Zone::Sections
            },
            list_tabs: cx
                .try_global::<LastTabs>()
                .map(|t| t.0.clone())
                .unwrap_or_default(),
            row_cursor: None,
            popup: None,
            popup_scroll: ScrollHandle::new(),
            search_bounds: Default::default(),
            dropdown: None,
            dropdown_scroll: ScrollHandle::new(),
            dropdown_anchor: Default::default(),
            dropdown_closed_at: None,
            selected: 0,
            keys: super::keys_ui::KeysUi {
                context: None,
                show: gitpoulpi_app::settings::keybindings::Show::All,
                conflicts_of: None,
                open: None,
                notice: None,
                query: String::new(),
                conflicts: Vec::new(),
                search: keys_search,
            },
            flash: None,
            search,
            query: String::new(),
            inputs: HashMap::new(),
            areas: HashMap::new(),
            message: None,
            scroll: ScrollHandle::new(),
            reveal: Default::default(),
            focus: cx.focus_handle(),
            seen_epoch: PrefsStore::get(cx).epoch(),
            int_form: None,
            inputs_stale: false,
            blank_inputs: Default::default(),
            _subs: subs,
            input_subs: Vec::new(),
            wsl_asked: Default::default(),
        };
        this.ask_daemon(cx);
        this.ask_workflow_branches(cx);
        this.ask_repo_auth(cx);
        #[cfg(feature = "ai")]
        this.probe_ai_keys(cx);
        this.probe_tokens(cx);
        this.reload(window, cx);
        this.host_follow(cx);
        this.selected = this.first_selectable(0);
        this
    }

    /// Builds the pages again from the files, with the colours of the theme in force.
    pub(super) fn build_pages(&mut self, cx: &App) {
        self.extras.swatches = swatches_of(cx);
        self.extras.integrations.profile_kinds = PrefsStore::get(cx)
            .common()
            .integrations
            .iter()
            .map(|i| (i.id.clone(), i.kind))
            .collect();
        self.pages = model::pages_with(PrefsStore::get(cx), &self.extras);
    }

    // ---- What is listed ---------------------------------------------------------------------

    /// Every row of `page` as the desktop builds it, in order (both tabs of a tabbed page, the list's
    /// detail last): what the audit tests compare with the shared row model.
    pub fn page_rows(&self, page: Page) -> Vec<&Item> {
        self.page_ix(page)
            .map(|p| self.pages[p].items.iter().collect())
            .unwrap_or_default()
    }

    /// What the repository pages read about the repository of the active tab.
    pub fn repo_snapshot(&self) -> Option<&super::repo_pages::RepoSnapshot> {
        self.extras.repo.as_ref()
    }

    /// The pages of the sidebar.
    pub fn pages(&self) -> Vec<Page> {
        self.pages.iter().map(|p| p.page).collect()
    }

    /// The folder name of the repository the repo-specific pages are about.
    pub fn repo_label(&self) -> Option<&str> {
        self.extras.repo.as_ref().map(|r| r.label.as_str())
    }

    pub fn page(&self) -> Page {
        self.page
    }

    /// The line a jump landed on and lit, until the next key or click.
    pub fn flashing(&self) -> Option<usize> {
        self.flash
    }

    /// Puts the flash out (a key or a click).
    pub fn clear_flash(&mut self, cx: &mut Context<Self>) {
        if self.flash.take().is_some() {
            cx.notify();
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn message(&self) -> Option<&Notice> {
        self.message.as_ref()
    }

    fn page_ix(&self, page: Page) -> Option<usize> {
        self.pages.iter().position(|p| p.page == page)
    }

    /// Whether the General tab of `page` has no row on a desktop window (the Keyboard & mouse page's
    /// holds only terminal rows): such a sub-section is not listed, the page opens on its list.
    pub fn general_empty(&self, page: Page) -> bool {
        page.has_sub_tabs()
            && self.page_ix(page).is_some_and(|p| {
                let m = &self.pages[p];
                m.list.as_ref().map_or(m.items.len(), |(_, at)| *at) == 0
            })
    }

    /// Whether the page in front shows its tab strip: it has tabs and each of them has rows.
    pub fn shows_tabs(&self) -> bool {
        self.page.has_sub_tabs() && !self.general_empty(self.page)
    }

    /// The tab of `page` (the list tab for a page without tabs, or whose General tab has no row).
    pub fn sub_tab_of(&self, page: Page) -> SubTab {
        if !page.has_sub_tabs() || self.list_tabs.contains(&page) || self.general_empty(page) {
            SubTab::List
        } else {
            SubTab::General
        }
    }

    /// The tab of the page in front.
    pub fn sub_tab(&self) -> SubTab {
        self.sub_tab_of(self.page)
    }

    /// Whether the list of a list page is on screen (its tab is in front).
    pub fn list_shown(&self) -> bool {
        (ListKind::of(self.page).is_some() && self.sub_tab() == SubTab::List)
            || self.page == Page::Integrations
    }

    /// The lines of the list: the current page's rows of the tab in front.
    pub fn visible(&self) -> Vec<Vis> {
        let Some(p) = self.page_ix(self.page) else {
            return Vec::new();
        };
        let m = &self.pages[p];
        let at = m.list.as_ref().map(|(_, at)| *at);
        let mut out: Vec<Vis> = Vec::new();
        let tabbed = self.page.has_sub_tabs();
        let tab = self.sub_tab();
        if tabbed && tab == SubTab::General {
            let end = at.unwrap_or(m.items.len());
            out.extend((0..end).map(|i| Vis::Item(p, i)));
        } else if tabbed && self.page == Page::Keybindings {
            out.extend(self.keys_visible().into_iter().map(Vis::Binding));
        } else if tabbed {
            out.push(Vis::List(p));
            out.extend((at.unwrap_or(0)..m.items.len()).map(|i| Vis::Item(p, i)));
        } else if self.page == Page::Integrations {
            // The generic rows, then the products' list and the selected product's view; the lines of
            // the other products are not shown.
            let kind = super::integrations::rows::selected_kind(&self.extras.integrations);
            let first = m.items.iter().position(|it| {
                it.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("@integration"))
            });
            for (i, it) in m.items.iter().enumerate() {
                if first == Some(i) {
                    out.push(Vis::List(p));
                }
                let hidden = it
                    .key
                    .as_deref()
                    .and_then(|k| k.strip_prefix(super::integrations::rows::PROFILE_KEY))
                    .and_then(|id| self.extras.integrations.profile_kinds.get(id))
                    .is_some_and(|k| *k != kind);
                if !hidden {
                    out.push(Vis::Item(p, i));
                }
            }
        } else {
            for i in 0..m.items.len() {
                if at == Some(i) {
                    out.push(Vis::List(p));
                }
                out.push(Vis::Item(p, i));
            }
            if at == Some(m.items.len()) {
                out.push(Vis::List(p));
            }
        }
        out
    }

    pub fn item(&self, p: usize, i: usize) -> Option<&Item> {
        self.pages.get(p)?.items.get(i)
    }

    /// The item that writes `key` (`desktop.ui.minimap`), wherever it is listed.
    pub fn item_of(&self, key: &str) -> Option<(usize, usize)> {
        self.pages.iter().enumerate().find_map(|(p, m)| {
            m.items
                .iter()
                .position(|i| i.key.as_deref() == Some(key))
                .map(|i| (p, i))
        })
    }

    pub(super) fn selectable(&self, v: &Vis) -> bool {
        match v {
            Vis::Item(p, i) => self.item(*p, *i).is_some_and(Item::selectable),
            Vis::Binding(_) => true,
            // The list is a stop of its own (the keyboard's second one), never a row.
            Vis::List(_) => self.zone == Zone::List,
        }
    }

    fn first_selectable(&self, from: usize) -> usize {
        let vis = self.visible();
        (from..vis.len())
            .find(|i| self.selectable(&vis[*i]))
            .unwrap_or(0)
    }

    /// The selected line.
    pub fn selected(&self) -> Option<Vis> {
        self.visible().get(self.selected).cloned()
    }

    /// The key the selected row writes, if it is a setting.
    pub fn selected_key(&self) -> Option<String> {
        match self.selected()? {
            Vis::Item(p, i) => self.item(p, i)?.key.clone(),
            _ => None,
        }
    }

    /// The shortcuts of the Keybindings page.
    pub fn bindings(&self) -> &[KeyRow] {
        &self.bindings
    }

    /// The id of the selected shortcut, if it is one.
    pub fn selected_binding(&self) -> Option<&KeyRow> {
        match self.selected()? {
            Vis::Binding(b) => self.bindings.get(b),
            _ => None,
        }
    }

    /// The keyboard cursor `delta` selectable lines on.
    pub fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let vis = self.visible();
        // On the list, Up and Down move its selection until its ends and never leave it.
        if self.zone == Zone::List {
            if self.page == Page::Integrations {
                self.step_kind(delta, cx);
                return;
            }
            if let Some(pane) = self.list_pane() {
                let last = pane.spec.items.len() as isize - 1;
                let next = (pane.selected as isize + delta).clamp(0, last.max(0));
                if next != pane.selected as isize {
                    self.select_list_item(next as usize, cx);
                }
            }
            return;
        }
        let mut at = self.selected as isize;
        let dir = delta.signum();
        for _ in 0..delta.abs() {
            let mut probe = at + dir;
            while (0..vis.len() as isize).contains(&probe) && !self.selectable(&vis[probe as usize])
            {
                probe += dir;
            }
            if !(0..vis.len() as isize).contains(&probe) {
                break;
            }
            at = probe;
        }
        self.selected = at as usize;
        self.scroll.scroll_to_item(self.selected);
        self.reveal.set(true);
        cx.notify();
    }

    /// A click on a row: the keyboard moves to the settings and the row is selected.
    pub fn select_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.zone = Zone::Rows;
        self.select(ix, cx);
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.visible().get(ix).is_some_and(|v| self.selectable(v)) {
            self.selected = ix;
            cx.notify();
        }
    }

    /// Selects the row that writes `key` on whatever page it is, and shows that page on the tab the row
    /// lives on.
    pub fn select_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((p, i)) = self.item_of(key) else {
            return false;
        };
        // A product's line, key row or Radar row: the product is the one selected.
        if let Some(id) = super::integrations::rows::profile_of_key(key) {
            if let Some(kind) = self.extras.integrations.profile_kinds.get(id).copied() {
                self.extras.integrations.kind = Some(kind);
                self.extras.integrations.focus = Some(id.to_string());
                self.build_pages(cx);
            }
        }
        let (p, i) = self.item_of(key).unwrap_or((p, i));
        self.set_page(self.pages[p].page, window, cx);
        let tab = self.tab_of_item(p, i);
        self.remember_tab(self.pages[p].page, tab);
        self.persist_tabs(cx);
        self.zone = Zone::Rows;
        if let Some(ix) = self.visible().iter().position(|v| *v == Vis::Item(p, i)) {
            self.selected = ix;
            self.flash = Some(ix);
            self.scroll.scroll_to_item(ix);
            self.reveal.set(true);
        }
        cx.notify();
        true
    }

    /// The tab an item of page `p` lives on.
    pub(super) fn tab_of_item(&self, p: usize, i: usize) -> SubTab {
        let m = &self.pages[p];
        match m.list {
            Some((_, at)) if m.page.has_sub_tabs() && i >= at => SubTab::List,
            _ => SubTab::General,
        }
    }

    // ---- Pages, tabs and the keyboard's stops ------------------------------------------------

    pub fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page_ix(page).is_none() {
            return;
        }
        self.clear_query(window, cx);
        self.popup = None;
        self.page = page;
        cx.set_global(LastPage(page));
        // Choosing a page moves the keyboard to its rows.
        self.focus.focus(window, cx);
        if self.zone == Zone::List && !self.list_shown() {
            self.zone = Zone::Rows;
        }
        self.row_cursor = None;
        self.flash = None;
        self.selected = self.first_selectable(0);
        self.scroll.scroll_to_item(0);
        self.message = None;
        cx.notify();
    }

    /// The previous (`-1`) or next (`1`) page of the sidebar; stops at the ends.
    pub fn step_page(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.page_ix(self.page) else {
            return;
        };
        let to = at.saturating_add_signed(delta).min(self.pages.len() - 1);
        self.set_page(self.pages[to].page, window, cx);
    }

    /// The section the person picked in the section list (a click, or Up/Down there): the keyboard stays
    /// on the list, as in the terminal UI.
    pub fn choose_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.set_page(page, window, cx);
        self.zone = Zone::Sections;
        cx.notify();
    }

    /// Keeps the tabs in front for the next time Settings opens.
    pub(super) fn persist_tabs(&self, cx: &mut App) {
        cx.set_global(LastTabs(self.list_tabs.clone()));
    }

    /// Records `tab` for `page` for the process, without touching the cursor.
    pub(super) fn remember_tab(&mut self, page: Page, tab: SubTab) {
        self.list_tabs.retain(|p| *p != page);
        if tab == SubTab::List && page.has_sub_tabs() {
            self.list_tabs.push(page);
        }
    }

    /// Brings `tab` of the page to the front: the cursor goes to its first row, the list gets the
    /// keyboard when it is shown and the keyboard was not on the section list.
    pub fn set_sub_tab(&mut self, tab: SubTab, window: &mut Window, cx: &mut Context<Self>) {
        if !self.shows_tabs() {
            return;
        }
        self.dropdown_cancel(cx);
        self.remember_tab(self.page, tab);
        self.persist_tabs(cx);
        self.row_cursor = None;
        if self.zone != Zone::Sections {
            self.zone = if self.list_shown() {
                Zone::List
            } else {
                Zone::Rows
            };
            self.focus.focus(window, cx);
        }
        self.selected = self.first_selectable(0);
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    /// The other tab, by key (`Alt+Right` / `Alt+Left`: with two tabs a step past an end stays put).
    pub fn step_sub_tab(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let next = match (self.sub_tab(), delta.signum()) {
            (SubTab::General, 1) => SubTab::List,
            (SubTab::List, -1) => SubTab::General,
            (current, _) => current,
        };
        if next != self.sub_tab() {
            self.set_sub_tab(next, window, cx);
        }
    }

    /// Which part has the keyboard.
    pub fn zone(&self) -> Zone {
        self.zone
    }

    /// Tab (`back`: Shift+Tab): the keyboard moves to the next stop, sections, list (when the page shows
    /// one) and settings.
    pub fn cycle_zone(&mut self, back: bool, cx: &mut Context<Self>) {
        let to = match (self.zone, self.list_shown(), back) {
            (Zone::Sections, true, false) => Zone::List,
            (Zone::Sections, true, true) => Zone::Rows,
            (Zone::List, _, false) => Zone::Rows,
            (Zone::List, _, true) => Zone::Sections,
            (Zone::Rows, true, false) => Zone::Sections,
            (Zone::Rows, true, true) => Zone::List,
            (Zone::Sections, false, _) => Zone::Rows,
            (Zone::Rows, false, _) => Zone::Sections,
        };
        self.go_zone(to, cx);
    }

    /// Tab: the keyboard moves to the next stop.
    pub fn toggle_zone(&mut self, cx: &mut Context<Self>) {
        self.cycle_zone(false, cx);
    }

    /// The keyboard moves to `to`; the settings remember the row it was on.
    pub(super) fn go_zone(&mut self, to: Zone, cx: &mut Context<Self>) {
        if self.zone == Zone::Rows && to != Zone::Rows {
            self.row_cursor = Some(self.selected);
        }
        self.zone = to;
        match to {
            Zone::List => {
                if let Some(at) = self
                    .visible()
                    .iter()
                    .position(|v| matches!(v, Vis::List(_)))
                {
                    self.selected = at;
                }
            }
            Zone::Rows => {
                let back = self.row_cursor.take().filter(|ix| {
                    self.visible()
                        .get(*ix)
                        .is_some_and(|v| self.selectable(v) && !matches!(v, Vis::List(_)))
                });
                self.selected = back.unwrap_or_else(|| self.first_selectable(0));
                self.scroll.scroll_to_item(self.selected);
            }
            Zone::Sections => {}
        }
        cx.notify();
    }

    /// The keyboard goes to the settings, or the list when the page has one (Enter, Space or Right on the
    /// section list).
    pub fn enter_rows(&mut self, cx: &mut Context<Self>) {
        self.row_cursor = None;
        let to = if self.list_shown() {
            Zone::List
        } else {
            Zone::Rows
        };
        self.go_zone(to, cx);
        if to == Zone::Rows {
            self.selected = self.first_selectable(0);
            self.scroll.scroll_to_item(0);
        }
    }

    /// The keyboard goes to the first row beside the list (Right or Enter on the list).
    pub fn enter_detail(&mut self, cx: &mut Context<Self>) {
        self.row_cursor = None;
        self.go_zone(Zone::Rows, cx);
        self.selected = self.first_selectable(0);
        cx.notify();
    }

    /// Left: from the settings back to the list (or the section list when the page has none); from the
    /// list to the section list.
    pub fn leave_rows(&mut self, cx: &mut Context<Self>) {
        let to = match (self.zone, self.list_shown()) {
            (Zone::Rows, true) => Zone::List,
            _ => Zone::Sections,
        };
        self.go_zone(to, cx);
    }

    /// Up and Down on the section list: the previous or next section, the keyboard staying there.
    pub fn step_section(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.page_ix(self.page) else {
            return;
        };
        let to = at.saturating_add_signed(delta).min(self.pages.len() - 1);
        self.choose_page(self.pages[to].page, window, cx);
    }

    pub(super) fn clear_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.query.is_empty() {
            self.search
                .update(cx, |i, cx| i.set_value(String::new(), window, cx));
            self.query.clear();
        }
    }

    /// The search field's focus handle.
    pub fn search_focus(&self, cx: &App) -> FocusHandle {
        self.search.read(cx).focus_handle(cx)
    }

    /// Puts the keyboard in the search field and opens the popup.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        self.open_popup(cx);
    }

    /// Types `text` into the search field (tests, and the palette's "search settings").
    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        self.query_changed(cx);
    }

    fn query_changed(&mut self, cx: &mut Context<Self>) {
        self.query = self.search.read(cx).value().to_string();
        self.open_popup(cx);
        self.refresh_popup(cx);
        cx.notify();
    }

    /// The keyboard goes from the search field to the settings.
    pub fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Enter in the search field: the selected result is where it jumps.
    fn leave_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.popup_commit(window, cx);
    }

    // ---- Reading what is stored -------------------------------------------------------------

    /// Builds the pages again from the files, and the inputs' texts.
    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.host_prepare(cx);
        self.build_pages(cx);
        // The language may have changed: the search fields' hints follow it like every other text.
        self.search.update(cx, |i, cx| {
            i.set_placeholder(screen::SEARCH_PLACEHOLDER.get(), window, cx)
        });
        self.keys.search.update(cx, |i, cx| {
            i.set_placeholder(
                gitpoulpi_i18n::msg::keys_page::SEARCH_PLACEHOLDER.get(),
                window,
                cx,
            )
        });
        self.bindings = keys_page::rows();
        self.keys_refresh();
        if self.page_ix(self.page).is_none() {
            self.page = self.pages.first().map_or(Page::General, |p| p.page);
        }
        self.seen_epoch = PrefsStore::get(cx).epoch();
        self.sync_inputs(window, cx);
        let n = self.visible().len();
        self.selected = self.selected.min(n.saturating_sub(1));
        cx.notify();
    }

    /// Called by the renderer: re-reads when the settings changed (an edit from outside, a write).
    /// With the Git backend page on screen, looks at the WSL distribution the settings name, once per
    /// distribution per opening of Settings (`wsl.exe --list` only, `git_backend_page::ask`), and shows
    /// the answer when the look ends. The one place a look starts on its own: never from the row
    /// builders, a focus change, a settings re-read or a timer.
    pub(super) fn ask_wsl(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::GitBackend {
            return;
        }
        let store = PrefsStore::get(cx);
        let key = store.common().git_backend.wsl_distro.trim().to_string();
        if !self.wsl_asked.insert(key) {
            return;
        }
        let checker = std::sync::Arc::clone(store.wsl());
        super::git_backend_page::ask(cx);
        cx.spawn(async move |this, cx| {
            while checker.busy() {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
            }
            let _ = this.update(cx, |this, cx| {
                this.build_pages(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn refresh_if_stale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if PrefsStore::get(cx).epoch() != self.seen_epoch {
            self.reload(window, cx);
        } else if self.inputs_stale {
            self.sync_inputs(window, cx);
        }
        self.host_follow(cx);
    }

    /// One text input per row that is typed into; they keep what is being typed while it has the keyboard.
    fn sync_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inputs_stale = false;
        let mut wanted: Vec<Wanted> = Vec::new();
        for m in &self.pages {
            for item in &m.items {
                if let (Some(key), Some(text)) = (&item.key, typed_text(&item.row.control)) {
                    if item.row.coming.is_none() && !is_secret_row(item) {
                        // A row that holds several lines is a text area: the Radar's Namespaces (4 rows),
                        // any other `Control::Area` (5 rows, the terminal's `area_lines` MAX) with what an
                        // empty one says. The workflow hooks open their own editor instead.
                        let area = if is_area_key(key) {
                            Some((AREA_ROWS, String::new()))
                        } else if matches!(item.row.control, Control::Area(_))
                            && super::workflow_page::hook_target(item).is_none()
                        {
                            Some((GENERIC_AREA_ROWS, area_placeholder(&item.row)))
                        } else {
                            None
                        };
                        wanted.push((key.clone(), text, area));
                    }
                }
            }
        }
        for (key, text, area) in wanted {
            if let Some((rows, placeholder)) = area {
                self.sync_area(key, text, rows, placeholder, window, cx);
                continue;
            }
            match self.inputs.get(&key) {
                Some(input) => {
                    let focused = input.read(cx).focus_handle(cx).is_focused(window);
                    if !focused && input.read(cx).value().as_ref() != text {
                        input.update(cx, |i, cx| i.set_value(text, window, cx));
                    }
                }
                None => {
                    let input = cx.new(|cx| {
                        // What empty means is drawn over the empty field in the accent colour
                        // (`blank_inputs`), not as a grey placeholder.
                        let mut s = InputState::new(window, cx);
                        s.set_value(text, window, cx);
                        s
                    });
                    let k = key.clone();
                    self.input_subs.push(cx.subscribe_in(
                        &input,
                        window,
                        move |this: &mut SettingsView, _, ev: &InputEvent, window, cx| {
                            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                                this.commit_input(&k, window, cx);
                            }
                        },
                    ));
                    self.inputs.insert(key, input);
                }
            }
        }
    }

    /// The text area of a several-line row: it keeps what is being typed while it has the keyboard, and
    /// writes the text when the keyboard leaves it (Enter adds a line).
    fn sync_area(
        &mut self,
        key: String,
        text: String,
        rows: usize,
        placeholder: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(area) = self.areas.get(&key) {
            let focused = area.read(cx).focus_handle(cx).is_focused(window);
            if !focused && area.read(cx).value().as_ref() != text {
                area.update(cx, |i, cx| i.set_value(text, window, cx));
            }
            return;
        }
        // One line while short, growing with the text up to `rows` (the terminal UI's preview is one
        // line when empty, the text up to its `area_lines` maximum otherwise); the Namespaces box keeps
        // its fixed height.
        let least = if rows == GENERIC_AREA_ROWS { 1 } else { rows };
        let area = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx)
                .auto_grow(least, rows)
                .placeholder(placeholder);
            s.set_value(text, window, cx);
            s
        });
        let k = key.clone();
        self.input_subs.push(cx.subscribe_in(
            &area,
            window,
            move |this: &mut SettingsView, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::Blur) {
                    this.commit_input(&k, window, cx);
                }
            },
        ));
        self.areas.insert(key, area);
    }

    /// The text area of the several-line row that writes `key` (tests type into it).
    pub fn area_of(&self, key: &str) -> Option<&Entity<TextareaState>> {
        self.areas.get(key)
    }

    /// The text field of the row that writes `key` (tests type into it).
    pub fn input_of(&self, key: &str) -> Option<&Entity<InputState>> {
        self.inputs.get(key)
    }

    // ---- Editing ----------------------------------------------------------------------------

    /// Types `text` in the row's field and commits it, as Enter does.
    pub fn type_in(&mut self, key: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.inputs_stale {
            self.sync_inputs(window, cx);
        }
        if let Some(input) = self.inputs.get(key) {
            input.update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        }
        if let Some(area) = self.areas.get(key) {
            area.update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        }
        self.commit_input(key, window, cx);
    }

    fn commit_input(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = match (self.inputs.get(key), self.areas.get(key)) {
            (Some(input), _) => input.read(cx).value().to_string(),
            (None, Some(area)) => area.read(cx).value().to_string(),
            _ => return,
        };
        let Some((p, i)) = self.item_of(key) else {
            return;
        };
        if self
            .item(p, i)
            .and_then(|it| typed_text(&it.row.control))
            .is_some_and(|stored| stored == text.trim())
        {
            return;
        }
        self.edit(key, Edit::Text(text), window, cx);
    }

    /// Flips a switch, or picks an option, or types a value: the one way a row changes.
    pub fn edit(&mut self, key: &str, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        // A text area that still has the keyboard writes what it holds first (the terminal writes it when
        // the cursor leaves the field, whichever way).
        let held: Vec<String> = self
            .areas
            .iter()
            .filter(|(k, a)| k.as_str() != key && a.read(cx).focus_handle(cx).is_focused(window))
            .map(|(k, _)| k.clone())
            .collect();
        for k in held {
            self.commit_input(&k, window, cx);
        }
        let Some(item) = self
            .item_of(key)
            .and_then(|(p, i)| self.item(p, i).cloned())
        else {
            return;
        };
        #[cfg(feature = "ai")]
        let review = self
            .edit_ai_review(&item, &edit, cx)
            .or_else(|| self.edit_repo_review(&item, &edit, cx));
        #[cfg(not(feature = "ai"))]
        let review: Option<Result<(), String>> = None;
        if let Some(result) = review
            .or_else(|| self.edit_own(&item, &edit, cx))
            .or_else(|| self.edit_repo(&item, &edit, cx))
            .or_else(|| self.edit_integration(&item, &edit, cx))
            .or_else(|| self.edit_host(&item, &edit, window, cx))
            .or_else(|| match item.row.target {
                Target::Workflow(t) => Some(self.edit_workflow(t, &item, &edit, cx)),
                Target::Sequence(t) => Some(self.edit_sequence(t, &item, &edit, cx)),
                #[cfg(feature = "ai")]
                Target::Ai(t) => Some(self.edit_ai(t, &item, &edit, cx)),
                Target::RepoAuth(t) => Some(self.edit_repo_auth(t, &item, &edit, cx)),
                _ => None,
            })
        {
            self.finished(result, cx);
            return;
        }
        let me = cx.entity().downgrade();
        let later = move |result, cx: &mut App| {
            let _ = me.update(cx, |v, cx| v.finished(result, cx));
        };
        if let Some(result) = apply::apply(&item, edit, window, cx, later) {
            self.finished(result, cx);
        }
    }

    pub(super) fn finished(&mut self, result: Result<(), String>, cx: &mut Context<Self>) {
        self.message = result.err().map(Notice::error);
        cx.notify();
    }

    /// Does what Enter does on the selected line.
    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.selected() {
            Some(Vis::Item(p, i)) => {
                let Some(item) = self.item(p, i).cloned() else {
                    return;
                };
                let Some(key) = item.key.clone() else { return };
                if super::own::first_button(&item).is_some() {
                    self.press_key(&key, 0, window, cx);
                    return;
                }
                if is_secret_row(&item) {
                    #[cfg(feature = "ai")]
                    self.open_ai_key_form(window, cx);
                    return;
                }
                if let Some(target) = super::workflow_page::hook_target(&item) {
                    self.open_hook_editor(target, window, cx);
                    return;
                }
                match &item.row.control {
                    Control::Toggle(on) => self.edit(&key, Edit::Toggle(!on), window, cx),
                    // A greyed number box (its checkbox unticked) is not typed in.
                    Control::Number { .. } if item.row.control.number_is_off() => {}
                    Control::Choice { .. } | Control::Combo { .. } | Control::Quantity { .. } => {
                        self.open_dropdown(&key, window, cx)
                    }
                    _ => {
                        if let Some(input) = self.inputs.get(&key) {
                            let handle = input.read(cx).focus_handle(cx);
                            handle.focus(window, cx);
                        } else if let Some(area) = self.areas.get(&key) {
                            let handle = area.read(cx).focus_handle(cx);
                            handle.focus(window, cx);
                        }
                    }
                }
            }
            Some(Vis::Binding(b)) => keys_page::rebind(self, b, window, cx),
            Some(Vis::List(_)) => self.enter_detail(cx),
            _ => {}
        }
    }

    /// Space on a number row with a checkbox before its box: ticks or unticks it, like every checkbox.
    /// `false` when the selected line has none (Space then does what Enter does).
    pub fn toggle_number_switch(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Vis::Item(p, i)) = self.selected() else {
            return false;
        };
        let Some(item) = self.item(p, i).cloned() else {
            return false;
        };
        let (Some(key), Some(switch)) = (item.key.clone(), item.row.control.number_switch()) else {
            return false;
        };
        self.edit(&key, Edit::Toggle(!switch.on), window, cx);
        true
    }

    /// Resets the selected shortcut, or all of them (Keybindings page).
    pub fn reset_selected_binding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Vis::Binding(b)) = self.selected() {
            keys_page::reset(self, b, window, cx);
        }
    }

    /// Says something in the view's message line.
    pub fn say(&mut self, notice: Notice, cx: &mut Context<Self>) {
        self.message = Some(notice);
        cx.notify();
    }
}

/// The chips of the Colors row: the theme's background, text, muted, accent, selection, danger, the diff's
/// added and removed backgrounds, then the first lane colours (the terminal UI's strip).
fn swatches_of(cx: &App) -> Vec<gitpoulpi_app::settings::Swatch> {
    use crate::theme::{rgb_of, Skin};
    let Some(skin) = cx.try_global::<Skin>() else {
        return Vec::new();
    };
    let mut chips = vec![
        skin.bg,
        skin.text,
        skin.muted,
        skin.accent,
        skin.selection,
        skin.danger,
        skin.diff.add_bg,
        skin.diff.del_bg,
    ];
    chips.extend(skin.lanes.iter().take(6).copied());
    chips
        .into_iter()
        .map(|c| {
            let (r, g, b) = rgb_of(c);
            gitpoulpi_app::settings::Swatch::Rgb(r, g, b)
        })
        .collect()
}

/// Where each dropdown band was drawn, by row key, with the window's height then.
pub(super) type DropdownAnchors = std::rc::Rc<
    std::cell::RefCell<HashMap<String, (gpui_kit::Bounds<gpui_kit::Pixels>, gpui_kit::Pixels)>>,
>;

/// A typed row: its key, its text, and for a several-line row the rows of its text area and what it says
/// when empty.
type Wanted = (String, String, Option<(usize, String)>);

/// Visible rows of the Namespaces text area (the terminal's `NS_ROWS`,
/// `crates/gitpoulpi-tui/src/integrations_page/radar.rs`).
pub const AREA_ROWS: usize = 4;

/// Visible rows of any other multi-line row (the AI instructions and the like): the terminal's `MAX` of
/// `area_lines` (`crates/gitpoulpi-tui/src/preferences/render.rs`).
pub const GENERIC_AREA_ROWS: usize = 5;

/// What an empty area says, grayed: the row's own placeholder (its first line, with ` ...` when it has
/// more), else `(empty)` (the terminal's `area_lines`).
fn area_placeholder(row: &gitpoulpi_app::settings::Row) -> String {
    match &row.placeholder {
        Some(p) => {
            let first = p.lines().next().unwrap_or("");
            if p.lines().count() > 1 {
                format!("{first} ...")
            } else {
                first.to_string()
            }
        }
        None => gitpoulpi_i18n::msg::settings_screen::EMPTY
            .get()
            .to_string(),
    }
}

/// Whether the row `key` holds several lines (the Radar's Namespaces).
pub fn is_area_key(key: &str) -> bool {
    key.strip_prefix(super::integrations::rows::RADAR_KEY)
        .is_some_and(|r| r.ends_with(":namespaces"))
}

/// A row whose value is a secret: it has no text input, so what it says ("stored") can never be taken
/// for what was typed.
pub fn is_secret_row(item: &Item) -> bool {
    matches!(
        item.row.target,
        Target::Ai(gitpoulpi_app::settings::ai::AiRowTarget::ProfileKey)
    )
}

/// What an empty typed row says, as the terminal UI's value does: a list's entry for "nothing" (`own
/// (default)`, `None (at the root)`), else "(not set)".
pub fn empty_text(row: &gitpoulpi_app::settings::Row) -> String {
    if let Some(text) = &row.placeholder {
        return text.clone();
    }
    match &row.control {
        Control::Combo { options, .. } => options
            .iter()
            .find(|(_, v)| v.is_empty())
            .map(|(label, _)| label.clone()),
        _ => None,
    }
    .unwrap_or_else(|| screen::NOT_SET.get().to_string())
}

/// The text a typed row holds now, `None` for a row that is not typed into.
pub fn typed_text(control: &Control) -> Option<String> {
    match control {
        Control::Number { value, .. } => Some(value.to_string()),
        Control::Quantity { value, .. } => Some(value.to_string()),
        Control::Text(t) | Control::Area(t) => Some(t.clone()),
        Control::Combo {
            value,
            custom: true,
            ..
        } => Some(value.clone()),
        _ => None,
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Opens Settings (or brings the open one to `page`).
pub fn open(page: Option<Page>, window: &mut Window, cx: &mut App) -> Entity<SettingsView> {
    if let Some(view) = current(cx) {
        if let Some(p) = page {
            view.update(cx, |v, cx| {
                v.set_page(p, window, cx);
                v.zone = Zone::Rows;
            });
        }
        return view;
    }
    let previous = window.focused(cx).map(|h| h.downgrade());
    let view = cx.new(|cx| SettingsView::new(page, window, cx));
    cx.set_global(Open {
        view: view.clone(),
        previous,
    });
    // The shell draws the panel instead of the tab's content.
    window.refresh();
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus.clone();
        handle.focus(window, cx);
    });
    view
}

/// Closes Settings (Esc, the cross, a command): unsaved work asks first. `true` when the panel is gone.
pub fn request_close(window: &mut Window, cx: &mut App) -> bool {
    if current(cx).is_none() {
        return true;
    }
    if !super::close_guard::may_close(window, cx) {
        return false;
    }
    close(window, cx);
    true
}

/// Closes Settings without asking (the question was answered, or there was nothing to keep): the
/// keyboard goes back to where it was.
pub fn close(window: &mut Window, cx: &mut App) {
    let Some(open) = cx.try_global::<Open>() else {
        return;
    };
    let previous = open.previous.clone().and_then(|h| h.upgrade());
    cx.remove_global::<Open>();
    window.refresh();
    if let Some(handle) = previous {
        window.defer(cx, move |window, cx| handle.focus(window, cx));
    }
}
