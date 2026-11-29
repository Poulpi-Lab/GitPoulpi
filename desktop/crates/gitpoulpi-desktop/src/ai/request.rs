//! What the desktop asks the AI for and what comes back: the request and answer vocabulary of the
//! window (the terminal UI keeps its own copy next to its popups).

use gitpoulpi_ai::{parse, prompts};
use gitpoulpi_config::AiAction;
use gitpoulpi_core::domain::{Oid, SplitPart, SplitSource};

/// What an "explain" is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExplainTarget {
    /// A commit: its diff against its first parent.
    Commit {
        oid: Oid,
        /// Its full message, sent along as context.
        message: String,
        /// "abc1234", for titles.
        short: String,
    },
    /// Everything uncommitted, staged and unstaged.
    Wip,
}

/// What the user asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiRequest {
    /// A commit message for what is staged (or, when nothing is, for everything that changed).
    CommitMessage,
    /// A plain-language explanation of a commit or of the working changes.
    Explain(ExplainTarget),
    /// A one-line name for a stash of the working changes.
    StashMessage,
    /// A plan splitting the working changes into logical commits.
    Compose,
    /// A split of one commit into several.
    SplitCommit { oid: Oid, short: String },
    /// A resolution of one merge conflict (0-based `conflict` of `path`); the context was read from the
    /// open merge view.
    ResolveConflict {
        path: String,
        conflict: usize,
        context: Box<prompts::ConflictContext>,
        /// The user saw the "too large" warning and chose "Send anyway".
        oversize_ok: bool,
    },
}

impl AiRequest {
    /// The configured action this request is an instance of (its profile, instructions and limits).
    pub fn action(&self) -> AiAction {
        match self {
            AiRequest::CommitMessage => AiAction::CommitMessage,
            AiRequest::Explain(_) => AiAction::ExplainChanges,
            AiRequest::StashMessage => AiAction::StashMessage,
            AiRequest::Compose => AiAction::CommitComposer,
            AiRequest::SplitCommit { .. } => AiAction::SplitCommit,
            AiRequest::ResolveConflict { .. } => AiAction::ConflictResolve,
        }
    }
}

/// What came back, by kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiAnswer {
    CommitMessage(parse::CommitMessage),
    Explanation(String),
    StashMessage(String),
    /// (message, files) per commit, validated against the change set.
    Plan(Vec<(String, Vec<String>)>),
    /// The resolved lines of one conflict.
    Resolution(Vec<String>),
    /// The commit's numbered changes (read either way, so the editor can open) and the validated plan
    /// for them, or why there is none.
    Split {
        source: Box<SplitSource>,
        plan: Result<Vec<SplitPart>, String>,
    },
}

/// How a request ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiOutcome {
    Done(AiRequest, Result<AiAnswer, String>),
    /// The user canceled; nothing to apply.
    Canceled(AiRequest),
}
