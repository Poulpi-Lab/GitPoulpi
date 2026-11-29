//! The AI request logic every frontend shares: what the user can ask for
//! ([`AiRequest`]), what comes back ([`AiAnswer`]), how a request becomes a
//! prepared [`Job`] (the profile, the repository's and the workspace's
//! instructions, the prompt variables, the limits and the privacy pipeline),
//! and [`execute`], which reads what the request needs over its own daemon
//! connection and runs it with the model.
//!
//! Plain data and async functions: no UI toolkit. The two dialogs a frontend
//! shows while a request runs ("Over the AI limit", "What is sent") are
//! reached through [`AiGates`], which the frontend implements.

use std::sync::Arc;

pub use gitpoulpi_ai::assist::RewriteScriptOutcome;
use gitpoulpi_ai::assist::{render_diff, Job};
pub use gitpoulpi_ai::prompts::ConflictContext;
use gitpoulpi_ai::{parse, prompts};
pub use gitpoulpi_app::ai_state::AiEnd;
use gitpoulpi_config::{AiAction, AiConfig};
use gitpoulpi_core::domain::{
    CommitGraph, DiffTarget, FileDiff, FileStatus, LogOptions, Oid, OperationKind, RepoRef,
    SplitPart, SplitSource, WorkingTree,
};
use gitpoulpi_ipc::{Client, Request};
use gitpoulpi_secrets::CredentialHelperTokens;

pub use gitpoulpi_app::rewrite_scope::SampleRow;
use gitpoulpi_i18n::msg::ai_page as action_msg;
use gitpoulpi_i18n::msg::ai_ui as msg;
use gitpoulpi_i18n::msg::rewrite_ai as rewrite_msg;

/// The two dialogs a request can stop at. A frontend implements this with its
/// own dialogs; a headless caller returns gates that answer on their own.
pub trait AiGates: Send + Sync {
    /// Asked when an input is over one of the `[ai.limits]` caps.
    fn limit_gate(&self) -> Arc<dyn gitpoulpi_ai::LimitGate>;
    /// The "What is sent" preview of `action`, sent via the profile `via`;
    /// `action_label` is the action's name in the UI language.
    fn send_gate(
        &self,
        action: AiAction,
        via: String,
        action_label: String,
    ) -> Arc<dyn gitpoulpi_ai::SendGate>;
    /// The model to ask instead of the one the profile names: a test seam
    /// (a fake model, no subprocess, no network). Every request prepared
    /// through these gates runs over it. `None` (the default) keeps the
    /// profile's own client.
    fn client(&self) -> Option<Arc<dyn gitpoulpi_ai::AiClient>> {
        None
    }
}

pub use crate::ai_data::{
    ProposalProblem, ProposalSettings, RulesCtx, RulesProposal, SeqDraftAnswer, SeqDraftRequest,
    SeqProblem,
};

/// An action's name in the UI language.
pub fn action_label(action: AiAction) -> &'static str {
    match action {
        AiAction::CommitMessage => action_msg::ACTION_COMMIT_MESSAGE,
        AiAction::ExplainChanges => action_msg::ACTION_EXPLAIN,
        AiAction::StashMessage => action_msg::ACTION_STASH,
        AiAction::PullRequestDescription => action_msg::ACTION_PULL_REQUEST,
        AiAction::CommitComposer => action_msg::ACTION_COMPOSER,
        AiAction::ConflictResolve => action_msg::ACTION_CONFLICT_RESOLVE,
        AiAction::CodeReview => gitpoulpi_i18n::msg::review_ai::ACTION_CODE_REVIEW,
        AiAction::SplitCommit => action_msg::ACTION_SPLIT_COMMIT,
        AiAction::RewriteScript => rewrite_msg::ACTION,
        AiAction::RewriteRules => gitpoulpi_i18n::msg::rewrite_rules_ai::ACTION,
        AiAction::WorktreeName => action_msg::ACTION_WORKTREE_NAME,
        AiAction::HostingReply => action_msg::ACTION_HOSTING_REPLY,
        AiAction::IssueBody => action_msg::ACTION_ISSUE_BODY,
        AiAction::SequenceDraft => gitpoulpi_i18n::msg::sequence_ai::ACTION,
    }
    .get()
}

/// The English name of `lang` for the Explain prompt's "Answer in ..."
/// line: `None` for English (the base prompt already is) and for the
/// pseudo-locale.
fn answer_language_name(lang: gitpoulpi_i18n::Lang) -> Option<&'static str> {
    use gitpoulpi_i18n::Lang;
    match lang {
        Lang::En | Lang::Qps => None,
        Lang::Fr => Some("French"),                 // i18n-english
        Lang::Es => Some("Spanish"),                // i18n-english
        Lang::PtBr => Some("Brazilian Portuguese"), // i18n-english
        Lang::PtPt => Some("European Portuguese"),  // i18n-english
        Lang::It => Some("Italian"),                // i18n-english
        Lang::De => Some("German"),                 // i18n-english
        Lang::ZhCn => Some("Simplified Chinese"),   // i18n-english
        Lang::Ja => Some("Japanese"),               // i18n-english
        Lang::Ru => Some("Russian"),                // i18n-english
        Lang::Ko => Some("Korean"),                 // i18n-english
        Lang::Nl => Some("Dutch"),                  // i18n-english
        Lang::Pl => Some("Polish"),                 // i18n-english
        Lang::Uk => Some("Ukrainian"),              // i18n-english
        Lang::Cs => Some("Czech"),                  // i18n-english
        Lang::Sv => Some("Swedish"),                // i18n-english
        Lang::Tr => Some("Turkish"),                // i18n-english
    }
}

