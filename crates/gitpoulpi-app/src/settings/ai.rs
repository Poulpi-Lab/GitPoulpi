//! The AI page's shared vocabulary and the repository AI page's rows.
//!
//! [`AiScope`] says where an AI row is saved, [`AiSection`] names a block of
//! the page that has instructions (its title, the help of its profile row and
//! its `config.toml` key). [`repo_rows`] builds the Repo-Specific Settings > AI
//! page: one block per action, each row an override of the global page. A
//! frontend turns each [`AiRowTarget`] into its own edit (the instructions
//! are edited in a multi-line editor, the profile and mode are choices) and
//! saves overrides into `repo-state.toml`.
//!
//! The blocks a frontend adds itself (the code review context rows) are
//! marked by a [`RepoAiPiece::Slot`] at the place they go.

mod profile;

pub use profile::{
    arg_purpose_text, env_purpose_text, profile_rows, ProfileCtx, TestView, ENV_MASK,
};

use super::lists::ai_profiles::{mode_label, profile_option};
use super::{Action, Control, Row, Target};
use gitpoulpi_config::{AiAction, AiConfig, RepoInstructionsMode};
use gitpoulpi_i18n::{msg::ai_page as t, M};
use gitpoulpi_session::RepoPreferences;

/// Where an AI row is saved: `config.toml`, or this repository's
/// `RepoPreferences::ai_overrides` (`.gitpoulpi/repo-state.toml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiScope {
    Global,
    Repo,
}

/// A block of the page that has instructions: the global one, or an action's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiSection {
    Global,
    Action(AiAction),
    /// The base prompt of the writing help on a host
    /// (`ai.hosting_reply.base_prompt`): global only, no repository twin.
    HostingBase,
}

