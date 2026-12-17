//! The repository's commit and merge behavior (Settings > Repository > Commit,
//! Merge options, Message template; plan `repo-settings.md`, slice 1).
//!
//! The switches live in the repo data directory (`RepoPreferences`); the
//! template is a file there that git's `commit.template` points at. This module
//! is the read side the window and the daemon link share: what the composer
//! starts with, what is stripped from a message, and the squash message git
//! leaves behind.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gitpoulpi_session::RepoPreferences;

/// This repository's preferences as saved (defaults when there is no file).
/// A small file read: callers are action tasks and the window's reload on
/// Settings close, never a per-frame path.
pub fn repo_preferences(repo_root: &Path) -> RepoPreferences {
    gitpoulpi_session::RepoState::load(&crate::repo_state_path::repo_state_path(repo_root))
        .map(|s| s.preferences)
        .unwrap_or_default()
}

/// The commit-time switches, resolved: what the composer and the commit
/// submit read.
#[derive(Debug, Clone, PartialEq)]
pub struct CommitSettings {
    pub push_after_commit: bool,
    /// The composer's Skip hooks option starts checked.
    pub skip_hooks_default: bool,
    /// An empty composer starts with the template.
    pub template_apply: bool,
    /// Comment lines are removed from the message when it is committed.
    pub strip_comments: bool,
    /// `core.commentChar`, `#` by default.
    pub comment_char: char,
    /// The template file (`commit.template`, else the repo data dir's own).
    pub template_path: PathBuf,
    /// Whether a merge may fast-forward here: this repository's Merge options
    /// choice, else `git.merge_fast_forward`. The daemon resolves the same
    /// way for the merge itself; this copy only labels the menus.
    pub merge_ff: gitpoulpi_core::domain::MergeFastForward,
}

impl Default for CommitSettings {
    fn default() -> Self {
        Self {
            push_after_commit: false,
            skip_hooks_default: false,
            template_apply: false,
            strip_comments: false,
            comment_char: '#',
            template_path: PathBuf::new(),
            merge_ff: gitpoulpi_core::domain::MergeFastForward::default(),
        }
    }
}

impl CommitSettings {
    /// Reads the saved preferences and resolves the template file from the
    /// repository-local `commit.template` and `core.commentChar` the daemon
    /// last reported (`repo_config`).
    pub fn load(repo_root: &Path, repo_config: &BTreeMap<String, Option<String>>) -> Self {
        let prefs = repo_preferences(repo_root);
        let state_path = crate::repo_state_path::repo_state_path(repo_root);
        let state_dir = state_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let configured = repo_config
            .get(gitpoulpi_core::repo_config::COMMIT_TEMPLATE)
            .and_then(|v| v.as_deref());
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let template_path = match configured.map(str::trim).filter(|v| !v.is_empty()) {
            Some(_) => gitpoulpi_session::template_path(repo_root, "", configured, home.as_deref()),
            None => state_dir.join(gitpoulpi_session::TEMPLATE_FILE),
        };
        Self {
            push_after_commit: prefs.push_after_commit.unwrap_or(false),
            skip_hooks_default: prefs.skip_hooks_by_default.unwrap_or(false),
            template_apply: prefs.template_apply.unwrap_or(false),
            strip_comments: prefs.template_strip_comments.unwrap_or(false),
            comment_char: gitpoulpi_core::repo_config::comment_char(
                repo_config
                    .get(gitpoulpi_core::repo_config::CORE_COMMENT_CHAR)
                    .and_then(|v| v.as_deref()),
            ),
            template_path,
            merge_ff: gitpoulpi_core::domain::MergeFastForward::resolve(
                prefs.merge_fast_forward.as_deref(),
                gitpoulpi_config::Settings::resolve_ambient()
                    .map(|s| s.config().git.merge_fast_forward)
                    .unwrap_or_default(),
            ),
        }
    }

    /// The template as the composer's `(summary, description)`; empty when
    /// there is none.
    pub fn template_fields(&self) -> (String, String) {
        gitpoulpi_session::split_template(&gitpoulpi_session::read_template(&self.template_path))
    }

