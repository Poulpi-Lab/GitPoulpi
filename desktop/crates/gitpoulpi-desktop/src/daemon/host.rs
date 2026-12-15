//! The desktop's side of [`gitpoulpi_link::LinkHost`].
//!
//! Every link has its own [`DesktopHost`] (the link keeps the host it was started with and hands each
//! hook the [`LinkContext`] it comes from), so a second window or a second repository never shares
//! jobs, lines or prompts with this one. The hooks run on the link's thread, so the state is plain data
//! behind a mutex. What the window waits for is the [`Notifier`] the host bumps on `wake`: it outlives a
//! repository switch (the window's [`super::Backend`] owns it and hands it to each new host), so the
//! window's pump (see `app::live`) and the query futures of [`super::Backend::call`] keep one place to
//! wait on. The jobs, the "said" lines and the last success are what the status line shows; hooks with
//! no desktop surface yet answer neutrally. The undo journal moving also wakes the window
//! ([`LinkHost::wake_on_journal`]), which is how the toolbar's Undo and Redo follow it.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

/// `log.timings` and `log.extended` of `config.toml` (the terminal UI's switches), published by
/// [`install_timings`]; `log.git_timings` lives in the link (`gitpoulpi_link::git_timings_on`).
static TIMINGS: AtomicBool = AtomicBool::new(true);
static EXTENDED: AtomicBool = AtomicBool::new(false);

/// Publishes the log switches the link's thread reads (start-up, and when the settings change). Git
/// timings also turn on the link's per-request traces (`refresh_trace`).
pub fn install_timings(log: &gitpoulpi_config::LogConfig) {
    TIMINGS.store(log.timings, Ordering::Relaxed);
    EXTENDED.store(log.extended, Ordering::Relaxed);
    gitpoulpi_link::set_git_timings(log.git_timings);
}

/// Whether the background operations get a line of the Git operations tab.
fn background_listed() -> bool {
    TIMINGS.load(Ordering::Relaxed) && EXTENDED.load(Ordering::Relaxed)
}
use std::task::{Context, Poll, Waker};

use gitpoulpi_core::domain::RefFilter;
use gitpoulpi_core::privacy::Sensitive;
use gitpoulpi_core::NotCancellableReason;
use gitpoulpi_ipc::{HostingChangeArgs, JobInfo};
use gitpoulpi_link::error_text::{error_text, typed_text};
use gitpoulpi_link::{
    Action, JobEvent, LinkContext, LinkHost, PushGroupEvent, Report, Requester, StepOutcome,
    Ticket, TimingKind, UndoKey,
};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::activity::{Feed, FeedEntry, GroupRun};
use crate::strings;

#[derive(Default)]
struct Wakes {
    epoch: u64,
    wakers: Vec<Waker>,
}

/// What a window waits on: an epoch the link's hooks bump and the wakers waiting for the next bump.
#[derive(Default)]
pub struct Notifier {
    wakes: Mutex<Wakes>,
}

impl Notifier {
    fn lock(&self) -> MutexGuard<'_, Wakes> {
        self.wakes.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Something happened: wakes everything that waits.
    pub fn bump(&self) {
        let wakers = {
            let mut s = self.lock();
            s.epoch += 1;
            std::mem::take(&mut s.wakers)
        };
        for w in wakers {
            w.wake();
        }
    }

    /// A future that resolves once the notifier was bumped after `seen`; `seen` is updated to the
    /// epoch it resolved at.
    pub fn changed<'a>(&'a self, seen: &'a mut u64) -> Changed<'a> {
        Changed {
            notifier: self,
            seen,
        }
    }

    /// The epoch now, for a pump to start from.
    pub fn epoch(&self) -> u64 {
        self.lock().epoch
    }

    /// Registers `waker` for the next bump (a query future that found its answer missing).
    pub(super) fn register(&self, waker: &Waker) {
        let mut s = self.lock();
        if !s.wakers.iter().any(|w| w.will_wake(waker)) {
            s.wakers.push(waker.clone());
        }
    }
}

/// See [`Notifier::changed`].
pub struct Changed<'a> {
    notifier: &'a Notifier,
    seen: &'a mut u64,
}

impl Future for Changed<'_> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        // The epoch check and the registration share one lock, so a bump cannot slip in between.
        let mut s = self.notifier.lock();
        if s.epoch != *self.seen {
            let epoch = s.epoch;
            drop(s);
            *self.seen = epoch;
            return Poll::Ready(());
        }
        if !s.wakers.iter().any(|w| w.will_wake(cx.waker())) {
            s.wakers.push(cx.waker().clone());
        }
        Poll::Pending
    }
}

