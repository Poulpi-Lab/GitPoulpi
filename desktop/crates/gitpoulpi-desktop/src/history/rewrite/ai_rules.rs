//! "Create Rules with AI" (`rewrite.ai_rules`, the palette row, the workbench's button): a form asks, in
//! plain words, how the history must be rewritten; "What is sent" shows the exact system prompt and the
//! request (the context only when its box is ticked: off by default, never file contents); the answer fills
//! the workbench with the rules, scope and settings the model proposes.
//!
//! **The AI only prepares. It never previews or applies.** The answer is `gitpoulpi_link::ai_data`'s plain
//! `RulesProposal`; [`RewriteView::put_ai_rules`] copies it into the recipe and marks the plan out of date
//! like any other edit, and the user reads, edits, previews and applies it themselves.

use gitpoulpi_core::domain::rewrite::Scope;
use gitpoulpi_core::domain::RepoRef;
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::{rewrite_ai as t, rewrite_rules_ai as r};
use gitpoulpi_link::ai_data::{ProposalProblem, RulesCtx, RulesProposal};
use gitpoulpi_link::ai_request::{
    rewrite_rules_prompt_preview, rewrite_rules_user_message, AiAnswer, AiOutcome, AiRequest,
};
use gpui_kit::{Context, Window};

use super::{RewriteView, Tab};
use crate::ai::exec::Gates;
use crate::ai::gates::Questions;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, Field, FormSpec};

impl RewriteView {
    /// What goes along when the box is ticked: the scope on screen, the branch and tag names and the authors
    /// of the commits the Log shows.
    fn rules_context(&self) -> RulesCtx {
        let ctx = &self.scope_ctx;
        let mut authors: Vec<(String, String)> = Vec::new();
        for row in &ctx.sample {
            let who = (row.author_name.clone(), row.author_email.clone());
            if !authors.contains(&who) {
                authors.push(who);
            }
        }
        RulesCtx {
            scope: match &self.recipe.scope {
                Scope::CurrentBranch { .. } => "the current branch", // i18n-english: sent to the model
                Scope::AllLocal => "every local branch and tag", // i18n-english: sent to the model
                Scope::Refs { .. } => "chosen branches and tags", // i18n-english: sent to the model
                Scope::Selection { .. } => "the selected commits", // i18n-english: sent to the model
                Scope::Range { .. } => "a range of commits", // i18n-english: sent to the model
            }
            .to_string(),
            current_branch: ctx.head_branch.clone(),
            refs: ctx
                .branches
                .iter()
                .chain(ctx.tags.iter())
                .cloned()
                .collect(),
            authors,
        }
    }

