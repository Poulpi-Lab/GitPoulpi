//! How a step is executed: the pure decisions, shared by every frontend.
//!
//! The command layer needs the window (`CommandCtx`), so the executing itself
//! lives in `event_loop/window/sequence.rs`. What does not need a window is
//! here: resolving a step id to its palette command, which kind of step it
//! is, which submitted action counts as its own, and the template variables.

use crate::sequence_machine::StepOptions;
use crate::Action;
use gitpoulpi_app::palette::{command_id, PaletteCommand, PALETTE_COMMANDS};
use gitpoulpi_config::sequences::{expand_template, TemplateVars};
use gitpoulpi_config::AiAction;

/// The palette command of a step id, and its label in the UI language.
pub fn resolve(id: &str) -> (Option<PaletteCommand>, String) {
    match PALETTE_COMMANDS
        .iter()
        .find(|e| command_id(&e.command) == id)
    {
        Some(entry) => (Some(entry.command), entry.label.get().to_string()),
        None => (None, id.replace('_', " ")),
    }
}

/// What kind of step this is, i.e. how the glue runs and waits for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// Stage everything.
    Stage,
    /// Commit (the composer's message, or `options.message`).
    Commit,
    /// Push the current branch.
    Push,
    /// Force push with lease (always asks).
    ForcePush,
    /// An AI request whose end the run waits for.
    Ai(AiAction),
    /// The AI composer's grouping into commits.
    Compose,
    /// The stash message prompt (a dialog the person answers).
    StashMessage,
    /// Create a worktree; `choose` starts from a branch of `options.branch`.
    Worktree { choose: bool },
    /// Open a worktree as a tab.
    OpenWorktreeInTab,
    /// Open the AI agent in the tab's folder.
    AgentHere,
    /// Open the tab's folder with an Open in entry, by label.
    OpenInLabel,
    /// Returns at once, nothing to wait for.
    Instant,
    /// Any other palette command: run it, the first action it submits is the
    /// step's.
    Action,
}

pub fn plan(id: &str) -> Plan {
    match id {
        "stage_all" => Plan::Stage,
        "commit" | "commit_now" => Plan::Commit,
        "push" => Plan::Push,
        "force_push_with_lease" => Plan::ForcePush,
        "ai_generate_commit_message" => Plan::Ai(AiAction::CommitMessage),
        "ai_compose_commits" => Plan::Compose,
        "ai_generate_stash_message" => Plan::StashMessage,
        "create_worktree_from_current_branch" => Plan::Worktree { choose: false },
        "create_worktree_choose_branch" => Plan::Worktree { choose: true },
        "open_worktree_in_tab" => Plan::OpenWorktreeInTab,
        "tab_open_agent_here" => Plan::AgentHere,
        "tab_open_in" => Plan::OpenInLabel,
        "tab_dir_terminal" | "tab_open_in_default" => Plan::Instant,
        _ => Plan::Action,
    }
}

/// Which submitted action counts as the step's own (so a stray stage click
/// during a pause cannot take the ticket of a commit).
pub fn accepts(plan: Plan) -> fn(&Action) -> bool {
    match plan {
        Plan::Stage => |a| matches!(a, Action::StageAll),
        Plan::Commit => |a| matches!(a, Action::Commit { .. }),
        Plan::Push | Plan::ForcePush => {
            |a| matches!(a, Action::Push { .. } | Action::PullThenPush { .. })
        }
        Plan::Compose => |a| matches!(a, Action::ComposeCommits { .. }),
        _ => |_| true,
    }
}

/// The variables of a template, from the repository's current branch.
pub fn expand(template: &str, branch: &str, exists: &dyn Fn(&str) -> bool) -> String {
    let now = gitpoulpi_core::time::unix_now();
    let secs = now.rem_euclid(86_400);
    let time = format!("{:02}-{:02}", secs / 3600, (secs % 3600) / 60);
    let date = gitpoulpi_core::time::civil_date(now);
    expand_template(
        template,
        &TemplateVars {
            branch,
            date: &date,
            time: &time,
        },
        exists,
    )
}

