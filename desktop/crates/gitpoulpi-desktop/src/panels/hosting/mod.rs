//! The PULL REQUESTS and ISSUES sections of the Refs sidebar. The rows, folds, counts and titles are the
//! shared `gitpoulpi_link::hosting_rows` ones (the terminal UI lists the same); the state is the
//! [`HostingUi`] (worker, refresh policy, snapshot). The Refs pane draws each list among its own sections, in
//! the user's order (`refs/order.rs`, `list_box`); this entity reports to the window through [`HostingEvent`].
//!
//! Keyboard: Up / Down (or `k` / `j`) move over the rows of the open sections, Enter opens the item's
//! conversation (a control row: its chooser), Left and Right fold and unfold the group or the section, `o` opens the row in
//! the browser, Shift+F10 or `.` opens the row menu. Every mouse gesture has one of these: a click is
//! Enter, a right click is the menu key, the header's `+` is `n`.

mod carried;
mod commands;
mod extra;
pub use extra::is_extra;
mod picks;
mod render;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_link::hosting_rows::{HostingList, HostingRow};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::Pixels;
use gpui_kit::{
    actions, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    KeyBinding, Point, ScrollStrategy, Subscription, Task, UniformListScrollHandle, Window,
};

use crate::daemon::Shared;
use crate::hosting::menus::HostingMenu;
use crate::hosting::{testing, Effect, HostingAct, HostingUi};

actions!(gp_hosting, [RowUp, RowDown, Activate, Collapse, Expand]);

/// Key context of the rows; the search boxes sit inside it, so typing a letter there stays typing
/// (the shortcuts are bound to this context, and an input swallows its own keys first).
pub(crate) const CONTEXT: &str = "GpHosting";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", RowUp, Some(CONTEXT)),
        KeyBinding::new("down", RowDown, Some(CONTEXT)),
        KeyBinding::new("enter", Activate, Some(CONTEXT)),
        KeyBinding::new("left", Collapse, Some(CONTEXT)),
        KeyBinding::new("right", Expand, Some(CONTEXT)),
    ]);
}

/// What the sections tell the window.
pub enum HostingEvent {
    /// Carry this out (a menu row or a click ended in it).
    Effect(Effect),
    /// A right click or the menu key: show this menu at the point.
    Menu {
        menu: HostingMenu,
        at: Point<Pixels>,
    },
    /// Put this line in the status line.
    Say(String),
    /// An action of the Radar whose refs are in: the window runs it (the worktree form, the new branch).
    Carried(gitpoulpi_link::radar::pending::Pending),
}

/// The row a command or a key acts on: the list and the row's place in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub list: HostingList,
    pub row: HostingRow,
}

/// Where every field was drawn last, by list key and field.
type FieldBounds = std::rc::Rc<std::cell::RefCell<HashMap<(u8, Field), gpui_kit::Bounds<Pixels>>>>;

/// The fields a section draws as a combobox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldKind {
    Filter,
    Provider,
    Repo,
}

impl FieldKind {
    /// The field whose list hangs from it.
    fn field(self) -> Option<Field> {
        Some(match self {
            FieldKind::Filter => Field::Filter,
            FieldKind::Provider => Field::Provider,
            FieldKind::Repo => Field::Repo,
        })
    }
}

/// A combobox field of a section: the state filter, the provider or the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    Filter,
    Provider,
    Repo,
}

