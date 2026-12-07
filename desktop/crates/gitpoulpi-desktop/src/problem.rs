//! Failures that are not a git action of the daemon (a clone, a new repository, a hosting request, an
//! external program, a file save, a sequence step), as the terminal UI's `activity_log::problem`: each one
//! is an error entry of the Activity Log, titled by what failed ("Clone failed", "Save failed"...) with the
//! recognized reason and next step (or the source's own words), and the red status line that leads to it.
//! A rejected token read by the hosting layer is remembered by its words (`install_failure_kind_hook`), so
//! its entry offers Open Integrations.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Mutex;

use gitpoulpi_core::FailureKind;
use gitpoulpi_i18n::msg::failure_card as f;
use gpui_kit::App;

use crate::commands::status;

/// What failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Clone,
    /// `git init` / a new repository.
    Create,
    /// A code host or issue tracker call.
    Hosting,
    /// An external program: editor, file manager, terminal, browser.
    Tool,
    /// A file that could not be written.
    Save,
    /// A step of a user-defined sequence.
    Sequence,
}

impl Source {
    pub fn title(self) -> String {
        match self {
            Source::Clone => f::TITLE_CLONE,
            Source::Create => f::TITLE_CREATE,
            Source::Hosting => f::TITLE_HOSTING,
            Source::Tool => f::TITLE_TOOL,
            Source::Save => f::TITLE_SAVE,
            Source::Sequence => f::TITLE_SEQUENCE,
        }
        .get()
        .to_string()
    }

    /// What the operation is called in the entry's context (English, as the terminal UI's report).
    fn label(self) -> &'static str {
        match self {
            Source::Clone => "Clone",              // i18n-english
            Source::Create => "Create repository", // i18n-english
            Source::Hosting => "Hosting request",  // i18n-english
            Source::Tool => "External program",    // i18n-english
            Source::Save => "Save file",           // i18n-english
            Source::Sequence => "Sequence step",   // i18n-english
        }
    }

    fn wording(self) -> (String, String) {
        let (summary, hint) = match self {
            Source::Clone => (f::SUMMARY_CLONE, f::HINT_CLONE),
            Source::Create => (f::SUMMARY_CREATE, f::HINT_CREATE),
            Source::Hosting => (f::SUMMARY_HOSTING, f::HINT_HOSTING),
            Source::Tool => (f::SUMMARY_TOOL, f::HINT_TOOL),
            Source::Save => (f::SUMMARY_SAVE, f::HINT_SAVE),
            Source::Sequence => (f::SUMMARY_SEQUENCE, f::HINT_SEQUENCE),
        };
        (summary.get().to_string(), hint.get().to_string())
    }
}

/// How many remembered readings are kept.
const KINDS_KEPT: usize = 32;

/// Messages already worded for the user with the reading of the typed error they came from.
static KINDS: Mutex<VecDeque<(String, FailureKind)>> = Mutex::new(VecDeque::new());

/// Remembers that `text` came from a failure of `kind` (the hosting layer's hook, installed at start).
pub fn remember_kind(text: &str, kind: FailureKind) {
    let mut kinds = KINDS.lock().unwrap_or_else(|e| e.into_inner());
    kinds.retain(|(t, _)| t != text);
    if kinds.len() >= KINDS_KEPT {
        kinds.pop_front();
    }
    kinds.push_back((text.to_string(), kind));
}

fn remembered(text: &str) -> Option<FailureKind> {
    let kinds = KINDS.lock().unwrap_or_else(|e| e.into_inner());
    kinds.iter().find(|(t, _)| t == text).map(|(_, k)| *k)
}

/// The Activity entry and the status line's error for a failure of `source`. `message` is what the status
/// line used to say; it is redacted here and stays the entry's details. `repo` is where it happened, when
/// that is known (a clone's destination, the repository of the tab).
pub fn report(cx: &mut App, source: Source, message: &str, repo: Option<&Path>) {
    report_as(cx, source, source.label(), "", message, repo);
}

/// [`report`] that says which call failed: `label` ("Hosting request: list issues") and its main `args`.
pub fn report_as(
    cx: &mut App,
    source: Source,
    label: &str,
    args: &str,
    message: &str,
    repo: Option<&Path>,
) {
    let kind = remembered(message).unwrap_or_else(|| match source {
        Source::Clone | Source::Hosting => FailureKind::classify(message),
        _ => FailureKind::Other,
    });
    let redacted = gitpoulpi_core::redact(message);
    let title = source.title();
    let (summary, hint) =
        gitpoulpi_link::friendly::wording(kind, &redacted).unwrap_or_else(|| source.wording());
    let line = format!("{title}: {summary}");
    // A caller is often inside an update of the workspace (a job's answer), which cannot be read then: the
    // entry is added once that update is over.
    let context = gitpoulpi_core::OpContext::named(label, args);
    let repo = repo.map(Path::to_path_buf);
    cx.defer(move |cx| {
        if let Some(ws) = crate::app::workspace_of(cx) {
            let host = ws.read(cx).backend().host();
            host.note_report(
                title,
                redacted,
                summary,
                hint,
                kind,
                repo.as_deref(),
                context,
            );
        }
    });
    status::set_error(cx, line);
}
