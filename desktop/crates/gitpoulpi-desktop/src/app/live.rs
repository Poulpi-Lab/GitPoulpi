//! Live updates and the write path of the window.
//!
//! The link's thread wakes the link's [`crate::daemon::DesktopHost`] whenever it queued something. A
//! task on the window's foreground executor waits for that wake ([`Workspace::start_pump`]), takes what
//! the link has ([`gitpoulpi_link::DaemonLink::drain`]) and applies it: a refresh the daemon pushed
//! because *any* client changed the repository reloads only the panels its [`RefreshSummary`] says
//! changed (the Log, the Refs sidebar, the working tree), the undo journal moving redraws the toolbar,
//! and failures and messages of actions go to the status line (`commands::status`, the one message
//! channel). Nothing here polls: no wake, no work.

use gitpoulpi_core::domain::OperationState;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::{LinkEvent, RefreshSummary};
use gpui_kit::Context;
use std::time::{Duration, Instant};

use super::workspace::Workspace;
use crate::commands::status::{self, Notice};
use crate::daemon::host::rejection_line;
use crate::daemon::transfer::Transfer;

/// What the window remembers between two wakes.
#[derive(Default)]
pub struct LiveState {
    /// Something reached the status line since the last transfer started (so a late "started" line
    /// does not overwrite a result that already arrived).
    settled: bool,
    /// Refreshes applied to the panels (a Log reload when it has loaded), for the sequence run and tests.
    pub refreshes: u64,
    /// The link's pending-refs generation the shown refs were built at (`general.optimistic_display`).
    pending_refs_seen: u64,
    /// The last action error the status line showed, for the line that says a change shown in advance
    /// was taken back.
    last_action_error: Option<(String, Instant)>,
    /// A ref action shown in advance that failed, waiting for its error to say both on the status line.
    rolled_back_ref: Option<(String, Instant)>,
    /// The refresh breakdown of the outcome applied last (`log.git_timings`), with when it was applied,
    /// and whether it waits for the Log's reload: written to the Activity Log once a frame shows it.
    refresh_trace: Option<(Box<gitpoulpi_link::RefreshTrace>, Instant, bool)>,
    /// A traced refresh the panels show now: finished when the next frame is drawn.
    trace_due: Option<(Box<gitpoulpi_link::RefreshTrace>, Instant)>,
}

/// Everything one wake took out of the link.
#[derive(Default)]
pub(super) struct Drained {
    /// What the refreshes since the last wake changed, all of them together.
    changed: Option<RefreshSummary>,
    /// The merge, cherry-pick, revert or rebase in progress as the newest refresh read it (`None`
    /// inside: nothing is in progress). Absent when no refresh arrived or the read failed.
    operation: Option<Option<OperationState>>,
    /// The index lock as the newest refresh read it, and whether the auto-stash record may have changed.
    index_lock: Option<Option<gitpoulpi_core::domain::IndexLock>>,
    pending_stash: bool,
    errors: Vec<String>,
    messages: Vec<String>,
    failure: Option<String>,
    /// Another frontend hid, showed or soloed refs.
    visibility: bool,
    /// Local changes are in the way of an action and auto-stash is `ask`.
    autostash: Vec<gitpoulpi_link::AutoStashNeeded>,
    /// Pushes the remote refused: the question (pull first, force push, cancel) is asked once.
    rejected: Vec<gitpoulpi_link::PushRejectedNotice>,
    /// Undos and redos the daemon found risky.
    undo_confirms: Vec<gitpoulpi_link::undo_ui::PendingConfirm>,
    /// The newest LFS snapshot a refresh carried.
    lfs: Option<gitpoulpi_link::lfs_ui::LfsSnapshot>,
    /// The merge view's answers (`views.rs`), and the conflicted files of the newest refresh.
    merges: Vec<gitpoulpi_link::MergeReply>,
    conflicts: Option<Vec<gitpoulpi_core::domain::ConflictEntry>>,
    /// The File History, File View, Blame and image reads the link answered (`file_views.rs`).
    insights: Vec<gitpoulpi_link::FileInsightOutcome>,
    /// The diffs the link answered for the File History's selection.
    history_diffs: Vec<gitpoulpi_link::WorkingDiffOutcome>,
    /// The newest generation a refresh that read the refs started at: the ref actions shown in advance
    /// that were answered before it are real now (`DaemonLink::confirm_pending_refs`).
    confirm_refs: Option<u64>,
    /// The refresh breakdown the newest traced outcome carried (`log.git_timings`).
    trace: Option<Box<gitpoulpi_link::RefreshTrace>>,
    /// Issues and requests another window or session wrote to (`take_hosting_changes`).
    hosting: Vec<gitpoulpi_ipc::HostingChangeArgs>,
    /// The link's first refresh, as the Log and the Refs pane take their first load from it.
    first: Option<
        Box<(
            crate::panels::log::FirstLoad,
            crate::panels::refs::FirstRefs,
        )>,
    >,
    /// A refresh read the Log and what it read is the exact page (`RefreshOutcome::read_exact_log`): the
    /// page that ends a provisional first page, whether or not its commits differ from it.
    log_exact: bool,
    /// A refresh other than the open's own load landed: it ends a status message that has been showing a
    /// while (`status::clear_if_stale`).
    refreshed: bool,
}

