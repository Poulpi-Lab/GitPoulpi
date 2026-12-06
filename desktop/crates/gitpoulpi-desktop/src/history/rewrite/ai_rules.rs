//! "Create Rules with AI" (`rewrite.ai_rules`, the palette row, the workbench's button): one dialog, as the
//! terminal UI's (`rewrite_view/rules_ai.rs`), asks in plain words how the history must be rewritten, shows
//! what is sent (the exact system prompt and the request; the context only when its box is ticked: off by
//! default, never file contents) and sends it; the answer fills the workbench with the rules, scope and
//! settings the model proposes, and the dialog says what went in ([`dialog`]).
//!
//! **The AI only prepares. It never previews or applies.** The answer is `gitpoulpi_link::ai_data`'s plain
//! `RulesProposal`; [`RewriteView::put_ai_rules`] copies it into the recipe and marks the plan out of date
//! like any other edit, and the user reads, edits, previews and applies it themselves.

use gitpoulpi_core::domain::rewrite::Scope;
use gitpoulpi_core::domain::RepoRef;
use gitpoulpi_i18n::msg::{rewrite_ai as t, rewrite_rules_ai as r};
use gitpoulpi_link::ai_data::{ProposalProblem, RulesCtx, RulesProposal};
use gitpoulpi_link::ai_request::{rewrite_rules_prompt_preview, AiAnswer, AiOutcome, AiRequest};
use gpui_kit::{Context, WeakEntity, Window};

use super::{RewriteView, Tab};
use crate::ai::exec::Gates;
use crate::ai::gates::Questions;

pub mod dialog;
pub use dialog::RulesAiDialog;
use dialog::{Seed, Shown};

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

    /// `rewrite.ai_rules`: the dialog. Refused with a notice when AI is off or another request runs.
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
        let gates = Gates {
            questions: Questions::new(self.backend.notifier().clone()),
        };
        let repo = RepoRef::from_root(&self.backend.repo_root());
        let system = rewrite_rules_prompt_preview(&gates, self.backend.session(), &repo)
            .map(|p| (p.system, p.via));
        let seed = Seed {
            owner: cx.entity().downgrade(),
            system,
            context: self.rules_context(),
            have_rules: !self.recipe.rules.is_empty(),
        };
        dialog::open(seed, window, cx);
    }

    /// Starts the request; the answer fills the workbench and `dialog` shows what it did.
    pub(super) fn send_ai_rules(
        &mut self,
        description: String,
        context: RulesCtx,
        replace: bool,
        dialog: WeakEntity<RulesAiDialog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let me = cx.entity().downgrade();
        let request = AiRequest::RewriteRules {
            description,
            context,
        };
        crate::ai::start(
            request,
            &self.backend.clone(),
            window,
            cx,
            move |outcome, window, cx| {
                let shown = me
                    .update(cx, |this, cx| {
                        this.on_ai_rules(outcome, replace, window, cx)
                    })
                    .ok()
                    .flatten();
                if let Some(shown) = shown {
                    let _ = dialog.update(cx, |d, cx| d.answered(shown, window, cx));
                }
            },
        )
        .map(|_| ())
    }

    fn on_ai_rules(
        &mut self,
        outcome: AiOutcome,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Shown> {
        match outcome {
            AiOutcome::Done(_, Ok(AiAnswer::RewriteRules(proposal))) => Some(Shown::Result(
                self.put_ai_rules(*proposal, replace, window, cx),
            )),
            AiOutcome::Done(_, Err(why)) => Some(Shown::Failed(why, true)),
            AiOutcome::Canceled(_) => Some(Shown::Failed(
                gitpoulpi_i18n::msg::window::AI_CANCELED.get().to_string(),
                false,
            )),
            AiOutcome::Done(..) => None,
        }
    }

    /// The model's proposal: into the recipe (rules, scope, settings), never applied. The plan on screen is out
    /// of date, like after any edit. The lines the dialog then shows (`true`: a heading), none when everything
    /// went in and the model said nothing more: the dialog then closes, as the terminal UI's.
    pub fn put_ai_rules(
        &mut self,
        proposal: RulesProposal,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Vec<(String, bool)>> {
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
            return None;
        }
        let mut lines: Vec<(String, bool)> = vec![(
            if added == 0 {
                r::RES_NONE.get().to_string()
            } else {
                r::res_filled(self.recipe.rules.len())
            },
            true,
        )];
        if !problems.is_empty() {
            lines.push((String::new(), false));
            lines.push((r::RES_LEFT_OUT.get().to_string(), true));
            for p in &problems {
                lines.push((
                    if p.position == 0 {
                        r::res_setting(&p.what, &p.reason)
                    } else {
                        r::res_item(p.position, &p.what, &p.reason)
                    },
                    false,
                ));
            }
        }
        if !proposal.notes.is_empty() {
            lines.push((String::new(), false));
            lines.push((r::RES_NOTES.get().to_string(), true));
            lines.extend(proposal.notes.iter().map(|n| (n.clone(), false)));
        }
        lines.push((String::new(), false));
        lines.push((r::DLG_FOOTER.get().to_string(), false));
        Some(lines)
    }
}
