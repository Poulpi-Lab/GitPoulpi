//! The Script rule's editor, in the detail pane under the script's text field: a live check (debounced, one
//! at a time, an answer for a text that is no longer on screen is dropped), the parameter fields (the shared
//! form's), "Test on selection" with its result table, and the AI button (`script_ai.rs`).
//!
//! Nothing here waits: the check and the test are daemon requests answered into the window. What is typed goes
//! into the rule at every key, so the rules list and the preview's out-of-date marker follow it. The test
//! cannot be stopped inside the daemon (it is a plain request bounded by the script's own limits): Cancel
//! forgets the answer.
//!
//! Restated from the terminal UI (`rewrite_view/script.rs`, extraction request): `key_of`, `CheckView`,
//! `result_lines`, the test blocker, the authored-hash list.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Duration;

use gitpoulpi_core::domain::rewrite::script::{ScriptCheck, ScriptTestRow};
use gitpoulpi_core::domain::rewrite::{
    script_hash, RewriteField, RuleKind, ScriptRef, ScriptSource, ScriptTrust,
};
use gitpoulpi_core::domain::{Oid, OperationKind};
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_ipc::rewrite::{ScriptCheckArgs, ScriptTestArgs};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::render::button;
use super::RewriteView;
use crate::theme::Skin;

/// The quiet time after the last edit before the check is sent.
const CHECK_DEBOUNCE: Duration = Duration::from_millis(350);

/// How many authored hashes are remembered.
const AUTHORED_MAX: usize = 64;

/// What the live check last learned, and the text it is about.
pub(super) enum CheckOutcome {
    Done(Box<ScriptCheck>),
    Failed(String),
}

/// A test of the script on some commits.
#[derive(Default)]
pub(super) enum TestState {
    #[default]
    Idle,
    Running {
        count: usize,
    },
    Done {
        rows: Vec<ScriptTestRow>,
        count: usize,
    },
    Failed(String),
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
    test: TestState,
    /// Bumped by every test and by Cancel.
    test_seq: u64,
    /// Content hashes of the scripts typed in this window (the last 64): vouched for on the next request, so a
    /// script written here runs without the trust question, while one that came with a recipe does not.
    authored: Vec<String>,
    /// The key of the script the AI wrote: the banner shows while the script on screen is still that one.
    pub(super) ai_mark: Option<u64>,
}

/// What the check line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckView {
    /// Nothing typed yet.
    Empty,
    Checking,
    /// Compiles; the entry point found.
    Ok(String),
    /// Compiles but defines no `rewrite_commit`.
    NoFunction,
    /// An external script that nobody trusted yet.
    Untrusted,
    /// An external script that answered the dry handshake.
    ExternalOk,
    /// `script:LINE: ...` problems.
    Problems(Vec<String>),
    Failed(String),
}

/// Identifies the text of a script (not its parameters): the check's answer is only shown while this matches.
pub(super) fn key_of(script: &ScriptRef) -> u64 {
    let mut h = DefaultHasher::new();
    std::mem::discriminant(&script.language).hash(&mut h);
    match &script.source {
        ScriptSource::Inline { text } => (0u8, text).hash(&mut h),
        ScriptSource::File { path } => (1u8, path).hash(&mut h),
    }
    h.finish()
}

fn field_label(field: &RewriteField) -> &'static str {
    match field {
        RewriteField::AuthorName => t::FLD_AUTHOR_NAME,
        RewriteField::AuthorEmail => t::FLD_AUTHOR_EMAIL,
        RewriteField::AuthorDate => t::FLD_AUTHOR_DATE,
        RewriteField::CommitterName => t::FLD_COMMITTER_NAME,
        RewriteField::CommitterEmail => t::FLD_COMMITTER_EMAIL,
        RewriteField::CommitterDate => t::FLD_COMMITTER_DATE,
        RewriteField::Message => t::FLD_MESSAGE,
        RewriteField::Tree => t::FLD_TREE,
        RewriteField::Signature => t::FLD_SIGNATURE,
        RewriteField::Encoding => t::FLD_ENCODING,
    }
    .get()
}

fn one_line(text: &str) -> String {
    text.trim_end().replace(['\n', '\r'], " ")
}

/// A line of the result table: the short id on the first line of each commit, the text, whether it is a
/// change.
pub struct ResultLine {
    pub commit: Option<String>,
    pub text: String,
    pub change: bool,
}

