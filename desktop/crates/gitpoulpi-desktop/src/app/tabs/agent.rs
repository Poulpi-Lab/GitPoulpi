//! The window as a viewer of an AI agent's view intents: presence, the daemon's requests, the deferral
//! policy, applying an intent to the tabs, the chip and the way back. The neutral data and timings are
//! `gitpoulpi_link::ui_viewer`, the pure policy `crate::agent_view`; the terminal UI's
//! `event_loop/window/agent_view.rs` is the reference for the behaviour.
//!
//! The window's one link for this is the Home link (`Shell::home_backend`): it lives as long as the window
//! and belongs to no repository, so switching tabs never re-attaches. A task of the shell wakes on every
//! poke of the link (the intent arrived) and runs [`Shell::agent_tick`]; a timer task covers what is due
//! at a time (the chip expiring, the dwell between two applied intents, a commit still being paged in).
//!
//! Applying is view-only by construction: it opens or moves a view (a tab, Home, Settings, the palette with
//! a query it never submits, Help, the Log's selection, a file view), through the same code a click or a
//! command uses, and pushes the view it replaced on the Back stack first.

use crate::zoom::zpx;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::{Oid, RepoId};
use gitpoulpi_i18n::msg;
use gitpoulpi_ipc::ui::{
    sanitize_display, sanitize_with_limit, FileAt, FileMode, SettingsPage, UiIntent, UiOrigin,
    UiOutcome, UiReportArgs, UiReportBody, UiState, UiTab,
};
use gitpoulpi_link::ui_viewer::{
    is_local, local_origin, stale_after, Inbound, Queued, REVEAL_POLL, SHOWN_FOR, TOAST_FOR,
};
use gpui_kit::component::{h_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::model::Which;
use super::Shell;
use crate::agent_view::{self, defer_reason, Snapshot};
use crate::app::workspace::{CommitStep, Workspace};
use crate::commands::status;
use crate::prefs::PrefsStore;
use crate::theme::Skin;

/// How long a commit an agent asked for may take to appear in the Log (paging included).
pub(super) const REVEAL_FOR: Duration = Duration::from_secs(6);

/// A commit being shown: waiting for the Log to have it.
pub struct Reveal {
    id: Option<u64>,
    origin: UiOrigin,
    what: String,
    oid: Oid,
    /// The view already moved (a ref row is selected): failing to reach the commit is a `Partial`.
    moved: bool,
    /// A note to answer `Partial` with once the rest works out.
    note: Option<String>,
    pushed: bool,
    until: Instant,
    /// `ui show commit`'s `files` and `focus`, applied once the commit is selected.
    files: bool,
    focus: Option<gitpoulpi_ipc::ui::PaneId>,
    /// The commit is selected; what is left is waiting for the right pane to reach it.
    selected: bool,
}

/// The result of applying one intent.
pub(super) enum Applied {
    Done,
    Partial(String),
    Waiting(Box<Reveal>),
    /// A look (a diff, a file, a conflict) on its way to the screen.
    Looking(Box<super::agent_look::Look>),
    /// A proposal's dialog opened pre-filled (its id): answered `Proposed`; the dialog's own banner says who.
    Proposed(String),
    Not(Box<UiOutcome>),
}

/// Runs `f` with English as the language: what an agent reads (a `ui` intent's reason or note) is English
/// whatever the interface language is.
pub(super) fn en<R>(f: impl FnOnce() -> R) -> R {
    gitpoulpi_i18n::with_lang(gitpoulpi_i18n::Lang::En, f)
}

pub(super) fn not_found(what: String) -> Applied {
    Applied::Not(Box::new(UiOutcome::NotFound { what }))
}

pub(super) fn refused(why: String) -> Applied {
    Applied::Not(Box::new(UiOutcome::refused(why)))
}

pub(super) fn refused_unsupported() -> Applied {
    Applied::Not(Box::new(UiOutcome::refused(en(|| {
        msg::agent_reason::NOT_SUPPORTED.get().to_string()
    }))))
}

/// The page a settings-page id names (the legacy ids included).
fn page_of(page: SettingsPage) -> gitpoulpi_app::settings::Page {
    use gitpoulpi_app::settings::Page as G;
    use SettingsPage as P;
    match page {
        P::General => G::General,
        P::Launcher => G::Launcher,
        P::ConflictPreventionGlobal => G::ConflictGlobal,
        P::Sync => G::Sync,
        P::Profiles => G::Profiles,
        P::Ssh => G::Ssh,
        P::Integrations => G::Integrations,
        P::Ai => G::Ai,
        P::AgentsMcp => G::AgentsMcp,
        P::Appearance | P::UiCustomization => G::Appearance,
        P::LogGraph => G::LogGraph,
        P::DiffEditor | P::Editor => G::DiffEditor,
        P::OpenIn => G::OpenIn,
        P::Images => G::Images,
        P::KeyboardMouse | P::KeyboardShortcuts => G::Keybindings,
        P::Sequences => G::Sequences,
        P::GitEncoding => G::GitAndEncoding,
        P::RepoAi => G::RepoAi,
        P::Workflow => G::Workflow,
        P::SparseCheckout => G::SparseCheckout,
        P::Lfs => G::Lfs,
        P::Commit => G::Commit,
        P::MergeBehavior => G::MergeBehavior,
        P::CommitTemplate => G::CommitTemplate,
        P::ConflictPrevention => G::ConflictPrevention,
        P::SshCredentials => G::RepoAuth,
    }
}

impl Shell {
    // ---- the link ----------------------------------------------------------------------------------------

    fn bridge_serial(&self) -> u64 {
        self.home_backend.with_link(|l| l.ui().serial)
    }

    fn report(&self, report: UiReportArgs) {
        self.home_backend.with_link(|l| l.ui().report(report));
    }

    fn report_outcome(&self, id: u64, outcome: UiOutcome) {
        self.report(UiReportArgs {
            id,
            body: UiReportBody::Outcome { outcome },
        });
    }

    // ---- presence and state --------------------------------------------------------------------------------

    /// The repositories of the tabs, and the active one (`None` on the Home, Radar and Workspaces tabs).
    fn agent_repos(&self) -> (Option<RepoId>, Vec<RepoId>) {
        let tabs: Vec<RepoId> = self
            .tabs
            .iter()
            .map(|t| RepoId::from_path(&t.path))
            .collect();
        let active = self.active.index().and_then(|i| tabs.get(i).cloned());
        (active, tabs)
    }

    /// Hands the window's presence to the link when it changed (called as the window draws).
    pub(crate) fn publish_agent_presence(&mut self) {
        let (active, tabs) = self.agent_repos();
        let serial = self.bridge_serial();
        if let Some(info) = self.agent.presence_to_publish(serial, active, tabs) {
            self.home_backend.with_link(|l| l.ui().publish(info));
        }
    }

    /// What `ui state` says about the window now.
    pub(crate) fn agent_state(
        &self,
        include_text: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> UiState {
        let active = self.active.index().and_then(|i| self.tabs.get(i));
        let ws = self.active_workspace();
        let central = match self.active {
            Which::Home => "home",
            Which::Radar => "radar",
            Which::Workspaces => "workspaces",
            Which::Notes => "release-notes",
            Which::Repo(_) => ws.as_ref().map_or("log", |w| w.read(cx).agent_central()),
        };
        let selected = ws
            .as_ref()
            .and_then(|w| w.read(cx).agent_selected_commit(cx));
        let picker = crate::commands::picker::current(cx).is_some();
        let dialog = window.has_active_dialog(cx);
        let overlay = if picker {
            Some("palette".to_string())
        } else if crate::settings::current(cx).is_some() {
            Some("settings".to_string())
        } else if dialog {
            Some("dialog:question".to_string())
        } else {
            None
        };
        let mut state = UiState {
            viewer: Some(gitpoulpi_link::ui_viewer::viewer_id().clone()),
            focused: self.agent.focused(),
            repo: active.map(|t| RepoId::from_path(&t.path).0),
            tabs: self
                .tabs
                .iter()
                .enumerate()
                .map(|(i, t)| UiTab {
                    path: RepoId::from_path(&t.path).0,
                    active: self.active == Which::Repo(i),
                })
                .collect(),
            central: Some(central.into()),
            focus: Some("log".into()),
            right_panel: Some("commit_detail".into()),
            overlay,
            input_busy: dialog || picker,
            proposals: self.agent.proposals.records(),
            log: Some(serde_json::json!({
                "selected_commit": selected.map(|o| o.to_string()),
            })),
            ..UiState::default()
        };
        let (diff, file, merge) = self.agent_view_state(cx);
        state.diff = diff;
        state.file = file;
        state.merge = merge;
        if include_text {
            let mut lines = vec![central.to_string()];
            if let Some(tab) = active {
                lines.push(tab.name.clone());
            }
            if let Some(oid) = selected {
                lines.push(oid.to_string());
            }
            state.text = Some(lines);
        }
        state
    }

    // ---- the tick ----------------------------------------------------------------------------------------

    /// Starts the task that runs [`Self::agent_tick`] whenever the link was poked (an intent arrived, a
    /// request for the state) and once now, so the presence goes out at once.
    pub(crate) fn start_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let notifier = crate::hosting::wake::notifier();
        let mut seen = notifier.epoch();
        self._agent_pump = Some(cx.spawn_in(window, async move |this, cx| loop {
            if this
                .update_in(cx, |this, window, cx| this.agent_tick(window, cx))
                .is_err()
            {
                break;
            }
            notifier.changed(&mut seen).await;
        }));
        // The user's own keys and clicks: the deferral policy's "in the middle of something", and the end
        // of the spark on a tab.
        self._agent_keys = Some(cx.observe_keystrokes(|this, ev, window, cx| {
            this.agent.note_input();
            if ev.keystroke.key == "escape" && this.agent_pending() && !window.has_active_dialog(cx)
            {
                this.agent_dismiss(cx);
            }
        }));
        self._agent_focus = Some(cx.observe_window_activation(window, |this, window, cx| {
            this.agent.set_focused(window.is_window_active());
            this.publish_agent_presence();
            cx.notify();
        }));
    }

    /// Arms the timer for the next thing that is due.
    fn agent_schedule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut due: Vec<Instant> = self.agent.next_deadline().into_iter().collect();
        if let Some(r) = &self.agent_reveal {
            due.push(Instant::now() + REVEAL_POLL);
            due.push(r.until);
        }
        if let Some(l) = &self.agent_look {
            due.push(Instant::now() + REVEAL_POLL);
            due.push(l.deadline());
        }
        if self.agent.proposals.active().is_some() {
            due.push(Instant::now() + REVEAL_POLL);
        }
        let Some(at) = due.into_iter().min() else {
            self._agent_timer = None;
            return;
        };
        let wait = at
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(20));
        self._agent_timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update_in(cx, |this, window, cx| this.agent_tick(window, cx));
        }));
    }

    /// Once per wake: presence, the daemon's requests, what the user chose, what arrived.
    pub(crate) fn agent_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.agent
            .set_allowed(PrefsStore::get(cx).ui().allow_agent_view_control);
        self.agent.set_focused(window.is_window_active());
        self.publish_agent_presence();
        if crate::agent_view::take_raise_request() {
            window.activate_window();
        }
        if self.agent.expire_chip() {
            cx.notify();
        }
        // Answers are only accepted from the connection that attached.
        if !self.agent.is_attached(self.bridge_serial()) {
            return;
        }
        // What the user decided about a proposal before this tick's answers are built.
        self.agent_propose_tick(window, cx);
        for request in self.home_backend.with_link(|l| l.ui().take_inbound()) {
            match request {
                Inbound::State { id, include_text } => {
                    let state = self.agent_state(include_text, window, cx);
                    self.report(UiReportArgs {
                        id,
                        body: UiReportBody::State { state },
                    });
                }
                Inbound::Intent { id, intent, origin } => {
                    let intent = *intent;
                    if let Some(outcome) = self.agent_accept(&intent, &origin, window, cx) {
                        self.report_outcome(id, outcome);
                    } else {
                        self.agent.push(Queued {
                            id,
                            intent,
                            origin,
                            at: Instant::now(),
                        });
                    }
                }
            }
        }
        self.agent_reveal_tick(window, cx);
        self.agent_look_tick(window, cx);
        if self.agent.take_back_request() {
            self.run_agent_intent(None, UiIntent::Back, UiOrigin::cli(), true, window, cx);
        }
        if let Some((intent, origin)) = self.agent.take_accepted() {
            self.run_agent_intent(None, intent, origin, true, window, cx);
        }
        if let Some(intent) = self.agent.take_go() {
            self.run_agent_intent(None, intent, local_origin(), true, window, cx);
        }
        self.agent_queue_tick(window, cx);
        self.agent_schedule(window, cx);
        cx.notify();
    }

    /// What can be answered at once: a switched-off window, a toast. `None` means the intent goes to the
    /// queue (policy, then applying).
    fn agent_accept(
        &mut self,
        intent: &UiIntent,
        origin: &UiOrigin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UiOutcome> {
        if !self.agent.allowed() {
            return Some(UiOutcome::refused(
                "the user turned agent view control off in this window", // i18n-english
            ));
        }
        if let UiIntent::Notify { message } = intent {
            let client = sanitize_display(&origin.client);
            let text = format!(
                "{} {client}: {}",
                agent_view::SPARK,
                sanitize_display(message)
            );
            self.agent_toast(text, TOAST_FOR, cx);
            return Some(UiOutcome::Applied {
                state: self.agent_state(false, window, cx),
            });
        }
        None
    }

    fn agent_toast(&mut self, text: String, _for: Duration, cx: &mut Context<Self>) {
        status::set(cx, text);
    }

    /// Whether a modal, a text field or a form owns the keyboard.
    fn agent_busy(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        window.has_active_dialog(cx) || crate::commands::picker::current(cx).is_some()
    }

    /// Whether the user is typing or answering a form: unlike `agent_busy`, not merely looking at Settings,
    /// Help or the palette, which is what Back exists to close.
    fn agent_typing(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let overlay_only = self.agent_overlay && self.agent_busy(window, cx);
        self.agent_busy(window, cx) && !overlay_only
    }

    fn agent_queue_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut queued = self.agent.take_queue();
        let Some(newest) = queued.pop() else { return };
        let say = |this: &Self, id: u64, reason: &str| {
            this.report_outcome(id, UiOutcome::refused(reason));
        };
        // Waited too long (the dwell, a slow tick): the agent has given up and the screen it meant has moved on.
        if newest.at.elapsed() > stale_after() {
            say(self, newest.id, "stale");
            for older in queued {
                say(self, older.id, "superseded");
            }
            return;
        }
        for older in queued {
            say(self, older.id, "superseded");
        }
        let (busy, typing) = (self.agent_busy(window, cx), self.agent_typing(window, cx));
        if let Some(reason) =
            defer_reason(&self.agent, &newest.intent, &newest.origin, typing, busy)
        {
            self.agent.offer(newest.intent, newest.origin);
            self.report_outcome(newest.id, UiOutcome::Deferred { reason });
            return;
        }
        if self.agent.dwell_left().is_some() {
            // Too soon after the last one: wait for the deadline.
            self.agent.hold(newest);
            return;
        }
        self.run_agent_intent(
            Some(newest.id),
            newest.intent,
            newest.origin,
            true,
            window,
            cx,
        );
    }

    // ---- what the user chooses ---------------------------------------------------------------------------

    /// Shows the offered view (the chip's button, `Ctrl+N Enter`, the palette).
    pub fn agent_show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A proposed sequence run: Run is the user's go-ahead.
        if self.agent.proposals.sequence_pending() {
            self.agent_proposal_run(window, cx);
        } else if self.agent.accept_pending() {
            self.agent_tick(window, cx);
        } else {
            status::set(cx, msg::palette::WHY_NO_AGENT_VIEW_IS_WAITING.get());
        }
    }

    /// Drops the offered view (the chip's cross, Esc, the palette).
    pub fn agent_dismiss(&mut self, cx: &mut Context<Self>) {
        if self.agent.proposals.sequence_pending() {
            self.agent_proposal_dismiss(cx);
        } else if self.agent.drop_chip() {
            cx.notify();
        } else {
            status::set(cx, msg::palette::WHY_NO_AGENT_VIEW_IS_WAITING.get());
        }
    }

    /// `Ctrl+N Backspace`: drops the offered view when there is one, else goes back.
    pub fn agent_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent_pending() {
            return self.agent_dismiss(cx);
        }
        if self.agent.depth() == 0 {
            return status::set(cx, msg::palette::WHY_NOTHING_TO_GO_BACK_TO.get());
        }
        self.agent.request_back();
        self.agent_tick(window, cx);
    }

    /// Whether Back would do something (the palette's rule).
    pub fn agent_can_back(&self) -> bool {
        self.agent.depth() > 0
    }

    /// Whether an offered view waits behind the chip.
    pub fn agent_pending(&self) -> bool {
        self.agent.has_pending() || self.agent.proposals.sequence_pending()
    }

    /// The text of the chip, `None` when there is none.
    pub fn agent_chip_text(&self) -> Option<String> {
        let chip = self.agent.chip()?;
        let accept =
            gitpoulpi_app::keymap::current().shown(gitpoulpi_app::keymap::Action::NavAgentShow);
        Some(agent_view::chip_text(chip, &accept))
    }

    /// Whether the tab of `path` carries the spark of an agent's last move.
    pub fn agent_marks(&self, path: &std::path::Path) -> bool {
        self.agent.marked_tab().is_some_and(|m| m == path)
    }

    // ---- applying ----------------------------------------------------------------------------------------

    fn capture_view(&self, cx: &mut Context<Self>) -> Snapshot {
        let (tab, commit) = match self.active {
            Which::Repo(i) => (
                self.tabs.get(i).map(|t| t.path.clone()),
                self.workspace_at(i)
                    .and_then(|w| w.read(cx).agent_selected_commit(cx)),
            ),
            _ => (None, None),
        };
        Snapshot { tab, commit }
    }

    fn agent_moves_view(&self, intent: &UiIntent) -> bool {
        match intent {
            UiIntent::Back | UiIntent::Notify { .. } | UiIntent::Highlight { .. } => false,
            UiIntent::ShowTab { repo } => {
                let path = std::path::Path::new(&repo.0);
                self.active_path()
                    .is_none_or(|a| !gitpoulpi_session::same_repo_path(&a, path))
            }
            _ => true,
        }
    }

    /// Applies one intent and answers it. `snapshot`: whether the view it replaces goes on the Back stack.
    fn run_agent_intent(
        &mut self,
        id: Option<u64>,
        intent: UiIntent,
        origin: UiOrigin,
        snapshot: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A newer intent ends a commit or a look still being waited for.
        if let Some(r) = self.agent_reveal.take() {
            if let Some(id) = r.id {
                self.report_outcome(id, UiOutcome::refused("superseded"));
            }
        }
        if let Some(id) = self.agent_supersede_look() {
            self.report_outcome(id, UiOutcome::refused("superseded"));
        }
        // A proposal opens a dialog over the view: nothing for Back to undo.
        let pushed = snapshot
            && !matches!(intent, UiIntent::Propose { .. })
            && self.agent_moves_view(&intent);
        if pushed {
            let view = self.capture_view(cx);
            self.agent.push_snapshot(view);
        }
        let result = self.apply_agent_intent(&intent, &origin, window, cx);
        self.conclude_agent_intent(
            id,
            &origin,
            &agent_view::describe(&intent),
            pushed,
            result,
            window,
            cx,
        );
    }

    /// Reports how applying an intent went: the toast, the answer, and the Back snapshot dropped when
    /// nothing moved.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn conclude_agent_intent(
        &mut self,
        id: Option<u64>,
        origin: &UiOrigin,
        what: &str,
        pushed: bool,
        result: Applied,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Applied::Done => {
                self.agent_moved(origin, what, cx);
                if let Some(id) = id {
                    let state = self.agent_state(false, window, cx);
                    self.report_outcome(id, UiOutcome::Applied { state });
                }
            }
            Applied::Partial(note) => {
                self.agent_moved(origin, what, cx);
                match id {
                    Some(id) => {
                        let state = self.agent_state(false, window, cx);
                        self.report_outcome(id, UiOutcome::Partial { state, note });
                    }
                    None => status::set(cx, msg::ui_intent::agent_shown_but(what, &note)),
                }
            }
            Applied::Waiting(mut reveal) => {
                reveal.id = id;
                reveal.origin = origin.clone();
                reveal.pushed = pushed;
                reveal.what = what.to_string();
                self.agent_reveal = Some(reveal);
            }
            Applied::Looking(mut look) => {
                look.id = id;
                look.origin = origin.clone();
                look.pushed = pushed;
                look.what = what.to_string();
                self.agent_look = Some(look);
            }
            Applied::Proposed(proposal) => {
                // The dialog's own "Proposed by" banner says who; no toast.
                self.agent.note_applied();
                if !is_local(origin) {
                    let marked = self.active_path();
                    self.agent.mark_tab(marked);
                }
                if let Some(id) = id {
                    let state = self.agent_state(false, window, cx);
                    self.report_outcome(
                        id,
                        UiOutcome::Proposed {
                            id: proposal,
                            state,
                        },
                    );
                }
            }
            Applied::Not(outcome) => {
                if pushed {
                    self.agent.pop_snapshot();
                }
                match id {
                    Some(id) => self.report_outcome(id, *outcome),
                    None => {
                        let reason = match &*outcome {
                            UiOutcome::Refused { reason } => reason.clone(),
                            UiOutcome::NotFound { what } => what.clone(),
                            _ => msg::ui_intent::NOT_POSSIBLE.get().to_string(),
                        };
                        status::set(cx, msg::ui_intent::agent_could_not_show(what, reason));
                    }
                }
            }
        }
    }

    /// An intent moved the view: the toast, the spark on the tab, the dwell.
    fn agent_moved(&mut self, origin: &UiOrigin, what: &str, cx: &mut Context<Self>) {
        self.agent.note_applied();
        if is_local(origin) {
            return;
        }
        let back =
            gitpoulpi_app::keymap::current().shown(gitpoulpi_app::keymap::Action::NavAgentBack);
        self.agent_toast(agent_view::shown_text(origin, what, &back), SHOWN_FOR, cx);
        let marked = self.active_path();
        self.agent.mark_tab(marked);
    }

    /// Opens (or shows) the tab of `repo`; `false` when there is no repository there.
    pub(super) fn agent_tab(
        &mut self,
        repo: &RepoId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let path = PathBuf::from(&repo.0);
        let here = self
            .active_path()
            .is_some_and(|a| gitpoulpi_session::same_repo_path(&a, &path));
        if here {
            return true;
        }
        self.open_path(&path, window, cx);
        self.active_path()
            .is_some_and(|a| gitpoulpi_session::same_repo_path(&a, &path))
    }

    fn apply_agent_intent(
        &mut self,
        intent: &UiIntent,
        origin: &UiOrigin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        // The view an intent opens over the one before it: an overlay it opened earlier gives way.
        if !matches!(intent, UiIntent::Back) {
            self.agent_close_overlay(window, cx);
        }
        match intent {
            UiIntent::ShowTab { repo } => {
                if self.agent_tab(repo, window, cx) {
                    Applied::Done
                } else {
                    not_found(msg::tabs::not_in_repo(&repo.0))
                }
            }
            UiIntent::ShowHome { filter } => {
                self.activate_home(window, cx);
                if let Some(filter) = filter {
                    let text = sanitize_with_limit(filter, 100);
                    self.home
                        .update(cx, |h, cx| h.set_filter(&text, window, cx));
                }
                Applied::Done
            }
            UiIntent::ShowSettings { page, setting } => {
                let view = crate::settings::open(page.map(page_of), window, cx);
                self.agent_overlay = true;
                match setting {
                    Some(key) if !view.update(cx, |v, cx| v.select_key(key, window, cx)) => {
                        not_found(key.clone())
                    }
                    _ => Applied::Done,
                }
            }
            UiIntent::ShowPalette { query } => {
                let state = crate::commands::context::window_state_in(window, self, cx);
                let picker = crate::commands::palette::open_with_state(state, window, cx);
                let text = sanitize_with_limit(query, 100);
                picker.update(cx, |p, cx| p.set_query(&text, window, cx));
                self.agent_overlay = true;
                Applied::Done
            }
            UiIntent::ShowHelp { topic } => {
                let view = crate::help::open(window, cx);
                if let Some(topic) = topic {
                    let text = sanitize_with_limit(topic, 100);
                    view.update(cx, |v, cx| v.set_filter(&text, window, cx));
                }
                self.agent_overlay = true;
                Applied::Done
            }
            UiIntent::Back => self.agent_apply_back(window, cx),
            UiIntent::ShowCommit {
                repo,
                commit,
                also,
                files,
                focus,
            } => {
                if !self.agent_tab(repo, window, cx) {
                    return not_found(msg::tabs::not_in_repo(&repo.0));
                }
                let note = (!also.is_empty())
                    .then(|| en(|| msg::agent_reason::others_not_in_log(also.len() as u64)));
                self.agent_start_reveal(*commit, note, false, (*files, *focus), window, cx)
            }
            UiIntent::ShowRef { repo, name } => {
                if !self.agent_tab(repo, window, cx) {
                    return not_found(msg::tabs::not_in_repo(&repo.0));
                }
                let Some(ws) = self.active_workspace() else {
                    return not_found(en(|| msg::agent_reason::REFS_NOT_LOADED.get().to_string()));
                };
                let found = ws.update(cx, |w, cx| w.agent_select_ref(name, cx));
                match found {
                    Some(oid) => {
                        self.agent_start_reveal(oid, None, true, (false, None), window, cx)
                    }
                    None => not_found(en(|| msg::agent_reason::no_ref_named(name))),
                }
            }
            UiIntent::ShowWip { repo, .. } => {
                if !self.agent_tab(repo, window, cx) {
                    return not_found(msg::tabs::not_in_repo(&repo.0));
                }
                if let Some(ws) = self.active_workspace() {
                    ws.update(cx, |w, cx| w.agent_show_log(window, cx));
                }
                self.agent_wip(intent, window, cx)
            }
            UiIntent::ShowSearch { repo, query } => self.agent_search(repo, query, window, cx),
            UiIntent::ShowHosting { repo, .. } => {
                if let Some(ws) = self
                    .agent_tab(repo, window, cx)
                    .then(|| self.active_workspace())
                    .flatten()
                {
                    ws.update(cx, |w, cx| w.agent_show_log(window, cx));
                }
                self.agent_hosting(intent, window, cx)
            }
            UiIntent::ShowDiff { repo, .. } => {
                if !self.agent_tab(repo, window, cx) {
                    return not_found(msg::tabs::not_in_repo(&repo.0));
                }
                self.agent_start_diff(intent, window, cx)
            }
            UiIntent::ShowConflict { repo, .. } => {
                if !self.agent_tab(repo, window, cx) {
                    return not_found(msg::tabs::not_in_repo(&repo.0));
                }
                self.agent_start_conflict(intent, window, cx)
            }
            UiIntent::Highlight { range, scroll } => {
                self.agent_highlight(*range, *scroll, window, cx)
            }
            UiIntent::ShowFile {
                repo,
                path,
                at,
                mode,
                ..
            } => {
                if !self.agent_tab(repo, window, cx) {
                    return not_found(msg::tabs::not_in_repo(&repo.0));
                }
                self.agent_show_file(intent, path, *at, *mode, window, cx)
            }
            UiIntent::Propose { repo, id, proposal } => {
                if !self.agent_tab(repo, window, cx) {
                    return not_found(msg::tabs::not_in_repo(&repo.0));
                }
                self.agent_apply_propose(id, proposal, origin, window, cx)
            }
            // A toast is answered before it gets here.
            UiIntent::Notify { .. } => refused_unsupported(),
        }
    }

    fn agent_show_file(
        &mut self,
        intent: &UiIntent,
        path: &str,
        at: FileAt,
        mode: FileMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        use crate::panels::file_views::insight::Mode;
        let Some(ws) = self.active_workspace() else {
            return refused_unsupported();
        };
        let head = ws.read(cx).agent_head(cx);
        let (rev, worktree, staged) = match at {
            FileAt::Rev(oid) => (Some(oid), false, false),
            FileAt::Worktree => (head, true, false),
            FileAt::Index => (head, false, true),
        };
        let Some(rev) = rev else {
            return not_found(en(|| msg::agent_reason::TREE_NOT_LOADED.get().to_string()));
        };
        let mode = match mode {
            FileMode::Content => Mode::File,
            FileMode::Blame => Mode::Blame,
            FileMode::History => {
                // The History walks from HEAD with the asked commit's row selected once it has loaded.
                let want = match at {
                    FileAt::Rev(oid) => Some(oid),
                    _ => None,
                };
                let at = head.unwrap_or(gitpoulpi_core::domain::Oid([0; 20]));
                ws.update(cx, |w, cx| {
                    w.open_history(PathBuf::from(path), at, want, window, cx)
                });
                return Applied::Done;
            }
        };
        let target = crate::app::workspace::FileTarget {
            path: PathBuf::from(path),
            at: rev,
            worktree,
            staged,
        };
        ws.update(cx, |w, cx| w.agent_open_file(target, mode, window, cx));
        let placed = matches!(
            intent,
            UiIntent::ShowFile { line, column, highlight, .. }
                if line.is_some() || column.is_some() || highlight.is_some()
        );
        if placed {
            self.agent_start_file_look(intent, window, cx)
        } else {
            Applied::Done
        }
    }

    // ---- a commit on its way to the Log ------------------------------------------------------------------

    fn agent_start_reveal(
        &mut self,
        oid: Oid,
        note: Option<String>,
        moved: bool,
        extras: (bool, Option<gitpoulpi_ipc::ui::PaneId>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let reveal = Box::new(Reveal {
            files: extras.0,
            focus: extras.1,
            selected: false,
            id: None,
            origin: local_origin(),
            what: String::new(),
            oid,
            moved,
            note,
            pushed: false,
            until: Instant::now() + REVEAL_FOR,
        });
        let Some(ws) = self.active_workspace() else {
            return refused_unsupported();
        };
        ws.update(cx, |w, cx| w.agent_show_log(window, cx));
        self.agent_step(reveal, &ws, window, cx)
    }

    /// One look at the Log: select the commit, give up, or ask for more.
    fn agent_step(
        &mut self,
        mut reveal: Box<Reveal>,
        ws: &gpui_kit::Entity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let step = if reveal.selected {
            CommitStep::Selected
        } else {
            ws.update(cx, |w, cx| w.agent_commit_step(reveal.oid, cx))
        };
        match step {
            CommitStep::Selected => {
                reveal.selected = true;
                let (oid, files, focus) = (reveal.oid, reveal.files, reveal.focus);
                let reached = ws.update(cx, |w, cx| {
                    w.agent_commit_extras(oid, files, focus, window, cx)
                });
                if !reached {
                    return if Instant::now() < reveal.until {
                        Applied::Waiting(reveal)
                    } else {
                        Applied::Partial(en(|| {
                            msg::agent_reason::LOG_COMMIT_TIMEOUT.get().to_string()
                        }))
                    };
                }
                match reveal.note.take() {
                    Some(note) => Applied::Partial(note),
                    None => Applied::Done,
                }
            }
            CommitStep::Waiting if Instant::now() < reveal.until => Applied::Waiting(reveal),
            CommitStep::Waiting => {
                let why = en(|| msg::agent_reason::LOG_COMMIT_TIMEOUT.get().to_string());
                if reveal.moved {
                    Applied::Partial(why)
                } else {
                    not_found(why)
                }
            }
            CommitStep::Missing => {
                let why = en(|| msg::agent_reason::LOG_COMMIT_TIMEOUT.get().to_string());
                if reveal.moved {
                    Applied::Partial(why)
                } else {
                    not_found(why)
                }
            }
        }
    }

    /// Ticks a commit still on its way (a tab just opened has no Log yet, a page is out).
    fn agent_reveal_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reveal) = self.agent_reveal.take() else {
            return;
        };
        // The user took over: a key or a click since it started ends it.
        let started = reveal.until - REVEAL_FOR;
        if self.agent.input_since(started) && !is_local(&reveal.origin) {
            if let Some(id) = reveal.id {
                self.report_outcome(
                    id,
                    UiOutcome::refused(en(|| msg::agent_reason::USER_TOOK_OVER.get().to_string())),
                );
            }
            if reveal.pushed {
                self.agent.pop_snapshot();
            }
            return;
        }
        let Some(ws) = self.active_workspace() else {
            return;
        };
        let (id, origin, what, pushed) = (
            reveal.id,
            reveal.origin.clone(),
            reveal.what.clone(),
            reveal.pushed,
        );
        let result = self.agent_step(reveal, &ws, window, cx);
        if let Applied::Waiting(mut again) = result {
            again.id = id;
            again.origin = origin;
            again.what = what;
            again.pushed = pushed;
            self.agent_reveal = Some(again);
            return;
        }
        self.conclude_agent_intent(id, &origin, &what, pushed, result, window, cx);
    }

    // ---- Back --------------------------------------------------------------------------------------------

    fn agent_apply_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Applied {
        let Some(snapshot) = self.agent.pop_snapshot() else {
            return Applied::Not(Box::new(UiOutcome::refused(en(|| {
                msg::agent_reason::NOTHING_TO_GO_BACK.get().to_string()
            }))));
        };
        self.agent_close_overlay(window, cx);
        match snapshot.tab {
            None => self.activate_home(window, cx),
            Some(path) => {
                let Some(i) = self.index_of(&path) else {
                    return not_found(en(|| msg::agent_reason::TAB_GONE.get().to_string()));
                };
                self.activate(Which::Repo(i), window, cx);
                if let (Some(oid), Some(ws)) = (snapshot.commit, self.workspace_at(i)) {
                    ws.update(cx, |w, cx| {
                        w.agent_show_log(window, cx);
                        w.agent_commit_step(oid, cx)
                    });
                } else if let Some(ws) = self.workspace_at(i) {
                    ws.update(cx, |w, cx| w.agent_show_log(window, cx));
                }
            }
        }
        Applied::Done
    }

    /// Closes the Settings, Help or palette an intent opened (never a form the user is filling in).
    fn agent_close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.agent_overlay) {
            return;
        }
        if crate::settings::current(cx).is_some() {
            crate::settings::close(window, cx);
        } else if window.has_active_dialog(cx) || crate::commands::picker::current(cx).is_some() {
            window.close_dialog(cx);
        }
    }

    // ---- the chip ----------------------------------------------------------------------------------------

    /// The strip under the menu bar offering a view an agent asked to show: its sentence, a Show button and
    /// a cross. Both have keys (`Ctrl+N Enter`, `Ctrl+N Backspace`, Esc) and palette rows.
    pub(crate) fn agent_chip(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let text = self.agent_chip_text()?;
        let skin = cx.global::<Skin>().clone();
        let button = |id: &'static str, label: String, accent: bool| {
            div()
                .id(id)
                .flex_none()
                .px(zpx(10.0))
                .h(zpx(22.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .cursor_pointer()
                .text_xs()
                .when(accent, |d| d.bg(skin.accent).text_color(skin.on_button))
                .when(!accent, |d| {
                    d.border_1()
                        .border_color(skin.border)
                        .hover(|h| h.bg(skin.hover))
                })
                .child(label)
        };
        Some(
            h_flex()
                .id("agent-chip")
                .flex_none()
                .min_h(zpx(30.0))
                .px(zpx(10.0))
                .gap(zpx(8.0))
                .items_center()
                .border_b_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.accent)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("{} {text}", agent_view::SPARK)),
                )
                .child(
                    button("agent-show", msg::keys_page::SHOW.get().to_string(), true)
                        .on_click(cx.listener(|this, _, window, cx| this.agent_show(window, cx))),
                )
                .child(
                    button(
                        "agent-dismiss",
                        format!("\u{2715} {}", msg::ui_intent::BUTTON_DISMISS.get()),
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.agent_dismiss(cx))),
                )
                .into_any_element(),
        )
    }
}