/// The UI language's English name, for the `${uilang}` prompt variable.
fn ui_language_english() -> &'static str {
    answer_language_name(gitpoulpi_i18n::current()).unwrap_or("English") // i18n-english
}

/// `job` told to write a ✦ Explain answer in the UI language (the other
/// actions ignore it: what lands in the repository follows the user's
/// instructions, not the UI).
fn with_ui_language(job: Job) -> Job {
    job.with_answer_language(answer_language_name(gitpoulpi_i18n::current()).map(str::to_string))
}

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
    /// A commit message for what is staged (or, when nothing is, for
    /// everything that changed).
    CommitMessage,
    /// A plain-language explanation of a commit or of the WIP.
    Explain(ExplainTarget),
    /// A one-line name for a stash of the working changes.
    StashMessage,
    /// A title and description for a pull request from `source` into
    /// `target` (branch names in this repository).
    PullRequest { source: String, target: String },
    /// A plan splitting the working changes into logical commits.
    Compose,
    /// A split of one commit into several: `oid`, `short` for titles.
    SplitCommit { oid: Oid, short: String },
    /// A resolution of one merge conflict (0-based `conflict` of `path`);
    /// the context was read from the open editor.
    ResolveConflict {
        path: String,
        conflict: usize,
        context: Box<prompts::ConflictContext>,
        /// The user saw the "too large" warning and chose "Send anyway":
        /// this one request ignores `ai.limits.conflict_bytes`.
        oversize_ok: bool,
    },
    /// A history rewrite script for `instruction`; `sample` is what the user
    /// agreed to send along (empty unless the box was ticked).
    RewriteScript {
        instruction: String,
        sample: Vec<SampleRow>,
    },
    /// Rules and settings for a history rewrite, from a description;
    /// `context` is what the user agreed to send along (empty unless the box
    /// was ticked). The answer only fills the workbench.
    RewriteRules {
        description: String,
        context: RulesCtx,
    },
    /// A worktree name and a branch name for a described task; `branches`
    /// are the repository's local branch names, so the answer follows
    /// their conventions. Only fills the Create worktree dialog's fields.
    WorktreeName {
        description: String,
        branches: Vec<String>,
    },
    /// A new action sequence, or a changed one, from a description (the
    /// Sequences page's "Create with AI" / "Edit with AI"). The answer is a
    /// proposal the user validates; nothing is saved or run.
    SequenceDraft(Box<SeqDraftRequest>),
}

impl AiRequest {
    pub fn action(&self) -> AiAction {
        match self {
            AiRequest::CommitMessage => AiAction::CommitMessage,
            AiRequest::Explain(_) => AiAction::ExplainChanges,
            AiRequest::StashMessage => AiAction::StashMessage,
            AiRequest::PullRequest { .. } => AiAction::PullRequestDescription,
            AiRequest::Compose => AiAction::CommitComposer,
            AiRequest::ResolveConflict { .. } => AiAction::ConflictResolve,
            AiRequest::SplitCommit { .. } => AiAction::SplitCommit,
            AiRequest::RewriteScript { .. } => AiAction::RewriteScript,
            AiRequest::RewriteRules { .. } => AiAction::RewriteRules,
            AiRequest::WorktreeName { .. } => AiAction::WorktreeName,
            AiRequest::SequenceDraft(_) => AiAction::SequenceDraft,
        }
    }
}

/// What came back, by kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiAnswer {
    CommitMessage(parse::CommitMessage),
    Explanation(String),
    StashMessage(String),
    PullRequest(parse::PullRequestText),
    /// (message, files) per commit, validated against the change set.
    Plan(Vec<(String, Vec<String>)>),
    /// The resolved lines of one conflict.
    Resolution(Vec<String>),
    /// The commit's numbered changes (read either way, so the editor can
    /// open) and the AI's validated plan for them, or why it has none.
    Split {
        source: Box<SplitSource>,
        plan: Result<Vec<SplitPart>, String>,
    },
    /// The script the model wrote and what the check said about it.
    RewriteScript(Box<RewriteScriptOutcome>),
    /// The rules, scope and settings the model proposed (data only).
    RewriteRules(Box<RulesProposal>),
    /// The worktree name (a slug) and the branch name, both valid.
    WorktreeName(AiNames),
    /// The sequence the model proposed (data only).
    SequenceDraft(Box<SeqDraftAnswer>),
}

/// What the worktree naming answered (see [`gitpoulpi_ai::worktree_name`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiNames {
    pub name: String,
    pub branch: String,
}

/// How a request ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiOutcome {
    Done(AiRequest, Result<AiAnswer, String>),
    /// The user canceled; nothing to apply.
    Canceled(AiRequest),
}

/// What `outcome` means to a waiter; read from the outcome the window
/// applies (`event_loop::window::tick`), never from a second poll.
pub fn finished_of(outcome: &AiOutcome) -> (AiAction, AiEnd) {
    match outcome {
        AiOutcome::Done(request, Ok(_)) => (request.action(), AiEnd::Ok),
        AiOutcome::Done(request, Err(why)) => (request.action(), AiEnd::Failed(why.clone())),
        AiOutcome::Canceled(request) => (request.action(), AiEnd::Canceled),
    }
}

// ---------------------------------------------------------------------
// The worker
// ---------------------------------------------------------------------