/// The table: a line per changed field, the script's `log` lines under their commit, and `no change` for a
/// commit the script left as it was.
pub fn result_lines(rows: &[ScriptTestRow]) -> Vec<ResultLine> {
    let mut out = Vec::new();
    for row in rows {
        let mut first = Some(row.commit.to_string().chars().take(7).collect::<String>());
        for change in &row.fields {
            out.push(ResultLine {
                commit: first.take(),
                text: format!(
                    "{}: {} -> {}",
                    field_label(&change.field),
                    one_line(&change.old),
                    one_line(&change.new)
                ),
                change: true,
            });
        }
        if row.fields.is_empty() {
            out.push(ResultLine {
                commit: first.take(),
                text: t::SCRIPT_NO_CHANGE.get().to_string(),
                change: false,
            });
        }
        for line in &row.log {
            out.push(ResultLine {
                commit: first.take(),
                text: t::script_log_line(one_line(line)),
                change: false,
            });
        }
    }
    out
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
        if self.script_blank() {
            return CheckView::Empty;
        }
        let external = self.script_ref().is_some_and(|s| s.language.is_external());
        match (&self.script.answer, self.script_key()) {
            (Some((k, outcome)), Some(key)) if *k == key => match outcome {
                CheckOutcome::Failed(why) => CheckView::Failed(why.clone()),
                CheckOutcome::Done(check) if !check.problems.is_empty() => {
                    CheckView::Problems(check.problems.clone())
                }
                CheckOutcome::Done(check) if external => match check.trust {
                    ScriptTrust::Untrusted => CheckView::Untrusted,
                    _ => CheckView::ExternalOk,
                },
                CheckOutcome::Done(check) => {
                    match check.functions.iter().find(|f| *f == "rewrite_commit") {
                        Some(f) => CheckView::Ok(f.clone()),
                        None => CheckView::NoFunction,
                    }
                }
            },
            _ => CheckView::Checking,
        }
    }

    /// The reason a test cannot start now, if any.
    pub fn test_blocker(&self) -> Option<String> {
        if self.script_ref().is_none() {
            return Some(t::SCRIPT_TEST_FIX_FIRST.get().to_string());
        }
        if matches!(self.script.test, TestState::Running { .. }) {
            return Some(t::B_BUSY.get().to_string());
        }
        if self.script_blank()
            || matches!(
                self.check_view(),
                CheckView::Problems(_) | CheckView::Failed(_)
            )
        {
            return Some(t::SCRIPT_TEST_FIX_FIRST.get().to_string());
        }
        if self.scope_ctx.test_commits.is_empty() {
            return Some(t::SCRIPT_TEST_NONE.get().to_string());
        }
        None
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

    /// Whether the AI wrote the script on screen and nobody changed it since.
    pub fn ai_mark_visible(&self) -> bool {
        self.script.ai_mark.is_some() && self.script.ai_mark == self.script_key()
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
        self.recipe
            .rules
            .iter()
            .filter_map(|rule| match &rule.kind {
                RuleKind::Script(s) if s.language.is_external() => match &s.source {
                    ScriptSource::Inline { text } => Some(script_hash(text)),
                    ScriptSource::File { .. } => None,
                },
                _ => None,
            })
            .filter(|h| self.script.authored.contains(h))
            .collect()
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
                cx.notify();
            });
        })
        .detach();
    }

    // ---- the test --------------------------------------------------------------------------------------

    /// "Test on selection": runs the script on the Log's selected commits, else the newest ones. Nothing is
    /// written.
    pub fn start_script_test(&mut self, cx: &mut Context<Self>) {
        if let Some(why) = self.test_blocker() {
            return self.say(why, true, cx);
        }
        let Some(script) = self.script_ref().cloned() else {
            return;
        };
        let commits: Vec<Oid> = self.scope_ctx.test_commits.clone();
        let count = commits.len();
        self.script.test_seq += 1;
        let seq = self.script.test_seq;
        self.script.test = TestState::Running { count };
        self.notice = None;
        let fut = self.backend.call_typed::<Vec<ScriptTestRow>>(
            OperationKind::RewriteScriptTest,
            serde_json::to_value(ScriptTestArgs {
                script,
                commits,
                vouched: self.vouched_hashes(),
            })
            .unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                if this.script.test_seq != seq {
                    return;
                }
                this.script.test = match answer {
                    Ok(rows) => TestState::Done { rows, count },
                    Err(error) => TestState::Failed(crate::daemon::host::failure_text(&error)),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Cancel: the answer is forgotten when it comes.
    pub fn cancel_script_test(&mut self, cx: &mut Context<Self>) {
        if self.test_running() {
            self.script.test_seq += 1;
            self.script.test = TestState::Canceled;
            cx.notify();
        }
    }

    /// Edits invalidate a result table: it is about another text.
    pub(super) fn script_edited(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.script.test,
            TestState::Done { .. } | TestState::Failed(_)
        ) {
            self.script.test = TestState::Idle;
        }
        self.note_authored();
        self.schedule_check(cx);
    }

    // ---- the screen ------------------------------------------------------------------------------------

    fn check_line(&self) -> (String, bool) {
        match self.check_view() {
            CheckView::Empty => (String::new(), false),
            CheckView::Checking => (t::SCRIPT_CHECKING.get().to_string(), false),
            CheckView::Ok(f) => (t::script_check_ok(f), false),
            CheckView::NoFunction => (t::script_check_nofn("rewrite_commit"), true),
            CheckView::Untrusted => (t::SCRIPT_CHECK_UNTRUSTED.get().to_string(), true),
            CheckView::ExternalOk => (t::SCRIPT_CHECK_EXTERNAL_OK.get().to_string(), false),
            CheckView::Problems(p) => (p.join("\n"), true),
            CheckView::Failed(why) => (t::script_check_failed(why), true),
        }
    }

    /// The block under the script's fields: the check line, the buttons and the result table.
    pub(super) fn script_block(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.script_ref()?;
        let (line, bad) = self.check_line();
        let running = self.test_running();
        let blocked = self.test_blocker().is_some();
        let status = match &self.script.test {
            TestState::Idle => t::SCRIPT_TEST_IDLE.get().to_string(),
            TestState::Running { count } => t::script_testing(*count as u64),
            TestState::Done { rows, count } => {
                let changed = rows.iter().filter(|r| !r.fields.is_empty()).count();
                t::script_test_done(*count as u64, changed as u64)
            }
            TestState::Failed(why) => why.clone(),
            TestState::Canceled => t::SCRIPT_TEST_CANCELED.get().to_string(),
        };
        let failed = matches!(self.script.test, TestState::Failed(_));
        let (muted, danger) = (skin.muted, skin.danger);
        let mut block = v_flex().id("rewrite-script").gap_1().child(
            div()
                .id("rewrite-script-check")
                .text_xs()
                .text_color(if bad { danger } else { muted })
                .child(SharedString::from(line)),
        );
        if self.ai_mark_visible() {
            block = block.child(
                div()
                    .id("rewrite-script-ai-banner")
                    .text_xs()
                    .text_color(skin.accent)
                    .child(format!(
                        "{} {}",
                        crate::ai::SPARK,
                        gitpoulpi_i18n::msg::rewrite_ai::BANNER.get()
                    )),
            );
        }
        block = block.child(
            h_flex()
                .gap_1()
                .flex_wrap()
                .child(
                    button(
                        skin,
                        "rewrite-script-test",
                        format!("{} ({})", t::SCRIPT_BTN_TEST.get(), self.test_target()),
                        false,
                    )
                    .when(blocked, |d| d.opacity(0.5))
                    .on_click(cx.listener(|this, _, _, cx| this.start_script_test(cx))),
                )
                .when(running, |d| {
                    d.child(
                        button(
                            skin,
                            "rewrite-script-cancel",
                            t::SCRIPT_BTN_CANCEL.get(),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_script_test(cx))),
                    )
                })
                .when(self.script_ai_offered(), |d| {
                    d.child(
                        button(
                            skin,
                            "rewrite-script-ai",
                            format!(
                                "{} {}",
                                crate::ai::SPARK,
                                gitpoulpi_i18n::msg::rewrite_ai::BTN_WRITE.get()
                            ),
                            false,
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.open_ai_script(window, cx)),
                        ),
                    )
                }),
        );
        block = block.child(
            div()
                .id("rewrite-script-status")
                .text_xs()
                .text_color(if failed { danger } else { muted })
                .child(SharedString::from(status)),
        );
        for (ix, line) in self.test_lines().into_iter().enumerate() {
            block = block.child(
                h_flex()
                    .id(("rewrite-script-row", ix))
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .w(gpui_kit::px(64.0))
                            .flex_none()
                            .text_color(muted)
                            .child(line.commit.unwrap_or_default()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .when(!line.change, |d| d.text_color(muted))
                            .child(SharedString::from(line.text)),
                    ),
            );
        }
        Some(block.into_any_element())
    }
}
