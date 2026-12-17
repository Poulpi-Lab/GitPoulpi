//! The Script rule's model: a live check (debounced, one at a time, an answer for a text that is no longer on
//! screen is dropped), "Test on selection" with its result table, the trust question, and the detail pane's
//! check line. The editor itself is an overlay over the workbench (`script_editor.rs`, the terminal UI's
//! "Lua script" panel); the AI that writes a script is `script_ai.rs`.
//!
//! Nothing here waits: the check and the test are daemon requests answered into the window. What is typed goes
//! into the rule at every key, so the rules list and the preview's out-of-date marker follow it. The test
//! cannot be stopped inside the daemon (it is a plain request bounded by the script's own limits): Cancel
//! forgets the answer.
//!
//! The check line, the result table, the test blocker and the authored-hash list are the shared
//! `gitpoulpi_link::rewrite_script` (the terminal UI reads the same ones).

use std::time::{Duration, Instant};

use gitpoulpi_app::rewrite_rules::form::{script_header, FieldId};
use gitpoulpi_core::domain::rewrite::script::{parse_script_failure, ScriptCheck, ScriptTestRow};
use gitpoulpi_core::domain::rewrite::{
    script_hash, RewriteRefusal, RuleKind, ScriptRef, ScriptSource,
};
use gitpoulpi_core::domain::{Oid, OperationKind};
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_ipc::rewrite::{ScriptCheckArgs, ScriptTestArgs};
use gitpoulpi_link::rewrite_script::{
    check_view, key_of, one_line, result_lines, test_blocker, vouched_hashes, CheckOutcome,
    CheckView, ResultLine, TestGate,
};
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _,
};

use super::RewriteView;
use crate::theme::Skin;

/// The quiet time after the last edit before the check is sent.
const CHECK_DEBOUNCE: Duration = Duration::from_millis(350);

/// How many authored hashes are remembered.
const AUTHORED_MAX: usize = 64;

/// A test of the script on some commits (the terminal UI's `TestState`).
#[derive(Default)]
pub(super) enum TestState {
    #[default]
    Idle,
    Running {
        count: usize,
        since: Instant,
    },
    /// `key` is the text the rows are about: an edit since marks them out of date.
    Done {
        rows: Vec<ScriptTestRow>,
        count: usize,
        key: u64,
    },
    /// The script failed on `commit` (`None`: it did not compile, or the daemon refused).
    Failed {
        commit: Option<Oid>,
        reason: String,
    },
    Canceled,
}

/// All the Script rule's state besides the rule itself.
#[derive(Default)]
pub struct ScriptState {
    /// The latest answer of the check and the key of the text it is about.
    answer: Option<(u64, CheckOutcome)>,
    /// The key of the text whose check is scheduled or in flight.
    asked: Option<u64>,
    /// Bumped by every schedule: an older timer or answer is dropped.
    seq: u64,
    pub(super) test: TestState,
    /// Bumped by every test and by Cancel.
    test_seq: u64,
    /// Content hashes of the scripts typed in this window (the last 64): vouched for on the next request, so a
    /// script written here runs without the trust question, while one that came with a recipe does not.
    authored: Vec<String>,
    /// The key of the script the AI wrote: the mark shows while the script on screen is still that one.
    pub(super) ai_mark: Option<u64>,
    /// The editor overlay, while it is open.
    pub(super) editor: Option<super::script_editor::ScriptEditor>,
    /// A file's text is going into the script: it is not vouched for as typed here.
    pub(super) loading: bool,
}

impl RewriteView {
    // ---- queries ---------------------------------------------------------------------------------------

    /// The script of the rule under the cursor.
    pub fn script_ref(&self) -> Option<&ScriptRef> {
        match &self.recipe.rules.get(self.rules.cursor)?.kind {
            RuleKind::Script(s) => Some(s),
            _ => None,
        }
    }

    pub(super) fn script_text(&self) -> Option<&str> {
        match &self.script_ref()?.source {
            ScriptSource::Inline { text } => Some(text),
            ScriptSource::File { .. } => None,
        }
    }

    fn script_blank(&self) -> bool {
        match self.script_ref().map(|s| &s.source) {
            Some(ScriptSource::Inline { text }) => text.trim().is_empty(),
            Some(ScriptSource::File { path }) => path.trim().is_empty(),
            None => true,
        }
    }

    pub(super) fn script_key(&self) -> Option<u64> {
        self.script_ref().map(key_of)
    }