    /// `message` as it is committed: without its comment lines when the
    /// setting is on.
    pub fn prepared(&self, message: &str) -> String {
        if self.strip_comments {
            gitpoulpi_core::repo_config::strip_comment_lines(message, self.comment_char)
        } else {
            message.to_string()
        }
    }
}

/// The message git left for the next commit after `merge --squash`
/// (`SQUASH_MSG`), with its modification time (to tell one squash from the
/// next), or `None`. Comment lines are dropped: a conflicted squash lists its
/// conflicts there.
pub fn squash_message(repo_root: &Path) -> Option<(std::time::SystemTime, String)> {
    let git_dir = gitpoulpi_core::paths::git_dir(repo_root)?;
    let path = git_dir.join("SQUASH_MSG");
    let modified = std::fs::metadata(&path).ok()?.modified().ok()?;
    let text = std::fs::read_to_string(&path).ok()?;
    let message = gitpoulpi_core::repo_config::strip_comment_lines(&text, '#');
    (!message.is_empty()).then_some((modified, message))
}

/// The message git keeps for the merge in progress (`MERGE_MSG`, written by a
/// merge that stopped on conflicts or ran with `--no-commit`), without its
/// comment lines (the conflict list), or `None` when there is none.
pub fn merge_message(repo_root: &Path, comment_char: char) -> Option<String> {
    let git_dir = gitpoulpi_core::paths::git_dir(repo_root)?;
    let text = std::fs::read_to_string(git_dir.join("MERGE_MSG")).ok()?;
    let message = gitpoulpi_core::repo_config::strip_comment_lines(&text, comment_char);
    (!message.is_empty()).then_some(message)
}

/// git's wording for a merge whose `MERGE_MSG` is gone: `Merge branch
/// '<theirs>' into <ours>` (`commit` for a bare commit id, no `into` on a
/// detached HEAD). A commit message, so never translated.
pub fn default_merge_message(their_label: &str, head_name: Option<&str>) -> String {
    let is_commit_id = their_label.len() >= 7 && their_label.chars().all(|c| c.is_ascii_hexdigit());
    let kind = if is_commit_id { "commit" } else { "branch" };
    match head_name {
        Some(head) => format!("Merge {kind} '{their_label}' into {head}"),
        None => format!("Merge {kind} '{their_label}'"),
    }
}

/// The commit message of the merge in progress: git's `MERGE_MSG` without
/// its comment lines, else git's own wording from the stopped merge's names;
/// `None` when no merge is in progress. From git, so never translated. A small
/// file read: off any render thread.
pub fn merge_commit_message(
    repo_root: &Path,
    state: &Option<gitpoulpi_core::domain::OperationState>,
    comment_char: char,
) -> Option<String> {
    let Some(gitpoulpi_core::domain::OperationState::Merge {
        head_name,
        their_label,
    }) = state
    else {
        return None;
    };
    Some(
        merge_message(repo_root, comment_char)
            .unwrap_or_else(|| default_merge_message(their_label, head_name.as_deref())),
    )
}

/// What the commit composer was offered for the merge in progress
/// ([`merge_fill_step`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeFill {
    /// The merge message offered (offered once per message).
    pub message: String,
    /// The `(summary, description)` it filled; `None` when the user had
    /// typed something, which is then left alone.
    pub filled: Option<(String, String)>,
}

/// What [`merge_fill_step`] asks the composer to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerFill {
    /// Leave the fields as they are.
    Keep,
    /// Put the merge message in: (summary, description).
    Fill(String, String),
    /// Empty both fields: the merge ended and its fill was left untouched.
    Clear,
}