impl AiSection {
    pub fn title(self) -> &'static str {
        match self {
            Self::Global => t::TITLE_GLOBAL,
            Self::Action(AiAction::CommitMessage) => t::TITLE_COMMIT_MESSAGE,
            Self::Action(AiAction::ExplainChanges) => t::TITLE_EXPLAIN,
            Self::Action(AiAction::StashMessage) => t::TITLE_STASH,
            Self::Action(AiAction::PullRequestDescription) => t::TITLE_PULL_REQUEST,
            Self::Action(AiAction::CommitComposer) => t::TITLE_COMPOSER,
            Self::Action(AiAction::ConflictResolve) => t::TITLE_CONFLICT_RESOLVE,
            Self::Action(AiAction::CodeReview) => gitpoulpi_i18n::msg::review_ai::TITLE_CODE_REVIEW,
            Self::Action(AiAction::SplitCommit) => t::TITLE_SPLIT_COMMIT,
            Self::Action(AiAction::RewriteScript) => gitpoulpi_i18n::msg::rewrite_ai::TITLE,
            Self::Action(AiAction::RewriteRules) => gitpoulpi_i18n::msg::rewrite_rules_ai::TITLE,
            Self::Action(AiAction::WorktreeName) => t::TITLE_WORKTREE_NAME,
            Self::Action(AiAction::HostingReply) => t::TITLE_HOSTING_REPLY,
            Self::Action(AiAction::IssueBody) => t::TITLE_ISSUE_BODY,
            Self::Action(AiAction::SequenceDraft) => gitpoulpi_i18n::msg::sequence_ai::TITLE,
            Self::HostingBase => t::TITLE_HOSTING_BASE,
        }
        .get()
    }

    /// "The profile GitPoulpi will use to ...": what the action does, as a
    /// whole sentence (`repo`: the repository page's wording).
    pub fn profile_help(action: AiAction, repo: bool) -> &'static str {
        match (action, repo) {
            (AiAction::CommitMessage, false) => t::PROFILE_HELP_COMMIT_MESSAGE,
            (AiAction::ExplainChanges, false) => t::PROFILE_HELP_EXPLAIN,
            (AiAction::StashMessage, false) => t::PROFILE_HELP_STASH,
            (AiAction::PullRequestDescription, false) => t::PROFILE_HELP_PULL_REQUEST,
            (AiAction::CommitComposer, false) => t::PROFILE_HELP_COMPOSER,
            (AiAction::SplitCommit, false) => t::PROFILE_HELP_SPLIT_COMMIT,
            (AiAction::RewriteScript, false) => gitpoulpi_i18n::msg::rewrite_ai::PROFILE_HELP,
            (AiAction::RewriteRules, false) => gitpoulpi_i18n::msg::rewrite_rules_ai::PROFILE_HELP,
            (AiAction::WorktreeName, false) => t::PROFILE_HELP_WORKTREE_NAME,
            (AiAction::WorktreeName, true) => t::REPO_PROFILE_HELP_WORKTREE_NAME,
            (AiAction::HostingReply, false) => t::PROFILE_HELP_HOSTING_REPLY,
            (AiAction::HostingReply, true) => t::REPO_PROFILE_HELP_HOSTING_REPLY,
            (AiAction::IssueBody, false) => t::PROFILE_HELP_ISSUE_BODY,
            (AiAction::IssueBody, true) => t::REPO_PROFILE_HELP_ISSUE_BODY,
            (AiAction::SequenceDraft, false) => gitpoulpi_i18n::msg::sequence_ai::PROFILE_HELP,
            (AiAction::SequenceDraft, true) => gitpoulpi_i18n::msg::sequence_ai::REPO_PROFILE_HELP,
            (AiAction::ConflictResolve, false) => t::PROFILE_HELP_CONFLICT_RESOLVE,
            (AiAction::CodeReview, false) => {
                gitpoulpi_i18n::msg::review_ai::PROFILE_HELP_CODE_REVIEW
            }
            (AiAction::CommitMessage, true) => t::REPO_PROFILE_HELP_COMMIT_MESSAGE,
            (AiAction::ExplainChanges, true) => t::REPO_PROFILE_HELP_EXPLAIN,
            (AiAction::StashMessage, true) => t::REPO_PROFILE_HELP_STASH,
            (AiAction::PullRequestDescription, true) => t::REPO_PROFILE_HELP_PULL_REQUEST,
            (AiAction::CommitComposer, true) => t::REPO_PROFILE_HELP_COMPOSER,
            (AiAction::SplitCommit, true) => t::REPO_PROFILE_HELP_SPLIT_COMMIT,
            (AiAction::RewriteScript, true) => gitpoulpi_i18n::msg::rewrite_ai::REPO_PROFILE_HELP,
            (AiAction::RewriteRules, true) => {
                gitpoulpi_i18n::msg::rewrite_rules_ai::REPO_PROFILE_HELP
            }
            (AiAction::ConflictResolve, true) => t::REPO_PROFILE_HELP_CONFLICT_RESOLVE,
            (AiAction::CodeReview, true) => {
                gitpoulpi_i18n::msg::review_ai::REPO_PROFILE_HELP_CODE_REVIEW
            }
        }
        .get()
    }

    /// The `config.toml` key holding this section's instructions.
    pub fn key(self) -> String {
        match self {
            Self::Global => "ai.global_instructions".to_string(),
            Self::Action(a) => format!("ai.actions.{}.instructions", a.key()),
            Self::HostingBase => "ai.hosting_reply.base_prompt".to_string(),
        }
    }
}