/// How many errors and lines an inactive tab keeps: the newest ones, so the memory it holds is bounded
/// however long it stays away.
const KEEP_LINES: usize = 4;

impl Drained {
    /// Nothing is held.
    pub(super) fn is_empty(&self) -> bool {
        self.changed.is_none()
            && self.operation.is_none()
            && self.index_lock.is_none()
            && !self.pending_stash
            && self.errors.is_empty()
            && self.messages.is_empty()
            && self.failure.is_none()
            && !self.visibility
            && self.autostash.is_empty()
            && self.rejected.is_empty()
            && self.undo_confirms.is_empty()
            && self.lfs.is_none()
            && self.insights.is_empty()
            && self.history_diffs.is_empty()
            && self.confirm_refs.is_none()
            && self.trace.is_none()
            && self.first.is_none()
            && !self.log_exact
            && self.hosting.is_empty()
            && !self.refreshed
    }

    /// Folds `newer` into what is held: a part changed when it changed in either, the newest operation
    /// state and LFS snapshot win, the questions are all kept (each is asked once), the lines are cut to
    /// the newest few.
    pub(super) fn absorb(&mut self, newer: Drained) {
        self.changed = match (self.changed.take(), newer.changed) {
            (Some(a), Some(b)) => Some(both(a, b)),
            (a, b) => a.or(b),
        };
        self.operation = newer.operation.or(self.operation.take());
        self.index_lock = newer.index_lock.or(self.index_lock.take());
        self.pending_stash |= newer.pending_stash;
        self.lfs = newer.lfs.or(self.lfs.take());
        self.failure = newer.failure.or(self.failure.take());
        self.visibility |= newer.visibility;
        self.errors.extend(newer.errors);
        self.messages.extend(newer.messages);
        for lines in [&mut self.errors, &mut self.messages] {
            let extra = lines.len().saturating_sub(KEEP_LINES);
            lines.drain(..extra);
        }
        self.autostash.extend(newer.autostash);
        self.rejected.extend(newer.rejected);
        self.undo_confirms.extend(newer.undo_confirms);
        self.insights.extend(newer.insights);
        let extra = self.insights.len().saturating_sub(8);
        self.insights.drain(..extra);
        self.history_diffs.extend(newer.history_diffs);
        let extra = self.history_diffs.len().saturating_sub(4);
        self.history_diffs.drain(..extra);
        self.confirm_refs = self.confirm_refs.max(newer.confirm_refs);
        self.trace = newer.trace.or(self.trace.take());
        self.first = newer.first.or(self.first.take());
        self.log_exact |= newer.log_exact;
        self.hosting.extend(newer.hosting);
        self.refreshed |= newer.refreshed;
    }
}

/// `a` and `b` together: a part changed when it changed in either.
fn both(a: RefreshSummary, b: RefreshSummary) -> RefreshSummary {
    RefreshSummary {
        first: a.first || b.first,
        log: a.log || b.log,
        head: a.head || b.head,
        refs: a.refs || b.refs,
        working_tree: a.working_tree || b.working_tree,
        stashes: a.stashes || b.stashes,
        worktrees: a.worktrees || b.worktrees,
        submodules: a.submodules || b.submodules,
        conflicts: a.conflicts || b.conflicts,
        remotes: a.remotes || b.remotes,
        config: a.config || b.config,
        lfs: a.lfs || b.lfs,
    }
}