/// The worker body: everything that may block.
pub async fn execute(
    gates: &dyn AiGates,
    config: AiConfig,
    session: String,
    repo: RepoRef,
    request: AiRequest,
) -> Result<AiAnswer, String> {
    match request {
        AiRequest::CommitMessage => commit_message(gates, &config, &session, &repo)
            .await
            .map(AiAnswer::CommitMessage),
        AiRequest::Explain(target) => explain(gates, &config, &session, &repo, &target)
            .await
            .map(AiAnswer::Explanation),
        AiRequest::StashMessage => stash_message(gates, &config, &session, &repo)
            .await
            .map(AiAnswer::StashMessage),
        AiRequest::Compose => compose(gates, &config, &session, &repo)
            .await
            .map(AiAnswer::Plan),
        AiRequest::SplitCommit { oid, .. } => {
            split_commit(gates, &config, &session, &repo, oid).await
        }
        AiRequest::ResolveConflict {
            context,
            oversize_ok,
            ..
        } => resolve_conflict(gates, &config, &session, &repo, &context, oversize_ok)
            .await
            .map(AiAnswer::Resolution),
        AiRequest::RewriteScript {
            instruction,
            sample,
        } => rewrite_script(gates, &config, &session, &repo, &instruction, &sample)
            .await
            .map(|o| AiAnswer::RewriteScript(Box::new(o))),
        AiRequest::RewriteRules {
            description,
            context,
        } => rewrite_rules(gates, &config, &session, &repo, &description, &context)
            .await
            .map(|p| AiAnswer::RewriteRules(Box::new(p))),
        AiRequest::WorktreeName {
            description,
            branches,
        } => worktree_name(gates, &config, &session, &repo, &description, &branches)
            .await
            .map(AiAnswer::WorktreeName),
        AiRequest::SequenceDraft(request) => {
            sequence_draft(gates, &config, &session, &repo, &request)
                .await
                .map(|a| AiAnswer::SequenceDraft(Box::new(a)))
        }
        AiRequest::PullRequest { source, target } => {
            pull_request(gates, &config, &session, &repo, &source, &target)
                .await
                .map(AiAnswer::PullRequest)
        }
    }
}

/// The repository's AI state, from `.gitpoulpi/repo-state.toml`.
fn repo_preferences(state_dir: &str, repo: &RepoRef) -> gitpoulpi_session::RepoPreferences {
    let path = gitpoulpi_session::RepoState::path_for(&repo.root, state_dir);
    gitpoulpi_session::RepoState::load(&path)
        .map(|s| s.preferences)
        .unwrap_or_default()
}

fn prepare(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    action: AiAction,
) -> Result<Job, String> {
    prepare_with(
        gates,
        config,
        session,
        repo,
        action,
        &CredentialHelperTokens::new(),
    )
}

/// [`prepare`] with the store the key is read from (the credential helper
/// is a subprocess: a caller on the input thread passes an empty one).
fn prepare_with(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    action: AiAction,
    tokens: &dyn gitpoulpi_secrets::TokenStore,
) -> Result<Job, String> {
    let state_dir = gitpoulpi_config::Settings::resolve_ambient()
        .map(|s| s.config().session.per_repo_state_dir.clone())
        .unwrap_or_else(|_| gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION.to_string());
    let prefs = repo_preferences(&state_dir, repo);
    let over = prefs.ai_override(action.key(), config);
    Job::prepare(config, action, over.as_ref(), tokens).map(|job| {
        let mut context = gitpoulpi_ai::vars::PromptContext::from_repo(&repo.root);
        context.uilang = ui_language_english().to_string();
        with_privacy(
            gates,
            with_ui_language(
                job.with_repo_instructions(prefs.ai_instructions)
                    .with_workspace(crate::workspaces_store::ai_for(session, &repo.root))
                    .with_context(context),
            ),
            action,
        )
    })
}

/// Actions whose request the generic "What is sent" dialog shows. The two
/// history-rewrite dialogs show their own before they ask.
fn previewed(action: AiAction) -> bool {
    // The worktree naming sends what the user typed in its own dialog and
    // branch names: nothing from the changes.
    !matches!(
        action,
        AiAction::RewriteScript | AiAction::RewriteRules | AiAction::WorktreeName
    )
}

/// The byte budget for a diff of `bytes`: `ai.limits.diff_bytes`, or no limit
/// when the user chose "Send all". Over the limit the worker waits here for
/// the answer of "Over the AI limit" (`ai_limit_dialog`); Cancel ends the
/// request as a cancel, not as a failure.
async fn diff_budget(job: &Job, bytes: usize) -> Result<usize, String> {
    job.diff_budget(gitpoulpi_ai::Part::Diff, bytes)
        .await
        .map_err(|e| e.to_string())
}

/// The job with the caps of `[ai.limits]` as the file says now, and the
/// dialog that asks before an input over one is cut.
fn with_limits(gates: &dyn AiGates, job: Job) -> Job {
    let mut job = job;
    if let Ok(settings) = gitpoulpi_config::Settings::resolve_ambient() {
        job.limit.limits = gitpoulpi_ai::Limits::from_config(&settings.config().ai.limits);
    }
    job.with_limit_gate(gates.limit_gate())
        .with_client(gates.client())
}

/// The job with the privacy settings as the files say now (a window's copy of
/// the config can be older), and the "What is sent" dialog as its gate when
/// the user wants to see this action's request first.
fn with_privacy(gates: &dyn AiGates, job: Job, action: AiAction) -> Job {
    let job = with_limits(gates, job);
    let Ok(settings) = gitpoulpi_config::Settings::resolve_ambient() else {
        return job;
    };
    let config = settings.config();
    let job = job.with_privacy(&config.ai.privacy, &config.privacy.sensitive_patterns);
    if previewed(action) && config.ai.sent_preview.shows(action) {
        let gate = gates.send_gate(
            action,
            job.profile.display_name().to_string(),
            action_label(action).to_string(),
        );
        job.with_send_gate(gate)
    } else {
        job
    }
}