/// What a step needs from the frontend beyond submitting an action: the parts
/// of a run only a window can do. A frontend handles each one, or refuses the
/// step with a reason, when [`Plan::need`] names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontendNeed {
    /// An AI request whose end the run waits for (commit message, ...).
    Ai(AiAction),
    /// The AI composer: a request, then a review of the proposed commits.
    AiCompose,
    /// The stash message prompt a person answers.
    StashPrompt,
    /// The worktree form; `choose` starts from a branch of `options.branch`.
    Worktree { choose: bool },
    /// Open the worktree the run made as a tab (`open_tab`): the next steps
    /// act there.
    OpenWorktreeTab,
    /// The push chooser (no `remote` option to push to).
    PushChooser,
    /// The force push's confirmation.
    ConfirmForcePush,
    /// Open the AI agent (`profile`, may be empty) in the tab's folder.
    OpenAgent { profile: String },
    /// Open the folder with an Open in entry by `label`.
    OpenIn { label: String },
    /// Open a terminal or the default Open in entry (returns at once).
    OpenTerminal,
}

impl Plan {
    /// The frontend part of this step, `None` when submitting an action
    /// covers it. A push that names its `remote` (`has_remote`) needs no
    /// chooser.
    pub fn need(self, options: &StepOptions, has_remote: bool) -> Option<FrontendNeed> {
        Some(match self {
            Plan::Ai(kind) => FrontendNeed::Ai(kind),
            Plan::Compose => FrontendNeed::AiCompose,
            Plan::StashMessage => FrontendNeed::StashPrompt,
            Plan::Worktree { choose } => FrontendNeed::Worktree { choose },
            Plan::OpenWorktreeInTab => FrontendNeed::OpenWorktreeTab,
            Plan::Push if !has_remote => FrontendNeed::PushChooser,
            Plan::ForcePush => FrontendNeed::ConfirmForcePush,
            Plan::AgentHere => FrontendNeed::OpenAgent {
                profile: options.text("profile").unwrap_or("").to_string(),
            },
            Plan::OpenInLabel => FrontendNeed::OpenIn {
                label: options.text("label").unwrap_or("").to_string(),
            },
            Plan::Instant => FrontendNeed::OpenTerminal,
            Plan::Stage | Plan::Commit | Plan::Push | Plan::Action => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_and_needs() {
        assert_eq!(plan("stage_all"), Plan::Stage);
        assert_eq!(plan("anything_else"), Plan::Action);
        let none = StepOptions::default();
        assert_eq!(plan("stage_all").need(&none, false), None);
        assert_eq!(
            plan("ai_compose_commits").need(&none, false),
            Some(FrontendNeed::AiCompose)
        );
        assert_eq!(plan("push").need(&none, true), None);
        assert_eq!(
            plan("push").need(&none, false),
            Some(FrontendNeed::PushChooser)
        );
        let mut t = toml::Table::new();
        t.insert("profile".into(), "claude".into());
        assert_eq!(
            plan("tab_open_agent_here").need(&StepOptions(t), false),
            Some(FrontendNeed::OpenAgent {
                profile: "claude".into()
            })
        );
    }

    #[test]
    fn accepts_only_the_steps_own_action() {
        assert!(accepts(Plan::Stage)(&Action::StageAll));
        assert!(!accepts(Plan::Commit)(&Action::StageAll));
        assert!(accepts(Plan::Action)(&Action::StageAll));
    }

    #[test]
    fn resolve_falls_back_to_the_id() {
        let (cmd, label) = resolve("no_such_command");
        assert!(cmd.is_none());
        assert_eq!(label, "no such command");
        assert!(resolve("stage_all").0.is_some());
    }
}
