//! The purge screen (`Rewrite: Purge Old History...`, the result's button): after a rewrite, delete the old
//! history from this clone for good.
//!
//! It takes the place of the workbench's body, opened by the result's button or the palette row. It shows
//! what the daemon's check says (`RewritePurgeCheck`): the journal entries that lose their undo, what would
//! be deleted, **what still holds the old history** with a fix per row (fetch the remotes, drop a stash
//! after a question, otherwise copy the name), and the steps to take on each host afterwards. The check is
//! asked again after every fix and on "Check again". "Purge" is available only when `PurgeCheck::can_run()`,
//! asks a question with no default (it is irreversible), then runs `RewritePurge` as a job that cannot be
//! stopped; the screen cannot be closed while it runs.
//!
//! The wording of the blockers, the hosts and the steps restates the terminal UI's
//! `rewrite_view::purge` (see the extraction requests).

use crate::zoom::zpx;
use std::time::Duration;

use gitpoulpi_core::domain::rewrite::{
    HostKind, HostStep, PurgeBlocker, PurgeBlockerKind, PurgeCheck, PurgeEntryInfo, PurgeOutcome,
    PurgeStatus, PurgeStep,
};
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_i18n::msg::{self, rewrite_purge as p, rewrite_view as t};
use gitpoulpi_i18n::M;
use gitpoulpi_ipc::rewrite::PurgeArgs;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, ClipboardItem, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _,
};

use super::render::{button, button_or_off};
use super::{Notice, RewriteView};
use crate::dialogs::{Choice, Spec};
use crate::theme::Skin;

/// What a blocker row can do about the blocker itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// Fetch the remotes: the remote-tracking refs move to the new history.
    Fetch,
    /// Drop stash `.0` (after a question).
    Drop(u32),
    /// Nothing the screen can do: the name can be copied.
    None,
}

/// The fix a blocker offers.
pub fn fix_of(blocker: &PurgeBlocker) -> Fix {
    match blocker.kind {
        PurgeBlockerKind::RemoteTracking => Fix::Fetch,
        PurgeBlockerKind::Stash => stash_index(&blocker.name).map_or(Fix::None, Fix::Drop),
        _ => Fix::None,
    }
}

/// `stash@{3}` -> 3.
fn stash_index(name: &str) -> Option<u32> {
    name.strip_prefix("stash@{")?
        .strip_suffix('}')?
        .parse()
        .ok()
}

/// The open purge screen.
pub struct PurgeScreen {
    /// Which journal entries: empty until the first check answers, then the rewrite entries it named (so
    /// every later check and the run are about the same ones).
    args: PurgeArgs,
    check: Option<PurgeCheck>,
    checking: bool,
    fixing: bool,
    running: bool,
    /// The part of the work the running purge is in, and its percentage.
    progress: Option<(Option<String>, Option<u8>)>,
    /// The last failure, in words.
    error: Option<String>,
    /// The blocker under the cursor.
    cursor: usize,
    /// How the purge ended.
    outcome: Option<PurgeOutcome>,
    /// Opened by the palette: closing it closes the workbench too.
    standalone: bool,
}

impl PurgeScreen {
    fn new(standalone: bool) -> Self {
        Self {
            args: PurgeArgs::default(),
            check: None,
            checking: false,
            fixing: false,
            running: false,
            progress: None,
            error: None,
            cursor: 0,
            outcome: None,
            standalone,
        }
    }

    pub fn blockers(&self) -> &[PurgeBlocker] {
        self.check.as_ref().map_or(&[][..], |c| &c.outcome.blockers)
    }

    pub fn check(&self) -> Option<&PurgeCheck> {
        self.check.as_ref()
    }

