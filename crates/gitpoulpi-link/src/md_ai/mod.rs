//! "Write with AI" inside a Markdown editor, without the editor: what to
//! draft ([`AiTask`]), who says what a text is about ([`AiContextSource`] and
//! its three implementations), the repository part (`context`: whether
//! "Let the AI read the repository" is offered, the reader over its own
//! daemon connection, what is kept between two drafts), the request and
//! answer handling (`worker`), the Recent instructions list and the exchange
//! of one sitting. A frontend draws its own panel and calls these.
//!
//! **The AI only drafts.** Nothing in here posts, edits or deletes on a host:
//! the text goes out only through the form's own Send.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use gitpoulpi_i18n::msg::md_editor as msg;

pub mod context;
#[cfg(feature = "ai")]
pub mod worker;

#[cfg(feature = "ai")]
pub use gitpoulpi_ai::hosting_reply::{Exchange, ReplyRequest};

/// A build without AI never builds a request: the type only has to exist.
#[cfg(not(feature = "ai"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyRequest;

/// Likewise: no exchange is ever kept without AI.
#[cfg(not(feature = "ai"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange;

/// State a form shares with the source it handed the editor (the issue
/// form's title, the pull request form's branches).
pub type Shared<T> = Arc<Mutex<T>>;

/// What to draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiTask {
    /// A comment, a thread answer, a review comment or summary, an issue
    /// description (`AiAction::HostingReply` / `AiAction::IssueBody`).
    Reply(Box<ReplyRequest>),
    /// The description of a pull request from `source` into `target`
    /// (`AiAction::PullRequestDescription`): the daemon reads the commits and
    /// the diff.
    PullRequest {
        source: String,
        target: String,
        hint: String,
        draft: Option<String>,
    },
}

/// What a text is about, asked when the user runs the helper. The owner of
/// the editor implements it (the review's comment box and Finish summary, the
/// issue form and the pull request form here; the conversation view's reply).
pub trait AiContextSource {
    /// The request for `hint` (what the user wants in this text) and `draft`
    /// (their own text to improve; `None` writes a new one). `Err` is a
    /// sentence for the panel ("Pick the branches first").
    fn task(&self, hint: &str, draft: Option<&str>) -> Result<AiTask, String>;

    /// Whether "Let the AI read the repository" makes sense for this text
    /// (a pull request description is written from its diff instead).
    fn reads_repository(&self) -> bool {
        true
    }
}

/// Where a run reads its settings and instructions from.
#[derive(Debug, Clone, Default)]
pub struct AiScope {
    pub session: String,
    /// The repository the text is about, when there is a clone: its
    /// preferences and workspace instructions layer over the global ones, and
    /// a pull request description is read from it.
    pub root: Option<std::path::PathBuf>,
}

/// A fixed request template: the review's comment box and Finish summary
/// know the thread and the item when they open, so the request is built then.
#[cfg(feature = "ai")]
pub struct ReplyTemplate(pub ReplyRequest);

#[cfg(feature = "ai")]
impl AiContextSource for ReplyTemplate {
    fn task(&self, hint: &str, draft: Option<&str>) -> Result<AiTask, String> {
        let mut request = self.0.clone();
        request.hint = hint.to_string();
        request.draft = draft.map(str::to_string);
        Ok(AiTask::Reply(Box::new(request)))
    }
}

/// The new-issue form's description: the title the form holds right now.
pub struct IssueBodySource {
    pub title: Shared<String>,
}

impl AiContextSource for IssueBodySource {
    fn task(&self, hint: &str, draft: Option<&str>) -> Result<AiTask, String> {
        #[cfg(feature = "ai")]
        {
            use gitpoulpi_ai::hosting_reply::ReplyTarget;
            let title = self.title.lock().map(|t| t.clone()).unwrap_or_default();
            let mut request = ReplyRequest::new(ReplyTarget::IssueBody { title });
            request.hint = hint.to_string();
            request.draft = draft.map(str::to_string);
            Ok(AiTask::Reply(Box::new(request)))
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = (hint, draft, &self.title);
            Err(gitpoulpi_core::Error::NotBuilt { feature: "ai" }.to_string())
        }
    }
}

/// The pull request form's description: the branch pair the form holds now.
pub struct PullRequestSource {
    /// `(source, target)` branch names; empty until chosen.
    pub branches: Shared<(String, String)>,
}

impl AiContextSource for PullRequestSource {
    fn reads_repository(&self) -> bool {
        false
    }

    fn task(&self, hint: &str, draft: Option<&str>) -> Result<AiTask, String> {
        let (source, target) = self.branches.lock().map(|b| b.clone()).unwrap_or_default();
        if source.trim().is_empty() || target.trim().is_empty() {
            return Err(msg::AI_PICK_BRANCHES.get().to_string());
        }
        Ok(AiTask::PullRequest {
            source,
            target,
            hint: hint.to_string(),
            draft: draft.map(str::to_string),
        })
    }
}

