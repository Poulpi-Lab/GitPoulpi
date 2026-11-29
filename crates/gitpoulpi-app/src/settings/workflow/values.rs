//! The Workflow page's values: the rows and buttons that are not plain config
//! keys, what the draft is compared against (this user's override), and the
//! words a combobox stores for a merge strategy, a finish mode or an issue
//! flow mode.

use gitpoulpi_core::workflow::{
    BranchPattern, FinishMode, IssueFlowMode, MergeStrategy, Token, Workflow, WorkflowOverride,
};
use gitpoulpi_i18n::msg::settings_workflow as t;

/// The rows of the Workflow page that are not plain config keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WfTarget {
    Template,
    BaseName,
    BaseAliases,
    BaseParent,
    BaseProtected,
    BaseMerge,
    BaseTag,
    BaseEnvironment,
    TopicId,
    TopicLabel,
    TopicPattern,
    TopicMore,
    TopicRegex,
    TopicParent,
    FinishInto,
    FinishMerge,
    FinishTag,
    TopicFinishMode,
    TopicDelete,
    HookAfterStart,
    HookBeforeFinish,
    IssueMode,
    IssueTitle,
    IssueLabels,
    IssueBranch,
    IssueWaitFor,
}

/// A button of the Workflow page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WfButton {
    Detect,
    UseDetected,
    Import,
    SaveShared,
    SaveMine,
    Discard,
}

/// What `override_from` could not express: nothing yet, kept for clarity.
pub fn override_from(shared: &Workflow, draft: &Workflow) -> WorkflowOverride {
    let mut o = WorkflowOverride::default();
    if draft.template != shared.template {
        o.template = Some(draft.template);
    }
    for b in &draft.bases {
        if shared.bases.iter().find(|s| s.name == b.name) != Some(b) {
            o.bases.push(b.clone());
        }
    }
    for s in &shared.bases {
        if !draft.bases.iter().any(|b| b.name == s.name) {
            o.disable_bases.push(s.name.clone());
        }
    }
    for tp in &draft.topics {
        if shared.topics.iter().find(|s| s.id == tp.id) != Some(tp) {
            o.topics.push(tp.clone());
        }
    }
    for s in &shared.topics {
        if !draft.topics.iter().any(|tp| tp.id == s.id) {
            o.disable_topics.push(s.id.clone());
        }
    }
    // The order is only stored when it differs from what the merge gives
    // without it: the shared order, then this user's own additions.
    let natural_bases: Vec<&str> = shared
        .bases
        .iter()
        .filter(|s| draft.bases.iter().any(|b| b.name == s.name))
        .map(|s| s.name.as_str())
        .chain(
            draft
                .bases
                .iter()
                .filter(|b| !shared.bases.iter().any(|s| s.name == b.name))
                .map(|b| b.name.as_str()),
        )
        .collect();
    let drafted: Vec<&str> = draft.bases.iter().map(|b| b.name.as_str()).collect();
    if drafted != natural_bases {
        o.base_order = draft.bases.iter().map(|b| b.name.clone()).collect();
    }
    let natural_topics: Vec<&str> = shared
        .topics
        .iter()
        .filter(|s| draft.topics.iter().any(|t| t.id == s.id))
        .map(|s| s.id.as_str())
        .chain(
            draft
                .topics
                .iter()
                .filter(|t| !shared.topics.iter().any(|s| s.id == t.id))
                .map(|t| t.id.as_str()),
        )
        .collect();
    let drafted: Vec<&str> = draft.topics.iter().map(|t| t.id.as_str()).collect();
    if drafted != natural_topics {
        o.topic_order = draft.topics.iter().map(|t| t.id.clone()).collect();
    }
    if draft.hooks != shared.hooks {
        o.hooks = Some(draft.hooks.clone());
    }
    if draft.issue_flow != shared.issue_flow {
        o.issue_flow = draft.issue_flow.clone();
    }
    o
}

pub(super) fn list_text(items: &[String]) -> String {
    items.join(", ")
}

pub(super) fn parse_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub(super) fn strategy_options() -> Vec<(String, String)> {
    vec![
        (t::DEFAULT.get().into(), String::new()),
        (t::MERGE_MERGE.get().into(), "merge".into()),
        (t::MERGE_SQUASH.get().into(), "squash".into()),
        (t::MERGE_REBASE.get().into(), "rebase".into()),
        (t::MERGE_FF.get().into(), "fast-forward".into()),
    ]
}

