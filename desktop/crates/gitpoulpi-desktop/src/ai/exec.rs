//! Doing one request on the worker thread: build the job (profile, instructions, privacy, limits and the
//! two questions), read what the model needs from the session's daemon over the window's link, ask, and
//! parse the answer. Nothing here touches the window; the questions go through [`Questions`].

use std::sync::Arc;

use gitpoulpi_ai::assist::{render_diff, Job};
use gitpoulpi_ai::{parse, prompts, AiClient, PrivacyClient};
use gitpoulpi_config::{AiAction, AiConfig};
use gitpoulpi_core::domain::{
    DiffTarget, FileDiff, FileStatus, Oid, OperationKind, RepoRef, SplitSource, WorkingTree,
};
use gitpoulpi_i18n::msg::ai_page as action_msg;
use gitpoulpi_i18n::msg::ai_ui as msg;
use gitpoulpi_secrets::CredentialHelperTokens;

use super::gates::{CutGate, Questions, SentGate};
use super::request::{AiAnswer, AiRequest, ExplainTarget};
use crate::daemon::Shared;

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
        AiAction::RewriteScript => gitpoulpi_i18n::msg::rewrite_ai::ACTION,
        AiAction::RewriteRules => gitpoulpi_i18n::msg::rewrite_rules_ai::ACTION,
        AiAction::WorktreeName => action_msg::ACTION_WORKTREE_NAME,
        AiAction::HostingReply => action_msg::ACTION_HOSTING_REPLY,
        AiAction::IssueBody => action_msg::ACTION_ISSUE_BODY,
        AiAction::SequenceDraft => gitpoulpi_i18n::msg::sequence_ai::ACTION,
    }
    .get()
}

/// The English name of `lang` for the Explain prompt's "Answer in ..." line: `None` for English (the base
/// prompt already is) and for the pseudo-locale.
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

/// The repository's AI state, from `.gitpoulpi/repo-state.toml`.
fn repo_preferences(state_dir: &str, repo: &RepoRef) -> gitpoulpi_session::RepoPreferences {
    let path = gitpoulpi_session::RepoState::path_for(&repo.root, state_dir);
    gitpoulpi_session::RepoState::load(&path)
        .map(|s| s.preferences)
        .unwrap_or_default()
}

/// Actions whose request the generic "What is sent" dialog shows: all of them here (the history-rewrite
/// requests show their own preview before they ask).
fn previewed(action: AiAction) -> bool {
    !matches!(
        action,
        AiAction::RewriteScript | AiAction::RewriteRules | AiAction::WorktreeName
    )
}

/// The job for `action` on `repo`: the profile with the repository's override, the instructions of the
/// three levels, the privacy settings and limits as the files say now, and the two questions.
pub fn prepare(
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    action: AiAction,
    questions: &Arc<Questions>,
) -> Result<Job, String> {
    let settings = gitpoulpi_config::Settings::resolve_ambient().ok();
    let state_dir = settings
        .as_ref()
        .map(|s| s.config().session.per_repo_state_dir.clone())
        .unwrap_or_else(|| gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION.to_string());
    let prefs = repo_preferences(&state_dir, repo);
    let over = prefs.ai_override(action.key(), config);
    let tokens = CredentialHelperTokens::new();
    let job = Job::prepare(config, action, over.as_ref(), &tokens)?;
    let mut context = gitpoulpi_ai::vars::PromptContext::from_repo(&repo.root);
    context.uilang = answer_language_name(gitpoulpi_i18n::current())
        .unwrap_or("English") // i18n-english
        .to_string();
    let mut job = job
        .with_repo_instructions(prefs.ai_instructions)
        .with_workspace(gitpoulpi_link::workspaces_store::ai_for(
            session, &repo.root,
        ))
        .with_context(context)
        .with_answer_language(answer_language_name(gitpoulpi_i18n::current()).map(str::to_string));
    if let Some(settings) = settings {
        let ai = &settings.config().ai;
        job.limit.limits = gitpoulpi_ai::Limits::from_config(&ai.limits);
        job = job.with_privacy(&ai.privacy, &settings.config().privacy.sensitive_patterns);
        if previewed(action) && ai.sent_preview.shows(action) {
            let via = job.profile.display_name().to_string();
            job = job.with_send_gate(Arc::new(SentGate {
                questions: questions.clone(),
                action,
                via,
                label: action_label(action).to_string(),
            }));
        }
    }
    Ok(job.with_limit_gate(Arc::new(CutGate {
        questions: questions.clone(),
    })))
}

