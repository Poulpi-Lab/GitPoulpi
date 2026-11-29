//! Plain data of the AI requests that cannot depend on the `ai` feature: the
//! frontend's pages build and read these whether or not AI is compiled in
//! (`ai_request` runs them).

use gitpoulpi_config::sequences::SequenceDef;
use gitpoulpi_core::domain::rewrite::{CommitterPolicy, PruneEmpty, Rule, Scope};

/// What the user agreed to send about the repository. All empty unless the
/// box was ticked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RulesCtx {
    /// The scope on screen, in English (it goes to the model).
    pub scope: String,
    pub current_branch: Option<String>,
    /// Local branch and tag names.
    pub refs: Vec<String>,
    /// Distinct authors of the newest commits shown: (name, email).
    pub authors: Vec<(String, String)>,
}

/// The run options the answer stated; `None` leaves the workbench's value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProposalSettings {
    pub include_tags: Option<bool>,
    pub committer: Option<CommitterPolicy>,
    pub prune_empty: Option<PruneEmpty>,
    pub update_message_hashes: Option<bool>,
    pub keep_backup_refs: Option<bool>,
}

/// An entry of the answer that was left out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalProblem {
    /// 1-based position in the answer's rules; 0 for the scope or a setting.
    pub position: usize,
    pub what: String,
    pub reason: String,
}

/// What the model proposed: data for the workbench, nothing else.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RulesProposal {
    pub scope: Option<Scope>,
    pub settings: ProposalSettings,
    pub rules: Vec<Rule>,
    pub problems: Vec<ProposalProblem>,
    pub notes: Vec<String>,
}

/// What the user asked for, as the window sends it to the AI. The lists are
/// empty unless the box was ticked; the window adds the remote names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeqDraftRequest {
    pub description: String,
    /// Edit mode: the sequence to change.
    pub edit: Option<SequenceDef>,
    /// Ids in use (a new proposal gets another one).
    pub taken_ids: Vec<String>,
    /// The "send context" box was ticked.
    pub context: bool,
    pub remotes: Vec<String>,
    pub ai_profiles: Vec<String>,
    pub open_in_labels: Vec<String>,
}

// The only non-`Eq` part is a TOML value inside an option of a step; no
// request is ever compared for ordering or hashed.
impl Eq for SeqDraftRequest {}

/// An entry of the answer that was left out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeqProblem {
    /// 1-based position in the answer's steps; 0 for a field.
    pub position: usize,
    pub what: String,
    pub reason: String,
}

/// What the model proposed: data, nothing else.
#[derive(Debug, Clone, PartialEq)]
pub struct SeqDraftAnswer {
    pub def: SequenceDef,
    pub problems: Vec<SeqProblem>,
    pub notes: Vec<String>,
    pub suggested_shortcut: Option<String>,
}

impl Eq for SeqDraftAnswer {}