/// One request on the worker's own daemon connection.
async fn call_daemon<T: serde::de::DeserializeOwned>(
    client: &mut Client,
    session: &str,
    repo: &RepoRef,
    id: u64,
    command: OperationKind,
    args: serde_json::Value,
) -> Result<T, String> {
    let request = Request {
        id,
        session: session.to_string(),
        repo: Some(repo.id.clone()),
        command,
        args,
    };
    let response = client.call(&request).await.map_err(msg::daemon_lost)?;
    match response.result {
        Ok(value) => serde_json::from_value(value)
            .map_err(|e| msg::daemon_malformed(format!("{command:?}"), e)),
        Err(e) => Err(e.message),
    }
}

async fn connect(session: &str) -> Result<Client, String> {
    let endpoint = crate::ensure_daemon(session).await?;
    Client::connect(&endpoint)
        .await
        .map_err(msg::daemon_unreachable)
}

/// The commits and the diff a pull request from `source` into `target`
/// would carry, and the model's title and description for them.
async fn pull_request(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    source: &str,
    target: &str,
) -> Result<parse::PullRequestText, String> {
    pull_request_hinted(gates, config, session, repo, source, target, "", None).await
}

/// [`pull_request`] with what the author typed in the composer's "Write with
/// AI" field and, when improving, their own draft of the description.
#[allow(clippy::too_many_arguments)]
pub async fn pull_request_hinted(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    source: &str,
    target: &str,
    hint: &str,
    draft: Option<&str>,
) -> Result<parse::PullRequestText, String> {
    let job = prepare(
        gates,
        config,
        session,
        repo,
        AiAction::PullRequestDescription,
    )?;
    let mut client = connect(session).await?;
    let mut id = 0u64;
    macro_rules! ask {
        ($t:ty, $kind:expr, $args:expr) => {{
            id += 1;
            call_daemon::<$t>(&mut client, session, repo, id, $kind, $args).await
        }};
    }
    // Full ref names: the log's `start_ref` is a ref, not a revision.
    let source_ref = format!("refs/heads/{source}");
    let source_tip: Oid = ask!(
        Oid,
        OperationKind::Resolve,
        serde_json::json!({ "rev": source_ref })
    )
    .map_err(|_| msg::branch_missing(source))?;
    // The remote-tracking branch is what the pull request merges into;
    // the local one is the fallback.
    let remote_ref = format!("refs/remotes/origin/{target}");
    let target_start = match ask!(
        Oid,
        OperationKind::Resolve,
        serde_json::json!({ "rev": remote_ref })
    ) {
        Ok(_) => remote_ref,
        Err(_) => format!("refs/heads/{target}"),
    };
    let log_of = |start: &str, limit: u32| LogOptions {
        limit: Some(limit),
        start_ref: Some(start.to_string()),
        ..LogOptions::default()
    };
    let source_log: CommitGraph = ask!(
        CommitGraph,
        OperationKind::Log,
        serde_json::json!({ "opts": log_of(&source_ref, 60) })
    )?;
    let target_log: CommitGraph = ask!(
        CommitGraph,
        OperationKind::Log,
        serde_json::json!({ "opts": log_of(&target_start, 3000) })
    )?;
    let target_ids = target_log.nodes.iter().map(|n| n.id).collect();
    let (subjects, base) = gitpoulpi_ai::assist::branch_range(&source_log.nodes, &target_ids);
    let base = match base {
        Some(base) => base,
        // The walk never met the target: fall back to the target's tip.
        None => ask!(
            Oid,
            OperationKind::Resolve,
            serde_json::json!({ "rev": target_start })
        )?,
    };
    if subjects.is_empty() {
        return Err(msg::no_new_commits(source, target));
    }
    let diffs: Vec<FileDiff> = ask!(
        Vec<FileDiff>,
        OperationKind::Diff,
        serde_json::json!({ "target": DiffTarget::CommitRange(base, source_tip) })
    )?;
    let diff = render_diff(&diffs);
    let budget = diff_budget(&job, diff.len()).await?;
    let prompt = prompts::pull_request_with_hint(&subjects, &diff, budget, hint, draft);
    let answer = job.run(&prompt).await.map_err(|e| e.to_string())?;
    parse::pull_request(&answer).map_err(|e| e.to_string())
}

/// One diff per target, over the worker's own daemon connection.
async fn fetch_diffs(
    session: &str,
    repo: &RepoRef,
    targets: Vec<DiffTarget>,
) -> Result<Vec<Vec<FileDiff>>, String> {
    let endpoint = crate::ensure_daemon(session).await?;
    let mut client = Client::connect(&endpoint)
        .await
        .map_err(msg::daemon_unreachable)?;
    let mut out = Vec::new();
    for (i, target) in targets.into_iter().enumerate() {
        let request = Request {
            id: i as u64 + 1,
            session: session.to_string(),
            repo: Some(repo.id.clone()),
            command: OperationKind::Diff,
            args: serde_json::json!({ "target": target }),
        };
        let response = client.call(&request).await.map_err(msg::daemon_lost)?;
        out.push(match response.result {
            Ok(value) => serde_json::from_value(value).map_err(msg::malformed_diff)?,
            Err(e) => return Err(e.message),
        });
    }
    Ok(out)
}