/// What the Log and the Refs pane are made of, taken out of the link's first refresh (the commits are moved,
/// not copied: nothing else reads them).
fn first_load_of(
    outcome: &mut gitpoulpi_link::RefreshOutcome,
) -> (
    crate::panels::log::FirstLoad,
    crate::panels::refs::FirstRefs,
) {
    let refs = outcome.refs_result.as_ref().ok().cloned();
    let remotes = outcome.remotes_result.as_ref().ok().cloned();
    let stashes = outcome.stashes_result.as_ref().ok().cloned();
    fn take<T>(r: &mut gitpoulpi_core::Result<T>) -> Option<T> {
        std::mem::replace(r, Err(gitpoulpi_core::Error::Backend(String::new()))).ok()
    }
    let submodules = outcome.submodules_result.as_ref().ok().cloned();
    let merge_names = std::sync::Arc::new(std::mem::take(&mut outcome.merge_names));
    let log = crate::panels::log::FirstLoad {
        log: take(&mut outcome.log_result),
        log_limit: outcome.log_limit,
        refs: refs.clone(),
        merge_names,
        stashes: stashes.clone(),
        status: take(&mut outcome.status_result),
        remotes: remotes.clone(),
        provisional: outcome.log_provisional,
    };
    let pane = crate::panels::refs::FirstRefs {
        refs,
        remotes,
        stashes,
        submodules,
    };
    (log, pane)
}

fn sort(events: Vec<LinkEvent>) -> Drained {
    let mut d = Drained::default();
    for event in events {
        match event {
            LinkEvent::Refreshed(mut outcome) => {
                if outcome.scope.intersects(gitpoulpi_ipc::ChangeScope::REFS) {
                    d.confirm_refs = d.confirm_refs.max(Some(outcome.generation));
                }
                if let Some(trace) = outcome.trace.take() {
                    d.trace = Some(trace);
                }
                // The banner follows the newest outcome, the first one included: it is the only
                // place the window learns an operation another frontend left stopped.
                if let Ok(state) = &outcome.operation_state_result {
                    d.operation = Some(state.clone());
                }
                if let Ok(lock) = &outcome.index_lock_result {
                    d.index_lock = Some(lock.clone());
                }
                d.pending_stash = true;
                if let Some(lfs) = &outcome.lfs {
                    d.lfs = Some(lfs.clone());
                }
                if let Ok(conflicts) = &outcome.conflicts_result {
                    d.conflicts = Some(conflicts.clone());
                }
                // The open's own load (its first outcome and the half that follows it) does not end a
                // message: anything on the status line then is the user's (the terminal UI's rule).
                if !outcome.summary.first && outcome.scope != gitpoulpi_link::FIRST_LOAD_LATER {
                    d.refreshed = true;
                }
                // Noted before the first load takes the page out of the outcome.
                if outcome.read_exact_log() {
                    d.log_exact = true;
                }
                if outcome.summary.first {
                    d.first = Some(Box::new(first_load_of(&mut outcome)));
                }
                // The first outcome only says what the panels loaded themselves just now.
                if !outcome.summary.first {
                    d.changed = Some(match d.changed {
                        Some(seen) => both(seen, outcome.summary),
                        None => outcome.summary,
                    });
                }
            }
            LinkEvent::Merge(reply) => d.merges.push(reply),
            LinkEvent::FileInsight(outcome) => d.insights.push(outcome),
            LinkEvent::WorkingDiff(outcome) => d.history_diffs.push(outcome),
            LinkEvent::ActionError(text) => d.errors.push(text),
            LinkEvent::PushRejected(notice) => d.rejected.push(notice),
            LinkEvent::UndoConfirm(confirm) => d.undo_confirms.push(confirm),
            LinkEvent::ActionMessage(text) => d.messages.push(text),
            LinkEvent::RefVisibilityChanged => d.visibility = true,
            LinkEvent::PendingAutoStashChanged | LinkEvent::PendingAutoStashGone(_) => {
                d.pending_stash = true
            }
            LinkEvent::AutoStashNeeded(needed) => d.autostash.push(needed),
            LinkEvent::Failed(why) => d.failure = Some(why),
            LinkEvent::HostingItemChanged(change) => d.hosting.push(change),
            // The journal moving is the wake itself: the toolbar asks the link when it draws. The
            // other events (auto-stash, file insight, merge, ...) have no desktop surface yet.
            _ => {}
        }
    }
    d
}