    pub fn outcome(&self) -> Option<&PurgeOutcome> {
        self.outcome.as_ref()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// A request of this screen is on its way.
    pub fn busy(&self) -> bool {
        self.checking || self.fixing || self.running
    }

    pub fn running(&self) -> bool {
        self.running
    }

    /// "Purge" is available: nothing blocks, nothing is going on.
    pub fn can_purge(&self) -> bool {
        self.outcome.is_none()
            && !self.busy()
            && self.check.as_ref().is_some_and(PurgeCheck::can_run)
    }
}

// ---- wording ---------------------------------------------------------------------------------------------

fn blocker_text(b: &PurgeBlocker) -> String {
    match b.kind {
        PurgeBlockerKind::Branch => p::blocker_branch(&b.name),
        PurgeBlockerKind::Tag => p::blocker_tag(&b.name),
        PurgeBlockerKind::RemoteTracking => p::blocker_remote_tracking(&b.name),
        PurgeBlockerKind::Stash => p::blocker_stash(&b.name),
        PurgeBlockerKind::Worktree => p::blocker_worktree(&b.name),
        PurgeBlockerKind::UndoPin => p::blocker_undo_pin(&b.name),
        PurgeBlockerKind::Notes => p::blocker_notes(&b.name),
        PurgeBlockerKind::Replace => p::blocker_replace(&b.name),
        PurgeBlockerKind::Other => p::blocker_other(&b.name),
    }
}

fn host_name(host: HostKind) -> M {
    match host {
        HostKind::GitHub => p::HOST_GITHUB,
        HostKind::GitLab => p::HOST_GITLAB,
        HostKind::AzureDevOps => p::HOST_AZURE_DEVOPS,
        HostKind::Bitbucket => p::HOST_BITBUCKET,
        HostKind::Other => p::HOST_OTHER,
    }
}

fn host_step_text(step: HostStep) -> M {
    match step {
        HostStep::RotateSecret => p::HOST_ROTATE_SECRET,
        HostStep::PushRewritten => p::HOST_PUSH_REWRITTEN,
        HostStep::TellCollaborators => p::HOST_TELL_COLLABORATORS,
        HostStep::GithubSupport => p::HOST_GITHUB_SUPPORT,
        HostStep::GithubForks => p::HOST_GITHUB_FORKS,
        HostStep::GithubRecreate => p::HOST_GITHUB_RECREATE,
        HostStep::GitlabCleanup => p::HOST_GITLAB_CLEANUP,
        HostStep::GitlabExpire => p::HOST_GITLAB_EXPIRE,
        HostStep::GitlabRecreate => p::HOST_GITLAB_RECREATE,
        HostStep::AzureSupport => p::HOST_AZURE_SUPPORT,
        HostStep::AzureRecreate => p::HOST_AZURE_RECREATE,
        HostStep::BitbucketSupport => p::HOST_BITBUCKET_SUPPORT,
        HostStep::BitbucketForks => p::HOST_BITBUCKET_FORKS,
        HostStep::BitbucketRecreate => p::HOST_BITBUCKET_RECREATE,
        HostStep::ServerGc => p::HOST_SERVER_GC,
    }
}

/// The first link of a host's steps (the English text is the one that names the address; every
/// translation keeps it).
pub fn host_link(steps: &[HostStep]) -> Option<String> {
    steps.iter().find_map(|s| {
        let text = s.text();
        let at = text.find("https://")?;
        let link: String = text[at..]
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != ')')
            .collect();
        Some(link.trim_end_matches(['.', ',', ';']).to_string())
    })
}

/// The job's phase name in the interface language.
fn step_text(phase: &str) -> String {
    let steps = [
        (PurgeStep::Checking, p::STEP_CHECKING),
        (PurgeStep::Pins, p::STEP_PINS),
        (PurgeStep::Reflogs, p::STEP_REFLOGS),
        (PurgeStep::Collecting, p::STEP_COLLECTING),
        (PurgeStep::Verifying, p::STEP_VERIFYING),
    ];
    steps
        .iter()
        .find(|(s, _)| s.name() == phase)
        .map_or_else(|| phase.to_string(), |(_, m)| m.get().to_string())
}

fn entry_line(e: &PurgeEntryInfo) -> String {
    if e.rewrite {
        p::entry_rewrite(e.id, &e.label)
    } else {
        p::entry_also(e.id, &e.label)
    }
}

// ---- the model -------------------------------------------------------------------------------------------

impl RewriteView {
    pub fn purge_open(&self) -> bool {
        self.purge.is_some()
    }

    /// The screen, while it is open.
    pub fn purge_screen(&self) -> Option<&PurgeScreen> {
        self.purge.as_ref()
    }

    /// A purge is running: the workbench cannot be closed or left.
    pub fn purging(&self) -> bool {
        self.purge.as_ref().is_some_and(PurgeScreen::running)
    }

