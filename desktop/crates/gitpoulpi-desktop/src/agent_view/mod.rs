//! The desktop window as a *viewer* for an external agent's view intents (`gitpoulpi ui ...`, the MCP `ui_*`
//! tools), the way the terminal UI is (`gitpoulpi_link::ui_viewer`, whose neutral types and constants this
//! uses). The terminal UI's `ui_viewer.rs` and `agent_look.rs` are the reference for the behaviour.
//!
//! Two halves, joined by the link's [`UiBridge`] (one per link, held in its activity):
//!
//! - the link side is shared code: it sends this window's presence and the answers, and drops what the
//!   daemon pushes into the bridge's inbox;
//! - this side ([`AgentView`], owned by the [`Shell`](crate::app::Shell)): the pure policy (what is deferred
//!   to the chip, what is superseded or stale, the dwell between two applied intents), the chip and the Back
//!   stack. Applying an intent to the window is `app/tabs/agent.rs`.
//!
//! One link carries the whole window: the Home link, which lives as long as the window and belongs to no
//! repository, so a tab switch never re-attaches. Nothing here can mutate a repository.

pub mod proposal;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::{Oid, RepoId, UiControl};
use gitpoulpi_i18n::msg::ui_intent as msg;
use gitpoulpi_ipc::ui::{
    sanitize_display, DeferReason, Proposal, ProposalStatus, UiIntent, UiOrigin, ViewerInfo,
};
use gitpoulpi_link::ui_viewer::{is_local, Queued, Wishes, CHIP_FOR, DWELL, RECENT_INPUT};

/// The mark of an agent in the chip and the toasts (the terminal UI's `AI_SPARK`).
pub const SPARK: &str = "\u{2726}";

static RAISE: AtomicBool = AtomicBool::new(false);

/// A launcher click asks the window to come to the front (the link's thread, from the daemon's request).
/// The window takes it on its next tick.
pub fn request_raise() {
    RAISE.store(true, Ordering::SeqCst);
    gitpoulpi_link::redraw::poke();
}

/// Whether a raise was asked since the last call (once).
pub fn take_raise_request() -> bool {
    RAISE.swap(false, Ordering::SeqCst)
}

/// How many views Back can go through.
const BACK_DEPTH: usize = 20;

/// A deferred intent offered on the chip.
pub struct Chip {
    pub what: String,
    pub client: String,
    pub intent: UiIntent,
    pub origin: UiOrigin,
    pub at: Instant,
}

/// Where a view was, for Back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The repository tab on screen (`None`: the Home).
    pub tab: Option<PathBuf>,
    /// The commit the Log had selected.
    pub commit: Option<Oid>,
}

/// What the window knows about the agent view, apart from what the link keeps.
pub struct AgentView {
    allowed: bool,
    focused: Option<bool>,
    /// The presence last handed to the link (and the bridge it went to), so an unchanged one is not sent again.
    published: Option<(u64, ViewerInfo)>,
    chip: Option<Chip>,
    queue: Vec<Queued>,
    last_input: Option<Instant>,
    last_applied: Option<Instant>,
    wishes: Wishes,
    back: Vec<Snapshot>,
    /// The tab an agent last moved, marked with a spark until the user's next key or click.
    marked: Option<PathBuf>,
    /// The agent's proposals and what the user decided (`ui state`'s `proposals`).
    pub proposals: proposal::Proposals,
}

impl AgentView {
    /// `allowed`: `desktop.ui.allow_agent_view_control`. Off, this window never attaches, so the daemon finds
    /// no viewer to route to.
    pub fn new(allowed: bool) -> Self {
        Self {
            allowed,
            focused: None,
            published: None,
            chip: None,
            queue: Vec::new(),
            last_input: None,
            last_applied: None,
            wishes: Wishes::default(),
            back: Vec::new(),
            marked: None,
            proposals: proposal::Proposals::default(),
        }
    }

    pub fn allowed(&self) -> bool {
        self.allowed
    }

    pub fn set_allowed(&mut self, allowed: bool) {
        self.allowed = allowed;
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = Some(focused);
    }