    /// `rewrite.ai_rules`: the form. Refused with a notice when AI is off or another request runs.
    pub fn open_ai_rules(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !crate::ai::enabled() {
            return self.say(t::DLG_OFF.get(), true, cx);
        }
        if crate::ai::running() {
            return self.say(t::BUSY.get(), true, cx);
        }
        if self.run.is_busy() {
            return;
        }
        self.add_menu = None;
        self.load_menu = None;
        let replace_row = !self.recipe.rules.is_empty();
        let mut fields = vec![
            Field::area(r::DLG_PROMPT_LABEL.get(), r::DLG_EXAMPLE.get(), ""),
            Field::check(r::DLG_CONTEXT.get(), false),
        ];
        if replace_row {
            fields.push(Field::check(r::DLG_REPLACE.get(), false));
        }
        let spec = FormSpec {
            title: format!("{} {}", crate::agent_view::SPARK, r::DLG_TITLE.get()),
            intro: vec![
                r::DLG_CONTEXT_OFF.get().to_string(),
                r::DLG_FOOTER.get().to_string(),
            ],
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
                if v.text(0).is_empty() {
                    Err(r::DLG_NEED_TEXT.get().to_string())
                } else {
                    Ok(())
                }
            },
            move |v, window, cx| {
                let description = v.text(0).to_string();
                let context = v.check(1);
                let replace = replace_row && v.check(2);
                let _ = me.update(cx, |this, cx| {
                    this.show_rules_sent(description, context, replace, window, cx)
                });
            },
        );
    }

    /// "What is sent": the system prompt and the request, then Send or Cancel. Nothing leaves before Send.
    fn show_rules_sent(
        &mut self,
        description: String,
        with_context: bool,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let gates = Gates {
            questions: Questions::new(self.backend.notifier().clone()),
        };
        let repo = RepoRef::from_root(&self.backend.repo_root());
        let preview = match rewrite_rules_prompt_preview(&gates, self.backend.session(), &repo) {
            Ok(preview) => preview,
            Err(why) => return self.say(why, true, cx),
        };
        let context = if with_context {
            self.rules_context()
        } else {
            RulesCtx::default()
        };
        let user = rewrite_rules_user_message(&description, &context);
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
                // The dialog answers inside an update of the window: the request starts right after it.
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        let _ = me.update(cx, |this, cx| {
                            this.send_ai_rules(description, context, replace, window, cx)
                        });
                    });
                });
            },
            || {},
        );
    }

    /// Starts the request; the answer fills the workbench.
    fn send_ai_rules(
        &mut self,
        description: String,
        context: RulesCtx,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let me = cx.entity().downgrade();
        let request = AiRequest::RewriteRules {
            description,
            context,
        };
        let started = crate::ai::start(
            request,
            &self.backend.clone(),
            window,
            cx,
            move |outcome, window, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.on_ai_rules(outcome, replace, window, cx)
                });
            },
        );
        match started {
            Ok(line) => self.say(line, false, cx),
            Err(why) => self.say(why, true, cx),
        }
    }

    fn on_ai_rules(
        &mut self,
        outcome: AiOutcome,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            AiOutcome::Done(_, Ok(AiAnswer::RewriteRules(proposal))) => {
                self.put_ai_rules(*proposal, replace, window, cx)
            }
            AiOutcome::Done(_, Err(why)) => self.say(why, true, cx),
            AiOutcome::Canceled(_) => {
                self.say(gitpoulpi_i18n::msg::window::AI_CANCELED.get(), false, cx)
            }
            AiOutcome::Done(..) => {}
        }
    }

    /// The model's proposal: into the recipe (rules, scope, settings), never applied. The plan on screen is out
    /// of date, like after any edit.
    pub fn put_ai_rules(
        &mut self,
        proposal: RulesProposal,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let replace = replace && !self.recipe.rules.is_empty();
        let mut problems = proposal.problems.clone();
        let first_new = if replace { 0 } else { self.recipe.rules.len() };
        if replace {
            self.recipe.rules.clear();
        }
        let added = proposal.rules.len();
        self.recipe.rules.extend(proposal.rules);
        if let Some(scope) = proposal.scope {
            let scope = match scope {
                Scope::Refs { refs } => {
                    let known: Vec<&String> = self
                        .scope_ctx
                        .branches
                        .iter()
                        .chain(self.scope_ctx.tags.iter())
                        .collect();
                    let (keep, drop): (Vec<String>, Vec<String>) =
                        refs.into_iter().partition(|r| known.contains(&r));
                    for name in drop {
                        problems.push(ProposalProblem {
                            position: 0,
                            what: "scope".into(),
                            reason: format!("no branch or tag named {name}"), // i18n-english: a detail like the checks of the other AI answers
                        });
                    }
                    (!keep.is_empty()).then_some(Scope::Refs { refs: keep })
                }
                other => Some(other),
            };
            if let Some(scope) = scope {
                self.recipe.scope = scope;
            }
        }
        let s = proposal.settings;
        if let Some(v) = s.include_tags {
            self.recipe.scope_options.include_tags = v;
        }
        if let Some(v) = s.committer {
            self.recipe.options.committer = v;
        }
        if let Some(v) = s.prune_empty {
            self.recipe.options.prune_empty = v;
        }
        if let Some(v) = s.update_message_hashes {
            self.recipe.options.update_message_hashes = v;
        }
        if let Some(v) = s.keep_backup_refs {
            self.recipe.options.keep_backup_refs = v;
        }
        // The first new rule is selected, so the user starts reading there.
        self.rules.cursor = first_new.min(self.recipe.rules.len().saturating_sub(1));
        self.preview_focus = false;
        self.tab = if self.tab.is_analysis() {
            Tab::Summary
        } else {
            self.tab
        };
        self.touch();
        self.reset_detail(window, cx);
        self.say(
            if added == 0 {
                r::RES_NONE.get().to_string()
            } else {
                r::done(added)
            },
            added == 0,
            cx,
        );
        if problems.is_empty() && proposal.notes.is_empty() && added > 0 {
            return;
        }
        let mut lines: Vec<String> = vec![if added == 0 {
            r::RES_NONE.get().to_string()
        } else {
            r::res_filled(self.recipe.rules.len())
        }];
        if !problems.is_empty() {
            lines.push(String::new());
            lines.push(r::RES_LEFT_OUT.get().to_string());
            for p in &problems {
                lines.push(if p.position == 0 {
                    r::res_setting(&p.what, &p.reason)
                } else {
                    r::res_item(p.position, &p.what, &p.reason)
                });
            }
        }
        if !proposal.notes.is_empty() {
            lines.push(String::new());
            lines.push(r::RES_NOTES.get().to_string());
            lines.extend(proposal.notes.iter().cloned());
        }
        lines.push(String::new());
        lines.push(r::DLG_FOOTER.get().to_string());
        dialogs::open(
            window,
            cx,
            Spec {
                title: format!("{} {}", crate::agent_view::SPARK, r::DLG_TITLE.get()),
                lines,
                choices: vec![Choice::new(r::RES_CLOSE.get())],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            |_, _| {},
            || {},
        );
    }
}
