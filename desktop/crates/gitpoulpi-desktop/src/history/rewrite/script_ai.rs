//! "Write a script with AI" (`palette.rewrite_script_ai`, the button under a Script rule's text): one dialog,
//! as the terminal UI's (`rewrite_view/script_ai.rs`), asks what the script must do, shows what is sent (the
//! exact system prompt and the request; author, date and subject of a few commits only when its box is
//! ticked: off by default, never file contents) and sends it ([`super::script_ai_dialog`]); the answer
//! replaces the script in the rule and is marked "written by AI" until the user changes it.
//!
//! **The AI only writes.** It never previews, tests or applies; the user reads, tests and previews it.

use gitpoulpi_core::domain::rewrite::{Rule, RuleKind, ScriptLanguage, ScriptSource};
use gitpoulpi_core::domain::RepoRef;
use gitpoulpi_i18n::msg::rewrite_ai as t;
use gitpoulpi_link::ai_request::{rewrite_prompt_preview, AiAnswer, AiOutcome, AiRequest};
use gpui_kit::{Context, WeakEntity, Window};

use super::script_ai_dialog::{ScriptAiDialog, Seed};
use super::RewriteView;
use crate::ai::exec::Gates;
use crate::ai::gates::Questions;

/// How many commits the sample holds at most.
pub const SAMPLE_MAX: usize = 20;

impl RewriteView {
    /// Whether the button is offered: AI is on and the script is an embedded Lua one with its text in the rule.
    pub fn script_ai_offered(&self) -> bool {
        crate::ai::enabled()
            && self.script_text().is_some()
            && self.script_ref().is_some_and(|s| !s.language.is_external())
    }

    /// `palette.rewrite_script_ai` from the workbench entry: a new Script rule, then the dialog.
    pub(super) fn open_ai_script_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !crate::ai::enabled() {
            return self.say(t::DLG_OFF.get(), true, cx);
        }
        self.add_template(
            gitpoulpi_app::palette::vocab::rewrite_view::RuleTemplate::Script,
            window,
            cx,
        );
        self.open_ai_script(window, cx);
    }

    /// The dialog (one dialog, as the terminal UI's: the request, the sample box, "What is sent" and Send).
    /// Refused with a notice when AI is off or another request runs.
    pub fn open_ai_script(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !crate::ai::enabled() {
            return self.say(t::DLG_OFF.get(), true, cx);
        }
        if crate::ai::running() {
            return self.say(t::BUSY.get(), true, cx);
        }
        if self.run.is_busy() || !self.script_ai_offered() {
            return;
        }
        self.add_menu = None;
        self.load_menu = None;
        let gates = Gates {
            questions: Questions::new(self.backend.notifier().clone()),
        };
        let repo = RepoRef::from_root(&self.backend.repo_root());
        let system = rewrite_prompt_preview(&gates, self.backend.session(), &repo)
            .map(|p| (p.system, p.via));
        // The terminal UI's `ai_replaces`: the starter script is not work the answer would replace.
        let starter = gitpoulpi_app::rewrite_rules::form::starter_for(ScriptLanguage::Lua).trim();
        let replaces = self
            .script_text()
            .is_some_and(|s| !s.trim().is_empty() && s.trim() != starter);
        let seed = Seed {
            owner: cx.entity().downgrade(),
            system,
            sample: self
                .scope_ctx
                .sample
                .iter()
                .take(SAMPLE_MAX)
                .cloned()
                .collect(),
            replaces,
        };
        super::script_ai_dialog::open(seed, window, cx);
    }

    /// Starts the request; the answer fills the script and closes `dialog`, a failure goes back to it.
    pub(super) fn send_ai_script(
        &mut self,
        instruction: String,
        sample: Vec<gitpoulpi_app::rewrite_scope::SampleRow>,
        dialog: WeakEntity<ScriptAiDialog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let me = cx.entity().downgrade();
        let rule = self.rules.cursor;
        crate::ai::start(
            AiRequest::RewriteScript {
                instruction,
                sample,
            },
            &self.backend.clone(),
            window,
            cx,
            move |outcome, window, cx| match outcome {
                AiOutcome::Done(_, Ok(AiAnswer::RewriteScript(out))) => {
                    let _ = dialog.update(cx, |d, cx| d.done(window, cx));
                    let _ = me.update(cx, |this, cx| {
                        this.put_ai_script(rule, out.script, !out.problems.is_empty(), window, cx)
                    });
                }
                AiOutcome::Done(_, Err(why)) => {
                    let _ = dialog.update(cx, |d, cx| d.stopped(why, true, cx));
                }
                AiOutcome::Canceled(_) => {
                    let why = gitpoulpi_i18n::msg::window::AI_CANCELED.get().to_string();
                    let _ = dialog.update(cx, |d, cx| d.stopped(why, false, cx));
                }
                AiOutcome::Done(..) => {
                    let _ = dialog.update(cx, |d, cx| d.done(window, cx));
                }
            },
        )
        .map(|_| ())
    }

    /// The model's script: into rule `rule`, marked, never previewed, tested or applied.
    pub fn put_ai_script(
        &mut self,
        rule: usize,
        script: String,
        problems: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Rule {
            kind: RuleKind::Script(s),
            ..
        }) = self.recipe.rules.get_mut(rule)
        else {
            return self.say(t::CLOSED.get(), true, cx);
        };
        if s.language.is_external() {
            s.language = ScriptLanguage::Lua;
        }
        s.source = ScriptSource::Inline { text: script };
        self.rules.cursor = rule;
        self.touch();
        self.reset_detail(window, cx);
        self.script_edited(cx);
        self.script.ai_mark = self.script_key();
        if problems {
            self.say(t::DONE_PROBLEMS.get(), true, cx)
        } else {
            self.say(t::DONE.get(), false, cx)
        }
    }
}