impl AiSection {
    /// The quick-insert chips: (button text, sentence appended). The
    /// sentence is sent to the model, so it is read with `english()`.
    pub fn chips(self) -> &'static [(M, M)] {
        match self {
            Self::Global => &[
                (t::CHIP_RESPOND_LANGUAGE, t::CHIP_RESPOND_LANGUAGE_TEXT),
                (t::CHIP_CONCISE, t::CHIP_CONCISE_TEXT),
                (t::CHIP_IMPERATIVE, t::CHIP_IMPERATIVE_TEXT),
                (t::CHIP_TECHNICAL, t::CHIP_TECHNICAL_TEXT),
                (t::CHIP_CASUAL, t::CHIP_CASUAL_TEXT),
            ],
            Self::Action(AiAction::CommitMessage) => &[
                (t::CHIP_CONVENTIONAL, t::CHIP_CONVENTIONAL_TEXT),
                (t::CHIP_LIMIT_50, t::CHIP_LIMIT_50_TEXT),
                (t::CHIP_ISSUE_NUMBERS, t::CHIP_ISSUE_NUMBERS_TEXT),
                (t::CHIP_NO_BODY, t::CHIP_NO_BODY_TEXT),
                (t::CHIP_WHAT_WHY, t::CHIP_WHAT_WHY_TEXT),
                (t::CHIP_IMPERATIVE, t::CHIP_IMPERATIVE_TEXT),
            ],
            Self::Action(AiAction::ExplainChanges) => &[
                (t::CHIP_BUSINESS_IMPACT, t::CHIP_BUSINESS_IMPACT_TEXT),
                (t::CHIP_BULLETS, t::CHIP_BULLETS_TEXT),
                (t::CHIP_COMPONENTS, t::CHIP_COMPONENTS_TEXT),
                (t::CHIP_BEGINNER, t::CHIP_BEGINNER_TEXT),
            ],
            Self::Action(AiAction::StashMessage) => &[
                (t::CHIP_TASK_CONTEXT, t::CHIP_TASK_CONTEXT_TEXT),
                (t::CHIP_ACTION_VERBS, t::CHIP_ACTION_VERBS_TEXT),
                (t::CHIP_BRANCH_NAME, t::CHIP_BRANCH_NAME_TEXT),
            ],
            Self::Action(AiAction::PullRequestDescription) => &[
                (t::CHIP_TESTING, t::CHIP_TESTING_TEXT),
                (t::CHIP_BREAKING, t::CHIP_BREAKING_TEXT),
                (t::CHIP_REVIEWER, t::CHIP_REVIEWER_TEXT),
            ],
            Self::Action(AiAction::ConflictResolve) => &[
                (t::CHIP_MINIMAL, t::CHIP_MINIMAL_TEXT),
                (t::CHIP_KEEP_BOTH, t::CHIP_KEEP_BOTH_TEXT),
            ],
            Self::Action(AiAction::CodeReview) => {
                use gitpoulpi_i18n::msg::review_ai as ra;
                &[
                    (ra::CHIP_SECURITY, ra::CHIP_SECURITY_TEXT),
                    (ra::CHIP_TESTS, ra::CHIP_TESTS_TEXT),
                    (ra::CHIP_NITS, ra::CHIP_NITS_TEXT),
                ]
            }
            Self::Action(AiAction::SplitCommit) => &[],
            Self::Action(AiAction::RewriteScript) => &[],
            Self::Action(AiAction::RewriteRules) => &[],
            Self::Action(AiAction::SequenceDraft) => &[],
            Self::Action(AiAction::WorktreeName) => &[],
            Self::Action(AiAction::HostingReply | AiAction::IssueBody) | Self::HostingBase => &[],
            Self::Action(AiAction::CommitComposer) => &[
                (t::CHIP_SMALL_COMMITS, t::CHIP_SMALL_COMMITS_TEXT),
                (t::CHIP_GROUP_FEATURE, t::CHIP_GROUP_FEATURE_TEXT),
                (t::CHIP_SEPARATE_REFACTORS, t::CHIP_SEPARATE_REFACTORS_TEXT),
                (t::CHIP_CONVENTIONAL, t::CHIP_CONVENTIONAL_TEXT),
            ],
        }
    }
}