pub struct HostingSections {
    pub(crate) ui: HostingUi,
    /// The sections the user hid (`ui.sidebar_sections_hidden`).
    hidden: HashSet<SidebarSection>,
    /// Sections folded to their header.
    closed: HashSet<u8>,
    cursor: Option<Cursor>,
    scrolls: HashMap<u8, UniformListScrollHandle>,
    searches: HashMap<u8, Entity<InputState>>,
    row_origin: std::rc::Rc<std::cell::RefCell<Option<Point<Pixels>>>>,
    /// Where each list's filter and provider fields were drawn: their lists hang from them.
    fields: FieldBounds,
    /// The bodies' heights the Refs pane's height leaves the sections (`refs/fit.rs`).
    pub(crate) fitted: crate::panels::refs::fit::Fitted,
    /// The lists in the user's order (`refs/order.rs`): drawn, and walked by the keys, so.
    list_order: Vec<HostingList>,
    /// Each list's whole height as last drawn (the Refs pane's drag starts from it).
    pub(crate) drawn: crate::panels::refs::fit::Drawn,
    /// The open list of a filter or provider field (the terminal UI's combobox).
    combo: Option<crate::combo_popup::Open<(HostingList, Field)>>,
    /// The open repository chooser, refreshed when the project list lands.
    /// What the Radar carried here, until it ran (`carried.rs`).
    carried: Option<(gitpoulpi_link::radar::pending::Pending, std::time::Instant)>,
    /// The subject of the Log's first commit (the Create pull request title).
    subject_of: Option<SubjectOf>,
    focus: FocusHandle,
    _pump: Option<Task<()>>,
    _timer: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

/// Reads the subject of the Log's first commit.
pub type SubjectOf = std::rc::Rc<dyn Fn(&App) -> Option<String>>;

impl HostingSections {
    /// Where the Create pull request form finds its title (the workspace's Log).
    pub fn set_subject_source(&mut self, source: SubjectOf) {
        self.subject_of = Some(source);
    }
}

impl EventEmitter<HostingEvent> for HostingSections {}

impl Focusable for HostingSections {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// `general.hosting_refresh_minutes` as the interval the refresh policy takes.
fn interval(cx: &App) -> Option<Duration> {
    let _ = cx;
    gitpoulpi_config::Settings::resolve_ambient()
        .ok()
        .and_then(|s| s.config().general.hosting_refresh_interval())
}

impl HostingSections {
    pub fn new(backend: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hooks = testing::hooks(cx);
        let ui = HostingUi::new(
            &backend.repo_root(),
            interval(cx),
            hooks.factory,
            hooks.profiles,
        );
        let mut subs = Vec::new();
        let mut searches = HashMap::new();
        for list in [HostingList::Pulls, HostingList::Issues] {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder(list)));
            crate::hints::follow(&input, move || placeholder(list).to_string(), cx);
            subs.push(
                cx.subscribe(&input, move |this, input, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let text = input.read(cx).value().to_string();
                        this.ui.set_query(list, &text);
                        cx.notify();
                    }
                }),
            );
            searches.insert(key(list), input);
        }
        let mut this = Self {
            ui,
            hidden: HashSet::new(),
            closed: HashSet::new(),
            cursor: None,
            scrolls: HashMap::new(),
            searches,
            row_origin: Default::default(),
            fields: Default::default(),
            fitted: Default::default(),
            list_order: vec![HostingList::Pulls, HostingList::Issues],
            drawn: Default::default(),
            combo: None,
            carried: None,
            subject_of: None,
            focus: cx.focus_handle(),
            _pump: None,
            _timer: None,
            _subs: subs,
        };
        this.start_pump(cx);
        this
    }

    // -- the workers ----------------------------------------------------------------------------------

    /// The hosting workers answer on their own threads and poke a process-wide notifier: wake on it,
    /// take what arrived. No wake, no work.
    fn start_pump(&mut self, cx: &mut Context<Self>) {
        let notifier = crate::hosting::wake::notifier();
        let mut seen = notifier.epoch();
        self._pump = Some(cx.spawn(async move |this, cx| loop {
            notifier.changed(&mut seen).await;
            if this.update(cx, |this, cx| this.take_answers(cx)).is_err() {
                break;
            }
        }));
    }

    pub(crate) fn take_answers(&mut self, cx: &mut Context<Self>) {
        let changed = self.ui.poll();
        if let Some(text) = self.ui.take_notice() {
            cx.emit(HostingEvent::Say(text));
        }
        for (profile, why) in self.ui.take_failed_listings() {
            crate::problem::report_as(
                cx,
                crate::problem::Source::Hosting,
                "Hosting request: list projects", // i18n-english
                &format!("profile={profile}"),
                &why,
                None,
            );
        }
        self.schedule(cx);
        self.run_carried(cx);
        if changed {
            self.sync_repo_list(cx);
            cx.notify();
        }
    }

    pub(crate) fn say(&mut self, text: String, cx: &mut Context<Self>) {
        cx.emit(HostingEvent::Say(text));
    }

    /// Sends a pending demand now (a source or a filter changed).
    pub(crate) fn kick(&mut self, cx: &mut Context<Self>) {
        self.ui.tick(std::time::Instant::now());
        self.schedule(cx);
        cx.notify();
    }

    /// Sets the timer that wakes the sections when the periodic refresh falls due, or when a request
    /// has been out long enough for the "Loading..." line.
    fn schedule(&mut self, cx: &mut Context<Self>) {
        let now = std::time::Instant::now();
        let mut wait = self
            .ui
            .next_due()
            .map(|due| due.saturating_duration_since(now));
        if self.ui.busy() {
            let spin = crate::hosting::state::LOADING_AFTER;
            wait = Some(wait.map_or(spin, |w| w.min(spin)));
        }
        self._timer = wait.map(|wait| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| {
                    this.ui.tick(std::time::Instant::now());
                    this.take_answers(cx);
                    cx.notify();
                });
            })
        });
    }

    /// A repository refresh landed: tell the hosting state what the repository looks like now.
    pub fn on_repo_refresh(
        &mut self,
        remotes: &[gitpoulpi_core::domain::Remote],
        refs: &[gitpoulpi_core::domain::Ref],
        cx: &mut Context<Self>,
    ) {
        self.ui.on_refresh(std::time::Instant::now(), remotes, refs);
        self.schedule(cx);
        self.run_carried(cx);
        cx.notify();
    }

    /// The sections the Refs pane hides now (its own show/hide commands changed them).
    pub fn set_hidden(&mut self, hidden: HashSet<SidebarSection>, cx: &mut Context<Self>) {
        self.hidden = hidden;
        cx.notify();
    }

    /// The settings were re-read.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.hidden = crate::prefs::sidebar::effective(cx, self.ui.repo_root());
        self.ui.set_interval(interval(cx));
        cx.notify();
    }

    // -- what is there ----------------------------------------------------------------------------------

    pub fn ui(&self) -> &HostingUi {
        &self.ui
    }

    pub fn ui_mut(&mut self) -> &mut HostingUi {
        &mut self.ui
    }

    fn section_shown(&self, list: HostingList) -> bool {
        let (pulls, issues) = self.ui.view().sections_visible();
        let shown = match list {
            HostingList::Pulls => pulls,
            HostingList::Issues => issues,
        };
        let section = match list {
            HostingList::Pulls => SidebarSection::PullRequests,
            HostingList::Issues => SidebarSection::Issues,
        };
        shown && !self.hidden.contains(&section)
    }

    /// The sections drawn now, in order.
    pub fn visible_lists(&self) -> Vec<HostingList> {
        self.list_order
            .iter()
            .copied()
            .filter(|l| self.section_shown(*l))
            .collect()
    }

    /// The lists in the user's order (the Refs pane hands it over, `refs/order.rs`).
    pub(crate) fn set_list_order(&mut self, order: Vec<HostingList>, cx: &mut Context<Self>) {
        if self.list_order != order {
            self.list_order = order;
            cx.notify();
        }
    }

    /// The list the keys act on: the cursor's, else the first shown.
    pub fn keyed_list(&self) -> Option<HostingList> {
        self.cursor
            .as_ref()
            .map(|c| c.list)
            .filter(|l| self.section_shown(*l))
            .or_else(|| self.visible_lists().first().copied())
    }

    /// The rows of a section as drawn.
    pub fn rows(&self, list: HostingList) -> Vec<HostingRow> {
        if !self.section_shown(list) {
            return Vec::new();
        }
        self.ui.rows(list)
    }

    /// The titles of the open sections with their counts, in order (tests and the window).
    pub fn section_titles(&self) -> Vec<String> {
        self.visible_lists()
            .into_iter()
            .map(|l| {
                let v = self.ui.view();
                format!("{} ({})", v.section_title(l), v.item_count(l))
            })
            .collect()
    }

    /// Labels of a section's item rows (`!53 Title`), for tests and the status line.
    pub fn item_labels(&self, list: HostingList) -> Vec<String> {
        self.rows(list)
            .iter()
            .filter_map(|r| self.item_text(r))
            .collect()
    }

    /// The row whose item text (`!53 Title`) contains `text`, with its list.
    pub fn find_item(&self, text: &str) -> Option<(HostingList, HostingRow)> {
        self.visible_lists().into_iter().find_map(|list| {
            self.rows(list)
                .into_iter()
                .find(|r| self.item_text(r).is_some_and(|t| t.contains(text)))
                .map(|row| (list, row))
        })
    }

    /// Types into a list's search box.
    pub fn set_search(
        &mut self,
        list: HostingList,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(input) = self.searches.get(&key(list)).cloned() {
            input.update(cx, |i, cx| i.set_value(text.to_string(), window, cx));
        }
        self.ui.set_query(list, text);
        cx.notify();
    }

    /// The search fields' hints say the window's term ("Search merge requests" once a GitLab project is
    /// linked), as the terminal UI reads it each time it draws. Set from this panel's own render, so only
    /// this window's fields change: a refresh of every field from the window's render would make two
    /// windows on different hosts redraw each other without end.
    pub(super) fn sync_hints(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for list in [HostingList::Pulls, HostingList::Issues] {
            let Some(input) = self.searches.get(&key(list)).cloned() else {
                continue;
            };
            let want = placeholder(list);
            if input.read(cx).presentation().placeholder() != want {
                input.update(cx, |i, cx| i.set_placeholder(want, window, cx));
            }
        }
    }

    /// The hint the search field of `list` shows while it is empty (tests).
    pub fn search_hint(&self, list: HostingList, cx: &gpui_kit::App) -> String {
        self.searches
            .get(&key(list))
            .map(|i| i.read(cx).presentation().placeholder().to_string())
            .unwrap_or_default()
    }

    pub fn cursor(&self) -> Option<&Cursor> {
        self.cursor.as_ref()
    }

    pub fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// Where the selected row was drawn (a menu opened by the keyboard appears there).
    pub fn selected_row_origin(&self) -> Option<Point<Pixels>> {
        *self.row_origin.borrow()
    }

    // -- the cursor ------------------------------------------------------------------------------------

    /// Every row of the open sections, in display order.
    fn order(&self) -> Vec<Cursor> {
        self.visible_lists()
            .into_iter()
            .filter(|l| !self.closed.contains(&key(*l)))
            .flat_map(|list| {
                self.rows(list)
                    .into_iter()
                    .map(move |row| Cursor { list, row })
            })
            .collect()
    }

    /// An agent's `ui show pr` / `issue`: the item's row, unfolded and selected.
    pub fn agent_reveal(
        &mut self,
        list: HostingList,
        number: u64,
        cx: &mut Context<Self>,
    ) -> crate::hosting::carry::Reveal {
        let found = self.ui.reveal(list, number);
        if let crate::hosting::carry::Reveal::Row(row) = &found {
            self.select(list, row.clone(), cx);
        }
        found
    }

    pub fn select(&mut self, list: HostingList, row: HostingRow, cx: &mut Context<Self>) {
        let at = self.rows(list).iter().position(|r| *r == row);
        self.cursor = Some(Cursor { list, row });
        if let Some(at) = at {
            self.scrolls
                .entry(key(list))
                .or_default()
                .scroll_to_item(at, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    pub fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let order = self.order();
        if order.is_empty() {
            return;
        }
        let at = self
            .cursor
            .as_ref()
            .and_then(|c| order.iter().position(|o| o == c));
        let next = match at {
            Some(p) => (p as isize + delta).clamp(0, order.len() as isize - 1) as usize,
            None if delta >= 0 => 0,
            None => order.len() - 1,
        };
        let Cursor { list, row } = order[next].clone();
        self.select(list, row, cx);
    }

    /// Folds both sections to their header (a maximized Refs section): the folds there were come back.
    pub fn fold_all_sections(&mut self, cx: &mut Context<Self>) -> HashSet<u8> {
        let parked = std::mem::replace(
            &mut self.closed,
            [key(HostingList::Pulls), key(HostingList::Issues)]
                .into_iter()
                .collect(),
        );
        cx.notify();
        parked
    }

    /// The lists folded to their header, by key (`refs/folds.rs` saves them).
    pub(crate) fn closed_sections(&self) -> HashSet<u8> {
        self.closed.clone()
    }

    /// Starts with the lists folded as the repository keeps them.
    pub(crate) fn with_closed(mut self, closed: HashSet<u8>) -> Self {
        self.closed = closed;
        self
    }

    /// Puts the folds `fold_all_sections` returned back.
    pub fn set_closed_sections(&mut self, closed: HashSet<u8>, cx: &mut Context<Self>) {
        self.closed = closed;
        cx.notify();
    }

    fn toggle_section(&mut self, list: HostingList, cx: &mut Context<Self>) {
        if !self.closed.remove(&key(list)) {
            self.closed.insert(key(list));
        }
        cx.notify();
    }

    /// Left (`fold`) or Right: folds or unfolds the group the cursor is on (a request group), else
    /// the section.
    pub fn set_fold(&mut self, fold: bool, cx: &mut Context<Self>) {
        match self.cursor.clone() {
            Some(Cursor {
                row: HostingRow::Group(group),
                ..
            })
            | Some(Cursor {
                row: HostingRow::Pull(group, _),
                ..
            }) => {
                if self.ui.is_folded(group) != fold {
                    self.ui.toggle_group(group);
                }
                if fold {
                    // A folded group takes its rows with it: keep the cursor on its header.
                    self.cursor = self.cursor.take().map(|c| Cursor {
                        row: HostingRow::Group(group),
                        ..c
                    });
                }
                cx.notify();
            }
            Some(Cursor { list, .. }) if self.closed.contains(&key(list)) != fold => {
                self.toggle_section(list, cx)
            }
            Some(_) | None => {}
        }
    }

    // -- acting on a row ---------------------------------------------------------------------------------

    /// Enter or a click: an item opens its conversation, a group folds, a control opens its chooser.
    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Cursor { list, row }) = self.cursor.clone() else {
            return;
        };
        match row {
            HostingRow::Group(group) => {
                self.ui.toggle_group(group);
                cx.notify();
            }
            HostingRow::Pull(_, i) => {
                let number = self
                    .ui
                    .snapshot()
                    .and_then(|s| s.prs.get(i))
                    .map(|p| p.number);
                if let Some(number) = number {
                    // Where a review exists, Enter opens it; elsewhere the conversation.
                    let act = if self.ui.review_supported() {
                        HostingAct::Review { number }
                    } else {
                        HostingAct::Conversation { number, pr: true }
                    };
                    self.run(act, cx);
                }
            }
            HostingRow::Issue(i) => {
                let number = self
                    .ui
                    .snapshot()
                    .and_then(|s| s.issues.get(i))
                    .map(|p| p.number);
                if let Some(number) = number {
                    self.run(HostingAct::Conversation { number, pr: false }, cx);
                }
            }
            HostingRow::Search => {
                if let Some(input) = self.searches.get(&key(list)) {
                    let handle = input.read(cx).focus_handle(cx);
                    handle.focus(window, cx);
                }
            }
            HostingRow::Filter => self.pick_filter(list, window, cx),
            HostingRow::PullProvider => self.pick_provider(HostingList::Pulls, window, cx),
            HostingRow::PullRepo => self.pick_repo(HostingList::Pulls, window, cx),
            HostingRow::IssueProvider => self.pick_provider(HostingList::Issues, window, cx),
            HostingRow::IssueRepo => self.pick_repo(HostingList::Issues, window, cx),
            HostingRow::Reconnect => {
                let profile = self.ui.reconnect_profile(list);
                self.run(HostingAct::Preferences(profile), cx)
            }
            HostingRow::IssueQuery => self.edit_issue_query(window, cx),
            HostingRow::Notice(_) => {}
        }
    }

    /// Runs an act and hands its effect to the window.
    pub fn run(&mut self, act: HostingAct, cx: &mut Context<Self>) {
        let effect = self.ui.run(act);
        self.emit_effect(effect, cx);
        cx.notify();
    }

    pub(crate) fn emit_effect(&mut self, effect: Effect, cx: &mut Context<Self>) {
        match effect {
            Effect::None => {}
            Effect::Message(text) => cx.emit(HostingEvent::Say(text)),
            other => cx.emit(HostingEvent::Effect(other)),
        }
    }

    /// `o`: the page of the item the cursor is on, in the browser.
    pub fn open_row_in_browser(&mut self, cx: &mut Context<Self>) {
        let url = match self.cursor.as_ref().map(|c| &c.row) {
            Some(HostingRow::Pull(_, i)) => self
                .ui
                .snapshot()
                .and_then(|s| s.prs.get(*i))
                .map(|p| p.web_url.clone()),
            Some(HostingRow::Issue(i)) => self
                .ui
                .snapshot()
                .and_then(|s| s.issues.get(*i))
                .map(|p| p.web_url.clone()),
            _ => None,
        };
        if let Some(url) = url.filter(|u| !u.is_empty()) {
            self.run(HostingAct::OpenUrl(url), cx);
        }
    }

    /// The menu of the row the cursor is on, if it has one.
    pub fn selected_menu(&self) -> Option<HostingMenu> {
        let c = self.cursor.as_ref()?;
        self.ui.row_menu(c.list, &c.row)
    }

    /// The menu key: the menu of the selected row.
    pub fn open_menu(&mut self, cx: &mut Context<Self>) -> bool {
        match self.selected_menu() {
            Some(menu) => {
                let at = self
                    .selected_row_origin()
                    .unwrap_or_else(|| Point::new(crate::zoom::zpx(48.0), crate::zoom::zpx(120.0)));
                cx.emit(HostingEvent::Menu { menu, at });
                true
            }
            None => false,
        }
    }

    /// Puts the keyboard on a list's search box (the palette's Search commands).
    pub fn focus_search(&mut self, list: HostingList, window: &mut Window, cx: &mut Context<Self>) {
        self.closed.remove(&key(list));
        if let Some(input) = self.searches.get(&key(list)) {
            let handle = input.read(cx).focus_handle(cx);
            handle.focus(window, cx);
        }
        cx.notify();
    }

    /// Which list the cursor is in (the header's `+` and `n` follow it).
    pub fn active_list(&self) -> HostingList {
        self.cursor.as_ref().map_or(HostingList::Pulls, |c| c.list)
    }

    /// The item the cursor is on: `(number, is a request)`.
    pub fn selected_item(&self) -> Option<(u64, bool)> {
        match self.cursor.as_ref().map(|c| &c.row)? {
            HostingRow::Pull(_, i) => Some((self.ui.snapshot()?.prs.get(*i)?.number, true)),
            HostingRow::Issue(i) => Some((self.ui.snapshot()?.issues.get(*i)?.number, false)),
            _ => None,
        }
    }
}