impl Workspace {
    /// Starts the task that applies what the link queues. Call once from `Workspace::new`.
    pub(super) fn start_pump(&mut self, cx: &mut Context<Self>) {
        let notifier = self.backend.notifier().clone();
        // From the start when the link already woke (it can be started before the window: `daemon::prestart`).
        let mut seen = if notifier.epoch() > 0 {
            0
        } else {
            notifier.epoch()
        };
        self._pump = Some(cx.spawn(async move |this, cx| loop {
            notifier.changed(&mut seen).await;
            if this.update(cx, |this, cx| this.on_link_wake(cx)).is_err() {
                break;
            }
        }));
        // A ref action shown in advance that the daemon answered (or refused) changes what the refs show
        // without a wake of the link's host (`redraw::poke`): checked on every poke, which costs a lock.
        let pokes = crate::hosting::wake::notifier();
        let mut seen = pokes.epoch();
        self._poke_pump = Some(cx.spawn(async move |this, cx| loop {
            pokes.changed(&mut seen).await;
            if this
                .update(cx, |this, cx| this.check_pending_refs((false, false), cx))
                .is_err()
            {
                break;
            }
        }));
    }

    pub(super) fn on_link_wake(&mut self, cx: &mut Context<Self>) {
        let mut drained = sort(self.backend.with_link(|link| link.drain()));
        // The real refs of a refresh started at this generation: the ref actions answered before it are
        // shown for real now (the panels read them again for the refresh's summary).
        if let Some(generation) = drained.confirm_refs.take() {
            self.backend
                .with_link(|link| link.confirm_pending_refs(generation));
        }
        // The first load is cheap to apply and the panels hold it either way, so a tab not on screen takes it too.
        let failed = drained.failure.is_some();
        if let Some(first) = drained.first.take() {
            self.apply_first_load(*first, cx);
        } else if failed {
            self.read_unloaded_panels(cx);
        }
        if !self.active {
            // Not on screen: take what the link queued (so it does not pile up) and keep it folded into
            // one small record. Nothing is reloaded, redrawn or asked; the tab bar learns once that news
            // is waiting.
            let first = self.deferred.is_empty();
            self.deferred.absorb(drained);
            if first && !self.deferred.is_empty() {
                cx.emit(super::workspace::TabNote::Pending);
            }
            return;
        }
        if !self.deferred.is_empty() {
            let mut held = std::mem::take(&mut self.deferred);
            held.absorb(drained);
            drained = held;
        }
        let host = self.backend.host();
        let news = host.take_news();
        // An action's error outranks its message, then what the host said, then a success; the link's
        // own failure only when nothing else spoke.
        // What an operation completed without doing (a folder it could not remove) follows the message of
        // the operation, or stands alone, as in the terminal UI. The daemon logged it already (Activity Log).
        let root = self.backend.repo_root();
        let mut warned = gitpoulpi_link::op_warnings::texts(&root);
        for text in &warned {
            host.note_warning(text.clone(), &root);
        }
        // Every message is also a line of the Activity Log's Git operations tab (the terminal UI's
        // `note_message`); the status line says the last one.
        for text in &drained.messages {
            host.note_message(text, &root);
        }
        let message = match drained.messages.into_iter().last() {
            Some(m) => Some(gitpoulpi_link::op_warnings::appended(
                m,
                std::mem::take(&mut warned),
            )),
            None if !warned.is_empty() => Some(warned.join("; ")),
            None => None,
        };
        // A refused push is the status line's plain words, as the terminal UI's `on_push_rejected` puts
        // them (no "error:" in front, not in the error style); a question about it follows.
        let refusal = drained
            .rejected
            .last()
            .map(|n| rejection_line(&n.rejection));
        if let Some(error) = refusal.as_ref().or(drained.errors.last()) {
            self.live.last_action_error = Some((error.clone(), Instant::now()));
        }
        let notice = refusal
            .map(Notice::info)
            .or_else(|| {
                drained
                    .errors
                    .into_iter()
                    .last()
                    .map(|e| Notice::error(host.claim_error(&e)))
            })
            .or_else(|| message.map(Notice::info))
            .or_else(|| news.said.into_iter().last().map(Notice::info))
            .or_else(|| {
                news.done
                    .map(|title| Notice::info(msg::desktop::finished(&title)))
            })
            .or_else(|| {
                // The link stopped: said once on the status line as the terminal UI's footer says it, and
                // by the Log for as long as it lasts (Refresh starts a fresh link).
                drained.failure.map(|reason| {
                    let line = msg::window::link_lost(&reason);
                    self.link_failure = Some(reason);
                    Notice::error(line)
                })
            });
        if let Some(n) = notice {
            self.live.settled = true;
            status::set_notice(cx, n);
        } else if drained.refreshed {
            self.end_stale_message(cx);
        }
        if let Some(state) = drained.operation {
            self.operation = state;
            let state = self.operation.clone();
            self.right.update(cx, |r, cx| r.set_operation(state, cx));
        }
        if let Some(lock) = drained.index_lock {
            self.index_lock = lock;
        }
        if drained.pending_stash {
            self.pending_stash = super::workspace::load_pending_stash(&self.backend.repo_root());
        }
        if drained.visibility {
            self.refs.update(cx, |r, cx| r.on_visibility_event(cx));
        }
        if let Some(lfs) = drained.lfs {
            self.set_lfs_snapshot(lfs, cx);
        }
        let mut reloaded = (false, false);
        if let Some(changed) = drained.changed {
            reloaded = self.apply_changes(changed, cx);
        }
        // The exact page of a first load that began with a provisional one: it replaces it even when the
        // refresh saw no change (the two pages equal) or was the first of a new link.
        if drained.log_exact && !reloaded.0 && self.log.read(cx).is_provisional() {
            self.log.update(cx, |l, cx| l.reload(cx));
            reloaded.0 = true;
        }
        if let Some(trace) = drained.trace.take() {
            self.live.refresh_trace = Some((trace, Instant::now(), reloaded.0));
            if !reloaded.0 {
                self.finish_refresh_trace_on_next_frame(cx);
            }
        }
        self.hosting_changed(std::mem::take(&mut drained.hosting), cx);
        self.check_pending_refs(reloaded, cx);
        // What became of the commit that was sent, and the stages the guard refused.
        self.right.update(cx, |r, cx| r.settle(cx));
        if !drained.autostash.is_empty() {
            self.ask_autostash(drained.autostash, cx);
        }
        if !drained.rejected.is_empty() || !drained.undo_confirms.is_empty() {
            self.ask_link_questions(drained.rejected, drained.undo_confirms, cx);
        }
        if !drained.history_diffs.is_empty() {
            self.on_history_diffs(std::mem::take(&mut drained.history_diffs), cx);
        }
        if !drained.insights.is_empty() {
            self.on_insight_news(std::mem::take(&mut drained.insights), cx);
        }
        if !drained.merges.is_empty() || drained.conflicts.is_some() {
            let (window, me) = (self.window, cx.weak_entity());
            let (merges, conflicts) = (drained.merges, drained.conflicts);
            cx.defer(move |cx| {
                let _ = window.update(cx, move |_, window, cx| {
                    let _ = me.update(cx, |ws, cx| ws.on_merge_news(merges, conflicts, window, cx));
                });
            });
        }
        let prompts = host.take_prompts();
        if !prompts.is_empty() {
            self.ask_sensitive(prompts, cx);
        }
        // A worktree removal its folder stopped (in use, or left after git let the worktree go): asked with
        // a Retry rather than left as the error line, as in the terminal UI.
        if let Some(offer) = gitpoulpi_link::worktree_retry::take(&root) {
            self.ask_worktree_retry(offer, cx);
        }
        // A refusal with proposed actions (`gitpoulpi_link::guided`): its question, or a branch delete's
        // confirmation with what the delete would lose.
        self.take_guided(cx);
        self.tick_conflict_badge(cx);
        self.tick_group_strip(cx);
        cx.notify();
    }