    /// Opens the screen and asks for the check. `standalone`: closing it closes the workbench too (the
    /// palette's way in).
    pub fn open_purge(&mut self, standalone: bool, cx: &mut Context<Self>) {
        if self.busy() {
            return self.say(msg::desktop::HISTORY_PURGE_BUSY.get(), true, cx);
        }
        self.add_menu = None;
        self.load_menu = None;
        self.host.howto = None;
        self.purge = Some(PurgeScreen::new(standalone));
        self.purge_check(cx);
        cx.notify();
    }

    /// Asks the daemon what a purge would do and what blocks it.
    pub fn purge_check(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &mut self.purge else {
            return;
        };
        if s.checking || s.running {
            return;
        }
        s.error = None;
        s.checking = true;
        let fut = self.backend.call_typed::<PurgeCheck>(
            OperationKind::RewritePurgeCheck,
            serde_json::to_value(&s.args).unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.on_purge_check(answer, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn on_purge_check(
        &mut self,
        answer: Result<PurgeCheck, gitpoulpi_core::Error>,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = &mut self.purge else {
            return;
        };
        s.checking = false;
        match answer {
            Ok(check) => {
                let ids: Vec<u64> = check
                    .entries
                    .iter()
                    .filter(|e| e.rewrite)
                    .map(|e| e.id)
                    .collect();
                if !ids.is_empty() {
                    s.args = PurgeArgs {
                        entries: ids,
                        all: false,
                    };
                }
                let last = check.outcome.blockers.len().saturating_sub(1);
                s.cursor = s.cursor.min(last);
                s.check = Some(check);
            }
            Err(error) => s.error = Some(crate::daemon::host::failure_text(&error)),
        }
        cx.notify();
    }

    /// The fix of blocker `index`: fetch, or (after a question) drop; a blocker with no fix copies its name.
    pub fn purge_fix(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(s) = &mut self.purge else {
            return;
        };
        if s.busy() || s.outcome.is_some() {
            return;
        }
        s.cursor = index;
        let Some(blocker) = s.blockers().get(index).cloned() else {
            return;
        };
        match fix_of(&blocker) {
            Fix::Fetch => {
                s.error = None;
                s.fixing = true;
                let fut = self.backend.call_typed::<serde_json::Value>(
                    OperationKind::FetchAll,
                    serde_json::json!({ "opts": { "prune": true } }),
                );
                self.after_fix(fut, cx);
            }
            Fix::Drop(id) => self.ask_drop(blocker.name, id, cx),
            Fix::None => self.purge_copy(index, cx),
        }
        cx.notify();
    }

    fn after_fix(
        &mut self,
        fut: crate::daemon::activity::Typed<serde_json::Value>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                let Some(s) = &mut this.purge else {
                    return;
                };
                s.fixing = false;
                let failure = answer.err().map(|e| crate::daemon::host::failure_text(&e));
                this.backend.with_link(|l| l.request_refresh());
                // The check again; a failure stays shown (`purge_check` clears it).
                this.purge_check(cx);
                if let Some(s) = &mut this.purge {
                    s.error = failure;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The stash is work: asks before it is dropped.
    fn ask_drop(&mut self, name: String, id: u32, cx: &mut Context<Self>) {
        let me = cx.entity().downgrade();
        let spec = Spec {
            title: p::drop_title(&name),
            lines: vec![p::drop_prompt(&name)],
            choices: vec![
                Choice::destructive(p::DROP_YES.get()),
                Choice::new(p::DROP_NO.get()),
            ],
            hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
            highlight_first: false,
            yes_no_keys: false,
        };
        self.ask(cx, spec, move |ix, cx| {
            if ix != 0 {
                return;
            }
            let _ = me.update(cx, |this, cx| {
                let Some(s) = &mut this.purge else {
                    return;
                };
                s.error = None;
                s.fixing = true;
                let fut = this.backend.call_typed::<serde_json::Value>(
                    OperationKind::StashDrop,
                    serde_json::json!({ "id": id }),
                );
                this.after_fix(fut, cx);
                cx.notify();
            });
        });
    }

    /// Copies the name of blocker `index`.
    pub fn purge_copy(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(s) = &mut self.purge else {
            return;
        };
        let Some(name) = s.blockers().get(index).map(|b| b.name.clone()) else {
            return;
        };
        s.cursor = index;
        cx.write_to_clipboard(ClipboardItem::new_string(name));
        self.notice = Some(Notice {
            text: format!("{} ({})", p::BUTTON_COPY.get(), p::WHAT_NAME.get()),
            error: false,
        });
        cx.notify();
    }

    /// Copies the first link of host `index`'s steps.
    pub fn purge_copy_link(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(link) = self
            .purge
            .as_ref()
            .and_then(|s| s.check.as_ref())
            .and_then(|c| c.hosts.get(index))
            .and_then(|h| host_link(&h.steps))
        else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        self.notice = Some(Notice {
            text: format!("{} ({})", p::BUTTON_COPY_LINK.get(), p::WHAT_LINK.get()),
            error: false,
        });
        cx.notify();
    }

    /// "Purge": asks the question (the run is irreversible); nothing is highlighted, a stray Enter answers
    /// nothing.
    pub fn purge_request(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &self.purge else {
            return;
        };
        if !s.can_purge() {
            return;
        }
        let mut lines = vec![p::CONFIRM_INTRO.get().to_string()];
        if let Some(check) = &s.check {
            lines.push(p::confirm_undo(check.entries.len() as u64));
            for e in check.entries.iter().take(6) {
                lines.push(format!("  {}", entry_line(e)));
            }
            if check.entries.len() > 6 {
                lines.push(format!("  (+{})", check.entries.len() - 6));
            }
            let o = &check.outcome;
            lines.push(p::objects_lost(o.old_commits, o.old_blobs));
            lines.push(p::reflog_lost(o.reflog_entries, o.reflogs.len()));
        }
        let me = cx.entity().downgrade();
        let spec = Spec {
            title: p::CONFIRM_TITLE.get().to_string(),
            lines,
            choices: vec![
                Choice::destructive(p::CONFIRM_YES.get()),
                Choice::new(p::CONFIRM_NO.get()),
            ],
            hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
            highlight_first: false,
            yes_no_keys: false,
        };
        self.ask(cx, spec, move |ix, cx| {
            if ix == 0 {
                let _ = me.update(cx, |this, cx| this.purge_run(cx));
            }
        });
    }

    /// Runs the purge: a job that cannot be stopped.
    fn purge_run(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &mut self.purge else {
            return;
        };
        if !s.can_purge() {
            return;
        }
        s.error = None;
        s.progress = None;
        s.running = true;
        let fut = self.backend.call_typed::<PurgeOutcome>(
            OperationKind::RewritePurge,
            serde_json::to_value(&s.args).unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| this.on_purge_run(answer, cx));
        })
        .detach();
        // The job's own progress, while it runs.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let alive = this
                .update(cx, |this, cx| {
                    let Some(s) = &mut this.purge else {
                        return false;
                    };
                    if !s.running {
                        return false;
                    }
                    if let Some(progress) =
                        crate::daemon::activity::running_progress(OperationKind::RewritePurge)
                    {
                        s.progress = Some(progress);
                        cx.notify();
                    }
                    true
                })
                .unwrap_or(false);
            if !alive {
                break;
            }
        })
        .detach();
        cx.notify();
    }

    fn on_purge_run(
        &mut self,
        answer: Result<PurgeOutcome, gitpoulpi_core::Error>,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = &mut self.purge else {
            return;
        };
        s.running = false;
        s.progress = None;
        match answer {
            Ok(outcome) if outcome.status == PurgeStatus::Blocked => {
                s.error = Some(p::OUTCOME_BLOCKED.get().to_string());
                self.purge_check_keep_error(cx);
            }
            Ok(outcome) => {
                s.outcome = Some(outcome);
                // The history the findings were read in is gone.
                self.secrets.stale = true;
                self.size.stale = true;
                self.backend.with_link(|l| l.request_refresh());
            }
            Err(error) => {
                s.error = Some(crate::daemon::host::failure_text(&error));
                self.purge_check_keep_error(cx);
            }
        }
        cx.notify();
    }

    /// The check again with the failure kept on screen (`purge_check` clears it).
    fn purge_check_keep_error(&mut self, cx: &mut Context<Self>) {
        let keep = self.purge.as_mut().and_then(|s| s.error.take());
        self.purge_check(cx);
        if let Some(s) = &mut self.purge {
            s.error = keep;
        }
    }

    /// The cross, Escape: closes the screen, unless the purge is running (it cannot be stopped). Opened by
    /// the palette, it closes the workbench too.
    pub fn purge_close(&mut self, cx: &mut Context<Self>) {
        let Some(s) = &self.purge else {
            return;
        };
        if s.running() {
            return;
        }
        let standalone = s.standalone;
        self.purge = None;
        if standalone {
            cx.emit(super::RewriteEvent::Close);
        }
        cx.notify();
    }

    pub fn purge_move(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(s) = &mut self.purge else {
            return;
        };
        let n = s.blockers().len();
        if n == 0 {
            return;
        }
        s.cursor = (s.cursor as isize + delta).clamp(0, n as isize - 1) as usize;
        cx.notify();
    }

    /// A key while the purge screen is open. `true` when it was used.
    pub fn purge_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(s) = &self.purge else {
            return false;
        };
        let cursor = s.cursor;
        match key {
            "escape" => self.purge_close(cx),
            "up" | "k" => self.purge_move(-1, cx),
            "down" | "j" => self.purge_move(1, cx),
            "enter" => self.purge_fix(cursor, cx),
            "c" => self.purge_copy(cursor, cx),
            "r" => self.purge_check(cx),
            "p" => self.purge_request(cx),
            _ => return false,
        }
        true
    }

