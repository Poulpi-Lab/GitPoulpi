//! The Settings view: its state, the rows it lists (a page, or what the search finds), the selection,
//! and what an edit does. Drawing is `render.rs`, the Keybindings page's rows `keys_page.rs`.

use std::collections::HashMap;

use gitpoulpi_app::settings::{search, Control, Page, Target};
use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global, ScrollHandle,
    Subscription, WeakFocusHandle, Window,
};

use super::apply;
use super::edit::Edit;
use super::keys_page::{self, KeyRow};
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

/// Which half of the screen has the keyboard: the section list or the settings (the terminal's Tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Sections,
    Rows,
}

/// What a line of the list is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vis {
    /// A page tag over search results.
    Tag(Page),
    /// A row of the shared model: (page index, item index).
    Item(usize, usize),
    /// A shortcut of the Keybindings page: index into the binding rows.
    Binding(usize),
    /// The list of a list page (page index): one stop for the keyboard, Up and Down move inside it.
    List(usize),
}

pub struct SettingsView {
    pub(super) pages: Vec<PageModel>,
    pub(super) extras: Extras,
    /// The shortcut, alias and installation jobs and what they read.
    pub(super) host: super::host_page::HostJobs,
    pub(super) bindings: Vec<KeyRow>,
    pub(super) page: Page,
    /// Which half has the keyboard.
    pub(super) zone: Zone,
    /// The open dropdown of a choice row.
    pub(super) dropdown: Option<super::dropdown::Dropdown>,
    pub(super) dropdown_scroll: ScrollHandle,
    /// When a click away last closed a dropdown (the click that closes it must not reopen it).
    pub(super) dropdown_closed_at: Option<std::time::Instant>,
    pub(super) selected: usize,
    pub(super) search: Entity<InputState>,
    pub(super) query: String,
    pub(super) inputs: HashMap<String, Entity<InputState>>,
    pub(super) message: Option<Notice>,
    pub(super) scroll: ScrollHandle,
    pub(super) focus: FocusHandle,
    seen_epoch: u64,
    /// The pages were rebuilt since the text inputs were last matched to them.
    pub(super) inputs_stale: bool,
    _subs: Vec<Subscription>,
    input_subs: Vec<Subscription>,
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
        let extras = Extras {
            repo: super::active_root(cx).map(|root| super::repo_pages::RepoSnapshot::read(&root)),
            swatches: swatches_of(cx),
            ..Extras::default()
        };
        let pages = model::pages_with(PrefsStore::get(cx), &extras);
        let first = page
            .filter(|p| pages.iter().any(|m| m.page == *p))
            .or_else(|| pages.first().map(|m| m.page))
            .unwrap_or(Page::General);
        let mut this = Self {
            pages,
            extras,
            host: super::host_page::HostJobs::default(),
            bindings: Vec::new(),
            page: first,
            zone: Zone::Rows,
            dropdown: None,
            dropdown_scroll: ScrollHandle::new(),
            dropdown_closed_at: None,
            selected: 0,
            search,
            query: String::new(),
            inputs: HashMap::new(),
            message: None,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            seen_epoch: PrefsStore::get(cx).epoch(),
            inputs_stale: false,
            _subs: subs,
            input_subs: Vec::new(),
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
        self.pages = model::pages_with(PrefsStore::get(cx), &self.extras);
    }

    // ---- What is listed ---------------------------------------------------------------------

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

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn message(&self) -> Option<&Notice> {
        self.message.as_ref()
    }

    fn page_ix(&self, page: Page) -> Option<usize> {
        self.pages.iter().position(|p| p.page == page)
    }