#[derive(Default)]
struct State {
    jobs: BTreeMap<u64, JobInfo>,
    /// Lines for the status line.
    said: Vec<String>,
    /// The title of the last action that succeeded.
    done: Option<String>,
    /// Stages the staging guard refused, waiting for the window to ask the person.
    prompts: Vec<SensitivePrompt>,
    /// The Git operations tab of the Activity Log.
    feed: Feed,
    /// The grouped push (or pull) the link last reported.
    group: Option<GroupRun>,
    /// Who each repository signs in as, as its last status said (the terminal UI's `identity` map).
    identities: gitpoulpi_link::identity::Identities,
    /// The failures reported and not shown yet: the raw line the link's error channel carries for each
    /// and its one-line wording for the status line (the terminal UI's `status_error::arm`).
    armed: Vec<(String, String)>,
    /// When each daemon job was first heard of, and the last job that ended with when it did: the
    /// status line shows it for a moment (the terminal UI's `jobs_ui::flash`).
    first_seen: BTreeMap<u64, std::time::Instant>,
    ended: Option<(JobInfo, std::time::Instant)>,
}

/// How long an ended job stays in the status line (the terminal UI's `jobs_ui::FLASH`).
pub const JOB_FLASH: std::time::Duration = std::time::Duration::from_secs(5);

/// Keeps every ended job in the status line until the next one ends, instead of [`JOB_FLASH`]: for the
/// headless tests, which read the indicator when a loaded machine lets them, not within five seconds.
pub fn keep_ended_jobs() {
    KEEP_ENDED.store(true, std::sync::atomic::Ordering::Relaxed);
}

static KEEP_ENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// A job that ended well sooner than this never shows (an auto-fetch of 200 ms is not news).
pub(crate) const JOB_FLASH_MIN_RUN: std::time::Duration = std::time::Duration::from_millis(1000);

/// A stage the guard refused because some files look like secrets: nothing was staged. The answer is
/// "Stage anyway" (the action again, wrapped in `Action::AllowSensitive`) or cancel (the ticket ends).
#[derive(Clone, Debug)]
pub struct SensitivePrompt {
    pub action: Action,
    pub files: Vec<Sensitive>,
    pub ticket: Option<Ticket>,
}

/// What the link told the window since the last [`DesktopHost::take_news`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct News {
    /// Lines for the status line (a job joined, a grouped push failed, a request this frontend cannot
    /// answer yet).
    pub said: Vec<String>,
    /// The title of the last action that succeeded.
    pub done: Option<String>,
}

pub struct DesktopHost {
    notifier: Arc<Notifier>,
    state: Mutex<State>,
    /// Fetches the window started on its own (fetch on open, auto-fetch) that have not ended: they travel
    /// as a plain `Action::FetchAll` (the terminal UI's `timing::BACKGROUND_FETCHES`).
    background_fetches: AtomicU32,
}

impl DesktopHost {
    /// The host of one link; `notifier` is what its wakes bump.
    pub fn new(notifier: Arc<Notifier>) -> Arc<DesktopHost> {
        super::local_jobs::register(&notifier);
        Arc::new(DesktopHost {
            notifier,
            state: Mutex::new(State::default()),
            background_fetches: AtomicU32::new(0),
        })
    }