/// The merge-message prefill rule both frontends follow: a merge in progress
/// (`message`, from [`merge_commit_message`]) offers its message to the
/// composer once, and only to an empty composer or one still holding an
/// earlier fill: typed text is never replaced. When the merge ends
/// (`message` is `None`), a fill nobody touched is cleared. `fields` are the
/// composer's (summary, description) now; an amend is left alone. Runs before
/// the commit template, so a merge's message wins an empty composer.
pub fn merge_fill_step(
    fill: &mut Option<MergeFill>,
    message: Option<String>,
    fields: (&str, &str),
    amend: bool,
) -> ComposerFill {
    let holds = |f: &MergeFill| {
        f.filled
            .as_ref()
            .is_some_and(|(s, d)| (s.as_str(), d.as_str()) == fields)
    };
    let Some(message) = message else {
        return match fill.take() {
            Some(f) if holds(&f) => ComposerFill::Clear,
            _ => ComposerFill::Keep,
        };
    };
    if amend || fill.as_ref().is_some_and(|f| f.message == message) {
        return ComposerFill::Keep;
    }
    let untouched =
        (fields.0.is_empty() && fields.1.is_empty()) || fill.as_ref().is_some_and(holds);
    let filled = untouched.then(|| gitpoulpi_session::split_template(&message));
    let step = match &filled {
        Some((summary, description)) => ComposerFill::Fill(summary.clone(), description.clone()),
        None => ComposerFill::Keep,
    };
    *fill = Some(MergeFill { message, filled });
    step
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(strip: bool, comment: char) -> CommitSettings {
        CommitSettings {
            strip_comments: strip,
            comment_char: comment,
            ..CommitSettings::default()
        }
    }

    #[test]
    fn comments_are_stripped_only_when_the_setting_is_on() {
        let text = "fix: x\n\n# why?\nbody\n";
        assert_eq!(settings(false, '#').prepared(text), text);
        assert_eq!(settings(true, '#').prepared(text), "fix: x\n\nbody");
        assert_eq!(settings(true, ';').prepared(text), text.trim());
    }

    #[test]
    fn a_merge_fills_an_empty_composer_once_and_never_typed_text() {
        let mut fill = None;
        let msg = || Some("Merge branch 'feature'".to_string());
        assert_eq!(
            merge_fill_step(&mut fill, msg(), ("", ""), false),
            ComposerFill::Fill("Merge branch 'feature'".into(), String::new())
        );
        // Offered once: emptied on purpose, it stays empty.
        assert_eq!(
            merge_fill_step(&mut fill, msg(), ("", ""), false),
            ComposerFill::Keep
        );
        // Typed text is kept, and not cleared when the merge ends.
        let mut fill = None;
        assert_eq!(
            merge_fill_step(&mut fill, msg(), ("mine", ""), false),
            ComposerFill::Keep
        );
        assert_eq!(
            merge_fill_step(&mut fill, None, ("mine", ""), false),
            ComposerFill::Keep
        );
        assert_eq!(fill, None);
    }

    #[test]
    fn an_untouched_fill_follows_a_new_message_and_is_cleared_at_the_end() {
        let mut fill = None;
        merge_fill_step(&mut fill, Some("Merge a".into()), ("", ""), false);
        assert_eq!(
            merge_fill_step(&mut fill, Some("Merge b".into()), ("Merge a", ""), false),
            ComposerFill::Fill("Merge b".into(), String::new())
        );
        assert_eq!(
            merge_fill_step(&mut fill, None, ("Merge b", ""), false),
            ComposerFill::Clear
        );
        // An amend is left alone.
        let mut fill = None;
        assert_eq!(
            merge_fill_step(&mut fill, Some("Merge a".into()), ("", ""), true),
            ComposerFill::Keep
        );
    }

    #[test]
    fn the_default_merge_message_is_gits_wording() {
        assert_eq!(
            default_merge_message("feature", Some("main")),
            "Merge branch 'feature' into main"
        );
        assert_eq!(
            default_merge_message("abc1234", Some("main")),
            "Merge commit 'abc1234' into main"
        );
        assert_eq!(
            default_merge_message("feature", None),
            "Merge branch 'feature'"
        );
    }

    #[test]
    fn the_merge_message_drops_the_conflict_list() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        assert_eq!(merge_message(dir.path(), '#'), None);
        std::fs::write(
            dir.path().join(".git/MERGE_MSG"),
            "Merge branch 'feature'\n\n# Conflicts:\n#\tnotes.txt\n",
        )
        .unwrap();
        assert_eq!(
            merge_message(dir.path(), '#').as_deref(),
            Some("Merge branch 'feature'")
        );
    }

    #[test]
    fn the_defaults_are_all_off() {
        let s = CommitSettings::default();
        assert!(!s.push_after_commit && !s.skip_hooks_default);
        assert!(!s.template_apply && !s.strip_comments);
        assert_eq!(s.comment_char, '#');
    }
}