    pub fn focused(&self) -> Option<bool> {
        self.focused
    }

    /// A key or a click: the deferral policy's "the user is in the middle of something", and the end of the
    /// spark on a tab.
    pub fn note_input(&mut self) {
        self.last_input = Some(Instant::now());
        self.marked = None;
    }

    pub fn recent_input(&self) -> bool {
        self.last_input
            .is_some_and(|at| at.elapsed() < RECENT_INPUT)
    }

    /// Whether the user pressed a key or clicked since `at`.
    pub fn input_since(&self, at: Instant) -> bool {
        self.last_input.is_some_and(|input| input > at)
    }

    pub fn note_applied(&mut self) {
        self.last_applied = Some(Instant::now());
    }

    /// Time left before another intent may be applied.
    pub fn dwell_left(&self) -> Option<Duration> {
        let at = self.last_applied?;
        DWELL.checked_sub(at.elapsed()).filter(|d| !d.is_zero())
    }

    // ---- presence ----------------------------------------------------------------------------------------

    /// The presence to send, `None` when it is the one the bridge `serial` already has (or this window may not
    /// be driven). The caller hands it to the bridge.
    pub fn presence_to_publish(
        &mut self,
        serial: u64,
        active: Option<RepoId>,
        tabs: Vec<RepoId>,
    ) -> Option<ViewerInfo> {
        if !self.allowed {
            return None;
        }
        let info = ViewerInfo {
            id: gitpoulpi_link::ui_viewer::viewer_id().clone(),
            pid: std::process::id(),
            active_repo: active,
            tabs,
            focused: self.focused,
            agent_control: self.allowed,
            last_focus_at: None,
        };
        if self.published.as_ref() == Some(&(serial, info.clone())) {
            return None;
        }
        self.published = Some((serial, info.clone()));
        Some(info)
    }

    /// Whether this window's presence reached the daemon on the link of `serial`: only then are answers
    /// accepted (the daemon takes a report from the connection that attached).
    pub fn is_attached(&self, serial: u64) -> bool {
        self.published.as_ref().is_some_and(|(s, _)| *s == serial)
    }

    // ---- the queue ---------------------------------------------------------------------------------------

    pub fn push(&mut self, queued: Queued) {
        self.queue.push(queued);
    }

    /// Everything that arrived since the last tick.
    pub fn take_queue(&mut self) -> Vec<Queued> {
        std::mem::take(&mut self.queue)
    }

    /// Puts an intent back to wait out the dwell.
    pub fn hold(&mut self, held: Queued) {
        self.queue.push(held);
    }

    pub fn queued(&self) -> bool {
        !self.queue.is_empty()
    }

    // ---- the chip ----------------------------------------------------------------------------------------

    pub fn chip(&self) -> Option<&Chip> {
        self.chip.as_ref()
    }

    pub fn has_pending(&self) -> bool {
        self.chip.is_some()
    }

    /// Offers `intent` on the chip instead of applying it (a newer offer replaces the older one).
    pub fn offer(&mut self, intent: UiIntent, origin: UiOrigin) {
        // A proposal the chip held is replaced: it expires.
        self.drop_chip_as(ProposalStatus::Expired);
        let client = sanitize_display(&origin.client);
        if let UiIntent::Propose { id, proposal, .. } = &intent {
            self.proposals
                .record(id, proposal.kind(), &client, ProposalStatus::Offered);
        }
        self.chip = Some(Chip {
            what: describe(&intent),
            client,
            intent,
            origin,
            at: Instant::now(),
        });
    }

    /// Drops the chip (the user's choice: a proposal on it is rejected); whether there was one.
    pub fn drop_chip(&mut self) -> bool {
        self.drop_chip_as(ProposalStatus::Rejected)
    }