/// What a row of the repository AI page edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiRowTarget {
    /// The repository instructions' combo: add to, or replace, the global
    /// instructions.
    RepoMode,
    /// An action's profile combo.
    ActionProfile(AiScope, AiAction),
    /// A section's instructions, edited in the multi-line editor.
    Instructions(AiScope, AiSection),
    // -- the selected connection profile ([`profile_rows`]) --
    ProfileName,
    ProfileKind,
    ProfileModel,
    ProfileBaseUrl,
    ProfileKey,
    ProfileCommand,
    ProfileArgs,
    /// The kind of agent (what the suggestions follow), apart from the
    /// command.
    ProfileHarness,
    /// The value of the n-th environment variable of the profile (in key
    /// order).
    ProfileEnv(usize),
    /// A combo: pick a suggested variable name or type `NAME` / `NAME=value`.
    ProfileEnvAdd,
    /// The HTTP provider preset combo.
    ProfilePreset,
    /// The local agent's option toggles (a combo whose pick adds or removes
    /// the option's arguments).
    ProfileOptions,
    /// The local agent's model, written as the harness's flag in the
    /// arguments.
    ProfileAgentModel,
    /// Headless or the virtual terminal.
    ProfileRunMode,
    /// The agent's working folder.
    ProfileWorkdir,
    /// Seconds before the agent is given up on.
    ProfileTimeout,
}

/// A button of the AI pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiRowButton {
    /// Drop this repository's override for an action.
    ResetRepo(AiAction),
    /// "Test connection" of the selected profile.
    Test,
    /// Open the agent once, visibly, in its working folder, so the user
    /// answers its first-run questions (folder trust, login...).
    OpenAgent,
    /// Type a new value for the n-th environment variable of the profile.
    EnvEdit(usize),
    /// Drop the n-th environment variable (its `[x]` button).
    EnvRemove(usize),
}

/// What [`repo_rows`] needs.
#[derive(Debug, Clone, Copy)]
pub struct RepoAiCtx<'a> {
    pub ai: &'a AiConfig,
    pub prefs: &'a RepoPreferences,
    /// The repository's folder name, for the heading.
    pub repo_label: &'a str,
}

/// One piece of the repository AI page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoAiPiece {
    Row(Box<Row>),
    /// The frontend's own rows of this action go here (the code review
    /// context rows come after the Code review block).
    Slot(AiAction),
}

