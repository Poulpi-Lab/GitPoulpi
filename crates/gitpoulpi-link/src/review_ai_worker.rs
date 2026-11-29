//! The ✦ suggestion worker of a review: resolves the `code_review` job
//! (profile, key, global + workspace + repository instructions), reads the
//! request's whole diff from the frontend's [`ReviewCode`], asks the model and
//! turns the answer into [`Item`]s. One thread per run; the view polls the
//! channel and cancels through the flag (dropping the request also stops a
//! local agent: its process is killed on drop).
//!
//! What the run is given besides the diff (`[ai.review]`, slice S5a): the
//! levels that decide it ([`own_values`], [`effective`]) and where the
//! files come from (the request's target branch: the daemon's `ReadBlob` of
//! the base commit for a clone, the host's `file_content` at the base commit
//! without one, both through [`ReviewCode::blob`]; a link goes through the
//! profile of its host, else an anonymous GET). The rules and the caps live
//! in `gitpoulpi_ai::review_context`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use async_trait::async_trait;
use gitpoulpi_ai::assist::ReviewOutcome;
use gitpoulpi_ai::prompts::{ReviewPrompt, ReviewThreadBrief};
use gitpoulpi_ai::review::{DraftVerdict, Severity, Side, Suggestion};
use gitpoulpi_ai::review_context::{
    fetch_link, resolve, ContextSource, EffectiveReviewContext, ProfileReader,
};
use gitpoulpi_config::{AiAction, AiReviewContext, Integration, RepoAiReview};
use gitpoulpi_core::domain::{Blob, BlobContent, FileDiff, Oid};
use gitpoulpi_hosting::{DiffSide, ReviewEvent};
use gitpoulpi_session::{RemoteReviews, RepoState};

use crate::ai_request::{prepare_for_root, prepare_remote, AiGates};
use crate::hosting_task::{ClientFactory, DefaultFactory};
use crate::redraw::NotifySend as _;
use crate::review_ai::{Answer, BriefThread, Done};
use crate::review_model::{Item, Place, Sev};

/// An answer on its way (a daemon reply, a worker thread): polled until it
/// is there.
pub struct Poll<T>(Box<dyn Fn() -> Option<Result<T, String>> + Send>);

impl<T> Poll<T> {
    pub fn new(poll: impl Fn() -> Option<Result<T, String>> + Send + 'static) -> Self {
        Self(Box::new(poll))
    }

    /// The answer, once; `None` while it is still coming.
    pub fn take(&self) -> Option<Result<T, String>> {
        (self.0)()
    }
}

/// Where a review's code comes from: the daemon for a clone, the host's API
/// without one.
pub trait ReviewCode: Send + Sync {
    /// The request's whole diff from `base` to `head`.
    fn all_files(&self, base: Oid, head: Oid) -> Poll<Vec<FileDiff>>;
    /// `path` as it is at commit `at`.
    fn blob(&self, at: Oid, path: &str) -> Poll<Blob>;
}

/// A test's stand-in for the model: gets the files the worker read.
pub type FakeModel = Arc<dyn Fn(&[FileDiff]) -> Done + Send + Sync>;

/// What the worker needs to ask.
#[derive(Clone)]
pub struct AskInput {
    pub session: String,
    /// `None`: the request is reviewed through the API, no clone.
    pub repo_root: Option<PathBuf>,
    pub source: Arc<dyn ReviewCode>,
    /// The frontend's dialogs and (for its tests) model.
    pub gates: Arc<dyn AiGates>,
    /// A test's stand-in for the model, in place of the whole run.
    pub fake: Option<FakeModel>,
    pub title: String,
    pub description: String,
    pub threads: Vec<BriefThread>,
    pub base: Oid,
    pub head: Oid,
    pub cancel: Arc<AtomicBool>,
    /// `host/project`, and `remote-reviews.toml` (no clone): where the
    /// project's own `[ai.review]` values live.
    pub remote_key: String,
    pub remote_file: Option<PathBuf>,
    /// Every configured profile: a context link goes through the one that
    /// matches its host.
    pub integrations: Vec<Integration>,
    /// The choices of the "✦ Review options" dialog for this run, over the
    /// repository's and the global defaults.
    pub per_run: RepoAiReview,
}