    /// The link's first refresh reaches the panels that wait for it: each takes its first load from it, or reads
    /// it the ordinary way when it cannot (a part failed, the Log's walk or depth differs).
    fn apply_first_load(
        &mut self,
        (log, pane): (
            crate::panels::log::FirstLoad,
            crate::panels::refs::FirstRefs,
        ),
        cx: &mut Context<Self>,
    ) {
        crate::open_trace::mark(crate::open_trace::Mark::FirstRefreshApplied);
        if !self.refs.read(cx).loaded() && !self.refs.update(cx, |r, cx| r.load_first(pane, cx)) {
            self.refs.update(cx, |r, cx| r.reload(cx));
        }
        if !self.log.read(cx).loaded() && !self.log.update(cx, |l, cx| l.load_first(log, cx)) {
            self.log.update(cx, |l, cx| l.reload(cx));
        }
    }

    /// The link stopped before its first refresh: the panels that wait for it read the ordinary way, so
    /// the failure shows where it always did.
    fn read_unloaded_panels(&mut self, cx: &mut Context<Self>) {
        if !self.refs.read(cx).loaded() {
            self.refs.update(cx, |r, cx| r.reload(cx));
        }
        if !self.log.read(cx).loaded() && !self.log.read(cx).loading() {
            self.log.update(cx, |l, cx| l.reload(cx));
        } else if self.log.read(cx).is_provisional() {
            // The link stopped with the provisional page on screen: no exact page is coming from it.
            self.log.update(cx, |l, cx| l.reload(cx));
        }
    }