/// Repo-Specific Settings > AI. `built` says whether this build has an
/// action's feature (an action it lacks has no block).
pub fn repo_rows(cx: &RepoAiCtx<'_>, built: impl Fn(AiAction) -> bool) -> Vec<RepoAiPiece> {
    let ai = cx.ai;
    let row = |r: Row| RepoAiPiece::Row(Box::new(r));
    let mut out = vec![row(Row::heading(&t::repo_overrides(cx.repo_label)))];
    if !ai.enabled {
        // AI off: no per-repository AI control at all, only where to turn it
        // on.
        out.push(row(Row::plain(
            gitpoulpi_i18n::msg::settings_general::AI_ASSISTANT.get(),
            Control::Info(gitpoulpi_i18n::msg::merge::MSG_AI_OFF.get().into()),
            Target::None,
        )));
        return out;
    }
    let profile_names: Vec<String> = ai.profiles.iter().map(profile_option).collect();
    let repo_ai = &cx.prefs.ai_instructions;
    out.push(row(Row::heading(t::REPO_INSTRUCTIONS_HEADING.get())));
    out.push(row(Row::plain(
        t::COMBINE.get(),
        Control::Choice {
            options: RepoInstructionsMode::ALL
                .iter()
                .map(|m| mode_label(*m).to_string())
                .collect(),
            index: RepoInstructionsMode::ALL
                .iter()
                .position(|m| *m == repo_ai.mode)
                .unwrap_or(0),
        },
        Target::Ai(AiRowTarget::RepoMode),
    )
    .with_help(t::COMBINE_HELP.get())));
    let mut repo_area = Row::plain(
        t::CUSTOM_INSTRUCTIONS.get(),
        Control::Area(repo_ai.text.clone()),
        Target::Ai(AiRowTarget::Instructions(AiScope::Repo, AiSection::Global)),
    )
    .with_help(t::REPO_INSTRUCTIONS_HELP.get());
    if repo_ai.text.is_empty() {
        repo_area = repo_area.with_placeholder(t::NO_REPO_INSTRUCTIONS.get());
    }
    out.push(row(repo_area));
    for action in AiAction::ALL {
        if !built(action) {
            continue;
        }
        let section = AiSection::Action(action);
        let global = ai.actions.get(action);
        // Reads through the legacy `ai_presets` choice, like the resolver.
        let over = cx.prefs.ai_override(action.key(), ai).unwrap_or_default();
        out.push(row(Row::heading(section.title())));
        // What the global settings resolve this action to.
        let global_name = ai
            .profile(&global.profile)
            .or_else(|| ai.profile(&ai.default_profile))
            .or_else(|| ai.profiles.first())
            .map(|p| p.display_name().to_string())
            .unwrap_or_else(|| t::NO_PROFILE.get().to_string());
        let mut options = vec![t::use_global(&global_name)];
        options.extend(profile_names.iter().cloned());
        let index = ai
            .profiles
            .iter()
            .position(|p| !over.profile.is_empty() && p.id == over.profile)
            .map(|i| i + 1)
            .unwrap_or(0);
        out.push(row(Row::plain(
            t::PROFILE.get(),
            Control::Choice { options, index },
            Target::Ai(AiRowTarget::ActionProfile(AiScope::Repo, action)),
        )
        .with_help(AiSection::profile_help(action, true))));
        let mut area = Row::plain(
            t::CUSTOM_INSTRUCTIONS.get(),
            Control::Area(over.instructions.clone()),
            Target::Ai(AiRowTarget::Instructions(AiScope::Repo, section)),
        )
        .with_help(t::REPO_ACTION_HELP.get());
        if over.instructions.is_empty() {
            let shown = if global.instructions.is_empty() {
                t::NO_GLOBAL_INSTRUCTIONS.get()
            } else {
                global.instructions.as_str()
            };
            area = area.with_placeholder(shown);
        }
        out.push(row(area));
        if !over.is_empty() {
            out.push(row(Row::button(
                t::RESET_TO_GLOBAL.get(),
                Action::Ai(AiRowButton::ResetRepo(action)),
            )));
        }
        out.push(RepoAiPiece::Slot(action));
    }
    out
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use gitpoulpi_config::AiProfile;
    use gitpoulpi_config::AiProviderKind;

    fn ctx<'a>(ai: &'a AiConfig, prefs: &'a RepoPreferences) -> RepoAiCtx<'a> {
        RepoAiCtx {
            ai,
            prefs,
            repo_label: "demo",
        }
    }

    #[test]
    fn with_ai_off_only_the_pointer_to_the_switch_shows() {
        let ai = AiConfig::default();
        let prefs = RepoPreferences::default();
        let rows = repo_rows(&ctx(&ai, &prefs), |_| true);
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn every_built_action_has_a_block_and_a_reset_only_for_an_override() {
        let mut ai = AiConfig::default();
        ai.enabled = true;
        ai.profiles = vec![AiProfile::new("a", "A", AiProviderKind::OpenAi)];
        let mut prefs = RepoPreferences::default();
        let none = repo_rows(&ctx(&ai, &prefs), |a| a == AiAction::CommitMessage);
        assert_eq!(
            none.iter()
                .filter(|p| matches!(p, RepoAiPiece::Slot(_)))
                .count(),
            1
        );
        assert!(!none.iter().any(|p| matches!(
            p,
            RepoAiPiece::Row(r) if matches!(r.target, Target::Action(Action::Ai(_)))
        )));
        prefs.ai_overrides.insert(
            AiAction::CommitMessage.key().to_string(),
            gitpoulpi_config::AiActionSettings {
                instructions: "x".into(),
                ..Default::default()
            },
        );
        let some = repo_rows(&ctx(&ai, &prefs), |a| a == AiAction::CommitMessage);
        assert!(some.iter().any(|p| matches!(
            p,
            RepoAiPiece::Row(r) if matches!(
                r.target,
                Target::Action(Action::Ai(AiRowButton::ResetRepo(AiAction::CommitMessage)))
            )
        )));
    }
}