async fn commit_message(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
) -> Result<parse::CommitMessage, String> {
    let job = prepare(gates, config, session, repo, AiAction::CommitMessage)?;
    let mut diffs = fetch_diffs(
        session,
        repo,
        vec![DiffTarget::IndexVsHead, DiffTarget::WorkingTreeVsIndex],
    )
    .await?;
    let unstaged = diffs.pop().unwrap_or_default();
    let staged = diffs.pop().unwrap_or_default();
    // What is staged, or, when nothing is, everything that changed.
    let diffs = if staged.is_empty() { unstaged } else { staged };
    if diffs.is_empty() {
        return Err(msg::NO_CHANGES_DESCRIBE.get().into());
    }
    let diff = render_diff(&diffs);
    let budget = diff_budget(&job, diff.len()).await?;
    let prompt = prompts::commit_message(&diff, budget);
    let answer = job.run(&prompt).await.map_err(|e| e.to_string())?;
    parse::commit_message(&answer).map_err(|e| e.to_string())
}

/// Asks for a commit plan and validates it against the real change set;
/// an invalid answer is sent back once with what was wrong with it.
async fn compose(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
) -> Result<Vec<(String, Vec<String>)>, String> {
    let job = prepare(gates, config, session, repo, AiAction::CommitComposer)?;
    let mut client = connect(session).await?;
    let tree: WorkingTree = call_daemon(
        &mut client,
        session,
        repo,
        1,
        OperationKind::Status,
        serde_json::json!({}),
    )
    .await?;
    let changed: Vec<String> = tree
        .files
        .iter()
        .filter(|f| f.index.is_some() || f.worktree.is_some())
        .map(|f| f.path.to_string_lossy().replace('\\', "/"))
        .collect();
    if changed.is_empty() {
        return Err(msg::NO_CHANGES_SPLIT.get().into());
    }
    if tree.files.iter().any(|f| {
        matches!(f.index, Some(FileStatus::Conflicted))
            || matches!(f.worktree, Some(FileStatus::Conflicted))
    }) {
        return Err(msg::RESOLVE_FIRST.get().into());
    }
    drop(client);
    let mut diff = wip_diff_text(session, repo).await?;
    // Paths with no textual diff (untracked, binary, mode-only) still
    // have to be assigned to a commit.
    for path in &changed {
        if !diff_names(&diff, path) {
            diff.push_str(&no_textual_diff(path));
        }
    }
    let budget = diff_budget(&job, diff.len()).await?;
    let prompt = prompts::commit_composer(&changed, &diff, budget);
    let answer = job.run(&prompt).await.map_err(|e| e.to_string())?;
    let plan = match parse::composer_plan(&answer, &changed) {
        Ok(plan) => plan,
        Err(first) => {
            let retry = retry_prompt(&prompt, &first.to_string());
            let answer = job.run(&retry).await.map_err(|e| e.to_string())?;
            parse::composer_plan(&answer, &changed).map_err(msg::plan_invalid_twice)?
        }
    };
    Ok(plan.into_iter().map(|c| (c.message, c.files)).collect())
}

/// Reads the commit's numbered changes and asks for a split plan. The
/// changes are returned even when the plan is not (`Done(Ok)` with an
/// `Err` plan), so the editor can still open for a manual split; only a
/// failure to read them is an `Err`.
async fn split_commit(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    commit: Oid,
) -> Result<AiAnswer, String> {
    let mut client = connect(session).await?;
    let source: SplitSource = call_daemon(
        &mut client,
        session,
        repo,
        1,
        OperationKind::SplitSource,
        serde_json::json!({ "commit": commit }),
    )
    .await?;
    drop(client);
    let plan = match prepare(gates, config, session, repo, AiAction::SplitCommit) {
        Ok(job) => job.plan_split(&source).await.map_err(|e| e.to_string()),
        Err(why) => Err(why),
    };
    Ok(AiAnswer::Split {
        source: Box::new(source),
        plan,
    })
}

/// Compiles a script through the worker's own daemon connection: the check
/// the retry of a ✦ script request goes by.
struct DaemonChecker {
    client: tokio::sync::Mutex<(Client, u64)>,
    session: String,
    repo: RepoRef,
}

#[async_trait::async_trait]
impl gitpoulpi_ai::assist::ScriptChecker for DaemonChecker {
    async fn check(&self, script: &str) -> Result<Vec<String>, String> {
        use gitpoulpi_core::domain::rewrite::script::ScriptCheck;
        use gitpoulpi_core::domain::rewrite::{ScriptLanguage, ScriptRef, ScriptSource};
        let args = gitpoulpi_ipc::rewrite::ScriptCheckArgs {
            script: ScriptRef {
                language: ScriptLanguage::Lua,
                source: ScriptSource::Inline {
                    text: script.to_string(),
                },
                params: Default::default(),
            },
            vouched: Vec::new(),
        };
        let mut guard = self.client.lock().await;
        guard.1 += 1;
        let id = guard.1;
        let check: ScriptCheck = call_daemon(
            &mut guard.0,
            &self.session,
            &self.repo,
            id,
            OperationKind::RewriteScriptCheck,
            serde_json::to_value(args).map_err(|e| e.to_string())?,
        )
        .await?;
        Ok(check.problems)
    }
}