    /// A refresh landed with nothing to say: the status message ends when it has been showing a while, as in
    /// the terminal UI. One still too young ends once it is old enough, unless another took its place: the
    /// terminal UI's next refresh (its file watcher and polls keep coming) does the same a moment later.
    fn end_stale_message(&mut self, cx: &mut Context<Self>) {
        let Some(wait) = status::clear_if_stale(cx) else {
            return;
        };
        let serial = status::serial(cx);
        self._stale_message = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(wait).await;
            cx.update(|cx| {
                if status::serial(cx) == serial {
                    status::clear(cx);
                }
            });
        }));
    }

    /// The questions the link raises about a refused push and a risky undo.
    fn ask_link_questions(
        &mut self,
        rejected: Vec<gitpoulpi_link::PushRejectedNotice>,
        confirms: Vec<gitpoulpi_link::undo_ui::PendingConfirm>,
        cx: &mut Context<Self>,
    ) {
        use crate::panels::activity::resolve;
        let (window, backend) = (self.window, self.backend.clone());
        let this = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = window.update(cx, move |_, window, cx| {
                let _ = this.update(cx, |ws, cx| {
                    for notice in rejected {
                        ws.ask_rejected_push(notice, window, cx);
                    }
                });
                for confirm in confirms {
                    resolve::ask_undo_confirm(confirm, backend.clone(), window, cx);
                }
            });
        });
    }

    /// The ref actions shown in advance (`general.optimistic_display`): when the link's pending set moved
    /// the Log and the Refs sidebar build their shown refs again from the real ones, unless they reload
    /// anyway (`reloaded`: the Log, the Refs sidebar), and a change taken back is said on the status line.
    pub(super) fn check_pending_refs(&mut self, reloaded: (bool, bool), cx: &mut Context<Self>) {
        self.take_hosting_changes(cx);
        if !self.active {
            return;
        }
        let generation = self
            .backend
            .with_link(|link| link.pending_refs_generation());
        if generation != self.live.pending_refs_seen {
            self.live.pending_refs_seen = generation;
            if !reloaded.0 {
                self.log.update(cx, |l, cx| l.reapply_pending_refs(cx));
            }
            if !reloaded.1 {
                self.refs.update(cx, |r, cx| r.reapply_pending_refs(cx));
            }
            cx.notify();
        }
        self.say_rolled_back_refs(cx);
    }

    /// Another window or session wrote to an issue or a request (the daemon's "hosting changed" event, this
    /// process's own echo already dropped): the conversation shown here, alone or in the review's Overview,
    /// reads it again when it is that item (the terminal UI's `on_hosting_changed`).
    ///
    /// The link hands them out twice over: in a wake's events (`LinkEvent::HostingItemChanged`) and here on
    /// a poke; whichever comes first takes them.
    fn take_hosting_changes(&mut self, cx: &mut Context<Self>) {
        let changes = self
            .backend
            .with_link(|link| link.take_hosting_item_changes());
        self.hosting_changed(changes, cx);
    }

    fn hosting_changed(
        &mut self,
        changes: Vec<gitpoulpi_ipc::HostingChangeArgs>,
        cx: &mut Context<Self>,
    ) {
        for change in &changes {
            let review = self.review().map(|r| r.read(cx).conversation().clone());
            for view in self.item().cloned().into_iter().chain(review) {
                view.update(cx, |v, cx| v.on_hosting_changed(change, cx));
            }
        }
    }

    /// A ref action shown in advance failed: the refs are already shown as they are again (the link dropped
    /// it); the status line says so, with the error. The error reaches the window on its own, possibly a
    /// wake later than the rollback: the line waits for it (a moment at most), as in the terminal UI.
    fn say_rolled_back_refs(&mut self, cx: &mut Context<Self>) {
        if let Some(label) = self
            .backend
            .with_link(|link| link.take_rolled_back_refs())
            .pop()
        {
            self.live.rolled_back_ref = Some((label, Instant::now()));
            // Said after two seconds at the latest, even when no error comes.
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(2100))
                    .await;
                let _ = this.update(cx, |this, cx| this.say_rolled_back_refs(cx));
            })
            .detach();
        }
        let Some((label, at)) = &self.live.rolled_back_ref else {
            return;
        };
        // An error from before this rollback belongs to another action.
        let error = self
            .live
            .last_action_error
            .as_ref()
            .filter(|(_, when)| when.elapsed() < Duration::from_secs(5))
            .map(|(e, _)| e.clone());
        if error.is_none() && at.elapsed() < Duration::from_secs(2) {
            return;
        }
        let text = msg::window::optimistic_rolled_back(
            label.trim_end_matches('\u{2026}').trim_end_matches("..."),
            error.unwrap_or_default(),
        );
        self.live.last_action_error = None;
        self.live.rolled_back_ref = None;
        status::set_notice(cx, Notice::error(text));
        cx.notify();
    }

    /// The Log showing a traced refresh loaded: its breakdown is written once the frame that shows it is
    /// drawn.
    pub(super) fn on_log_loaded_for_trace(&mut self, cx: &mut Context<Self>) {
        if matches!(self.live.refresh_trace, Some((_, _, true))) {
            self.finish_refresh_trace_on_next_frame(cx);
        }
    }

    /// Git timings: the breakdown of the refresh after an action goes to the Activity Log when the next
    /// frame is drawn ([`Workspace::finish_refresh_trace`], called by the window's render), with the time
    /// from the action's answer to then (the terminal UI's `finish_refresh_trace`).
    fn finish_refresh_trace_on_next_frame(&mut self, cx: &mut Context<Self>) {
        if let Some((trace, applied_at, _)) = self.live.refresh_trace.take() {
            self.live.trace_due = Some((trace, applied_at));
            cx.notify();
        }
    }

    /// The frame that shows a traced refresh is being drawn: its breakdown goes to the Activity Log.
    pub(super) fn finish_refresh_trace(&mut self) {
        if let Some((trace, applied_at)) = self.live.trace_due.take() {
            let root = self.backend.repo_root();
            self.backend
                .host()
                .refresh_trace(&root, &trace, applied_at, Instant::now());
        }
    }

    /// Reloads the panels the refresh says changed, and only those; says whether the Log and the Refs
    /// sidebar reload.
    fn apply_changes(&mut self, changed: RefreshSummary, cx: &mut Context<Self>) -> (bool, bool) {
        // The Log shows the commits, the ref chips, the stash rows and the WIP row.
        let log =
            changed.log || changed.head || changed.refs || changed.stashes || changed.working_tree;
        let refs = changed.refs
            || changed.head
            || changed.stashes
            || changed.worktrees
            || changed.submodules;
        if log {
            self.log.update(cx, |l, cx| l.reload(cx));
        }
        if changed.working_tree {
            self.refresh_working_diff(cx);
        }
        if refs {
            self.refs.update(cx, |r, cx| r.reload(cx));
        }
        if refs || changed.config {
            self.ask_flow_report(cx);
        }
        // A Log reload counts once its rows and the status reached the panels (`LogEvent::Loaded`): a
        // sequence run reads the composer right after a refresh.
        if refs && !log {
            self.live.refreshes += 1;
        }
        (log, refs)
    }

    /// Opens the link a worktree removal parked again ([`crate::daemon::Backend::unpark`]: the worktree is
    /// still there) and reloads every panel, since nothing was heard meanwhile.
    pub(in crate::app) fn resume_after_park(&mut self, cx: &mut Context<Self>) {
        if !self.backend.is_parked() {
            return;
        }
        self.backend.unpark();
        self.apply_changes(
            RefreshSummary {
                first: false,
                log: true,
                head: true,
                refs: true,
                working_tree: true,
                stashes: true,
                worktrees: true,
                submodules: true,
                conflicts: true,
                remotes: true,
                config: true,
                lfs: true,
            },
            cx,
        );
    }

    /// The window's link to the daemon.
    pub fn backend(&self) -> &crate::daemon::Shared {
        &self.backend
    }

    /// The last line the status line shows (an action's result, a command's answer).
    pub fn notice(&self, cx: &gpui_kit::App) -> Option<Notice> {
        status::notice(cx)
    }

    /// How many times a daemon-pushed refresh reloaded the panels.
    pub fn live_refreshes(&self) -> u64 {
        self.live.refreshes
    }

    /// Starts Fetch, Pull, Push, Undo or Redo; the status line follows what the daemon does.
    pub fn transfer(&mut self, what: Transfer, cx: &mut Context<Self>) {
        status::clear(cx);
        self.live.settled = false;
        let backend = self.backend.clone();
        // Submitted now when nothing has to be read first: a sequence step armed for this action
        // checks right after the command whether it was sent.
        if let Some(started) = backend.start_transfer_now(what) {
            match started {
                Ok(text) => status::set(cx, text),
                Err(why) => {
                    status::set_error(cx, why);
                    // An undo blocked by a stopped merge or rebase: finish or abort it first.
                    self.take_guided(cx);
                }
            }
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            let started = backend.start_transfer(what).await;
            let _ = this.update(cx, |this, cx| {
                match started {
                    Ok(text) if !this.live.settled => status::set(cx, text),
                    Ok(_) => {}
                    Err(why) => {
                        status::set_error(cx, why);
                        // A push on a detached HEAD or with no remote: create a branch, add a remote.
                        this.take_guided(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(
        provisional: bool,
    ) -> Option<
        Box<(
            crate::panels::log::FirstLoad,
            crate::panels::refs::FirstRefs,
        )>,
    > {
        Some(Box::new((
            crate::panels::log::FirstLoad {
                log: None,
                log_limit: 5000,
                refs: None,
                merge_names: Default::default(),
                stashes: None,
                status: None,
                remotes: None,
                provisional,
            },
            crate::panels::refs::FirstRefs {
                refs: None,
                remotes: None,
                stashes: None,
                submodules: None,
            },
        )))
    }

    fn provisional_of(d: &Drained) -> Option<bool> {
        d.first.as_ref().map(|f| f.0.provisional)
    }

    /// The provisional first page and the exact page, folded in a tab that is not on screen, whichever
    /// order the wakes brought them in: the newest first load stands, and the news that the exact page
    /// was read is not lost, so the tab ends on the exact page when it is shown again. Falsified by
    /// leaving `log_exact` out of `absorb` (the swap is forgotten) and by keeping the oldest first load.
    #[test]
    fn a_provisional_and_an_exact_outcome_folded_together_end_exact() {
        // Provisional first, then the exact page read by a later refresh.
        let mut held = Drained {
            first: first(true),
            ..Drained::default()
        };
        held.absorb(Drained {
            log_exact: true,
            ..Drained::default()
        });
        assert_eq!(
            provisional_of(&held),
            Some(true),
            "the first load applied is the one it was"
        );
        assert!(
            held.log_exact,
            "the exact page's news is kept for when the tab is shown"
        );
        assert!(!held.is_empty());

        // A new link's first load with the exact page replaces an older provisional one.
        let mut held = Drained {
            first: first(true),
            ..Drained::default()
        };
        held.absorb(Drained {
            first: first(false),
            log_exact: true,
            ..Drained::default()
        });
        assert_eq!(
            provisional_of(&held),
            Some(false),
            "the newest first load wins"
        );
        assert!(held.log_exact);

        // The exact news first, then a provisional first load of a link started since: the page that
        // is shown is provisional, and the news of the older exact page does not make it exact.
        let mut held = Drained {
            log_exact: true,
            ..Drained::default()
        };
        held.absorb(Drained {
            first: first(true),
            ..Drained::default()
        });
        assert_eq!(provisional_of(&held), Some(true));
    }
}
