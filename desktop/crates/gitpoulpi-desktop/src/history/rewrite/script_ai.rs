//! "Write a script with AI" (`palette.rewrite_script_ai`, the button under a Script rule's text): a form asks
//! what the script must do, "What is sent" shows the exact system prompt and the request (author, date and
//! subject of a few commits only when its box is ticked: off by default, never file contents), the answer
//! replaces the script in the rule and is marked "written by AI" until the user changes it.
//!
//! **The AI only writes.** It never previews, tests or applies; the user reads, tests and previews it.

use gitpoulpi_core::domain::rewrite::{Rule, RuleKind, ScriptLanguage, ScriptSource};
use gitpoulpi_core::domain::RepoRef;
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::rewrite_ai as t;
use gitpoulpi_link::ai_request::{
    rewrite_prompt_preview, rewrite_user_message, AiAnswer, AiOutcome, AiRequest,
};
use gpui_kit::{Context, Window};

use super::RewriteView;
use crate::ai::exec::Gates;
use crate::ai::gates::Questions;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};

/// How many commits the sample holds at most.
pub const SAMPLE_MAX: usize = 20;

impl RewriteView {
    /// Whether the button is offered: AI is on and the script is an embedded Lua one with its text in the rule.
    pub fn script_ai_offered(&self) -> bool {
        crate::ai::enabled()
            && self.script_text().is_some()
            && self.script_ref().is_some_and(|s| !s.language.is_external())
    }

    /// `palette.rewrite_script_ai` from the workbench entry: a new Script rule, then the form.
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

    /// The form. Refused with a notice when AI is off or another request runs.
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
        let sample = self.scope_ctx.sample.len().min(SAMPLE_MAX);
        let mut fields = vec![Field::area(
            t::DLG_PROMPT_LABEL.get(),
            t::DLG_EXAMPLE.get(),
            "",
        )];
        let mut intro = vec![if sample == 0 {
            t::DLG_SAMPLE_NONE.get().to_string()
        } else {
            t::DLG_SAMPLE_OFF.get().to_string()
        }];
        if sample > 0 {
            fields.push(Field::check(t::dlg_sample(sample as u64), false));
        }
        if self.script_text().is_some_and(|s| !s.trim().is_empty()) {
            intro.push(t::DLG_REPLACES.get().to_string());
        }
        let spec = FormSpec {
            title: format!("{} {}", crate::agent_view::SPARK, t::DLG_TITLE.get()),
            intro,
            fields,
            submit: msg::desktop::AI_REVIEW_SENT_BUTTON.get().to_string(),
            cancel: gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
        };
        let me = cx.entity().downgrade();
        form_dialog::open(
            window,
            cx,
            spec,
            |v| {
                if v.text(0).trim().is_empty() {
                    Err(t::DLG_NEED_TEXT.get().to_string())
                } else {
                    Ok(())
                }
            },
            move |v, window, cx| {
                let instruction = v.text(0).to_string();
                let with_sample = sample > 0 && v.check(1);
                let _ = me.update(cx, |this, cx| {
                    this.show_script_sent(instruction, with_sample, window, cx)
                });
            },
        );
    }

    /// "What is sent": the system prompt and the request, then Send or Cancel. Nothing leaves before Send.
    fn show_script_sent(
        &mut self,
        instruction: String,
        with_sample: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let gates = Gates {
            questions: Questions::new(self.backend.notifier().clone()),
        };
        let repo = RepoRef::from_root(&self.backend.repo_root());
        let preview = match rewrite_prompt_preview(&gates, self.backend.session(), &repo) {
            Ok(preview) => preview,
            Err(why) => return self.say(why, true, cx),
        };
        let sample: Vec<gitpoulpi_app::rewrite_scope::SampleRow> = if with_sample {
            self.scope_ctx
                .sample
                .iter()
                .take(SAMPLE_MAX)
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let user = rewrite_user_message(&instruction, &sample);
        let mut lines = vec![t::DLG_SENT_SYSTEM.get().to_string()];
        lines.extend(preview.system.lines().map(str::to_string));
        lines.push(String::new());
        lines.push(t::DLG_SENT_USER.get().to_string());
        lines.extend(user.lines().map(str::to_string));
        let me = cx.entity().downgrade();
        let handle = window.window_handle();
        dialogs::open(
            window,
            cx,
            Spec {
                title: gitpoulpi_i18n::msg::ai_privacy::title(&preview.via),
                lines,
                choices: vec![
                    Choice::new(gitpoulpi_i18n::msg::ai_privacy::SEND.get()),
                    Choice::new(gitpoulpi_i18n::msg::ai_privacy::CANCEL.get()),
                ],
                hint: gitpoulpi_i18n::msg::ai_privacy::HINT.get().to_string(),
                highlight_first: false,
                yes_no_keys: false,
            },
            move |ix, cx| {
                if ix != 0 {
                    return;
                }
                let (instruction, sample) = (instruction.clone(), sample.clone());
                let me = me.clone();
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.send_ai_script(instruction, sample, window, cx)
                        });
                    });
                });
            },
            || {},
        );
    }

    /// Starts the request; the answer fills the script.
    fn send_ai_script(
        &mut self,
        instruction: String,
        sample: Vec<gitpoulpi_app::rewrite_scope::SampleRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let me = cx.entity().downgrade();
        let rule = self.rules.cursor;
        let started = crate::ai::start(
            AiRequest::RewriteScript {
                instruction,
                sample,
            },
            &self.backend.clone(),
            window,
            cx,
            move |outcome, window, cx| {
                let _ = me.update(cx, |this, cx| this.on_ai_script(rule, outcome, window, cx));
            },
        );
        match started {
            Ok(line) => self.say(line, false, cx),
            Err(why) => self.say(why, true, cx),
        }
    }

    fn on_ai_script(
        &mut self,
        rule: usize,
        outcome: AiOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            AiOutcome::Done(_, Ok(AiAnswer::RewriteScript(out))) => {
                self.put_ai_script(rule, out.script, !out.problems.is_empty(), window, cx)
            }
            AiOutcome::Done(_, Err(why)) => self.say(why, true, cx),
            AiOutcome::Canceled(_) => {
                self.say(gitpoulpi_i18n::msg::window::AI_CANCELED.get(), false, cx)
            }
            AiOutcome::Done(..) => {}
        }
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
