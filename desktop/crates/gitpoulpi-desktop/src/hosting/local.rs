//! The local Markdown issue source in the ISSUES section: the row-menu and palette actions (close, reopen,
//! open in Obsidian, create the Base). Restated from the terminal UI's `hosting_ui::local`; the work itself
//! ([`run`]) is a blocking function the window calls off its thread, so a test hands it a fake host.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gitpoulpi_config::Integration;
use gitpoulpi_hosting::{IssueState, IssueSummary};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::{error_text, request_task_failed, ClientFactory};

use super::act::{Effect, HostingAct};
use super::menus::MenuRow;
use super::state::HostingUi;
use crate::ref_menu::Item;

/// What a write to the notes folder does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalKind {
    /// Close (`closed`) or reopen the issue.
    SetState {
        number: u64,
        closed: bool,
        caption: String,
    },
    /// Write `issues.base` next to the notes.
    CreateBase,
}

/// A write to make: what the thread needs, as plain data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalJob {
    pub integration: Integration,
    pub all: Vec<Integration>,
    /// The notes folder, absolute.
    pub folder: String,
    pub kind: LocalKind,
}

/// The `obsidian://` link of the note a `file://` URL names, when the note is inside a vault.
pub fn obsidian_url(file_url: &str) -> Option<(PathBuf, String)> {
    let path = gitpoulpi_hosting::local_markdown::path_from_file_url(file_url)?;
    let url = gitpoulpi_hosting::local_markdown::obsidian::open_url(&path)?;
    Some((path, url))
}

/// The rows of a local issue's menu: Obsidian, then Close or Reopen.
pub fn local_rows(issue: &IssueSummary) -> Vec<MenuRow> {
    let obsidian = if obsidian_url(&issue.web_url).is_some() {
        (
            Item::Action {
                label: msg::local_issues::OPEN_IN_OBSIDIAN.get().to_string(),
                op: None,
                disabled: None,
                danger: false,
                key: None,
            },
            Some(HostingAct::OpenObsidian(issue.web_url.clone())),
        )
    } else {
        (
            Item::off(
                msg::local_issues::OPEN_IN_OBSIDIAN.get().to_string(),
                msg::local_issues::WHY_NO_VAULT_SHORT.get().to_string(),
            ),
            None,
        )
    };
    let closed = issue.state == IssueState::Closed;
    let state = (
        Item::Action {
            label: if closed {
                msg::local_issues::REOPEN_ISSUE.get().to_string()
            } else {
                msg::local_issues::CLOSE_ISSUE.get().to_string()
            },
            op: None,
            disabled: None,
            danger: false,
            key: None,
        },
        Some(HostingAct::LocalState {
            number: issue.number,
            closed: !closed,
        }),
    );
    vec![obsidian, state]
}

impl HostingUi {
    /// The folder the local source reads, absolute.
    pub fn local_folder(&self) -> Option<PathBuf> {
        let target = self.snapshot()?.issues_target.as_ref()?;
        (target.profile.kind.capabilities().local_folder && !target.project.is_empty())
            .then(|| gitpoulpi_hosting::resolve_local_folder(self.repo_root(), &target.project))
    }

    /// The issue's `#3 Title` caption.
    pub fn issue_caption(&self, number: u64) -> String {
        self.snapshot()
            .and_then(|s| s.issues.iter().find(|i| i.number == number))
            .map(|i| format!("{} {}", i.iid_label, i.title))
            .unwrap_or_else(|| format!("#{number}"))
    }

    /// The write for `kind`, or why the source is not a local folder.
    pub fn local_job(&self, kind: LocalKind) -> Result<LocalJob, String> {
        let not_local = || msg::local_issues::WHY_NOT_LOCAL.get().to_string();
        let target = self
            .snapshot()
            .and_then(|s| s.issues_target.as_ref())
            .ok_or_else(not_local)?;
        let all = self.profiles();
        let integration = all
            .iter()
            .find(|i| i.id == target.profile.id)
            .ok_or_else(not_local)?
            .clone();
        let folder = self
            .local_folder()
            .ok_or_else(not_local)?
            .to_string_lossy()
            .into_owned();
        Ok(LocalJob {
            integration,
            all,
            folder,
            kind,
        })
    }

    /// The effect of a local-issue act.
    pub fn local_effect(&self, kind: LocalKind) -> Effect {
        match self.local_job(kind) {
            Ok(job) => Effect::Local(Box::new(job)),
            Err(why) => Effect::Message(why),
        }
    }

    /// The effect of "open this note in Obsidian".
    pub fn obsidian_effect(&self, file_url: &str) -> Effect {
        match obsidian_url(file_url) {
            Some((path, link)) => Effect::Obsidian {
                link,
                shown: path.display().to_string(),
            },
            None => Effect::Message(msg::local_issues::WHY_NO_VAULT.get().to_string()),
        }
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(request_task_failed)
}

/// Makes the write and answers the line to say. Blocking: call it off the window's thread.
pub fn run(factory: Arc<dyn ClientFactory>, job: LocalJob) -> Result<String, String> {
    let rt = runtime()?;
    let client = factory
        .client(&job.integration, &job.all)
        .map_err(|e| error_text(&e))?;
    match job.kind {
        LocalKind::SetState {
            number,
            closed,
            caption,
        } => {
            rt.block_on(client.set_issue_state(&job.folder, number, closed))
                .map_err(|e| error_text(&e))?;
            Ok(if closed {
                msg::local_issues::closed_issue(&caption)
            } else {
                msg::local_issues::reopened_issue(&caption)
            })
        }
        LocalKind::CreateBase => {
            let statuses = rt
                .block_on(client.issue_statuses(&job.folder))
                .map_err(|e| error_text(&e))?;
            let path = create_base(Path::new(&job.folder), &statuses)?;
            Ok(msg::local_issues::base_created(path.display()))
        }
    }
}

fn create_base(folder: &Path, statuses: &[String]) -> Result<PathBuf, String> {
    gitpoulpi_hosting::local_markdown::obsidian::create_base(folder, statuses)
        .map_err(|e| e.to_string())
}