    /// A host that wakes nobody in particular: for a second client of a session (a test, a helper).
    pub fn detached() -> Arc<DesktopHost> {
        Self::new(Arc::new(Notifier::default()))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The jobs that have not ended, oldest first: what the status line counts.
    pub fn live_jobs(&self) -> Vec<JobInfo> {
        let mut jobs: Vec<JobInfo> = self
            .lock()
            .jobs
            .values()
            .filter(|j| !j.state.is_finished())
            .cloned()
            .collect();
        jobs.extend(
            super::local_jobs::all()
                .into_iter()
                .filter(|j| !j.state.is_finished()),
        );
        jobs
    }

    /// The daemon job that ended in the last [`JOB_FLASH`] (a failed or canceled one, or one that ran
    /// at least a second): the status line says `✓ Push: tool` or `✗ Push: tool (Failed)`.
    pub fn ended_job(&self) -> Option<JobInfo> {
        // The daemon's and this process's own (an AI request), whichever ended last.
        let daemon = self.lock().ended.clone();
        let (job, at) = match (daemon, super::local_jobs::ended()) {
            (Some(d), Some(l)) => {
                if l.1 > d.1 {
                    l
                } else {
                    d
                }
            }
            (d, l) => d.or(l)?,
        };
        (KEEP_ENDED.load(std::sync::atomic::Ordering::Relaxed) || at.elapsed() < JOB_FLASH)
            .then_some(job)
    }

    /// Every job the daemon still lists, the running ones first (then by id): the jobs panel.
    pub fn all_jobs(&self) -> Vec<JobInfo> {
        let mut jobs: Vec<JobInfo> = self.lock().jobs.values().cloned().collect();
        jobs.extend(super::local_jobs::all());
        jobs.sort_by_key(|j| (j.state.is_finished(), j.id));
        jobs
    }

    /// When the window first heard of job `id` (its start, near enough): the jobs indicator's time, as
    /// the terminal UI's `jobs_ui::first_seen`.
    pub fn job_seen_at(&self, id: u64) -> Option<std::time::Instant> {
        if super::local_jobs::is_local(id) {
            return super::local_jobs::started(id);
        }
        self.lock().first_seen.get(&id).copied()
    }

    /// The job with this id, finished or not.
    pub fn job(&self, id: u64) -> Option<JobInfo> {
        if super::local_jobs::is_local(id) {
            return super::local_jobs::get(id);
        }
        self.lock().jobs.get(&id).cloned()
    }

    /// The Git operations feed, oldest first.
    pub fn feed(&self) -> Vec<FeedEntry> {
        self.lock().feed.snapshot()
    }

    /// Empties the Git operations feed.
    pub fn clear_feed(&self) {
        self.lock().feed.clear();
        super::activity::set_error_present(false);
        super::activity::set_remedy_present(false);
        self.notifier.bump();
    }

    /// Errors of the feed the Activity Log has not shown yet (the status line's badge).
    pub fn unread_errors(&self) -> usize {
        self.lock().feed.unread_errors()
    }

    /// The Activity Log was opened: its errors are looked at.
    pub fn mark_feed_read(&self) {
        self.lock().feed.mark_all_read();
    }

    /// The newest failed operation, for "copy / open the last error".
    pub fn last_error(&self) -> Option<FeedEntry> {
        self.lock().feed.last_error()
    }

    /// The grouped push the link last reported, if any.
    pub fn group_run(&self) -> Option<GroupRun> {
        self.lock().group.clone()
    }

    /// Remembers who `repo` signs in as, from the `repo_auth` of a status that just landed (`None`: its
    /// SSH & credentials profile is all default).
    pub fn note_identity(
        &self,
        repo: &Path,
        identity: Option<&gitpoulpi_core::domain::ActiveIdentity>,
    ) {
        self.lock().identities.note(repo, identity);
    }

    /// "Signs in as: work (token)" and the like for `repo`, when its profile is not all default: the
    /// line of the Push dropdown and of the Activity Log entries of fetch, pull and push.
    pub fn identity_line(&self, repo: &Path) -> Option<String> {
        self.lock().identities.line_for(repo)
    }

    /// What was reported since the last call.
    /// The status line of an error line of the link's error channel: the one-line wording of the failure
    /// it stands for ("error: Revert failed: Local changes would be overwritten."), as the terminal UI's
    /// `status_error::claim` words it; any other error keeps its text, on one line.
    pub fn claim_error(&self, line: &str) -> String {
        let mut s = self.lock();
        let armed = s
            .armed
            .iter()
            .rposition(|(raw, _)| raw == line)
            .map(|i| s.armed.remove(i).1);
        s.armed.clear();
        let reason = armed.unwrap_or_else(|| one_line(line));
        gitpoulpi_i18n::msg::window::error_line(&reason)
    }

    pub fn take_news(&self) -> News {
        let mut s = self.lock();
        News {
            said: std::mem::take(&mut s.said),
            done: s.done.take(),
        }
    }

    /// The refused stages that no dialog asked about yet.
    pub fn take_prompts(&self) -> Vec<SensitivePrompt> {
        std::mem::take(&mut self.lock().prompts)
    }

    /// Git timings: the refresh that showed an action's result was drawn at `drawn_at` (applied at
    /// `applied_at`). One entry on the Git operations tab (kept, one per action) with the time from the
    /// action's answer to the repaint and one line per read in its details; always a line in the
    /// application log (the terminal UI's `timing::refresh_trace`).
    pub fn refresh_trace(
        &self,
        repo: &Path,
        trace: &gitpoulpi_link::RefreshTrace,
        applied_at: std::time::Instant,
        drawn_at: std::time::Instant,
    ) {
        let (total, detail) =
            gitpoulpi_link::refresh_trace::after_detail(trace, applied_at, drawn_at);
        let title = gitpoulpi_i18n::msg::activity_log::OP_REFRESH_AFTER
            .get()
            .to_string();
        let repo_text = repo.display().to_string();
        tracing::info!(target: "git", repo = repo_text.as_str(), "{title} - {total} ms - {detail}");
        if !gitpoulpi_link::git_timings_on() {
            return;
        }
        let mut lines = vec![detail];
        lines.extend(
            trace
                .steps
                .iter()
                .map(gitpoulpi_link::refresh_trace::call_line),
        );
        self.lock().feed.push(
            gitpoulpi_log::Level::Info,
            title,
            lines,
            Some(repo.to_path_buf()),
            Some(total),
        );
        self.notifier.bump();
    }

    /// A failure that is not a git action (an AI request): an error entry of the Activity Log with the
    /// message as its details, as the terminal UI's `activity_log::problem::report`.
    pub fn note_problem(&self, title: String, message: String, repo: &Path) {
        tracing::warn!(target: "desktop", repo = repo.display().to_string().as_str(), "{title}: {message}");
        self.lock().feed.push(
            gitpoulpi_log::Level::Error,
            title,
            vec![message],
            Some(repo.to_path_buf()),
            None,
        );
        self.notifier.bump();
    }

    /// A failure that is not a git action of the daemon (`problem.rs`): an error entry with the reason and
    /// next step, its context, and the remedies its kind allows (Open Integrations for a rejected token).
    #[allow(clippy::too_many_arguments)]
    pub fn note_report(
        &self,
        title: String,
        message: String,
        summary: String,
        hint: String,
        kind: gitpoulpi_core::FailureKind,
        repo: Option<&Path>,
        context: gitpoulpi_core::OpContext,
    ) {
        let where_ = repo.map(|r| r.display().to_string()).unwrap_or_default();
        tracing::warn!(target: "desktop", repo = where_.as_str(), "{}", context.failure_line(&message));
        let mut slot = self.lock();
        slot.feed.push(
            gitpoulpi_log::Level::Error,
            title,
            vec![message],
            repo.map(Path::to_path_buf),
            None,
        );
        slot.feed.set_failure(super::activity::Failure {
            summary: Some(summary),
            hint: Some(hint),
            kind,
            retry: None,
            auth: Default::default(),
        });
        slot.feed
            .set_context(context, repo.unwrap_or(Path::new("")));
        drop(slot);
        self.notifier.bump();
    }

    /// What an operation completed without doing (`Response::warnings`) as a warning line of the Activity
    /// Log's Git operations tab. The status line says it with the operation's message.
    pub fn note_warning(&self, text: String, repo: &Path) {
        self.lock().feed.push(
            gitpoulpi_log::Level::Warn,
            text,
            Vec::new(),
            Some(repo.to_path_buf()),
            None,
        );
        self.notifier.bump();
    }

    fn say(&self, text: String) {
        self.lock().said.push(text);
        self.notifier.bump();
    }

    /// An action's informational line (the one the status line shows) as an entry of the Git operations
    /// tab, as the terminal UI's `note_message`: "fetched every remote: 0 refs updated" and the like.
    pub fn note_message(&self, text: &str, repo: &Path) {
        let flat = text.lines().next().unwrap_or("").trim();
        if flat.is_empty() {
            return;
        }
        tracing::info!(target: "desktop", repo = repo.display().to_string().as_str(), "{flat}");
        self.lock().feed.push(
            gitpoulpi_log::Level::Info,
            flat.to_string(),
            Vec::new(),
            Some(repo.to_path_buf()),
            None,
        );
        self.notifier.bump();
    }

    /// A `FetchAll` ended: whether it was one the window started on its own (the terminal UI's
    /// `take_background_fetch`).
    fn take_background_fetch(&self, action: &Action) -> bool {
        if !matches!(action, Action::FetchAll) {
            return false;
        }
        // Not `fetch_update`: deprecated on newer toolchains (the terminal UI's loop).
        let mut n = self.background_fetches.load(Ordering::SeqCst);
        while n > 0 {
            match self.background_fetches.compare_exchange(
                n,
                n - 1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return true,
                Err(now) => n = now,
            }
        }
        false
    }
}

/// What an action is called in the Git operations tab ("Commit - 5 ms"); `None` for the many small
/// mutations (stage a file, create a tag) that are not worth a line (the terminal UI's
/// `timing::label_for`).
fn timed_label(action: &Action) -> Option<String> {
    use gitpoulpi_i18n::msg::activity_log as m;
    let action = match action {
        Action::AutoStashed(inner) | Action::AllowSensitive(inner) => inner,
        other => other,
    };
    Some(
        match action {
            Action::Push { .. }
            | Action::PullThenPush { .. }
            | Action::FetchThenForcePush { .. } => m::OP_PUSH,
            Action::Pull(_) => m::OP_PULL,
            Action::PullAllBranches(_) => m::OP_PULL_ALL_BRANCHES,
            Action::Fetch(_) | Action::FetchAll => m::OP_FETCH,
            Action::CheckoutBranch(_)
            | Action::CheckoutCommit(_)
            | Action::CheckoutThen { .. }
            | Action::CheckoutPullRequestHead { .. } => m::OP_CHECKOUT,
            Action::Merge(_) => m::OP_MERGE,
            Action::Rebase(_) | Action::RebaseInteractive(_) => m::OP_REBASE,
            Action::Commit { .. } | Action::ComposeCommits { .. } => m::OP_COMMIT,
            Action::StashPush
            | Action::StashPushWith { .. }
            | Action::StashFile(_)
            | Action::StashPop(_)
            | Action::StashApply(_)
            | Action::StashDrop(_) => m::OP_STASH,
            _ => return None,
        }
        .get()
        .to_string(),
    )
}

/// What a failed action's entry is called, as the terminal UI's `report_failure`: "Push failed" and the
/// like, else "<what it was> failed".
fn failure_title(action: &Action, context: &gitpoulpi_core::OpContext) -> String {
    let title = gitpoulpi_link::friendly::title_for(action);
    if title == gitpoulpi_i18n::msg::git_error::TITLE_OTHER.get() {
        gitpoulpi_i18n::msg::activity_log::failed_title(&context.label)
    } else {
        title
    }
}

/// The title the status line gives a finished action, for the ones the desktop starts.
fn title_of(action: &Action) -> Option<String> {
    use gitpoulpi_i18n::msg;
    Some(match action {
        Action::AutoStashed(inner) | Action::AllowSensitive(inner) => return title_of(inner),
        Action::Fetch(_) | Action::FetchAll => msg::menu_ref::FETCH.get().to_string(),
        Action::Pull(_) | Action::PullThenPush { .. } => msg::toolbar::PULL.get().to_string(),
        Action::Push { .. } | Action::FetchThenForcePush { .. } => {
            msg::toolbar::PUSH.get().to_string()
        }
        Action::Undo { .. } | Action::UndoSequence { .. } => msg::toolbar::UNDO.get().to_string(),
        Action::Redo { .. } => msg::toolbar::REDO.get().to_string(),
        _ => return None,
    })
}

impl LinkHost for DesktopHost {
    fn wake(&self, _link: &LinkContext) {
        self.notifier.bump();
    }