/// The repository's own values (a clone's state file, or the project's entry
/// of `remote-reviews.toml`), which sit between the global table and a run.
pub fn own_values(
    repo_root: Option<&Path>,
    remote_file: Option<&Path>,
    remote_key: &str,
    state_dir: &str,
) -> RepoAiReview {
    match (repo_root, remote_file) {
        (Some(root), _) => RepoState::load(&RepoState::path_for(root, state_dir))
            .map(|s| s.preferences.ai_review)
            .unwrap_or_default(),
        (None, Some(file)) => RemoteReviews::load(file)
            .ai_review
            .get(remote_key)
            .cloned()
            .unwrap_or_default(),
        (None, None) => RepoAiReview::default(),
    }
}

/// What a draft run is given: the global table, the repository's own values
/// over it and the choices of the options dialog over both.
pub fn effective(
    global: &AiReviewContext,
    own: &RepoAiReview,
    per_run: &RepoAiReview,
) -> EffectiveReviewContext {
    resolve(global, Some(own), per_run)
}

/// The review's code source as a [`ContextSource`].
pub struct ViewContext {
    pub source: Arc<dyn ReviewCode>,
    /// The commit the request merges into.
    pub base: Oid,
    pub cancel: Arc<AtomicBool>,
    pub integrations: Vec<Integration>,
}

struct Profiles<'a>(&'a [Integration]);

#[async_trait]
impl ProfileReader for Profiles<'_> {
    async fn read(
        &self,
        integration: &Integration,
        project: &str,
        path: &str,
        rev: &str,
    ) -> Result<Option<Vec<u8>>, String> {
        let client = DefaultFactory
            .client(integration, self.0)
            .map_err(|e| e.to_string())?;
        client
            .file_content(project, path, Some(rev))
            .await
            .map_err(|e| e.to_string())
    }
}

#[async_trait]
impl ContextSource for ViewContext {
    async fn repo_file(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let pending = self.source.blob(self.base, path);
        loop {
            if let Some(answer) = pending.take() {
                // A file that is not there is an error of the source; for a
                // context file that is the ordinary "absent".
                return Ok(match answer.map(|blob| blob.content) {
                    Ok(BlobContent::Text { lines, .. }) => Some(lines.join("\n").into_bytes()),
                    _ => None,
                });
            }
            if self.cancel.load(Ordering::Relaxed) {
                return Err(String::new());
            }
            tokio::time::sleep(Duration::from_millis(4)).await;
        }
    }

    async fn link_file(&self, url: &str) -> Result<Option<Vec<u8>>, String> {
        let transport = gitpoulpi_hosting::shared_network_transport().map_err(|e| e.to_string())?;
        fetch_link(
            url,
            &self.integrations,
            &Profiles(&self.integrations),
            &*transport,
        )
        .await
    }
}

fn side(s: Side) -> DiffSide {
    match s {
        Side::Old => DiffSide::Old,
        Side::New => DiffSide::New,
    }
}

fn severity(s: Severity) -> Sev {
    match s {
        Severity::Info => Sev::Info,
        Severity::Warning => Sev::Warning,
        Severity::Issue => Sev::Issue,
    }
}

/// A suggestion as the view holds it. `id` is given by the draft.
pub fn item_of(s: &Suggestion) -> Item {
    let place = if s.anchored {
        Some(Place {
            side: side(s.side),
            line: s.line,
            other_line: s.other_line,
            start_line: s.start_line,
        })
    } else {
        // A comment about the file goes on its first changed line, saying
        // which line it was about.
        s.fallback.map(|a| Place {
            side: side(a.side),
            line: a.line,
            other_line: a.other_line,
            start_line: None,
        })
    };
    Item {
        id: 0,
        path: s.path.clone(),
        line: s.line,
        severity: severity(s.severity),
        body: s.body.clone(),
        anchored: s.anchored,
        place,
        prefix: if !s.anchored && s.line > 0 {
            gitpoulpi_i18n::msg::review_ai::about_prefix(s.line)
        } else {
            String::new()
        },
    }
}