    /// Removes the chip; a proposal on it is settled with `status`.
    fn drop_chip_as(&mut self, status: ProposalStatus) -> bool {
        match self.chip.take() {
            Some(Chip {
                intent: UiIntent::Propose { id, .. },
                ..
            }) => {
                self.proposals.settle(&id, status);
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    /// Drops a chip that waited longer than [`CHIP_FOR`]; whether it did.
    pub fn expire_chip(&mut self) -> bool {
        if self
            .chip
            .as_ref()
            .is_some_and(|c| c.at.elapsed() > CHIP_FOR)
        {
            self.drop_chip_as(ProposalStatus::Expired);
            return true;
        }
        false
    }

    // ---- what the user chose -----------------------------------------------------------------------------

    /// The user chose to show the offered view (the chip's button, `Ctrl+N Enter`, the palette).
    pub fn accept_pending(&mut self) -> bool {
        if self.chip.is_some() {
            self.wishes.accept = true;
            return true;
        }
        false
    }

    /// The user chose Back (`Ctrl+N Backspace`, the palette).
    pub fn request_back(&mut self) {
        self.wishes.back = true;
    }

    /// The user chose to go to `intent`'s view (a local choice, applied like an intent but not announced).
    pub fn go(&mut self, intent: UiIntent) {
        self.wishes.go = Some(intent);
    }

    pub fn take_back_request(&mut self) -> bool {
        std::mem::take(&mut self.wishes.back)
    }

    pub fn take_go(&mut self) -> Option<UiIntent> {
        self.wishes.go.take()
    }

    /// The intent the user accepted from the chip, with who offered it.
    pub fn take_accepted(&mut self) -> Option<(UiIntent, UiOrigin)> {
        if !std::mem::take(&mut self.wishes.accept) {
            return None;
        }
        self.chip.take().map(|c| (c.intent, c.origin))
    }

    // ---- Back --------------------------------------------------------------------------------------------

    pub fn push_snapshot(&mut self, snapshot: Snapshot) {
        self.back.push(snapshot);
        let extra = self.back.len().saturating_sub(BACK_DEPTH);
        self.back.drain(..extra);
    }

    pub fn pop_snapshot(&mut self) -> Option<Snapshot> {
        self.back.pop()
    }

    /// How many views Back can go through.
    pub fn depth(&self) -> usize {
        self.back.len()
    }

    // ---- the spark on a tab ------------------------------------------------------------------------------

    pub fn mark_tab(&mut self, path: Option<PathBuf>) {
        self.marked = path;
    }

    pub fn marked_tab(&self) -> Option<&PathBuf> {
        self.marked.as_ref()
    }

    // ---- time --------------------------------------------------------------------------------------------

    /// When something time-driven becomes due: the chip expiring, an intent waiting out the dwell.
    pub fn next_deadline(&self) -> Option<Instant> {
        let chip = self.chip.as_ref().map(|c| c.at + CHIP_FOR);
        let dwell = (!self.queue.is_empty())
            .then(|| self.last_applied.map(|at| at + DWELL))
            .flatten();
        [chip, dwell].into_iter().flatten().min()
    }
}

/// Why an intent from `origin` must wait for the user instead of moving the view now.
pub fn defer_reason(
    view: &AgentView,
    intent: &UiIntent,
    origin: &UiOrigin,
    typing: bool,
    busy: bool,
) -> Option<DeferReason> {
    if is_local(origin) {
        // The user's own command (`gitpoulpi --add`): never "ask", and only a form being filled in holds it
        // back (the chip then offers it).
        typing.then_some(DeferReason::InputBusy)
    } else if origin.control == UiControl::Ask {
        Some(DeferReason::Ask)
    } else if matches!(intent, UiIntent::Back) {
        // Undoing the agent's own change: only typing holds it back.
        typing.then_some(DeferReason::InputBusy)
    } else if busy {
        Some(DeferReason::InputBusy)
    } else if view.recent_input() {
        Some(DeferReason::RecentInput)
    } else {
        None
    }
}

/// What the chip and the toast call an intent.
pub fn describe(intent: &UiIntent) -> String {
    match intent {
        UiIntent::ShowTab { repo } => {
            let name = std::path::Path::new(&repo.0)
                .file_name()
                .map_or_else(|| repo.0.clone(), |n| n.to_string_lossy().into_owned());
            msg::tab(name)
        }
        UiIntent::ShowHome { filter: Some(f) } => msg::home_filter(f),
        UiIntent::ShowHome { filter: None } => msg::HOME.get().into(),
        UiIntent::ShowSettings { page, setting } => {
            let page = page.as_ref().map(|page| {
                serde_json::to_value(page)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default()
            });
            match (page, setting) {
                (Some(page), Some(setting)) => msg::settings_page_setting(page, setting),
                (Some(page), None) => msg::settings_page(page),
                (None, Some(setting)) => msg::settings_setting(setting),
                (None, None) => msg::SETTINGS.get().into(),
            }
        }
        UiIntent::ShowPalette { query } if query.is_empty() => msg::PALETTE.get().into(),
        UiIntent::ShowPalette { query } => msg::palette_query(query),
        UiIntent::ShowHelp { .. } => msg::HELP.get().into(),
        UiIntent::Back => msg::BACK.get().into(),
        UiIntent::ShowCommit { commit, .. } => {
            msg::commit(commit.to_string().chars().take(8).collect::<String>())
        }
        UiIntent::ShowRef { name, .. } => msg::ref_name(name),
        UiIntent::ShowSearch { query, .. } => msg::search(query),
        UiIntent::ShowHosting {
            item: gitpoulpi_ipc::ui::HostingItem::Pr(n),
            ..
        } => msg::pull_request(n),
        UiIntent::ShowHosting {
            item: gitpoulpi_ipc::ui::HostingItem::Issue(n),
            ..
        } => msg::issue(n),
        UiIntent::ShowWip { path: Some(p), .. } => msg::wip_path(p),
        UiIntent::ShowWip { .. } => msg::WIP.get().into(),
        UiIntent::ShowConflict { path, .. } => msg::conflicts(path),
        UiIntent::Propose { proposal, .. } => describe_proposal(proposal, None),
        other => other.kind().trim_start_matches("show_").replace('_', " "),
    }
}

/// What the chip and the banner call a proposal. `sequence` is the name of the sequence a run proposal
/// names, when the window knows it (else its id).
pub fn describe_proposal(proposal: &Proposal, sequence: Option<&str>) -> String {
    let short = |oid: &Oid| oid.to_string().chars().take(8).collect::<String>();
    match proposal {
        Proposal::ConflictResolution { path, .. } => msg::prop_resolution(path),
        Proposal::Reword { commit, .. } => msg::prop_reword(short(commit)),
        Proposal::SplitCommit { commit, .. } => msg::prop_split(short(commit)),
        Proposal::Rewrite { recipe } => msg::prop_rewrite(recipe.rules.len() as u64),
        Proposal::CommitMessage { .. } => msg::PROP_COMMIT_MESSAGE.get().into(),
        Proposal::Branch { name, start_point } => msg::prop_branch(name, short(start_point)),
        Proposal::Tag { name, target, .. } => msg::prop_tag(name, short(target)),
        Proposal::SequenceRun { id } => msg::prop_sequence(sequence.unwrap_or(id)),
    }
}

/// The chip's sentence: who wants to show (or proposes) what, and how to accept it. `accept` is the key
/// chord.
pub fn chip_text(chip: &Chip, accept: &str) -> String {
    if matches!(chip.intent, UiIntent::Propose { .. }) {
        msg::chip_propose(&chip.client, &chip.what, accept)
    } else {
        msg::chip_show(&chip.client, &chip.what, accept)
    }
}

/// The toast of an applied intent. `back` is the chord that goes back.
pub fn shown_text(origin: &UiOrigin, what: &str, back: &str) -> String {
    format!(
        "{SPARK} {}",
        msg::shown(sanitize_display(&origin.client), what, back)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::UiControl;

    fn origin(control: UiControl) -> UiOrigin {
        UiOrigin {
            client: "claude-code".into(),
            label: None,
            control,
        }
    }

    fn show_tab() -> UiIntent {
        UiIntent::ShowTab {
            repo: RepoId("/work/alpha".into()),
        }
    }

    #[test]
    fn ask_mode_busy_and_recent_input_defer_in_that_order_and_a_quiet_window_applies() {
        let mut view = AgentView::new(true);
        let auto = origin(UiControl::Auto);
        assert_eq!(defer_reason(&view, &show_tab(), &auto, false, false), None);
        assert_eq!(
            defer_reason(&view, &show_tab(), &origin(UiControl::Ask), false, false),
            Some(DeferReason::Ask)
        );
        assert_eq!(
            defer_reason(&view, &show_tab(), &auto, false, true),
            Some(DeferReason::InputBusy)
        );
        view.note_input();
        assert_eq!(
            defer_reason(&view, &show_tab(), &auto, false, false),
            Some(DeferReason::RecentInput)
        );
    }

    #[test]
    fn back_and_the_users_own_commands_wait_only_for_typing() {
        let mut view = AgentView::new(true);
        view.note_input();
        let auto = origin(UiControl::Auto);
        assert_eq!(
            defer_reason(&view, &UiIntent::Back, &auto, false, true),
            None
        );
        assert_eq!(
            defer_reason(&view, &UiIntent::Back, &auto, true, true),
            Some(DeferReason::InputBusy)
        );
        let local = gitpoulpi_link::ui_viewer::local_origin();
        assert_eq!(defer_reason(&view, &show_tab(), &local, false, true), None);
        assert_eq!(
            defer_reason(&view, &show_tab(), &local, true, true),
            Some(DeferReason::InputBusy)
        );
    }

    #[test]
    fn the_chip_is_accepted_once_and_a_newer_offer_replaces_it() {
        let mut view = AgentView::new(true);
        assert!(!view.accept_pending());
        view.offer(show_tab(), origin(UiControl::Ask));
        view.offer(UiIntent::ShowHome { filter: None }, origin(UiControl::Ask));
        assert!(view.has_pending());
        assert!(view.accept_pending());
        let (intent, _) = view.take_accepted().expect("accepted");
        assert_eq!(intent, UiIntent::ShowHome { filter: None });
        assert!(!view.has_pending());
        assert!(view.take_accepted().is_none());
    }

    #[test]
    fn dismissing_drops_the_chip_and_back_keeps_the_newest_views() {
        let mut view = AgentView::new(true);
        view.offer(show_tab(), origin(UiControl::Ask));
        assert!(view.drop_chip());
        assert!(!view.drop_chip());
        for i in 0..30 {
            view.push_snapshot(Snapshot {
                tab: Some(PathBuf::from(format!("/r{i}"))),
                commit: None,
            });
        }
        assert_eq!(view.depth(), BACK_DEPTH);
        assert_eq!(
            view.pop_snapshot().and_then(|s| s.tab),
            Some(PathBuf::from("/r29"))
        );
    }

    #[test]
    fn presence_is_sent_once_per_link_and_never_when_the_user_turned_control_off() {
        let mut view = AgentView::new(true);
        let repo = RepoId("/work/alpha".into());
        let first = view.presence_to_publish(7, Some(repo.clone()), vec![repo.clone()]);
        assert!(first.is_some());
        assert!(view.is_attached(7) && !view.is_attached(8));
        assert!(view
            .presence_to_publish(7, Some(repo.clone()), vec![repo.clone()])
            .is_none());
        // A tab opened: the presence changed.
        assert!(view
            .presence_to_publish(
                7,
                Some(repo.clone()),
                vec![repo.clone(), RepoId("/b".into())]
            )
            .is_some());
        let mut off = AgentView::new(false);
        assert!(off.presence_to_publish(7, Some(repo), vec![]).is_none());
        assert!(!off.is_attached(7));
    }

    #[test]
    fn what_the_chip_calls_an_intent_names_the_tab_and_the_commit() {
        assert!(describe(&show_tab()).contains("alpha"));
        let oid = Oid([0x01; 20]);
        let text = describe(&UiIntent::ShowCommit {
            repo: RepoId("/r".into()),
            commit: oid,
            also: vec![],
            files: false,
            focus: None,
        });
        assert!(text.contains("01010101"), "{text}");
    }
}
