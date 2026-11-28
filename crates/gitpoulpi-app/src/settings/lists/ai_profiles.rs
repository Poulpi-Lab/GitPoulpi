//! The AI page's connection profiles (`ai.profiles`): the master list, the
//! writers behind its buttons and the plain text rules of the profile rows.
//!
//! What stays with the frontend: the rows that follow a local agent's kind
//! (they read `gitpoulpi-ai`'s preset catalog, which is not a dependency of
//! this crate), the key's presence probe and the credential-helper calls.
//! [`apply_op`] returns the token key to drop (a [`ProfilesEdit::delete_token`]),
//! the frontend deletes it.

use super::{ListItem, ListOp, ListSpec, Mark};
use gitpoulpi_config::{AiAction, AiConfig, AiProfile, AiProviderKind, RepoInstructionsMode};
use gitpoulpi_i18n::msg::ai_page as t;

/// A provider's name on the page (the config crate's `label()` is English).
pub fn provider_label(kind: AiProviderKind) -> &'static str {
    match kind {
        AiProviderKind::OpenAi => t::PROVIDER_OPENAI,
        AiProviderKind::Anthropic => t::PROVIDER_ANTHROPIC,
        AiProviderKind::OpenRouter => t::PROVIDER_OPENROUTER,
        AiProviderKind::OpenAiCompatible => t::PROVIDER_COMPATIBLE,
        AiProviderKind::LocalAgent => t::PROVIDER_LOCAL_AGENT,
    }
    .get()
}

/// An action's name for the archive of old presets.
pub fn action_label(action: AiAction) -> &'static str {
    match action {
        AiAction::CommitMessage => t::ACTION_COMMIT_MESSAGE,
        AiAction::ExplainChanges => t::ACTION_EXPLAIN,
        AiAction::StashMessage => t::ACTION_STASH,
        AiAction::PullRequestDescription => t::ACTION_PULL_REQUEST,
        AiAction::CommitComposer => t::ACTION_COMPOSER,
        AiAction::SplitCommit => t::ACTION_SPLIT_COMMIT,
        AiAction::RewriteScript => gitpoulpi_i18n::msg::rewrite_ai::ACTION,
        AiAction::RewriteRules => gitpoulpi_i18n::msg::rewrite_rules_ai::ACTION,
        AiAction::WorktreeName => t::ACTION_WORKTREE_NAME,
        AiAction::HostingReply => t::ACTION_HOSTING_REPLY,
        AiAction::IssueBody => t::ACTION_ISSUE_BODY,
        AiAction::SequenceDraft => gitpoulpi_i18n::msg::sequence_ai::ACTION,
        AiAction::ConflictResolve => t::ACTION_CONFLICT_RESOLVE,
        AiAction::CodeReview => gitpoulpi_i18n::msg::review_ai::ACTION_CODE_REVIEW,
    }
    .get()
}

/// How a repository's instructions combine with the global ones.
pub fn mode_label(mode: RepoInstructionsMode) -> &'static str {
    match mode {
        RepoInstructionsMode::Add => t::MODE_ADD,
        RepoInstructionsMode::Replace => t::MODE_REPLACE,
    }
    .get()
}

/// `Name (Provider)`, how a profile is listed in the dropdowns.
pub fn profile_option(p: &AiProfile) -> String {
    format!("{} ({})", p.display_name(), provider_label(p.kind))
}