/// The ✦ history rewrite script: the model writes it, the daemon checks it,
/// a compile error goes back once. Nothing is applied.
async fn rewrite_script(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    instruction: &str,
    sample: &[SampleRow],
) -> Result<RewriteScriptOutcome, String> {
    let job = prepare(gates, config, session, repo, AiAction::RewriteScript)?;
    let checker = DaemonChecker {
        client: tokio::sync::Mutex::new((connect(session).await?, 0)),
        session: session.to_string(),
        repo: repo.clone(),
    };
    let request = rewrite_request(instruction, sample);
    job.write_rewrite_script(&request, &checker)
        .await
        .map_err(|e| e.to_string())
}

fn rewrite_request(
    instruction: &str,
    sample: &[SampleRow],
) -> gitpoulpi_ai::assist::RewriteScriptRequest {
    gitpoulpi_ai::assist::RewriteScriptRequest {
        instruction: instruction.to_string(),
        sample: sample
            .iter()
            .map(|r| prompts::SampleCommit {
                author_name: r.author_name.clone(),
                author_email: r.author_email.clone(),
                timestamp: r.timestamp,
                subject: r.subject.clone(),
            })
            .collect(),
    }
}

/// What a ✦ script request will send, for the dialog that shows it before
/// anything leaves the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptPreview {
    /// The system prompt: the fixed contract, then the user's instructions.
    pub system: String,
    /// The profile's name.
    pub via: String,
}

/// The system prompt a script request would send and the profile it would go
/// to (no key is read: nothing is sent).
pub fn rewrite_prompt_preview(
    gates: &dyn AiGates,
    session: &str,
    repo: &RepoRef,
) -> Result<PromptPreview, String> {
    let config = gitpoulpi_config::Settings::resolve_ambient()
        .map(|s| s.config().ai.clone())
        .unwrap_or_default();
    let job = prepare_with(
        gates,
        &config,
        session,
        repo,
        AiAction::RewriteScript,
        &gitpoulpi_secrets::InMemoryTokens::default(),
    )?;
    Ok(PromptPreview {
        system: job.system_prompt(),
        via: job.profile.display_name().to_string(),
    })
}

/// The user message of a script request: exactly what the model is sent
/// besides [`rewrite_prompt_preview`]'s system prompt.
pub fn rewrite_user_message(instruction: &str, sample: &[SampleRow]) -> String {
    let request = rewrite_request(instruction, sample);
    prompts::rewrite_script(&request.instruction, &request.sample)
}

/// The ✦ "Create Rules with AI": the model proposes rules, a scope and
/// settings; the answer is parsed into data and nothing else happens (no
/// daemon call, no preview, no apply).
async fn rewrite_rules(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    description: &str,
    context: &RulesCtx,
) -> Result<RulesProposal, String> {
    let job = prepare(gates, config, session, repo, AiAction::RewriteRules)?;
    let request = rules_request(description, context);
    let outcome = job
        .create_rewrite_rules(&request)
        .await
        .map_err(|e| e.to_string())?;
    let a = outcome.answer;
    Ok(RulesProposal {
        scope: a.scope,
        settings: ProposalSettings {
            include_tags: a.settings.include_tags,
            committer: a.settings.committer,
            prune_empty: a.settings.prune_empty,
            update_message_hashes: a.settings.update_message_hashes,
            keep_backup_refs: a.settings.keep_backup_refs,
        },
        rules: a.rules,
        problems: a
            .problems
            .into_iter()
            .map(|p| ProposalProblem {
                position: p.position,
                what: p.what,
                reason: p.reason,
            })
            .collect(),
        notes: a.notes,
    })
}

/// The Sequences page's ✦ "Create / Edit with AI": the model proposes a
/// sequence; the answer is parsed into data and nothing else happens (no
/// save, no run).
async fn sequence_draft(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    request: &SeqDraftRequest,
) -> Result<SeqDraftAnswer, String> {
    let job = prepare(gates, config, session, repo, AiAction::SequenceDraft)?;
    let ask = gitpoulpi_ai::assist::SequenceDraftRequest {
        description: request.description.clone(),
        edit: request.edit.clone(),
        taken_ids: request.taken_ids.clone(),
        context: prompts::SequenceContext {
            remotes: request.remotes.clone(),
            ai_profiles: request.ai_profiles.clone(),
            open_in_labels: request.open_in_labels.clone(),
        },
    };
    let outcome = job.draft_sequence(&ask).await.map_err(|e| e.to_string())?;
    let p = outcome.proposal;
    Ok(SeqDraftAnswer {
        def: p.def,
        problems: p
            .problems
            .into_iter()
            .map(|x| SeqProblem {
                position: x.position,
                what: x.what,
                reason: x.reason,
            })
            .collect(),
        notes: p.notes,
        suggested_shortcut: p.suggested_shortcut,
    })
}

fn rules_request(
    description: &str,
    context: &RulesCtx,
) -> gitpoulpi_ai::assist::RewriteRulesRequest {
    gitpoulpi_ai::assist::RewriteRulesRequest {
        description: description.to_string(),
        context: prompts::RulesContext {
            scope: context.scope.clone(),
            current_branch: context.current_branch.clone(),
            refs: context.refs.clone(),
            authors: context.authors.clone(),
        },
    }
}

/// The system prompt a rules request would send and the profile it would go
/// to (no key is read: nothing is sent).
pub fn rewrite_rules_prompt_preview(
    gates: &dyn AiGates,
    session: &str,
    repo: &RepoRef,
) -> Result<PromptPreview, String> {
    let config = gitpoulpi_config::Settings::resolve_ambient()
        .map(|s| s.config().ai.clone())
        .unwrap_or_default();
    let job = prepare_with(
        gates,
        &config,
        session,
        repo,
        AiAction::RewriteRules,
        &gitpoulpi_secrets::InMemoryTokens::default(),
    )?;
    Ok(PromptPreview {
        system: job.system_prompt(),
        via: job.profile.display_name().to_string(),
    })
}