/// A finished draft: the text, or the sentence that says why not (empty when
/// the user stopped it).
pub type Answer = Result<String, String>;

/// A test's stand-in for the model: the task in, the text out.
pub type Fake = Arc<dyn Fn(&AiTask) -> Answer + Send + Sync>;

// -- the exchange of one sitting ---------------------------------------------

/// Gives a reply task what came before it in this sitting, and returns what
/// the run is asked with (the instruction and the text to improve), to record
/// its answer under. `None` for a task that is not a reply.
#[cfg(feature = "ai")]
pub fn attach_exchange(
    exchange: &[Exchange],
    task: &mut AiTask,
    hint: &str,
    draft: Option<&str>,
) -> Option<(String, Option<String>)> {
    match task {
        AiTask::Reply(request) => {
            request.exchange = exchange.to_vec();
            Some((hint.to_string(), draft.map(str::to_string)))
        }
        AiTask::PullRequest { .. } => None,
    }
}

#[cfg(not(feature = "ai"))]
pub fn attach_exchange(
    _: &[Exchange],
    _: &mut AiTask,
    _: &str,
    _: Option<&str>,
) -> Option<(String, Option<String>)> {
    None
}

/// The answer of a finished run joins the exchange.
#[cfg(feature = "ai")]
pub fn record_answer(
    exchange: &mut Vec<Exchange>,
    asked: Option<(String, Option<String>)>,
    answer: &Answer,
) {
    if let (Some((hint, draft)), Ok(text)) = (asked, answer) {
        gitpoulpi_ai::hosting_reply::exchange::push_capped(
            exchange,
            Exchange {
                hint,
                draft,
                answer: text.clone(),
            },
        );
    }
}

#[cfg(not(feature = "ai"))]
pub fn record_answer(_: &mut Vec<Exchange>, _: Option<(String, Option<String>)>, _: &Answer) {}

// -- the Recent list -----------------------------------------------------------

/// Instructions remembered.
pub const RECENT_MAX: usize = 8;

const RECENT_FILE: &str = "ai-hints.toml";

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct RecentFile {
    #[serde(default)]
    recent: Vec<String>,
}

/// The remembered instructions in `dir`, newest first.
pub fn load_recent(dir: &std::path::Path) -> VecDeque<String> {
    std::fs::read_to_string(dir.join(RECENT_FILE))
        .ok()
        .and_then(|s| toml::from_str::<RecentFile>(&s).ok())
        .map(|f| f.recent.into_iter().take(RECENT_MAX).collect())
        .unwrap_or_default()
}

/// Writes the list to `dir` (best effort).
pub fn save_recent(dir: &std::path::Path, recent: &VecDeque<String>) {
    let file = RecentFile {
        recent: recent.iter().cloned().collect(),
    };
    let Ok(text) = toml::to_string(&file) else {
        return;
    };
    if std::fs::create_dir_all(dir).is_ok() {
        let _ = std::fs::write(dir.join(RECENT_FILE), text);
    }
}

/// `hint` goes first in `recent` (once), the list is cut to [`RECENT_MAX`].
pub fn remember_hint(recent: &mut VecDeque<String>, hint: &str) {
    recent.retain(|h| h != hint);
    recent.push_front(hint.to_string());
    recent.truncate(RECENT_MAX);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remembered_hint_goes_first_once_and_the_list_is_capped() {
        let mut recent = VecDeque::new();
        for n in 0..12 {
            remember_hint(&mut recent, &format!("h{n}"));
        }
        remember_hint(&mut recent, "h5");
        assert_eq!(recent.len(), RECENT_MAX);
        assert_eq!(recent[0], "h5");
        assert_eq!(recent.iter().filter(|h| *h == "h5").count(), 1);
    }

    #[test]
    fn the_recent_list_survives_a_round_trip_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let list: VecDeque<String> = ["b".to_string(), "a".to_string()].into();
        save_recent(dir.path(), &list);
        assert_eq!(load_recent(dir.path()), list);
        assert!(load_recent(&dir.path().join("none")).is_empty());
    }

    #[test]
    fn the_pull_request_source_wants_both_branches() {
        let source = PullRequestSource {
            branches: Shared::default(),
        };
        assert!(source.task("h", None).is_err());
        assert!(!source.reads_repository());
        *source.branches.lock().unwrap() = ("a".into(), "b".into());
        assert!(matches!(
            source.task("h", Some("d")),
            Ok(AiTask::PullRequest { .. })
        ));
    }
}
