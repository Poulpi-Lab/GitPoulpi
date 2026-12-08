//! The Radar tab: the pull and merge requests, issues and work in progress of every repository of a scope in
//! one list (the terminal UI's Radar). The model, the account rows, the worker and the vocabulary are the
//! shared `gitpoulpi_link::radar` and `gitpoulpi_app::palette::vocab::radar`; this module is the window.
//!
//! | Module      | Role |
//! |-------------|------|
//! | `state`     | the data and rules over it, no window: answers, board, filters, rows, selection |
//! | `acts`      | what an action does to the selected row (`Out`), and why it cannot run |
//! | `menu`      | the row menu's rows and the Actions column's buttons |
//! | `scope`     | which repositories are asked (open tabs, a workspace, a folder) |
//! | `prepare`   | the worker's filesystem wiring |
//! | `host_call` | the writes on the host (Merge, Close, Mark as ready) |
//! | `labels`    | the catalog words |
//! | `view`      | drawing, keys and the mouse |
//!
//! The tab opens only while the `radar` feature is built and `general.radar_enabled` is on
//! ([`offered`]); the view is created when the tab is first shown, and dropped when it is closed.

pub mod acts;
mod badges;
pub mod columns;
pub mod combo;
pub mod geo;
mod host_call;
pub mod labels;
pub mod menu;
pub mod prepare;
mod review_ask;
pub mod scope;
pub mod state;
mod view;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gitpoulpi_app::features::{self, Feature};
use gitpoulpi_app::palette::vocab::radar::{Act, RadarCommand};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::radar::model::{ItemKind, Row, View, Who};
use gitpoulpi_session::SnoozeFor;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, Global, Point,
    ScrollHandle, Subscription, Task, WeakEntity, Window,
};

use crate::commands::file_ops;
use crate::dialogs::{self, Choice, Spec};
use crate::panels::item::{ItemEvent, ItemView};
use crate::panels::review::{ReviewView, ReviewViewEvent};
use acts::{HostCall, Out};
pub use badges::NavSpot;
use gitpoulpi_link::item_target::ItemTarget;
use gitpoulpi_link::review_model::DraftStore;
pub use host_call::{real_runner, HostRunner};
use menu::RowMenu;
use state::{RadarModel, Wiring};

/// The key context of the view: the keystroke interceptor leaves its bare keys to it.
pub const CONTEXT: &str = "GpRadar";

/// Whether this build has the Radar and the user left it on (`general.radar_enabled`).
pub fn offered() -> bool {
    features::offered(Some(Feature::Radar))
}

/// What a test hands the Radar instead of the real worker and host: the fake hosting factory, the
/// repositories' preparation, the clock and the host-call runner.
#[derive(Clone, Default)]
pub struct TestWiring {
    pub wiring: Option<Wiring>,
    pub runner: Option<HostRunner>,
}

impl Global for TestWiring {}

/// What the Radar asks of the window.
#[derive(Debug, Clone)]
pub enum RadarEvent {
    /// Switch to the repository's tab (open it when it is not one).
    OpenRepo(PathBuf),
    /// The same, then run the action in that tab once it is ready.
    OpenRepoThen(PathBuf, gitpoulpi_link::radar::pending::Pending),
    /// The Clone dialog, on this URL.
    Clone(String, String, String),
    /// The Clone dialog, on this URL, then the action in the new repository's tab.
    CloneThen(
        String,
        gitpoulpi_link::radar::pending::Pending,
        String,
        String,
        String,
    ),
    /// Back to the Home tab (`Esc`).
    Back,
    /// Close the Radar tab.
    CloseTab,
    /// A line for the status line.
    Say(String),
}

impl EventEmitter<RadarEvent> for RadarView {}

/// The header controls, as the badges and the palette name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Scope,
    View,
    Who,
    Profile,
}