/// The user message of a rules request: exactly what the model is sent
/// besides [`rewrite_rules_prompt_preview`]'s system prompt.
pub fn rewrite_rules_user_message(description: &str, context: &RulesCtx) -> String {
    let request = rules_request(description, context);
    prompts::rewrite_rules(&request.description, &request.context)
}

/// Whether the rendered diff has a section for `path`.
fn diff_names(diff: &str, path: &str) -> bool {
    diff.contains(&format!("diff -- {path} ")) // i18n-english
}

/// A line of the model's input for a path with no textual diff.
fn no_textual_diff(path: &str) -> String {
    format!("(no textual diff available for {path})\n") // i18n-english
}

/// The composer's second attempt: the prompt plus what was wrong. Sent to
/// the model, so English.
fn retry_prompt(prompt: &str, first: &str) -> String {
    format!(
        "{prompt}\n\nYour previous answer was rejected: {first}. Answer again with a valid JSON array only." // i18n-english
    )
}

/// Staged and unstaged changes, rendered one after the other.
async fn wip_diff_text(session: &str, repo: &RepoRef) -> Result<String, String> {
    let mut diffs = fetch_diffs(
        session,
        repo,
        vec![DiffTarget::IndexVsHead, DiffTarget::WorkingTreeVsIndex],
    )
    .await?;
    let unstaged = render_diff(&diffs.pop().unwrap_or_default());
    let staged = render_diff(&diffs.pop().unwrap_or_default());
    let mut text = String::new();
    if !staged.is_empty() {
        text.push_str("== Staged changes ==\n"); // i18n-english: sent to the model
        text.push_str(&staged);
    }
    if !unstaged.is_empty() {
        text.push_str("== Unstaged changes ==\n"); // i18n-english: sent to the model
        text.push_str(&unstaged);
    }
    Ok(text)
}

/// One conflict's resolution: the context came from the open editor, so
/// no daemon is needed.
async fn resolve_conflict(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    context: &prompts::ConflictContext,
    oversize_ok: bool,
) -> Result<Vec<String>, String> {
    let job = prepare(gates, config, session, repo, AiAction::ConflictResolve)?;
    // Past the warning: the privacy pipeline (`prepare` hooked it in) still
    // cleans the request exactly like any other.
    let job = if oversize_ok {
        job.without_conflict_limit()
    } else {
        job
    };
    job.resolve_conflict(context)
        .await
        .map_err(|e| e.to_string())
}

async fn stash_message(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
) -> Result<String, String> {
    let job = prepare(gates, config, session, repo, AiAction::StashMessage)?;
    let diff = wip_diff_text(session, repo).await?;
    if diff.trim().is_empty() {
        return Err(msg::NO_CHANGES_STASH.get().into());
    }
    let budget = diff_budget(&job, diff.len()).await?;
    let prompt = prompts::stash_message(&diff, budget);
    let answer = job.run(&prompt).await.map_err(|e| e.to_string())?;
    parse::stash_message(&answer).map_err(|e| e.to_string())
}

async fn worktree_name(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    description: &str,
    branches: &[String],
) -> Result<AiNames, String> {
    let job = prepare(gates, config, session, repo, AiAction::WorktreeName)?;
    let names = gitpoulpi_ai::worktree_name::suggest(&job, description, branches)
        .await
        .map_err(|e| e.to_string())?;
    Ok(AiNames {
        name: names.name,
        branch: names.branch,
    })
}

async fn explain(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    target: &ExplainTarget,
) -> Result<String, String> {
    let mut job = prepare(gates, config, session, repo, AiAction::ExplainChanges)?;
    if let ExplainTarget::Commit { message, short, .. } = target {
        // `${ref}` / `${commit}` / `${commit_subject}` name the commit asked about.
        job.context.commit = short.clone();
        job.context.commit_subject = message.lines().next().unwrap_or("").to_string();
    }
    let (subject, message, diff) = match target {
        ExplainTarget::Commit {
            oid,
            message,
            short,
        } => {
            let mut diffs =
                fetch_diffs(session, repo, vec![DiffTarget::CommitVsParent(*oid)]).await?;
            (
                format!("the commit {short}"), // i18n-english: sent to the model
                Some(message.clone()),
                render_diff(&diffs.pop().unwrap_or_default()),
            )
        }
        ExplainTarget::Wip => (
            "the uncommitted working changes".to_string(), // i18n-english: sent to the model
            None,
            wip_diff_text(session, repo).await?,
        ),
    };
    if diff.trim().is_empty() {
        return Err(msg::NOTHING_TO_EXPLAIN.get().into());
    }
    let budget = diff_budget(&job, diff.len()).await?;
    let prompt = prompts::explain_changes(&subject, message.as_deref(), &diff, budget);
    job.run(&prompt).await.map_err(|e| e.to_string())
}

/// [`prepare`] for the repository rooted at `root`: the review view's
/// suggestions resolve their job the way every other action does, with the
/// repository's and the workspace's instructions.
pub fn prepare_for_root(
    gates: &dyn AiGates,
    config: &AiConfig,
    session: &str,
    root: &std::path::Path,
    action: AiAction,
) -> Result<Job, String> {
    prepare(gates, config, session, &RepoRef::from_root(root), action)
}