    fn wake_on_journal(&self) -> bool {
        true
    }

    fn before_exit(&self, _link: &LinkContext) {}

    fn close_for_update(&self, _link: &LinkContext) -> bool {
        // The window closes itself on its next tick, like any quit.
        crate::updates::request_close_for_update();
        true
    }

    fn raise_window(&self, _link: &LinkContext) -> Result<String, String> {
        // The window raises itself on its next tick (it runs on the window's thread, not this one).
        crate::agent_view::request_raise();
        Ok(strings::RAISED.to_string())
    }

    fn ask_sensitive_stage(
        &self,
        _link: &LinkContext,
        _root: PathBuf,
        action: Action,
        files: Vec<Sensitive>,
        ticket: Option<Ticket>,
    ) {
        // The window of this link asks (`app::live` takes the prompt on its next wake); the ticket
        // stays waiting.
        gitpoulpi_link::report_ticket(
            ticket,
            StepOutcome::NeedsUser(gitpoulpi_link::UserWait::SensitiveStage),
        );
        self.lock().prompts.push(SensitivePrompt {
            action,
            files,
            ticket,
        });
        self.notifier.bump();
    }

    fn on_connected(&self, _link: &LinkContext, _requester: Requester) {
        // The link's requester is reached through its activity handle (see `Backend::open_link`).
        self.notifier.bump();
    }