    /// What the check line says for the script under the cursor.
    pub fn check_view(&self) -> CheckView {
        check_view(
            gitpoulpi_app::features::REWRITE_SCRIPTS,
            self.script.answer.as_ref(),
            self.script_key(),
            self.script_blank(),
            self.script_ref().is_some_and(|s| s.language.is_external()),
        )
    }

    /// The reason a test cannot start now, if any.
    pub fn test_blocker(&self) -> Option<String> {
        let Some(script) = self.script_ref() else {
            return Some(t::SCRIPT_TEST_FIX_FIRST.get().to_string());
        };
        let missing = script_header(script, self.detail.file_header.as_ref())
            .map(|header| header.missing_params(&script.params))
            .unwrap_or_default();
        test_blocker(&TestGate {
            built: gitpoulpi_app::features::REWRITE_SCRIPTS,
            running: matches!(self.script.test, TestState::Running { .. }),
            blank: self.script_blank(),
            check: &self.check_view(),
            missing_params: &missing,
            no_commits: self.scope_ctx.test_commits.is_empty(),
        })
    }

    /// What the test would run on, in words.
    pub fn test_target(&self) -> String {
        let n = self.scope_ctx.test_commits.len() as u64;
        if self.scope_ctx.test_from_selection {
            t::script_test_selected(n)
        } else {
            t::script_test_newest(n)
        }
    }

    /// The result table lines of the last test.
    pub fn test_lines(&self) -> Vec<ResultLine> {
        match &self.script.test {
            TestState::Done { rows, .. } => result_lines(rows),
            _ => Vec::new(),
        }
    }

    pub fn test_running(&self) -> bool {
        matches!(self.script.test, TestState::Running { .. })
    }

    /// The status line under the Test button (the terminal UI's `paint_script_right`): the reason the button
    /// is flat, else what it would do; the count while running; the outcome; the failed commit and why.
    /// `true`: in the danger colour.
    pub fn test_status(&self) -> (Vec<String>, bool, bool) {
        let key = self.script_key().unwrap_or(0);
        match &self.script.test {
            TestState::Idle => (
                vec![self
                    .test_blocker()
                    .unwrap_or_else(|| t::SCRIPT_TEST_IDLE.get().to_string())],
                false,
                true,
            ),
            TestState::Canceled => (vec![t::SCRIPT_TEST_CANCELED.get().to_string()], false, true),
            TestState::Running { count, since } => (
                vec![format!(
                    "{} {}s",
                    t::script_testing(*count as u64),
                    since.elapsed().as_secs()
                )],
                false,
                false,
            ),
            TestState::Done {
                rows,
                count,
                key: k,
            } => {
                let changed = rows.iter().filter(|r| !r.fields.is_empty()).count();
                let mut s = t::script_test_done(*count as u64, changed as u64);
                if *k != key {
                    s = format!("{s} {}", t::SCRIPT_TEST_STALE.get());
                }
                (vec![s], false, false)
            }
            TestState::Failed { commit, reason } => {
                let mut lines = Vec::new();
                if let Some(c) = commit {
                    lines.push(t::script_failed_on(super::render::short(c)));
                }
                lines.push(reason.clone());
                (lines, true, false)
            }
        }
    }

    /// Whether the AI wrote the script on screen and nobody changed it since.
    pub fn ai_mark_visible(&self) -> bool {
        self.script.ai_mark.is_some() && self.script.ai_mark == self.script_key()
    }

    /// The parameter fields of the detail form: `(position in the form, index in the header)`.
    pub(super) fn param_fields(&self) -> Vec<(usize, usize)> {
        self.detail
            .fields
            .iter()
            .enumerate()
            .filter_map(|(at, f)| match f.id {
                FieldId::ScriptParam(i) => Some((at, i)),
                _ => None,
            })
            .collect()
    }

    // ---- authored hashes -------------------------------------------------------------------------------

    /// Remembers that the script under the cursor was typed here.
    pub(super) fn note_authored(&mut self) {
        let Some(text) = self.script_text() else {
            return;
        };
        let hash = script_hash(text);
        let authored = &mut self.script.authored;
        if !authored.contains(&hash) {
            authored.push(hash);
            let extra = authored.len().saturating_sub(AUTHORED_MAX);
            authored.drain(..extra);
        }
    }

    /// The hashes of the recipe's external inline scripts that were typed in this window: sent with the
    /// requests, so they run without the trust question. Never a script that only came with a recipe.
    pub(super) fn vouched_hashes(&self) -> Vec<String> {
        vouched_hashes(&self.recipe.rules, &self.script.authored)
    }