    /// The lines of the list: the current page, or what the search finds on every page.
    pub fn visible(&self) -> Vec<Vis> {
        let words = search::query_words(&self.query);
        if words.is_empty() {
            let Some(p) = self.page_ix(self.page) else {
                return Vec::new();
            };
            let at = self.pages[p].list.as_ref().map(|(_, at)| *at);
            let mut out: Vec<Vis> = Vec::new();
            for i in 0..self.pages[p].items.len() {
                if at == Some(i) {
                    out.push(Vis::List(p));
                }
                out.push(Vis::Item(p, i));
            }
            if at == Some(self.pages[p].items.len()) {
                out.push(Vis::List(p));
            }
            if self.page == Page::Keybindings {
                out.extend((0..self.bindings.len()).map(Vis::Binding));
            }
            return out;
        }
        let mut hits: Vec<(u8, Vis)> = Vec::new();
        for (p, m) in self.pages.iter().enumerate() {
            for (i, item) in m.items.iter().enumerate() {
                if let Some(t) = model::matches(&words, m.page, item) {
                    hits.push((t, Vis::Item(p, i)));
                }
            }
        }
        hits.extend(
            (0..self.bindings.len())
                .filter(|b| keys_page::matches(&words, &self.bindings[*b]))
                .map(|b| (3, Vis::Binding(b))),
        );
        hits.sort_by_key(|(t, _)| *t);
        let mut out = Vec::new();
        let mut last_page: Option<Page> = None;
        for (_, v) in hits {
            let page = match &v {
                Vis::Item(p, _) => self.pages[*p].page,
                _ => Page::Keybindings,
            };
            if last_page != Some(page) {
                out.push(Vis::Tag(page));
                last_page = Some(page);
            }
            out.push(v);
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

    fn selectable(&self, v: &Vis) -> bool {
        match v {
            Vis::Tag(_) => false,
            Vis::Item(p, i) => self.item(*p, *i).is_some_and(Item::selectable),
            Vis::Binding(_) | Vis::List(_) => true,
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
        // Inside a list, Up and Down move its selection until its ends.
        if let (Some(Vis::List(_)), 1 | -1) = (vis.get(self.selected), delta) {
            if let Some(pane) = self.list_pane() {
                let next = pane.selected as isize + delta;
                if (0..pane.spec.items.len() as isize).contains(&next) {
                    self.select_list_item(next as usize, cx);
                    return;
                }
            }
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

    /// Selects the row that writes `key` on whatever page it is, and shows that page.
    pub fn select_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((p, i)) = self.item_of(key) else {
            return false;
        };
        self.clear_query(window, cx);
        self.set_page(self.pages[p].page, window, cx);
        if let Some(ix) = self.visible().iter().position(|v| *v == Vis::Item(p, i)) {
            self.selected = ix;
            self.scroll.scroll_to_item(ix);
        }
        cx.notify();
        true
    }

    // ---- Pages and search -------------------------------------------------------------------

    pub fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page_ix(page).is_none() {
            return;
        }
        self.clear_query(window, cx);
        self.page = page;
        // Choosing a page moves the keyboard to its rows.
        self.focus.focus(window, cx);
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

    /// Which half has the keyboard.
    pub fn zone(&self) -> Zone {
        self.zone
    }

    /// Tab: the keyboard moves to the other half.
    pub fn toggle_zone(&mut self, cx: &mut Context<Self>) {
        self.zone = match self.zone {
            Zone::Sections => Zone::Rows,
            Zone::Rows => Zone::Sections,
        };
        if self.zone == Zone::Rows && !self.selectable_at_cursor() {
            self.selected = self.first_selectable(0);
        }
        cx.notify();
    }

    /// The keyboard goes to the settings (Enter, Space or Right on the section list).
    pub fn enter_rows(&mut self, cx: &mut Context<Self>) {
        self.zone = Zone::Rows;
        self.selected = self.first_selectable(0);
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    /// The keyboard goes back to the section list.
    pub fn leave_rows(&mut self, cx: &mut Context<Self>) {
        self.zone = Zone::Sections;
        cx.notify();
    }

    fn selectable_at_cursor(&self) -> bool {
        self.visible()
            .get(self.selected)
            .is_some_and(|v| self.selectable(v))
    }

    /// Up and Down on the section list: the previous or next section, the keyboard staying there.
    pub fn step_section(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.page_ix(self.page) else {
            return;
        };
        let to = at.saturating_add_signed(delta).min(self.pages.len() - 1);
        self.choose_page(self.pages[to].page, window, cx);
    }

    fn clear_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    /// Puts the keyboard in the search field.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    /// Types `text` into the search field (tests, and the palette's "search settings").
    pub fn set_query(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        self.query_changed(cx);
    }

    fn query_changed(&mut self, cx: &mut Context<Self>) {
        self.query = self.search.read(cx).value().to_string();
        self.selected = self.first_selectable(0);
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    /// The keyboard goes from the search field to the list.
    pub fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn leave_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.selected = self.first_selectable(0);
        cx.notify();
    }

    // ---- Reading what is stored -------------------------------------------------------------

    /// Builds the pages again from the files, and the inputs' texts.
    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.host_prepare(cx);
        self.build_pages(cx);
        self.bindings = keys_page::rows();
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
        let mut wanted: Vec<(String, String)> = Vec::new();
        for m in &self.pages {
            for item in &m.items {
                if let (Some(key), Some(text)) = (&item.key, typed_text(&item.row.control)) {
                    if item.row.coming.is_none() && !is_secret_row(item) {
                        wanted.push((key.clone(), text));
                    }
                }
            }
        }
        for (key, text) in wanted {
            match self.inputs.get(&key) {
                Some(input) => {
                    let focused = input.read(cx).focus_handle(cx).is_focused(window);
                    if !focused && input.read(cx).value().as_ref() != text {
                        input.update(cx, |i, cx| i.set_value(text, window, cx));
                    }
                }
                None => {
                    let input = cx.new(|cx| {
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
        self.commit_input(key, window, cx);
    }

    fn commit_input(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.inputs.get(key) else {
            return;
        };
        let text = input.read(cx).value().to_string();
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
        let Some(item) = self
            .item_of(key)
            .and_then(|(p, i)| self.item(p, i).cloned())
        else {
            return;
        };
        if let Some(result) = self
            .edit_own(&item, &edit, cx)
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
                    Control::Choice { .. } | Control::Combo { .. } | Control::Quantity { .. } => {
                        self.open_dropdown(&key, window, cx)
                    }
                    _ => {
                        if let Some(input) = self.inputs.get(&key) {
                            let handle = input.read(cx).focus_handle(cx);
                            handle.focus(window, cx);
                        }
                    }
                }
            }
            Some(Vis::Binding(b)) => keys_page::rebind(self, b, window, cx),
            Some(Vis::List(_)) => self.step(1, cx),
            _ => {}
        }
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

/// A row whose value is a secret: it has no text input, so what it says ("stored") can never be taken
/// for what was typed.
pub fn is_secret_row(item: &Item) -> bool {
    matches!(
        item.row.target,
        Target::Ai(gitpoulpi_app::settings::ai::AiRowTarget::ProfileKey)
    )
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
            view.update(cx, |v, cx| v.set_page(p, window, cx));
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