pub(super) fn strategy_value(s: Option<MergeStrategy>) -> String {
    match s {
        None => String::new(),
        Some(MergeStrategy::Merge) => "merge".into(),
        Some(MergeStrategy::Squash) => "squash".into(),
        Some(MergeStrategy::Rebase) => "rebase".into(),
        Some(MergeStrategy::FastForward) => "fast-forward".into(),
    }
}

pub(super) fn strategy_of(value: &str) -> Option<MergeStrategy> {
    match value {
        "merge" => Some(MergeStrategy::Merge),
        "squash" => Some(MergeStrategy::Squash),
        "rebase" => Some(MergeStrategy::Rebase),
        "fast-forward" => Some(MergeStrategy::FastForward),
        _ => None,
    }
}

pub(super) fn finish_mode_options() -> Vec<(String, String)> {
    vec![
        (t::DEFAULT.get().into(), String::new()),
        (t::MODE_LOCAL.get().into(), "local-merge".into()),
        (t::MODE_REQUEST.get().into(), "merge-request".into()),
        (t::MODE_ASK.get().into(), "ask".into()),
    ]
}

pub(super) fn finish_mode_value(m: Option<FinishMode>) -> String {
    match m {
        None => String::new(),
        Some(FinishMode::LocalMerge) => "local-merge".into(),
        Some(FinishMode::MergeRequest) => "merge-request".into(),
        Some(FinishMode::Ask) => "ask".into(),
    }
}

pub(super) fn finish_mode_of(value: &str) -> Option<FinishMode> {
    match value {
        "local-merge" => Some(FinishMode::LocalMerge),
        "merge-request" => Some(FinishMode::MergeRequest),
        "ask" => Some(FinishMode::Ask),
        _ => None,
    }
}

pub(super) fn issue_mode_options() -> Vec<(String, String)> {
    vec![
        (t::ISSUE_LOCAL.get().into(), "local".into()),
        (t::ISSUE_HOST.get().into(), "host-creates-branch".into()),
        (t::ISSUE_BOT.get().into(), "bot".into()),
    ]
}

pub(super) fn issue_mode_value(m: IssueFlowMode) -> String {
    match m {
        IssueFlowMode::Local => "local".into(),
        IssueFlowMode::HostCreatesBranch => "host-creates-branch".into(),
        IssueFlowMode::Bot => "bot".into(),
    }
}

pub(super) fn issue_mode_of(value: &str) -> IssueFlowMode {
    match value {
        "host-creates-branch" => IssueFlowMode::HostCreatesBranch,
        "bot" => IssueFlowMode::Bot,
        _ => IssueFlowMode::Local,
    }
}

/// A value for each token, for "would create".
pub(super) fn sample_fields(pattern: &BranchPattern) -> gitpoulpi_core::workflow::Fields {
    pattern
        .tokens()
        .into_iter()
        .map(|tok| {
            let v = match tok {
                Token::Slug => "add-login",
                Token::Issue => "123",
                Token::IssueKey => "ABC-123",
                Token::User => "ada",
                Token::Date => "2026-10-16",
                Token::Version => "1.4.0",
                Token::N => "1",
            };
            (tok.name().to_string(), v.to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::workflow::{TopicType, WorkflowTemplate};

    fn gitflow() -> Workflow {
        WorkflowTemplate::GitFlow.workflow()
    }

    #[test]
    fn an_unchanged_draft_is_an_empty_override() {
        let shared = gitflow();
        assert!(override_from(&shared, &shared).is_empty());
    }

    #[test]
    fn the_override_is_what_merged_with_turns_the_shared_into_the_draft() {
        let shared = gitflow();
        let mut draft = shared.clone();
        draft.bases[1].protected = true;
        draft.topics[0].pattern = "feat/{slug}".into();
        draft.topics.retain(|t| t.id != "support");
        draft.topics.push(TopicType {
            id: "chore".into(),
            pattern: "chore/{slug}".into(),
            ..Default::default()
        });
        draft.hooks.before_finish = vec!["cargo test".into()];
        let ovr = override_from(&shared, &draft);
        assert_eq!(ovr.disable_topics, ["support"]);
        assert_eq!(ovr.bases.len(), 1);
        let merged = shared.merged_with(&ovr);
        assert_eq!(merged, draft);
    }

    #[test]
    fn lists_round_trip() {
        assert_eq!(parse_list(" a, b ,,c "), ["a", "b", "c"]);
        assert_eq!(list_text(&parse_list("x,y")), "x, y");
    }
}