/// A list as a map key (the shared enum has no `Hash`).
/// The keys of the lists among the folded `sections` (`refs/folds.rs`).
pub(crate) fn folded_keys(sections: &HashSet<SidebarSection>) -> HashSet<u8> {
    [HostingList::Pulls, HostingList::Issues]
        .into_iter()
        .filter(|l| sections.contains(&section_of(*l)))
        .map(key)
        .collect()
}

/// The shared section a list stands for.
pub(crate) fn section_of(list: HostingList) -> SidebarSection {
    match list {
        HostingList::Pulls => SidebarSection::PullRequests,
        HostingList::Issues => SidebarSection::Issues,
    }
}

/// The shared sections of the list keys in `keys`.
pub(crate) fn sections_of(keys: &HashSet<u8>) -> impl Iterator<Item = SidebarSection> + '_ {
    [HostingList::Pulls, HostingList::Issues]
        .into_iter()
        .filter(|l| keys.contains(&key(*l)))
        .map(section_of)
}

pub(crate) fn key(list: HostingList) -> u8 {
    match list {
        HostingList::Pulls => 0,
        HostingList::Issues => 1,
    }
}

fn placeholder(list: HostingList) -> &'static str {
    use gitpoulpi_i18n::msg::hosting_ui as m;
    match list {
        HostingList::Pulls => m::SEARCH_PRS.get(),
        HostingList::Issues => m::SEARCH_ISSUES.get(),
    }
}