    // ---- painting ------------------------------------------------------------------------------------------

    /// The purge screen, in place of the workbench's body.
    pub(super) fn purge_panel(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(s) = &self.purge else {
            return div().into_any_element();
        };
        let (muted, warning, danger, success, hover, sel) = (
            skin.muted,
            skin.warning,
            skin.danger,
            skin.success,
            skin.hover,
            skin.selection,
        );
        let text = |t: String| div().text_sm().child(t);
        let mut body = v_flex()
            .id("purge-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_3()
            .gap_1()
            .child(text(p::INTRO.get().to_string()).text_color(muted))
            .child(text(p::ROTATE_FIRST.get().to_string()).text_color(warning));
        if let Some(out) = &s.outcome {
            body = match out.status {
                PurgeStatus::Purged => {
                    body.child(text(p::done(out.old_objects)).text_color(success))
                }
                _ => body.child(text(p::incomplete(out.remaining)).text_color(danger)),
            };
        }
        match &s.check {
            None if s.checking => {
                body = body.child(text(p::CHECKING.get().to_string()).text_color(muted));
            }
            None => {}
            Some(check) => {
                if s.outcome.is_none() {
                    if check.entries.is_empty() {
                        body = body.child(text(p::NOTHING.get().to_string()).text_color(muted));
                    } else {
                        body = body.child(
                            text(p::UNDO_LOST.get().to_string())
                                .pt_2()
                                .font_weight(gpui_kit::FontWeight::BOLD),
                        );
                        for e in &check.entries {
                            body = body.child(
                                text(format!("  {}", entry_line(e)))
                                    .when(!e.rewrite, |d| d.text_color(muted)),
                            );
                        }
                        let o = &check.outcome;
                        body = body
                            .child(text(p::objects_lost(o.old_commits, o.old_blobs)).pt_2())
                            .child(text(p::reflog_lost(o.reflog_entries, o.reflogs.len())))
                            .child(text(p::NO_STOP.get().to_string()).text_color(warning));
                        if o.blockers.is_empty() {
                            body = body
                                .child(text(p::READY.get().to_string()).pt_2().text_color(success));
                        } else {
                            body = body.child(
                                text(p::BLOCKERS_TITLE.get().to_string())
                                    .pt_2()
                                    .text_color(danger),
                            );
                            for (ix, b) in o.blockers.iter().enumerate() {
                                let fix = fix_of(b);
                                let label = match fix {
                                    Fix::Fetch => msg::rewrite_purge::BUTTON_FETCH.get(),
                                    Fix::Drop(_) => p::BUTTON_DROP.get(),
                                    Fix::None => p::BUTTON_COPY.get(),
                                };
                                body = body.child(
                                    h_flex()
                                        .id(("purge-blocker", ix))
                                        .gap_2()
                                        .items_center()
                                        .px_1()
                                        .rounded(zpx(3.0))
                                        .hover(move |d| d.bg(hover))
                                        .when(ix == s.cursor, move |d| d.bg(sel))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(s) = &mut this.purge {
                                                s.cursor = ix;
                                            }
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_sm()
                                                .child(blocker_text(b)),
                                        )
                                        .child(
                                            button(skin, ("purge-fix", ix), label, false)
                                                .when(s.busy(), |d| d.opacity(0.5))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.purge_fix(ix, cx)
                                                })),
                                        ),
                                );
                            }
                            body =
                                body.child(text(p::NOT_READY.get().to_string()).text_color(muted));
                        }
                    }
                }
                if !check.hosts.is_empty() {
                    body = body.child(
                        text(p::HOSTS_HEADING.get().to_string())
                            .pt_3()
                            .font_weight(gpui_kit::FontWeight::BOLD),
                    );
                    for (i, host) in check.hosts.iter().enumerate() {
                        body = body.child(
                            text(p::host_title(&host.remote, host_name(host.host).get()))
                                .pt_1()
                                .font_weight(gpui_kit::FontWeight::BOLD),
                        );
                        for step in &host.steps {
                            body = body
                                .child(text(format!("- {}", host_step_text(*step).get())).pl_2());
                        }
                        if host_link(&host.steps).is_some() {
                            body = body.child(
                                h_flex().pl_2().child(
                                    button(
                                        skin,
                                        ("purge-copy-link", i),
                                        p::BUTTON_COPY_LINK.get(),
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| this.purge_copy_link(i, cx),
                                    )),
                                ),
                            );
                        }
                    }
                }
            }
        }
        // The footer as the terminal UI's: the running line and the warning that it cannot be stopped, or a
        // failure (or the check under way) above the hint, then the buttons.
        let (message, hint): (Option<(String, gpui_kit::Hsla)>, (String, gpui_kit::Hsla)) =
            if s.running {
                let (phase, percent) = s.progress.clone().unwrap_or((None, None));
                let step = phase
                    .as_deref()
                    .map(step_text)
                    .unwrap_or_else(|| p::STEP_CHECKING.get().to_string());
                (
                    Some((p::running(step, percent.unwrap_or(0)), skin.text)),
                    (p::NO_STOP.get().to_string(), skin.warning),
                )
            } else {
                let message = if let Some(error) = &s.error {
                    Some((error.clone(), danger))
                } else if s.checking && s.check.is_some() {
                    Some((p::CHECKING.get().to_string(), muted))
                } else {
                    None
                };
                (message, (p::HINT.get().to_string(), muted))
            };
        let done = s.outcome.is_some();
        v_flex()
            .id("purge")
            .flex_1()
            .min_h_0()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .p_2()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(
                        div()
                            .flex_1()
                            .text_base()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(p::SCREEN_TITLE.get().to_string()),
                    )
                    .child(
                        // The panel's cross, a plain glyph as the terminal UI's.
                        div()
                            .id("purge-close")
                            .px_1()
                            .text_color(muted)
                            .cursor_pointer()
                            .hover({
                                let text = skin.text;
                                move |d| d.text_color(text)
                            })
                            .child("\u{00D7}")
                            .when(s.running, |d| d.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| this.purge_close(cx))),
                    ),
            )
            .child(body)
            .child(
                v_flex()
                    .gap_1()
                    .p_2()
                    .border_t_1()
                    .border_color(skin.border)
                    .children(message.map(|(text, color)| {
                        div()
                            .id("purge-message")
                            .debug_selector(|| "purge-message".into())
                            .text_sm()
                            .text_color(color)
                            .child(text)
                    }))
                    .child(
                        div()
                            .id("purge-line")
                            .debug_selector(|| "purge-line".into())
                            .text_sm()
                            .text_color(hint.1)
                            .child(hint.0),
                    )
                    .when(!s.running, |d| {
                        d.child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .when(!done, |d| {
                                    d.child(
                                        button_or_off(
                                            skin,
                                            "purge-run",
                                            p::BUTTON_PURGE.get(),
                                            true,
                                            s.can_purge(),
                                        )
                                        .debug_selector(|| "purge-run".into())
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.purge_request(cx)),
                                        ),
                                    )
                                    .child(
                                        button_or_off(
                                            skin,
                                            "purge-check",
                                            p::BUTTON_CHECK.get(),
                                            false,
                                            !s.busy(),
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.purge_check(cx)),
                                        ),
                                    )
                                })
                                .child(
                                    button(skin, "purge-cancel", t::BTN_CLOSE.get(), done)
                                        .debug_selector(|| "purge-cancel".into())
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.purge_close(cx)),
                                        ),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }
}