/// The client a job talks to: the test client behind the privacy pipeline, or the profile's real one.
pub fn client_of(job: &Job) -> Result<Box<dyn AiClient>, String> {
    if let Some(fake) = super::state::test_client() {
        struct Fake(Arc<dyn AiClient>);
        #[async_trait::async_trait]
        impl AiClient for Fake {
            async fn complete(&self, system: &str, user: &str) -> gitpoulpi_ai::Result<String> {
                self.0.complete(system, user).await
            }
        }
        return Ok(Box::new(PrivacyClient::new(
            Box::new(Fake(fake)),
            job.privacy.clone(),
        )));
    }
    gitpoulpi_ai::client_for_network_with(
        &job.profile,
        job.api_key.clone(),
        job.repo_path().as_deref(),
        &job.privacy,
        job.scrub_env,
    )
    .map_err(|e| e.to_string())
}

/// Everything one request needs.
pub struct Env {
    pub config: AiConfig,
    pub session: String,
    pub repo: RepoRef,
    pub backend: Shared,
    pub questions: Arc<Questions>,
}

impl Env {
    fn prepare(&self, action: AiAction) -> Result<Job, String> {
        prepare(
            &self.config,
            &self.session,
            &self.repo,
            action,
            &self.questions,
        )
    }

    async fn diffs(&self, target: DiffTarget) -> Result<Vec<FileDiff>, String> {
        self.backend
            .call(OperationKind::Diff, serde_json::json!({ "target": target }))
            .await
    }

    /// Staged and unstaged changes, rendered one after the other.
    async fn wip_diff_text(&self) -> Result<String, String> {
        let staged = render_diff(&self.diffs(DiffTarget::IndexVsHead).await?);
        let unstaged = render_diff(&self.diffs(DiffTarget::WorkingTreeVsIndex).await?);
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
}

/// Runs `request` to its answer.
pub async fn execute(env: &Env, request: &AiRequest) -> Result<AiAnswer, String> {
    match request {
        AiRequest::CommitMessage => commit_message(env).await.map(AiAnswer::CommitMessage),
        AiRequest::Explain(target) => explain(env, target).await.map(AiAnswer::Explanation),
        AiRequest::StashMessage => stash_message(env).await.map(AiAnswer::StashMessage),
        AiRequest::Compose => compose(env).await.map(AiAnswer::Plan),
        AiRequest::SplitCommit { oid, .. } => split_commit(env, *oid).await,
        AiRequest::ResolveConflict {
            context,
            oversize_ok,
            ..
        } => resolve_conflict(env, context, *oversize_ok)
            .await
            .map(AiAnswer::Resolution),
    }
}

async fn ask(job: &Job, prompt: &str) -> Result<String, String> {
    let client = client_of(job)?;
    job.run_context_with(&*client, None, &[], prompt)
        .await
        .map(|c| c.text)
        .map_err(|e| e.to_string())
}

async fn budget(job: &Job, bytes: usize) -> Result<usize, String> {
    job.diff_budget(gitpoulpi_ai::Part::Diff, bytes)
        .await
        .map_err(|e| e.to_string())
}

async fn commit_message(env: &Env) -> Result<parse::CommitMessage, String> {
    let job = env.prepare(AiAction::CommitMessage)?;
    let staged = env.diffs(DiffTarget::IndexVsHead).await?;
    let unstaged = env.diffs(DiffTarget::WorkingTreeVsIndex).await?;
    // What is staged, or, when nothing is, everything that changed.
    let diffs = if staged.is_empty() { unstaged } else { staged };
    if diffs.is_empty() {
        return Err(msg::NO_CHANGES_DESCRIBE.get().into());
    }
    let diff = render_diff(&diffs);
    let prompt = prompts::commit_message(&diff, budget(&job, diff.len()).await?);
    let answer = ask(&job, &prompt).await?;
    parse::commit_message(&answer).map_err(|e| e.to_string())
}

async fn stash_message(env: &Env) -> Result<String, String> {
    let job = env.prepare(AiAction::StashMessage)?;
    let diff = env.wip_diff_text().await?;
    if diff.trim().is_empty() {
        return Err(msg::NO_CHANGES_STASH.get().into());
    }
    let prompt = prompts::stash_message(&diff, budget(&job, diff.len()).await?);
    let answer = ask(&job, &prompt).await?;
    parse::stash_message(&answer).map_err(|e| e.to_string())
}

async fn explain(env: &Env, target: &ExplainTarget) -> Result<String, String> {
    let mut job = env.prepare(AiAction::ExplainChanges)?;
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
        } => (
            format!("the commit {short}"), // i18n-english: sent to the model
            Some(message.clone()),
            render_diff(&env.diffs(DiffTarget::CommitVsParent(*oid)).await?),
        ),
        ExplainTarget::Wip => (
            "the uncommitted working changes".to_string(), // i18n-english: sent to the model
            None,
            env.wip_diff_text().await?,
        ),
    };
    if diff.trim().is_empty() {
        return Err(msg::NOTHING_TO_EXPLAIN.get().into());
    }
    let prompt = prompts::explain_changes(
        &subject,
        message.as_deref(),
        &diff,
        budget(&job, diff.len()).await?,
    );
    ask(&job, &prompt).await
}