    fn jobs(&self, _link: &LinkContext, event: JobEvent) {
        {
            let mut s = self.lock();
            match event {
                JobEvent::Seed(list) => {
                    // A job already running when the link connected counts from now, as the terminal
                    // UI's `jobs_ui::seed`.
                    let now = std::time::Instant::now();
                    for j in &list {
                        s.first_seen.entry(j.id).or_insert(now);
                    }
                    s.jobs = list.into_iter().map(|j| (j.id, j)).collect();
                }
                JobEvent::Changed(info) => {
                    let now = std::time::Instant::now();
                    let first = *s.first_seen.entry(info.id).or_insert(now);
                    let was_live = s.jobs.get(&info.id).is_none_or(|j| !j.state.is_finished());
                    if info.state.is_finished() && was_live {
                        let news = info.state != gitpoulpi_ipc::JobState::Done
                            || now.saturating_duration_since(first) >= JOB_FLASH_MIN_RUN;
                        if news {
                            s.ended = Some((info.clone(), now));
                            // The line goes back once the moment is over.
                            let notifier = self.notifier.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(JOB_FLASH);
                                notifier.bump();
                            });
                        }
                    }
                    s.jobs.insert(info.id, info);
                }
                JobEvent::Removed(id) => {
                    s.jobs.remove(&id);
                    s.first_seen.remove(&id);
                }
                JobEvent::Say(text) => s.said.push(text),
            }
        }
        super::activity::publish_jobs(self.all_jobs());
        self.notifier.bump();
    }

    fn push_group(&self, _link: &LinkContext, event: PushGroupEvent<'_>) {
        {
            let mut s = self.lock();
            match &event {
                PushGroupEvent::Started { request, .. } => {
                    GroupRun::on_started(&mut s.group, request)
                }
                PushGroupEvent::Outcome { outcome, .. } => {
                    GroupRun::on_outcome(&mut s.group, outcome)
                }
                PushGroupEvent::Failed { why, .. } => GroupRun::on_failed(&mut s.group, why),
                PushGroupEvent::Progress {
                    run_id,
                    remote,
                    status,
                } => GroupRun::on_progress(&mut s.group, run_id, remote, status.clone()),
            }
        }
        if let PushGroupEvent::Failed { why, .. } = event {
            self.say(why.to_string());
        } else {
            self.notifier.bump();
        }
    }

    fn report(&self, _link: &LinkContext, report: Report<'_>) {
        use gitpoulpi_log::Level;
        let ms = |d: std::time::Duration| Some(d.as_millis() as u64);
        match report {
            Report::Success {
                action,
                repo,
                elapsed,
            } => {
                // As the terminal UI's `report_success`: a push or a pull is named by what it did, the
                // timed operations ("Commit - 5 ms") by their name, the small mutations get no line, and a
                // fetch the window started on its own is a background operation.
                let background = self.take_background_fetch(action);
                let timed = TIMINGS
                    .load(Ordering::Relaxed)
                    .then(|| ms(elapsed))
                    .flatten();
                let label = timed_label(action);
                let mut s = self.lock();
                // Who it signed in as, for the operations that sign in (the terminal UI's entry line).
                let signs_in: Vec<String> = s
                    .identities
                    .line_for(repo)
                    .filter(|_| gitpoulpi_link::identity::uses_network(action))
                    .into_iter()
                    .collect();
                let done = gitpoulpi_link::friendly::done_title(action);
                let line = match (&done, &label) {
                    (Some(title), Some(label)) => {
                        Some((if timed.is_some() { label } else { title }).clone())
                    }
                    (Some(title), None) => Some(title.clone()),
                    (None, Some(label)) if timed.is_some() && !background => Some(label.clone()),
                    (None, Some(label)) if background && background_listed() => Some(label.clone()),
                    _ => None,
                };
                if let Some(line) = line {
                    let level = if background {
                        gitpoulpi_log::Level::Debug
                    } else {
                        Level::Info
                    };
                    s.feed
                        .push(level, line, signs_in, Some(repo.to_path_buf()), timed);
                }
                if !background {
                    if let Some(title) = title_of(action) {
                        s.done = Some(title);
                    }
                }
                drop(s);
                self.notifier.bump();
            }
            // The failures also reach the window typed, as `LinkEvent`s of the link's own drain.
            Report::Failure {
                action,
                error,
                repo,
                elapsed,
                context,
            } => {
                let details = vec![gitpoulpi_core::redact(&error_text(error))];
                super::activity::set_error_present(true);
                let kind = gitpoulpi_link::friendly::kind_of(error);
                let text = match error.detail() {
                    Some(d) => format!("{}\n{error}", d.stderr),
                    None => error.to_string(),
                };
                let (summary, hint) = match gitpoulpi_link::friendly::wording(kind, &text) {
                    Some((summary, hint)) => (Some(summary), Some(hint)),
                    // A typed refusal has its own sentence.
                    None if error.typed().is_some() => (Some(error_text(error)), None),
                    None => (None, None),
                };
                let identity = self.lock().identities.get(repo);
                let failure = super::activity::Failure {
                    summary,
                    hint,
                    kind,
                    retry: Some(action.clone()),
                    auth: gitpoulpi_link::friendly::auth_context(
                        kind,
                        gitpoulpi_link::friendly::is_repo_auth_error(error),
                        true,
                        identity.as_ref(),
                    ),
                };
                self.take_background_fetch(action);
                let mut s = self.lock();
                // The status line's wording, as the terminal UI's `report_failure` makes it: the
                // operation's title and the one-line reason (a refusal keeps the link's own line).
                if is_failure(error) {
                    let title = failure_title(action, &context);
                    let reason = failure
                        .summary
                        .clone()
                        .unwrap_or_else(|| one_line(&gitpoulpi_core::redact(&error.to_string())));
                    s.armed
                        .push((error_text(error), format!("{title}: {reason}")));
                    let extra = s.armed.len().saturating_sub(16);
                    s.armed.drain(..extra);
                }
                s.feed.push(
                    Level::Error,
                    failure_title(action, &context),
                    details,
                    Some(repo.to_path_buf()),
                    ms(elapsed),
                );
                s.feed.set_failure(failure);
                s.feed.set_context(context.clone(), repo);
                super::activity::set_remedy_present(
                    s.feed
                        .last_error()
                        .is_some_and(|e| !e.remedies().is_empty()),
                );
                drop(s);
                self.notifier.bump();
            }
            Report::Rejection {
                action,
                rejection,
                repo,
                elapsed,
            } => {
                // The terminal UI's `note_rejection`: the refusal's own words, the friendly reason of a
                // remote that moved on, Retry, and what produced it (`[Desktop #n]`).
                let kind = gitpoulpi_core::FailureKind::NonFastForward;
                let (summary, hint) = match gitpoulpi_link::friendly::wording(kind, "") {
                    Some((summary, hint)) => (Some(summary), Some(hint)),
                    None => (None, None),
                };
                let identity = self.lock().identities.get(repo);
                // The raw lines are the git command's (command, exit code, stderr) when it said them,
                // else the refusal's sentence.
                let raw = match rejection.detail.as_deref() {
                    Some(detail) => detail
                        .lines()
                        .iter()
                        .map(|l| gitpoulpi_core::redact(l))
                        .collect(),
                    None => vec![gitpoulpi_core::redact(
                        &gitpoulpi_core::Error::PushRejected(rejection.clone()).to_string(),
                    )],
                };
                let mut s = self.lock();
                s.feed.push(
                    Level::Warn,
                    gitpoulpi_link::friendly::title_for(action),
                    raw,
                    Some(repo.to_path_buf()),
                    ms(elapsed),
                );
                s.feed.set_failure(super::activity::Failure {
                    summary,
                    hint,
                    kind,
                    retry: Some(action.clone()),
                    auth: gitpoulpi_link::friendly::auth_context(
                        kind,
                        false,
                        false,
                        identity.as_ref(),
                    ),
                });
                s.feed.set_context(action.op_context(), repo);
                drop(s);
                self.notifier.bump();
            }
            Report::Message { text, repo } => {
                self.lock().feed.push(
                    Level::Info,
                    text.to_string(),
                    Vec::new(),
                    Some(repo.to_path_buf()),
                    None,
                );
                self.say(text.to_string())
            }
            Report::BackgroundFetchSkipped { .. } => {
                self.take_background_fetch(&Action::FetchAll);
            }
        }
    }

    fn timing(&self, _link: &LinkContext, kind: TimingKind, repo: &Path, label: String, ms: u64) {
        // The foreground timings (opening the repository, loading the graph) are lines of their own when
        // the timings are on; the background polls (the refresh after a change, the status poll) are
        // listed only with "use extended logging" too, as in the terminal UI (`timing::record`,
        // `timing::record_background`): else a refresh every few seconds pushed the operations out.
        let listed = match kind {
            TimingKind::Foreground => TIMINGS.load(Ordering::Relaxed),
            TimingKind::Background => background_listed(),
        };
        if listed {
            let level = match kind {
                TimingKind::Foreground => gitpoulpi_log::Level::Info,
                TimingKind::Background => gitpoulpi_log::Level::Debug,
            };
            self.lock()
                .feed
                .push(level, label, Vec::new(), Some(repo.to_path_buf()), Some(ms));
            self.notifier.bump();
        }
    }

    /// Git timings (`log.git_timings`): every git call goes to the application log (the Activity Log's
    /// Application tab), the complete record, as in the terminal UI (`timing::git_call`).
    fn git_call(&self, _link: &LinkContext, repo: &Path, step: &gitpoulpi_link::TraceStep) {
        let repo = repo.display().to_string();
        tracing::info!(target: "git", repo = repo.as_str(), "{}", gitpoulpi_link::refresh_trace::call_line(step));
    }

    /// Git timings: an action ended, with these git calls. One entry on the Git operations tab, kept (one
    /// per action), the calls in its details (the terminal UI's `timing::action_git_calls`).
    fn action_git_calls(
        &self,
        _link: &LinkContext,
        repo: &Path,
        action: &str,
        ms: u64,
        steps: &[gitpoulpi_link::TraceStep],
    ) {
        if !gitpoulpi_link::git_timings_on() {
            return;
        }
        self.lock().feed.push(
            gitpoulpi_log::Level::Info,
            gitpoulpi_i18n::msg::activity_log::op_git_calls(action),
            steps
                .iter()
                .map(gitpoulpi_link::refresh_trace::call_line)
                .collect(),
            Some(repo.to_path_buf()),
            Some(ms),
        );
        self.notifier.bump();
    }

    fn expect_background_fetch(&self, _link: &LinkContext) {
        self.background_fetches.fetch_add(1, Ordering::SeqCst);
    }

    fn background_fetch_pending(&self, _link: &LinkContext) -> bool {
        self.background_fetches.load(Ordering::SeqCst) > 0
    }

    fn job_label(&self, id: u64) -> String {
        self.lock()
            .jobs
            .get(&id)
            .map_or_else(|| format!("#{id}"), |j| j.label.clone())
    }

    fn not_cancellable(&self, _reason: NotCancellableReason) -> &'static str {
        ""
    }

    fn initial_log_filter(&self, _root: &Path) -> RefFilter {
        RefFilter::default()
    }

    fn undo_key(&self, which: UndoKey) -> String {
        match which {
            UndoKey::Undo => "Ctrl+Z".to_string(),
            UndoKey::UndoOffer => String::new(),
        }
    }

    fn daemon_job_live(&self) -> bool {
        !self.live_jobs().is_empty()
    }

    fn is_own_hosting_change(&self, change: &HostingChangeArgs) -> bool {
        gitpoulpi_link::hosting_notify::is_own(change)
    }
}