/// Splits `text` into arguments on whitespace, honouring double quotes.
pub fn split_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has = false;
    for c in text.chars() {
        match c {
            '"' => {
                in_quotes = !in_quotes;
                has = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has {
                    out.push(std::mem::take(&mut current));
                    has = false;
                }
            }
            c => {
                current.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(current);
    }
    out
}

/// The inverse of [`split_args`].
pub fn join_args(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if a.is_empty() || a.chars().any(char::is_whitespace) {
                format!("\"{a}\"")
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The master list: one row per profile, the default one marked, never
/// emptier than one profile.
pub fn list_spec(ai: &AiConfig) -> ListSpec {
    let items = ai
        .profiles
        .iter()
        .map(|p| ListItem {
            label: p.display_name().to_string(),
            sub: Some(provider_label(p.kind).to_string()),
            mark: if p.id == ai.default_profile {
                Mark::Active
            } else {
                Mark::None
            },
            pristine: p.name == t::NEW_PROFILE.english()
                && p.model.is_empty()
                && p.env.is_empty()
                && p.token_ref.is_empty(),
            ..ListItem::default()
        })
        .collect();
    ListSpec {
        title: t::PROFILES_HEADING.get().to_string(),
        items,
        duplicate: true,
        reorder: true,
        min_len: 1,
        ..ListSpec::default()
    }
}

/// The index of the selected profile, clamped (`None`: no profile).
pub fn selected(ai: &AiConfig, index: usize) -> Option<usize> {
    let len = ai.profiles.len();
    (len > 0).then(|| index.min(len - 1))
}

/// The id the "Default profile" choice at `next` stands for.
pub fn default_profile_for_choice(ai: &AiConfig, next: usize) -> String {
    ai.profiles
        .get(next)
        .map(|p| p.id.clone())
        .unwrap_or_default()
}

/// The profile id an action's profile choice at `next` stands for (option 0
/// is "the default profile": empty).
pub fn action_profile_for_choice(ai: &AiConfig, next: usize) -> String {
    next.checked_sub(1)
        .and_then(|i| ai.profiles.get(i))
        .map(|p| p.id.clone())
        .unwrap_or_default()
}

/// What a list gesture changed. The frontend writes `ai.profiles` to
/// `config.toml`, then the rest in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilesEdit {
    /// The selection after the gesture.
    pub selected: usize,
    /// Write `ai.default_profile` as empty: the removed profile was it.
    pub clear_default: bool,
    /// Write `ai.actions.<action>.profile` as empty for each: they named the
    /// removed profile.
    pub clear_actions: Vec<AiAction>,
    /// Delete the key kept under this name in the credential helper (the
    /// removed profile's).
    pub delete_token: Option<String>,
    /// The row focus goes back to the first selectable one (a removal).
    pub reset_field: bool,
    /// Probe the presence of the keys again (the list changed shape).
    pub probe_keys: bool,
}

/// Applies a list gesture to `ai.profiles`. `None`: not a gesture of this
/// page (or out of range, or the last profile), nothing changed.
pub fn apply_op(ai: &mut AiConfig, op: &ListOp) -> Option<ProfilesEdit> {
    let len = ai.profiles.len();
    let edit = |selected| ProfilesEdit {
        selected,
        clear_default: false,
        clear_actions: Vec::new(),
        delete_token: None,
        reset_field: false,
        probe_keys: true,
    };
    match *op {
        ListOp::Add(_) => {
            let id = ai.new_profile_id("profile");
            // Stored in config.toml: always the English name.
            ai.profiles.push(AiProfile::new(
                id,
                t::NEW_PROFILE.english(),
                AiProviderKind::OpenAi,
            ));
            Some(edit(len))
        }
        ListOp::Duplicate(i) if i < len => {
            let mut copy = ai.profiles[i].clone();
            copy.id = ai.new_profile_id(&copy.id);
            copy.name = gitpoulpi_i18n::msg::settings_profiles::duplicate_name(copy.display_name());
            // The key belongs to the original: the copy has none until one
            // is typed.
            copy.token_ref = String::new();
            ai.profiles.insert(i + 1, copy);
            Some(edit(i + 1))
        }
        ListOp::Remove(i) if i < len && len > 1 => {
            let removed = ai.profiles[i].clone();
            let clear_default = ai.default_profile == removed.id;
            let clear_actions = AiAction::ALL
                .into_iter()
                .filter(|a| ai.actions.get(*a).profile == removed.id)
                .collect();
            ai.remove_profile(&removed.id);
            Some(ProfilesEdit {
                selected: i.saturating_sub(1),
                clear_default,
                clear_actions,
                delete_token: Some(removed.token_ref).filter(|r| !r.is_empty()),
                reset_field: true,
                probe_keys: false,
            })
        }
        ListOp::Move { from, to } if from < len && to < len => {
            let item = ai.profiles.remove(from);
            ai.profiles.insert(to, item);
            Some(edit(to))
        }
        _ => None,
    }
}

/// A text row of the selected profile that needs nothing from the agent
/// catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSlot {
    Name,
    Model,
    BaseUrl,
    /// The arguments of the active run mode, split like a shell would.
    Arguments,
    /// Seconds; empty is the mode's default.
    Timeout,
}

/// Why a text was refused (the frontend shows it on its status line).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotRefusal {
    TimeoutNotANumber,
}