pub struct RadarView {
    pub model: RadarModel,
    runner: HostRunner,
    pub(crate) input: Entity<InputState>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    pub menu: Option<RowMenu>,
    /// A host call is in flight.
    pub acting: bool,
    follow: bool,
    /// The column the keyboard sizes (`C`).
    pub col_pick: Option<columns::Col>,
    /// A separator being dragged: its column, where the pointer was (pixels) and how wide the column was.
    pub col_drag: Option<(columns::Col, f32, usize)>,
    /// The separator under the pointer: lit down the whole table, as the terminal UI's grab line.
    pub col_hover: Option<columns::Col>,
    /// The question "how do you want to review this request?", while it is open.
    asking: Option<review_ask::Asking>,
    /// The question's keyboard while it is open: a popup's (`GpPopup`), so no tooltip shows under it, as
    /// under the terminal UI's popups; its keys still reach the Radar's handler and the global `Ctrl+N`.
    ask_focus: FocusHandle,
    /// The open combobox (one of the four lists of the header, or the snooze durations of a row).
    pub combo: Option<combo::Combo>,
    combo_closed_at: Option<std::time::Instant>,
    /// Whether the filter field has the keyboard (the last frame's answer).
    pub input_focused: bool,
    /// The window's width in cells and the rows the list shows (the last frame's).
    pub cells_wide: f32,
    pub list_rows: usize,
    active: bool,
    pump: Option<Task<()>>,
    /// The hosting factory the conversation view reads through.
    factory: Arc<dyn gitpoulpi_link::hosting_task::ClientFactory>,
    /// The conversation of a row, shown in place of the list (`Esc` or its close control goes back).
    item: Option<(Entity<ItemView>, Subscription)>,
    /// The review of a row's request, shown in place of the list (its close cross or `Esc` goes back).
    review: Option<(Entity<ReviewView>, Subscription)>,
    /// What the last frame drew, for the `Ctrl+N` badges.
    shown: badges::Shown,
    _subs: Vec<Subscription>,
}