/// [`prepare_for_root`] for a request of a repository that is not cloned:
/// the global profile and instructions only (there is no repository to read
/// a preference or a work tree from).
pub fn prepare_remote(
    gates: &dyn AiGates,
    config: &AiConfig,
    action: AiAction,
) -> Result<Job, String> {
    let job = Job::prepare(config, action, None, &CredentialHelperTokens::new())?;
    let context = gitpoulpi_ai::vars::PromptContext {
        uilang: ui_language_english().to_string(),
        ..Default::default()
    };
    Ok(with_privacy(
        gates,
        with_ui_language(job.with_context(context)),
        action,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job_for(action: AiAction) -> Job {
        let config = AiConfig {
            enabled: true,
            ..AiConfig::default()
        };
        with_ui_language(
            Job::prepare(
                &config,
                action,
                None,
                &gitpoulpi_secrets::InMemoryTokens::default(),
            )
            .unwrap(),
        )
    }

    #[test]
    fn explain_answers_in_the_ui_language_and_other_prompts_ignore_it() {
        let english = job_for(AiAction::ExplainChanges).system_prompt();
        assert!(!english.contains("Answer in"), "{english}");
        let _fr = gitpoulpi_i18n::override_lang(gitpoulpi_i18n::Lang::Fr);
        let french = job_for(AiAction::ExplainChanges).system_prompt();
        assert!(french.ends_with("\n\nAnswer in French."), "{french}");
        // What lands in the repository follows the user's instructions.
        for action in [
            AiAction::CommitMessage,
            AiAction::StashMessage,
            AiAction::PullRequestDescription,
            AiAction::CommitComposer,
        ] {
            let prompt = job_for(action).system_prompt();
            assert!(!prompt.contains("Answer in"), "{action:?}: {prompt}");
            assert_eq!(prompt, prompts::system_prompt(action, "", ""));
        }
    }
}

#[cfg(test)]
mod finished_tests {
    use super::*;
    use gitpoulpi_app::ai_state::{record_finished, take_finished};

    /// What a waiter reads comes from the outcome the window applied: `Ok`,
    /// the failure's text, or a cancel, once per kind of request.
    #[test]
    fn the_applied_outcome_is_what_a_waiter_takes_once() {
        assert_eq!(take_finished(AiAction::StashMessage), None);

        let done = AiOutcome::Done(
            AiRequest::StashMessage,
            Ok(AiAnswer::StashMessage("wip".into())),
        );
        record_finished(finished_of(&done));
        assert_eq!(take_finished(AiAction::StashMessage), Some(AiEnd::Ok));
        assert_eq!(take_finished(AiAction::StashMessage), None, "taken once");

        let failed = AiOutcome::Done(AiRequest::StashMessage, Err("no profile".into()));
        record_finished(finished_of(&failed));
        assert_eq!(
            take_finished(AiAction::StashMessage),
            Some(AiEnd::Failed("no profile".into()))
        );

        let canceled = AiOutcome::Canceled(AiRequest::StashMessage);
        record_finished(finished_of(&canceled));
        assert_eq!(take_finished(AiAction::StashMessage), Some(AiEnd::Canceled));
    }

    #[test]
    fn kinds_do_not_see_each_other() {
        let done = AiOutcome::Done(AiRequest::Compose, Ok(AiAnswer::Plan(Vec::new())));
        record_finished(finished_of(&done));
        assert_eq!(take_finished(AiAction::CommitMessage), None);
        assert_eq!(take_finished(AiAction::CommitComposer), Some(AiEnd::Ok));
    }
}

#[cfg(test)]
mod client_seam_tests {
    use super::*;

    struct Fake;

    #[async_trait::async_trait]
    impl gitpoulpi_ai::AiClient for Fake {
        async fn complete(&self, _: &str, user: &str) -> gitpoulpi_ai::Result<String> {
            Ok(format!("fake:{user}"))
        }
    }

    struct Nobody;

    #[async_trait::async_trait]
    impl gitpoulpi_ai::LimitGate for Nobody {
        async fn ask(&self, _: &[gitpoulpi_ai::Cut]) -> gitpoulpi_ai::LimitAnswer {
            gitpoulpi_ai::LimitAnswer::Cancel
        }
    }

    struct Gates(bool);

    impl AiGates for Gates {
        fn limit_gate(&self) -> Arc<dyn gitpoulpi_ai::LimitGate> {
            Arc::new(Nobody)
        }
        fn send_gate(&self, _: AiAction, _: String, _: String) -> Arc<dyn gitpoulpi_ai::SendGate> {
            unreachable!("not previewed here")
        }
        fn client(&self) -> Option<Arc<dyn gitpoulpi_ai::AiClient>> {
            self.0
                .then(|| Arc::new(Fake) as Arc<dyn gitpoulpi_ai::AiClient>)
        }
    }

    fn job() -> Job {
        let config = AiConfig {
            enabled: true,
            ..AiConfig::default()
        };
        Job::prepare(
            &config,
            AiAction::CommitMessage,
            None,
            &gitpoulpi_secrets::InMemoryTokens::default(),
        )
        .unwrap()
    }

    /// A frontend's gates can hand the request a fake model: the job runs
    /// over it, with no subprocess and no network.
    #[tokio::test]
    async fn gates_can_inject_the_model() {
        let job = with_limits(&Gates(true), job());
        assert_eq!(job.run("hello").await.unwrap(), "fake:hello");
    }

    #[test]
    fn without_a_client_the_profile_keeps_its_own() {
        assert!(with_limits(&Gates(false), job()).client_override.is_none());
    }
}