/// Starts the run.
pub fn start(input: AskInput) -> mpsc::Receiver<Answer> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let cancel = input.cancel.clone();
        let answer = run(input);
        if !cancel.load(Ordering::Relaxed) {
            let _ = tx.send_notify(answer);
        }
    });
    rx
}

/// The whole request's diff: where the suggestions are placed. From the
/// daemon for a clone, from the host's `pull_request_diff` without one.
fn read_files(input: &AskInput) -> Result<Vec<FileDiff>, String> {
    let reply = input.source.all_files(input.base, input.head);
    loop {
        if let Some(answer) = reply.take() {
            return answer;
        }
        if input.cancel.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

fn run(input: AskInput) -> Answer {
    let files = read_files(&input)?;
    if files.is_empty() {
        return Err(gitpoulpi_i18n::msg::review_ai::WHY_NO_DIFF
            .get()
            .to_string());
    }
    if let Some(fake) = &input.fake {
        return Ok(fake(&files));
    }
    let settings = gitpoulpi_config::Settings::resolve_ambient().map_err(|e| e.to_string())?;
    let job = match &input.repo_root {
        Some(root) => prepare_for_root(
            &*input.gates,
            &settings.config().ai,
            &input.session,
            root,
            AiAction::CodeReview,
        )?,
        None => prepare_remote(&*input.gates, &settings.config().ai, AiAction::CodeReview)?,
    };
    // What the run is given besides the diff: the global `[ai.review]`, the
    // repository's (or the project's) own values over it. `run_in_repository`
    // decides where a local agent works.
    let config = settings.config();
    let own = own_values(
        input.repo_root.as_deref(),
        input.remote_file.as_deref(),
        &input.remote_key,
        &config.session.per_repo_state_dir,
    );
    let context = effective(&config.ai.review, &own, &input.per_run);
    let workdir = context.run_in_repository.apply(job.profile.workdir);
    let job = job.with_workdir(Some(workdir));
    let source = ViewContext {
        source: input.source.clone(),
        base: input.base,
        cancel: input.cancel.clone(),
        integrations: input.integrations.clone(),
    };
    let briefs: Vec<ReviewThreadBrief> = input
        .threads
        .iter()
        .map(|t| ReviewThreadBrief {
            path: t.path.clone(),
            line: t.line,
            resolved: t.resolved,
            comments: t.comments.clone(),
        })
        .collect();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let cancel = input.cancel.clone();
    let outcome: Result<ReviewOutcome, String> = runtime.block_on(async {
        // The context files, the description, the comments and the diff are
        // read and capped together (`[ai.limits]`): over a cap the worker
        // waits for the answer of "Over the AI limit".
        let ask = async {
            let prompt = ReviewPrompt {
                title: &input.title,
                description: &input.description,
                files: &files,
                threads: &briefs,
                ..ReviewPrompt::default()
            };
            job.suggest_review_with_context(&context, &source, &prompt)
                .await
        };
        let canceled = async {
            while !cancel.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::select! {
            result = ask => result.map_err(|e| e.to_string()),
            _ = canceled => Err(String::new()),
        }
    });
    Ok(done_of(outcome?))
}

/// What a finished review run means to a draft.
pub fn done_of(outcome: ReviewOutcome) -> Done {
    let mut notes: Vec<String> = outcome
        .context_problems
        .iter()
        .cloned()
        .map(gitpoulpi_i18n::msg::review_options::context_problem)
        .collect();
    notes.extend(
        outcome
            .context_cut
            .iter()
            .map(gitpoulpi_i18n::msg::review_options::context_cut),
    );
    Done {
        items: outcome
            .suggestions
            .suggestions
            .iter()
            .map(item_of)
            .collect(),
        verdict: match outcome.suggestions.verdict.unwrap_or_default() {
            DraftVerdict::Approve => ReviewEvent::Approve,
            DraftVerdict::RequestChanges => ReviewEvent::RequestChanges,
            DraftVerdict::Comment => ReviewEvent::Comment,
        },
        body: outcome.suggestions.body,
        summary: outcome.suggestions.summary,
        cut: outcome.cut.len(),
        left_out: outcome.left_out.len(),
        context_notes: notes,
    }
}