impl RadarView {
    /// The view for `session` over the config folder `dir`. A test's [`TestWiring`] replaces the worker.
    pub fn new(
        session: &str,
        dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let test = cx.try_global::<TestWiring>().cloned().unwrap_or_default();
        let runner = test.runner.unwrap_or_else(|| real_runner(dir.clone()));
        let wiring = test.wiring.unwrap_or_default();
        let factory = wiring.factory.clone();
        let model = RadarModel::open(session, dir, wiring);
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(msg::radar::FILTER_PROMPT.get().to_string())
        });
        crate::hints::follow(&input, || msg::radar::FILTER_PROMPT.get().to_string(), cx);
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut RadarView, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    this.model.set_query(&text);
                    this.follow = true;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.focus_list(window, cx),
                _ => {}
            },
        )];
        Self {
            model,
            runner,
            input,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            menu: None,
            acting: false,
            follow: true,
            col_pick: None,
            col_drag: None,
            col_hover: None,
            asking: None,
            ask_focus: cx.focus_handle(),
            combo: None,
            combo_closed_at: None,
            input_focused: false,
            cells_wide: 120.0,
            list_rows: 10,
            active: false,
            pump: None,
            factory,
            item: None,
            review: None,
            shown: badges::Shown::default(),
            _subs: subs,
        }
    }

    // ---- life ------------------------------------------------------------------------------------------

    /// The tab came on screen or went away. Only while it is shown are the worker's answers taken.
    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.active = active;
        if !active {
            self.pump = None;
            return;
        }
        self.model.reread_profiles();
        self.model.rebuild();
        self.pump = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(150))
                .await;
            let alive = this.update(cx, |v, cx| {
                if v.tick() {
                    cx.notify();
                }
            });
            if alive.is_err() {
                break;
            }
        }));
        cx.notify();
    }

    /// Takes what the worker answered. True when something on screen changed.
    pub fn tick(&mut self) -> bool {
        // A round in flight repaints, so the status line's spinner turns.
        self.model.poll() || self.model.in_flight
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// The question "how do you want to review this request?" is up.
    pub fn is_asking(&self) -> bool {
        self.asking.is_some()
    }

    pub fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    pub fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.input.read(cx).focus_handle(cx).focus(window, cx);
    }

    pub fn filter_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.input.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Whether anything of the Radar has the keyboard.
    pub fn has_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.contains_focused(window, cx) || self.filter_focused(window, cx)
    }

    pub fn say(&mut self, text: String, cx: &mut Context<Self>) {
        self.model.message = Some(text.clone());
        cx.emit(RadarEvent::Say(text));
        cx.notify();
    }

    // ---- commands --------------------------------------------------------------------------------------

    /// A palette command of the Radar (each is also a key or a click).
    pub fn command(&mut self, cmd: RadarCommand, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            RadarCommand::Open => {}
            RadarCommand::Refresh => {
                self.model.reload();
                self.say(msg::hosting_ui::REFRESHING.get().to_string(), cx);
            }
            RadarCommand::Search => self.focus_filter(window, cx),
            RadarCommand::Act(act) => self.act(act, window, cx),
            RadarCommand::Scope => {
                self.pick(Pick::Scope, window, cx);
            }
            RadarCommand::View => {
                self.pick(Pick::View, window, cx);
            }
            RadarCommand::Filter => {
                self.pick(Pick::Who, window, cx);
            }
            RadarCommand::Profile => {
                self.pick(Pick::Profile, window, cx);
            }
            RadarCommand::NotCloned => {
                let text = self.model.toggle_not_cloned();
                self.say(text, cx);
            }
            RadarCommand::Drafts => {
                let text = self.model.toggle_drafts();
                self.say(text, cx);
            }
            RadarCommand::Menu => self.open_menu_at_selected(window, cx),
            RadarCommand::Back => cx.emit(RadarEvent::Back),
            RadarCommand::CloseTab => cx.emit(RadarEvent::CloseTab),
            RadarCommand::Column(c) => {
                let text = self.model.column_command(&mut self.col_pick, c);
                self.say(text, cx);
            }
        }
    }

    /// Runs `act` on the selected row.
    pub fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let out = self.model.run(act);
        self.carry(out, window, cx);
        self.follow = true;
        cx.notify();
    }

    fn carry(&mut self, out: Out, window: &mut Window, cx: &mut Context<Self>) {
        match out {
            Out::None => {}
            Out::Say(text) => self.say(text, cx),
            Out::OpenRepo(path) => cx.emit(RadarEvent::OpenRepo(path)),
            Out::OpenRepoThen(path, then) => cx.emit(RadarEvent::OpenRepoThen(path, *then)),
            Out::Clone(url, integration, project) => {
                cx.emit(RadarEvent::Clone(url, integration, project))
            }
            Out::CloneThen(url, then, integration, project, note) => cx.emit(
                RadarEvent::CloneThen(url, *then, integration, project, note),
            ),
            Out::OpenUrl(url) => self.open_url(&url, cx),
            Out::Review(target) => self.open_review(*target, window, cx),
            Out::AskReview(ask) => {
                self.combo = None;
                self.menu = None;
                self.asking = Some(review_ask::Asking::new(*ask));
                self.ask_focus.focus(window, cx);
            }
            Out::ReviewInBrowser(url) => {
                self.open_url(&url, cx);
                self.say(msg::radar::msg_review_in_browser(&url), cx);
            }
            Out::Conversation(target) => self.open_item(*target, window, cx),
            Out::Integrations(profile) => {
                crate::settings::open_integrations(profile.as_deref(), false, window, cx);
            }
            Out::Meta(target, field) => {
                let me = cx.entity().downgrade();
                crate::meta::view::open(
                    window,
                    cx,
                    self.factory.clone(),
                    *target,
                    field,
                    move |text, _, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.say(text, cx);
                            this.model.reload();
                        });
                    },
                );
            }
            Out::Snooze(index) => self.pick_snooze(index, window, cx),
            Out::Ask(ask) => self.ask(*ask, window, cx),
            Out::Call(call) => self.start_call(*call, cx),
        }
    }

    /// Shows the conversation of a row in place of the list.
    fn open_item(&mut self, target: ItemTarget, window: &mut Window, cx: &mut Context<Self>) {
        let factory = self.factory.clone();
        let view = cx.new(|cx| ItemView::new(target, None, factory, window, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &ItemEvent, window, cx| match ev {
                ItemEvent::Close => this.close_item(window, cx),
                ItemEvent::Say(text) => this.say(text.clone(), cx),
                // No repository here: the view never offers it, and nothing else can ask.
                ItemEvent::ShowCommit(_) => {
                    this.say(msg::radar::MSG_CLONE_FIRST.get().to_string(), cx)
                }
                ItemEvent::OpenCode(target, code) => {
                    this.item = None;
                    this.open_review((**target).clone(), window, cx);
                    if let Some((view, _)) = &this.review {
                        view.update(cx, |v, cx| v.open_code((**code).clone(), cx));
                    }
                }
                ItemEvent::Checkout(_) => this.act(Act::Checkout, window, cx),
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.item = Some((view, sub));
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Shows the review of a row's request in place of the list.
    fn open_review(
        &mut self,
        target: gitpoulpi_link::review_model::ReviewTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let factory = self.factory.clone();
        let store = match (target.repo_root.clone(), self.model.dir.as_deref()) {
            (Some(root), _) => DraftStore::Repo(root),
            (None, Some(dir)) => {
                DraftStore::Remote(Some(gitpoulpi_session::RemoteReviews::file_in(dir)))
            }
            (None, None) => DraftStore::Remote(None),
        };
        // Not cloned: the code comes from the host's API (the terminal UI's `ReviewView::open_api`).
        let code = crate::panels::review::worker::Code::Api;
        let view = cx.new(|cx| ReviewView::new(target, factory, code, store, window, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &ReviewViewEvent, window, cx| match ev {
                ReviewViewEvent::Close => this.close_review(window, cx),
                ReviewViewEvent::Say(text) => this.say(text.clone(), cx),
                ReviewViewEvent::MetaSaved => {}
                // A review opened from the Radar is of a request that may not be cloned: clone first
                // (the terminal UI's answer too).
                ReviewViewEvent::Checkout(_) => {
                    this.say(msg::radar::MSG_CLONE_FIRST.get().to_string(), cx)
                }
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.review = Some((view, sub));
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Leaves the review for the list.
    pub fn close_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// The review the Radar shows, if one is open.
    pub fn review(&self) -> Option<&Entity<ReviewView>> {
        self.review.as_ref().map(|(v, _)| v)
    }

    /// Leaves the conversation for the list.
    pub fn close_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.item.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// The conversation the Radar shows, if one is open.
    pub fn item(&self) -> Option<&Entity<ItemView>> {
        self.item.as_ref().map(|(v, _)| v)
    }

    fn open_url(&mut self, url: &str, cx: &mut Context<Self>) {
        let text = match gitpoulpi_config::browser::check_url(url, &["http", "https", "mailto"]) {
            Err(e) => msg::menu_repo::no_browser(e),
            Ok(()) => {
                let (program, mut args) = gitpoulpi_config::browser::launcher_command(url);
                args.insert(0, program);
                match file_ops::spawn(&args, None) {
                    Ok(()) => msg::hosting_ui::opened_in_browser(url),
                    Err(e) => msg::menu_repo::no_browser(e),
                }
            }
        };
        self.say(text, cx);
    }

    /// Enter and a double click: what the row does by default.
    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.model.rows.get(self.model.selected).cloned() else {
            return;
        };
        match row {
            Row::Heading(..) => {
                self.model.toggle_fold();
                self.follow = true;
                cx.notify();
            }
            // A request not cloned asks how to review it (the menu's and the button's Review): there is no
            // repository to open yet.
            Row::Item(_) => {
                let review_far = self.model.selected_item().is_some_and(|item| {
                    item.repo.is_none()
                        && item.kind == ItemKind::Pr
                        && item.review
                        && features::REVIEW
                });
                self.act(
                    if review_far {
                        Act::Review
                    } else {
                        Act::OpenRepo
                    },
                    window,
                    cx,
                );
            }
            Row::Note(_) => self.act(Act::Link, window, cx),
            Row::Hint(_) => self.act(Act::TurnOn, window, cx),
            Row::Empty | Row::Blank => {}
        }
    }

    // ---- the lists of the header -------------------------------------------------------------------------

    fn pick_rows(&self, which: Pick) -> Vec<(String, String, bool)> {
        let m = &self.model;
        match which {
            Pick::Scope => {
                let mut rows = vec![(
                    msg::radar::SCOPE_TABS.get().to_string(),
                    scope::OPEN_TABS.to_string(),
                    m.scope == scope::OPEN_TABS,
                )];
                rows.extend(
                    m.scopes
                        .iter()
                        .map(|s| (s.name.clone(), s.id.clone(), m.scope == s.id)),
                );
                for (id, name) in [
                    (scope::CLONE_FOLDER, msg::radar::SCOPE_CLONE.get()),
                    (scope::BROWSE_FOLDER, msg::radar::SCOPE_BROWSE.get()),
                ] {
                    let set = m
                        .dir
                        .as_deref()
                        .is_some_and(|d| scope::folder_of(d, id).is_some());
                    let label = if set {
                        name.to_string()
                    } else {
                        msg::radar::scope_unset(name)
                    };
                    rows.push((label, id.to_string(), m.scope == id));
                }
                rows
            }
            Pick::View => View::ALL
                .iter()
                .map(|v| {
                    (
                        labels::view_label(*v).to_string(),
                        v.key().to_string(),
                        m.view == *v,
                    )
                })
                .collect(),
            Pick::Who => Who::ALL
                .iter()
                .map(|w| {
                    (
                        labels::who_label(*w).to_string(),
                        w.key().to_string(),
                        m.who == *w,
                    )
                })
                .collect(),
            Pick::Profile => {
                let mut rows = vec![(
                    msg::radar::PROFILE_ALL.get().to_string(),
                    state::ALL_PROFILES.to_string(),
                    m.profile == state::ALL_PROFILES,
                )];
                rows.extend(
                    m.profiles
                        .iter()
                        .map(|p| (p.label.clone(), p.id.clone(), m.profile == p.id)),
                );
                rows
            }
        }
    }

    /// The text of a header control's current choice (what its button shows).
    pub fn current_label(&self, which: Pick) -> String {
        self.pick_rows(which)
            .into_iter()
            .find(|(_, _, on)| *on)
            .map(|(label, _, _)| label)
            .unwrap_or_default()
    }

    /// Opens the list of a header control: Scope, View, Show or Profile, hanging under its field. One row
    /// chosen sets it; Esc or a click away closes it.
    pub fn pick(&mut self, which: Pick, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        if which == Pick::Scope || which == Pick::Profile {
            self.model.reread_profiles();
        }
        let rows = self
            .pick_rows(which)
            .into_iter()
            .map(|(label, value, current)| combo::ComboRow {
                greyed: which == Pick::Scope
                    && matches!(value.as_str(), scope::CLONE_FOLDER | scope::BROWSE_FOLDER)
                    && !self.folder_set(&value),
                label,
                value,
                current,
            })
            .collect();
        let target = match which {
            Pick::Scope => combo::Target::Scope,
            Pick::View => combo::Target::View,
            Pick::Who => combo::Target::Who,
            Pick::Profile => combo::Target::Profile,
        };
        self.combo = Some(combo::Combo::new(target, rows));
        // The keyboard is the list's: the combobox is modal and takes its keys from there.
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn folder_set(&self, id: &str) -> bool {
        self.model
            .dir
            .as_deref()
            .is_some_and(|d| scope::folder_of(d, id).is_some())
    }

    /// Closes the open combobox without a choice.
    pub fn close_combo(&mut self, cx: &mut Context<Self>) {
        if self.combo.take().is_some() {
            self.combo_closed_at = Some(std::time::Instant::now());
            cx.notify();
        }
    }

    /// Whether a combobox closed an instant ago (the click that closed it by pressing away must not reopen
    /// it on its release).
    pub fn combo_recently_closed(&mut self) -> bool {
        self.combo_closed_at
            .take()
            .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
    }

    /// A click on row `n` of the open combobox: picks it.
    pub fn combo_click(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(combo) = self.combo.as_ref() else {
            return;
        };
        if let combo::Outcome::Picked(value) = combo.click(n) {
            self.combo_picked(value, window, cx);
        }
    }

    /// The combobox's row `value` was chosen: it closes and its target is set.
    pub fn combo_picked(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(combo) = self.combo.take() else {
            return;
        };
        match combo.target {
            combo::Target::Scope => self.picked(Pick::Scope, &value, window, cx),
            combo::Target::View => self.picked(Pick::View, &value, window, cx),
            combo::Target::Who => self.picked(Pick::Who, &value, window, cx),
            combo::Target::Profile => self.picked(Pick::Profile, &value, window, cx),
            combo::Target::Snooze(index) => {
                if let Some(how) = gitpoulpi_link::radar::labels::snooze_from_key(&value) {
                    self.snoozed(index, how, cx);
                }
            }
        }
        self.focus_list(window, cx);
    }

    fn picked(&mut self, which: Pick, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match which {
            Pick::Scope => {
                // An unset folder asks for its Settings row: the screen opens on it.
                if let Some(key) = self.model.set_scope(id) {
                    crate::settings::open_key(key, window, cx);
                }
            }
            Pick::View => {
                if let Some(v) = View::from_key(id) {
                    self.model.set_view(v);
                }
            }
            Pick::Who => {
                if let Some(w) = Who::from_key(id) {
                    self.model.set_who(w);
                }
            }
            Pick::Profile => self.model.set_profile(id),
        }
        self.follow = true;
        cx.notify();
    }

    fn pick_snooze(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let rows = SnoozeFor::ALL
            .into_iter()
            .map(|how| combo::ComboRow {
                label: labels::snooze_label(how).to_string(),
                value: gitpoulpi_link::radar::labels::snooze_key(how).to_string(),
                current: false,
                greyed: false,
            })
            .collect();
        self.combo = Some(combo::Combo::new(combo::Target::Snooze(index), rows));
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn snoozed(&mut self, index: usize, how: SnoozeFor, cx: &mut Context<Self>) {
        if let Out::Say(text) = self.model.snooze(index, how) {
            self.say(text, cx);
        }
        cx.notify();
    }

    // ---- the host's writes ---------------------------------------------------------------------------------

    fn ask(&mut self, ask: acts::HostAsk, window: &mut Window, cx: &mut Context<Self>) {
        let choices: Vec<Choice> = ask
            .choices
            .iter()
            .map(|(label, act)| match act {
                Some(acts::HostAct::Close) => Choice::destructive(label.clone()),
                _ => Choice::new(label.clone()),
            })
            .collect();
        let me: WeakEntity<RadarView> = cx.weak_entity();
        let (call, picks) = (ask.call.clone(), ask.choices.clone());
        // A column of answers, the first one focused: the terminal UI's stacked `Confirm`.
        dialogs::open_stacked(
            window,
            cx,
            Spec {
                title: ask.title,
                lines: ask.lines,
                choices,
                hint: String::new(),
                highlight_first: false,
                yes_no_keys: false,
            },
            0,
            move |answer, cx| {
                if let Some(Some(act)) = picks.get(answer).map(|(_, a)| *a) {
                    let mut call = call;
                    call.act = act;
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |v, cx| v.start_call(call, cx));
                    });
                }
            },
            || {},
        );
    }

    /// Runs the call off the render thread; its answer asks the lists again.
    fn start_call(&mut self, call: HostCall, cx: &mut Context<Self>) {
        if self.acting {
            return self.say(msg::radar::MSG_HOST_BUSY.get().to_string(), cx);
        }
        self.acting = true;
        let runner = Arc::clone(&self.runner);
        let job = call.clone();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { runner(&job) })
                .await;
            let _ = this.update(cx, |v, cx| {
                v.acting = false;
                let text = v.model.host_done(&call, answer);
                v.say(text, cx);
            });
        })
        .detach();
        self.say(msg::radar::MSG_ASKING_HOST.get().to_string(), cx);
    }

    // ---- the menu ----------------------------------------------------------------------------------------

    pub fn open_menu(&mut self, at: Point<gpui_kit::Pixels>, cx: &mut Context<Self>) {
        if let Some((title, entries)) = menu::menu_for(&self.model, self.model.selected) {
            self.menu = Some(RowMenu::new(title, entries, at));
        }
        cx.notify();
    }

    fn open_menu_at_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        self.open_menu(at, cx);
    }

    /// The menu of the column titles: fit the column whose title was right-clicked, or all of them.
    pub fn open_header_menu(
        &mut self,
        col: Option<columns::Col>,
        at: Point<gpui_kit::Pixels>,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_app::palette::vocab::radar::SizedColumn;
        let mut entries: Vec<menu::Entry> = Vec::new();
        if let Some(col) = col {
            let sized = match col {
                columns::Col::Repo => SizedColumn::Repo,
                columns::Col::Branches => SizedColumn::Branches,
                columns::Col::Num => SizedColumn::Num,
                columns::Col::Author => SizedColumn::Author,
                columns::Col::Age => SizedColumn::Age,
            };
            entries.push(menu::Entry::Act {
                label: msg::log_draw::column_menu_fit(col.name()),
                act: Act::FitColumn(sized),
                danger: false,
            });
        }
        entries.push(menu::Entry::Act {
            label: msg::log_draw::COLUMN_MENU_FIT_ALL.get().to_string(),
            act: Act::FitAllColumns,
            danger: false,
        });
        self.combo = None;
        self.menu = Some(RowMenu::new(
            msg::commit_column::COLUMNS_MENU_TITLE.get().to_string(),
            entries,
            at,
        ));
        cx.notify();
    }

    /// A press on a separator: a double click fits the column to its content, else a drag begins.
    pub fn divider_press(
        &mut self,
        col: columns::Col,
        x: f32,
        double: bool,
        cx: &mut Context<Self>,
    ) {
        if double {
            self.col_drag = None;
            let shown = self.model.fit_one(col);
            self.model.save_state();
            let text = msg::radar::column_width(col.name(), shown as u64);
            self.say(text, cx);
            return;
        }
        self.col_drag = Some((col, x, self.model.width_of(col)));
        cx.notify();
    }

    /// The pointer moved with the button down on a separator.
    pub fn divider_drag(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some((col, start_x, start_w)) = self.col_drag else {
            return;
        };
        let cell = f32::from(crate::zoom::zpx(columns::CELL_PX));
        let mut delta = ((x - start_x) / cell).round() as i32;
        // The author and the age sit at the right: their separator is on the left edge.
        if matches!(col, columns::Col::Author | columns::Col::Age) {
            delta = -delta;
        }
        let width = (start_w as i32 + delta).max(columns::MIN_WIDTH as i32) as usize;
        self.model.set_width(col, Some(width));
        cx.notify();
    }

    /// The button came up: saves a finished drag.
    pub fn divider_release(&mut self, cx: &mut Context<Self>) {
        if self.col_drag.take().is_some() {
            self.model.save_state();
            cx.notify();
        }
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
    }

    /// Runs the menu's selected row.
    pub fn menu_run(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.clone() else {
            return;
        };
        match menu.entries.get(ix) {
            Some(menu::Entry::Act { act, .. }) => {
                let act = *act;
                self.act(act, window, cx);
            }
            Some(menu::Entry::Disabled { why, .. }) => {
                let why = why.clone();
                self.say(why, cx);
            }
            _ => {}
        }
    }
}

impl Focusable for RadarView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}