/// Sets one text row of `profile`. The draft is trimmed (the arguments are
/// split from the untrimmed text, as typed).
pub fn set_text(profile: &mut AiProfile, slot: TextSlot, draft: &str) -> Result<(), SlotRefusal> {
    let value = draft.trim().to_string();
    match slot {
        TextSlot::Name => profile.name = value,
        TextSlot::Model => profile.model = value,
        TextSlot::BaseUrl => profile.base_url = value,
        TextSlot::Timeout => match value.parse::<u64>() {
            Ok(n) => profile.timeout_secs = n,
            Err(_) if value.is_empty() => profile.timeout_secs = 0,
            Err(_) => return Err(SlotRefusal::TimeoutNotANumber),
        },
        TextSlot::Arguments => *profile.active_args_mut() = split_args(draft),
    }
    Ok(())
}

/// Changes the provider of `profile`: the model follows the provider's
/// default unless it was customised, the key name follows whether the
/// provider needs a key, and a local agent starts on `claude`.
pub fn set_kind(profile: &mut AiProfile, kind: AiProviderKind) {
    let old = profile.kind;
    profile.kind = kind;
    if profile.model.trim().is_empty() || profile.model == old.default_model() {
        profile.model = kind.default_model().to_string();
    }
    profile.token_ref = if kind.needs_key() {
        AiProfile::token_ref_for(&profile.id)
    } else {
        String::new()
    };
    if kind == AiProviderKind::LocalAgent && profile.command.is_empty() {
        profile.command = "claude".into();
        profile.harness = "claude".into();
        profile.args = vec!["-p".into()];
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    fn cfg() -> AiConfig {
        let mut ai = AiConfig::default();
        ai.profiles = vec![
            AiProfile::new("a", "A", AiProviderKind::OpenAi),
            AiProfile::new("b", "B", AiProviderKind::Anthropic),
        ];
        ai.default_profile = "b".into();
        ai
    }

    #[test]
    fn removing_the_default_clears_it_and_hands_back_its_key() {
        let mut ai = cfg();
        ai.actions.get_mut(AiAction::CommitMessage).profile = "b".into();
        let e = apply_op(&mut ai, &ListOp::Remove(1)).unwrap();
        assert!(e.clear_default && e.reset_field && !e.probe_keys);
        assert_eq!(e.clear_actions, vec![AiAction::CommitMessage]);
        assert_eq!(e.delete_token.as_deref(), Some("ai:b"));
        assert_eq!((ai.profiles.len(), e.selected), (1, 0));
        // The last profile stays.
        assert!(apply_op(&mut ai, &ListOp::Remove(0)).is_none());
    }

    #[test]
    fn add_duplicate_and_move_select_the_item() {
        let mut ai = cfg();
        let e = apply_op(&mut ai, &ListOp::Add(None)).unwrap();
        assert_eq!((e.selected, ai.profiles.len()), (2, 3));
        let e = apply_op(&mut ai, &ListOp::Duplicate(0)).unwrap();
        assert_eq!(e.selected, 1);
        assert!(ai.profiles[1].token_ref.is_empty());
        let e = apply_op(&mut ai, &ListOp::Move { from: 0, to: 3 }).unwrap();
        assert_eq!((e.selected, ai.profiles[3].id.as_str()), (3, "a"));
        assert!(list_spec(&ai).items.iter().any(|i| i.mark == Mark::Active));
    }

    #[test]
    fn texts_and_provider_changes() {
        let mut p = AiProfile::new("a", "A", AiProviderKind::OpenAi);
        assert_eq!(
            set_text(&mut p, TextSlot::Timeout, "x"),
            Err(SlotRefusal::TimeoutNotANumber)
        );
        set_text(&mut p, TextSlot::Timeout, " 30 ").unwrap();
        assert_eq!(p.timeout_secs, 30);
        set_kind(&mut p, AiProviderKind::LocalAgent);
        assert_eq!((p.command.as_str(), p.token_ref.as_str()), ("claude", ""));
        set_text(&mut p, TextSlot::Arguments, "-p \"a b\"").unwrap();
        assert_eq!(join_args(p.active_args()), "-p \"a b\"");
        assert_eq!(selected(&cfg(), 9), Some(1));
        assert_eq!(action_profile_for_choice(&cfg(), 0), "");
        assert_eq!(action_profile_for_choice(&cfg(), 2), "b");
        assert_eq!(default_profile_for_choice(&cfg(), 0), "a");
    }
}