fn diff_names(diff: &str, path: &str) -> bool {
    diff.contains(&format!("diff -- {path} ")) // i18n-english
}

/// A line of the model's input for a path with no textual diff (untracked, binary, mode-only: it still
/// has to be assigned to a commit).
fn no_textual_diff(path: &str) -> String {
    format!("(no textual diff available for {path})\n") // i18n-english
}

/// Asks for a commit plan and validates it against the real change set; an invalid answer is sent back
/// once with what was wrong with it.
async fn compose(env: &Env) -> Result<Vec<(String, Vec<String>)>, String> {
    let job = env.prepare(AiAction::CommitComposer)?;
    let tree: WorkingTree = env.backend.status().await?;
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
    let mut diff = env.wip_diff_text().await?;
    for path in &changed {
        if !diff_names(&diff, path) {
            diff.push_str(&no_textual_diff(path));
        }
    }
    let prompt = prompts::commit_composer(&changed, &diff, budget(&job, diff.len()).await?);
    let answer = ask(&job, &prompt).await?;
    let plan = match parse::composer_plan(&answer, &changed) {
        Ok(plan) => plan,
        Err(first) => {
            let retry = format!(
                "{prompt}\n\nYour previous answer was rejected: {first}. Answer again with a valid JSON array only." // i18n-english
            );
            let answer = ask(&job, &retry).await?;
            parse::composer_plan(&answer, &changed).map_err(msg::plan_invalid_twice)?
        }
    };
    Ok(plan.into_iter().map(|c| (c.message, c.files)).collect())
}

/// Reads the commit's numbered changes and asks for a split plan. The changes come back even when the plan
/// does not, so the editor can still open for a manual split; only a failure to read them is an `Err`.
async fn split_commit(env: &Env, commit: Oid) -> Result<AiAnswer, String> {
    let source: SplitSource = env
        .backend
        .call(
            OperationKind::SplitSource,
            serde_json::json!({ "commit": commit }),
        )
        .await?;
    let plan = match env.prepare(AiAction::SplitCommit) {
        Ok(job) => match client_of(&job) {
            Ok(client) => job
                .plan_split_with(&*client, &source)
                .await
                .map_err(|e| e.to_string()),
            Err(why) => Err(why),
        },
        Err(why) => Err(why),
    };
    Ok(AiAnswer::Split {
        source: Box::new(source),
        plan,
    })
}

async fn resolve_conflict(
    env: &Env,
    context: &prompts::ConflictContext,
    oversize_ok: bool,
) -> Result<Vec<String>, String> {
    let job = env.prepare(AiAction::ConflictResolve)?;
    // Past the warning the privacy pipeline still cleans the request like any other.
    let job = if oversize_ok {
        job.without_conflict_limit()
    } else {
        job
    };
    let client = client_of(&job)?;
    job.resolve_conflict_with(&*client, context)
        .await
        .map_err(|e| e.to_string())
}