    // ---- the check -------------------------------------------------------------------------------------

    /// Schedules the check of the script on screen: [`CHECK_DEBOUNCE`] after the last change, at most the
    /// newest one is sent, and nothing when an answer for this text is already here.
    pub(super) fn schedule_check(&mut self, cx: &mut Context<Self>) {
        let key = if self.script_blank() {
            None
        } else {
            self.script_key()
        };
        let Some(key) = key else {
            self.script.asked = None;
            self.script.seq += 1;
            return;
        };
        let known = self.script.answer.as_ref().is_some_and(|(k, _)| *k == key);
        if known || self.script.asked == Some(key) {
            return;
        }
        self.script.asked = Some(key);
        self.script.seq += 1;
        let seq = self.script.seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CHECK_DEBOUNCE).await;
            let args = this
                .update(cx, |this, _| {
                    if this.script.seq != seq {
                        return None;
                    }
                    let script = this.script_ref().cloned()?;
                    Some((
                        key_of(&script),
                        this.backend.call_typed::<ScriptCheck>(
                            OperationKind::RewriteScriptCheck,
                            serde_json::to_value(ScriptCheckArgs {
                                script,
                                vouched: this.vouched_hashes(),
                            })
                            .unwrap_or_default(),
                        ),
                    ))
                })
                .ok()
                .flatten();
            let Some((key, fut)) = args else { return };
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                if this.script.seq != seq {
                    return;
                }
                this.script.asked = None;
                this.script.answer = Some((
                    key,
                    match answer {
                        Ok(check) => CheckOutcome::Done(Box::new(check)),
                        Err(error) => {
                            CheckOutcome::Failed(crate::daemon::host::failure_text(&error))
                        }
                    },
                ));
                this.sync_file_header();
                cx.notify();
            });
        })
        .detach();
    }

    /// The header of a script read from a file comes from the check (the terminal UI's `sync_file_header`).
    fn sync_file_header(&mut self) {
        let want = match (self.script_ref(), &self.script.answer, self.script_key()) {
            (Some(s), Some((k, CheckOutcome::Done(check))), Some(key))
                if matches!(s.source, ScriptSource::File { .. }) && *k == key =>
            {
                Some(check.header.clone())
            }
            _ => None,
        };
        if want != self.detail.file_header {
            self.detail.file_header = want;
            if let Some(rule) = self.recipe.rules.get(self.rules.cursor) {
                self.detail.rebuild(rule);
            }
        }
    }

    // ---- the test --------------------------------------------------------------------------------------

    /// "Test on selection": runs the script on the Log's selected commits, else the newest ones. Nothing is
    /// written. A refusal says why on the editor's note line (the workbench's notice when it is closed).
    pub fn start_script_test(&mut self, cx: &mut Context<Self>) {
        if let Some(why) = self.test_blocker() {
            return self.script_note(why, true, cx);
        }
        let Some(script) = self.script_ref().cloned() else {
            return;
        };
        let commits: Vec<Oid> = self.scope_ctx.test_commits.clone();
        let count = commits.len();
        self.script.test_seq += 1;
        let seq = self.script.test_seq;
        self.script.test = TestState::Running {
            count,
            since: Instant::now(),
        };
        if let Some(ed) = &mut self.script.editor {
            ed.note = None;
        }
        let fut = self.backend.call_typed::<Vec<ScriptTestRow>>(
            OperationKind::RewriteScriptTest,
            serde_json::to_value(ScriptTestArgs {
                script,
                commits,
                vouched: self.vouched_hashes(),
            })
            .unwrap_or_default(),
        );
        // The seconds count while it runs (the terminal UI repaints every frame).
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let going = this
                .update(cx, |this, cx| {
                    let going = this.script.test_seq == seq && this.test_running();
                    if going {
                        cx.notify();
                    }
                    going
                })
                .unwrap_or(false);
            if !going {
                break;
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                if this.script.test_seq != seq {
                    return;
                }
                this.script.test = match answer {
                    Ok(rows) => TestState::Done {
                        rows,
                        count,
                        key: this.script_key().unwrap_or(0),
                    },
                    Err(error) => match error.typed() {
                        Some(gitpoulpi_core::TypedError::RewriteRefused(
                            RewriteRefusal::ScriptFailed,
                            detail,
                        )) => {
                            let (commit, reason) = parse_script_failure(&detail);
                            TestState::Failed { commit, reason }
                        }
                        Some(gitpoulpi_core::TypedError::RewriteRefused(
                            RewriteRefusal::ScriptNotTrusted,
                            hash,
                        )) => {
                            this.ask_trust(hash, super::question::AfterTrust::Test, cx);
                            TestState::Idle
                        }
                        _ => TestState::Failed {
                            commit: None,
                            reason: crate::daemon::host::failure_text(&error),
                        },
                    },
                };
                if let Some(ed) = &mut this.script.editor {
                    ed.cursor = 0;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The daemon refused a script nobody trusted: asks. No answer is preselected.
    pub(super) fn ask_trust(
        &mut self,
        hash: String,
        then: super::question::AfterTrust,
        cx: &mut Context<Self>,
    ) {
        self.open_question(
            super::question::Question::TrustScript {
                hash,
                then,
                cursor: None,
            },
            cx,
        );
    }

    /// "Trust it": the daemon keeps the hash for this repository, then the refused action runs again (the
    /// terminal UI's `trust_script`).
    pub(super) fn trust_script(
        &mut self,
        hash: String,
        then: super::question::AfterTrust,
        cx: &mut Context<Self>,
    ) {
        let fut = self.backend.call_typed::<serde_json::Value>(
            OperationKind::RewriteTrustScript,
            serde_json::to_value(gitpoulpi_ipc::rewrite::TrustArgs {
                hash,
                label: "workbench".to_string(),
            })
            .unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(_) => {
                        // The check line was about an untrusted script.
                        this.script.answer = None;
                        this.script.asked = None;
                        this.schedule_check(cx);
                        match then {
                            super::question::AfterTrust::Preview => this.preview(cx),
                            super::question::AfterTrust::Test => this.start_script_test(cx),
                        }
                    }
                    Err(error) => this.say(crate::daemon::host::failure_text(&error), true, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Cancel: the answer is forgotten when it comes.
    pub fn cancel_script_test(&mut self, cx: &mut Context<Self>) {
        if self.test_running() {
            self.script.test_seq += 1;
            self.script.test = TestState::Canceled;
            cx.notify();
        }
    }

    /// The script changed: the check follows. A result table stays, marked out of date (its key is the old
    /// text's), as in the terminal UI.
    pub(super) fn script_edited(&mut self, cx: &mut Context<Self>) {
        self.schedule_check(cx);
    }

    // ---- the screen ------------------------------------------------------------------------------------

    /// The check line, as many lines as it has (the terminal UI's `check_text`): one for OK or checking, up to
    /// three problems. `true`: in the danger colour.
    pub fn check_lines(&self) -> (Vec<String>, bool) {
        let view = self.check_view();
        let bad = matches!(view, CheckView::Problems(_) | CheckView::Failed(_));
        let lines = match view {
            CheckView::NotBuilt => vec![t::SCRIPT_NOT_BUILT.get().to_string()],
            CheckView::Empty => Vec::new(),
            CheckView::Checking => vec![t::SCRIPT_CHECKING.get().to_string()],
            CheckView::Ok(f) => vec![t::script_check_ok(f)],
            CheckView::NoFunction => vec![t::script_check_nofn("rewrite_commit")],
            CheckView::Untrusted => vec![t::SCRIPT_CHECK_UNTRUSTED.get().to_string()],
            CheckView::ExternalOk => vec![t::SCRIPT_CHECK_EXTERNAL_OK.get().to_string()],
            CheckView::Failed(why) => vec![t::script_check_failed(why)],
            CheckView::Problems(p) => p.iter().map(|p| one_line(p)).take(3).collect(),
        };
        (lines, bad)
    }

    /// The detail pane's line under a script's fields (the terminal UI's `detail_check_line`): the check's
    /// first line.
    pub(super) fn detail_check(&self, skin: &Skin) -> Option<AnyElement> {
        self.script_ref()?;
        let (lines, bad) = self.check_lines();
        let line = lines.into_iter().next()?;
        Some(
            div()
                .id("rewrite-script-check")
                .debug_selector(|| "rewrite-script-check".into())
                .px_1()
                .truncate()
                .text_sm()
                .text_color(if bad { skin.danger } else { skin.muted })
                .child(SharedString::from(line))
                .into_any_element(),
        )
    }

    /// What loading, saving or a refused test said: the editor's note line, or the workbench's notice when
    /// the editor is closed.
    pub(super) fn script_note(&mut self, text: String, error: bool, cx: &mut Context<Self>) {
        match &mut self.script.editor {
            Some(ed) => {
                ed.note = Some(super::Notice { text, error });
                cx.notify();
            }
            None => self.say(text, error, cx),
        }
    }
}