/// The text of a failed request, as the status line words it.
pub fn failure_text(error: &gitpoulpi_core::Error) -> String {
    error_text(error)
}

/// The status line's words for a refused push, as the terminal UI's `RemoteUi::on_push_rejected` puts
/// them: a moved lease says to fetch, check, then decide; the rest is the refusal itself.
pub fn rejection_line(rejection: &gitpoulpi_core::domain::PushRejection) -> String {
    match rejection.reason {
        gitpoulpi_core::domain::PushRejectReason::StaleLease => {
            gitpoulpi_i18n::msg::remotes::stale_lease(&rejection.remote, &rejection.branch)
        }
        _ => rejection_text(rejection),
    }
}

/// The text of a refused push.
pub fn rejection_text(rejection: &gitpoulpi_core::domain::PushRejection) -> String {
    typed_text(&gitpoulpi_core::TypedError::PushRejected(rejection.clone()))
}

/// The first line of `text` that says something: the status line is one line.
fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

/// A failure the status line words (the terminal UI's `activity_log::is_failure`); a refusal keeps the
/// link's own line.
fn is_failure(error: &gitpoulpi_core::Error) -> bool {
    use gitpoulpi_core::Error as E;
    matches!(
        error,
        E::Backend(_)
            | E::Git { .. }
            | E::Io(_)
            | E::NotFastForward
            | E::Conflict { .. }
            | E::DirtyWorkingTree { .. }
    )
}
