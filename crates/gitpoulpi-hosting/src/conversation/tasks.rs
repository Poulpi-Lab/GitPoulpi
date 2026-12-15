//! Ticking a task item (`- [ ]` / `- [x]`) of a pull / merge request's
//! description or of one of its comments: the one flow every frontend runs
//! (the terminal UI's conversation, `hosting review task-toggle` of the CLI
//! and its MCP tool), so they agree on what is refused and why.
//!
//! **Safety.** What the user ticked is the item they saw. Before anything is
//! written the text is read again from the host and the item is found by its
//! index *and* its words (and its state, when the caller knows it): when
//! someone else changed the text in the meantime the toggle is refused
//! ([`TaskError::Changed`] / [`TaskError::Gone`]) and nothing is overwritten.
//! Only the one character between the brackets changes
//! (`gitpoulpi_core::task_list`), everything else is written back as read.
//!
//! **Undo.** A tick is an outward write to the host, like a comment: it is not
//! in the undo journal. Ticking the same item again is the way back, and it
//! gives the text back exactly.
//!
//! Only pull / merge requests are ticked, and only where the host lets the
//! text be replaced ([`ConversationCaps::edit_description`] for the
//! description, `edit_own` for comments).

use gitpoulpi_core::task_list::{self, Mismatch, TaskItem};
use serde::{Deserialize, Serialize};

use super::{
    Comment, ConversationCaps, ItemKey, ItemKind, MarkupFlavor, PageCursor, TimelineEntry,
    TimelineOpts,
};
use crate::client::HostingClient;

/// How many older windows are read to find a comment before giving up.
const MAX_OLDER_WINDOWS: usize = 20;

/// Which text the item is in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "in", rename_all = "snake_case")]
pub enum TaskTarget {
    /// The description of the request.
    Description,
    /// A comment (a plain one or one of a code thread), by its id.
    Comment { id: String },
}

/// What the user saw: the item's words, and its state when known.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskExpect {
    pub text: String,
    pub checked: Option<bool>,
}

/// One tick to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskToggle {
    pub target: TaskTarget,
    /// The item's place among the text's items, from 0.
    pub index: usize,
    /// `None`: the item is taken as it is now (a script that read the list
    /// just before); the terminal UI always sends what it showed.
    pub expect: Option<TaskExpect>,
    /// The state wanted; `None` flips it.
    pub to: Option<bool>,
}

/// What a tick did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toggled {
    /// The item as it is now.
    pub item: TaskItem,
    /// The whole text as written (or as read, when nothing changed).
    pub body: String,
    /// False when the item was already in the wanted state: nothing was sent.
    pub changed: bool,
    /// The host's answer for a comment (its new body and edit time).
    pub comment: Option<Comment>,
}

/// Why an item cannot be ticked here at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Blocked {
    /// Only pull / merge requests are ticked.
    NotARequest,
    /// The host does not let the description be replaced.
    DescriptionReadOnly,
    /// The host does not let comments be edited.
    CommentsReadOnly,
    /// The host says the token may not edit this comment.
    NoPermission,
    /// The text is not Markdown (a plain-text or HTML host).
    NotMarkdown,
}

impl Blocked {
    /// The reason in English (the CLI and MCP speak English; the terminal UI
    /// maps the value to its own catalog).
    pub fn english(self) -> &'static str {
        match self {
            Self::NotARequest => "task items can only be ticked on pull/merge requests",
            Self::DescriptionReadOnly => "this host does not let the description be edited",
            Self::CommentsReadOnly => "this host does not let comments be edited",
            Self::NoPermission => "the host says this token may not edit this comment",
            Self::NotMarkdown => "this text is not Markdown, so it has no task items",
        }
    }
}

/// Why a tick did not happen.
#[derive(Debug)]
pub enum TaskError {
    Blocked(Blocked),
    /// The comment is not in the conversation any more.
    NoComment(String),
    /// The text has no such item now (`count` items).
    Gone {
        index: usize,
        count: usize,
    },
    /// The item at the index is not the one the user saw: someone changed
    /// the text. Nothing was written.
    Changed {
        index: usize,
        now: TaskItem,
    },
    /// The host refused the read or the write.
    Host(crate::Error),
}

impl std::fmt::Display for TaskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Blocked(b) => f.write_str(b.english()),
            Self::NoComment(id) => write!(f, "comment {id} is not in the conversation any more"),
            Self::Gone { index, count } => write!(
                f,
                "the text changed on the host: it has no task item {index} any more ({count} items); nothing was written"
            ),
            Self::Changed { index, now } => write!(
                f,
                "the text changed on the host: task item {index} now reads \"{}\" ({}); nothing was written",
                now.text,
                if now.checked { "ticked" } else { "not ticked" }
            ),
            Self::Host(e) => write!(f, "{e}"),
        }
    }
}

impl From<crate::Error> for TaskError {
    fn from(e: crate::Error) -> Self {
        Self::Host(e)
    }
}

/// Whether `flavor` is read as Markdown (task boxes mean something).
pub fn is_markdown(flavor: MarkupFlavor) -> bool {
    !matches!(
        flavor,
        MarkupFlavor::PlainText
            | MarkupFlavor::Html
            | MarkupFlavor::JiraWiki
            | MarkupFlavor::Textile
    )
}

/// Why the items of `target` cannot be ticked, from what is known without a
/// request: the item kind, the host's capabilities, the text's flavor and
/// what the host said about the comment (`can_edit`). `None`: they can (the
/// host may still refuse, it has the last word on permissions).
pub fn blocked(
    kind: ItemKind,
    caps: &ConversationCaps,
    target: &TaskTarget,
    flavor: MarkupFlavor,
    can_edit: Option<bool>,
) -> Option<Blocked> {
    if kind != ItemKind::PullRequest {
        return Some(Blocked::NotARequest);
    }
    match target {
        TaskTarget::Description if !caps.edit_description => {
            return Some(Blocked::DescriptionReadOnly)
        }
        TaskTarget::Comment { .. } if !caps.edit_own => return Some(Blocked::CommentsReadOnly),
        TaskTarget::Comment { .. } if can_edit == Some(false) => {
            return Some(Blocked::NoPermission)
        }
        _ => {}
    }
    (!is_markdown(flavor)).then_some(Blocked::NotMarkdown)
}

/// The comment `id` among `entries`.
fn find_comment<'a>(entries: &'a [TimelineEntry], id: &str) -> Option<&'a Comment> {
    entries.iter().find_map(|e| match e {
        TimelineEntry::Comment(c) if c.id == id => Some(c),
        TimelineEntry::Thread(t) => t.comments.iter().find(|c| c.id == id),
        _ => None,
    })
}

/// The text as the host has it now: `(text, flavor, can_edit)`.
pub async fn current_text(
    client: &dyn HostingClient,
    project: &str,
    key: &ItemKey,
    target: &TaskTarget,
) -> Result<(String, MarkupFlavor, Option<bool>), TaskError> {
    let opts = TimelineOpts { events: false };
    let page = client.item_timeline(project, key, None, &opts).await?;
    let id = match target {
        TaskTarget::Description => {
            return Ok((page.header.body.text, page.header.body.flavor, None));
        }
        TaskTarget::Comment { id } => id,
    };
    if let Some(c) = find_comment(&page.entries, id) {
        return Ok((c.body.text.clone(), c.body.flavor, c.can_edit));
    }
    let mut older: Option<PageCursor> = page.older;
    for _ in 0..MAX_OLDER_WINDOWS {
        let Some(cursor) = older.take() else { break };
        let page = client
            .item_timeline(project, key, Some(&cursor), &opts)
            .await?;
        if let Some(c) = find_comment(&page.entries, id) {
            return Ok((c.body.text.clone(), c.body.flavor, c.can_edit));
        }
        older = page.older;
    }
    Err(TaskError::NoComment(id.clone()))
}

/// Ticks (or unticks) one item: reads the text again, checks the item is the
/// one the user saw, writes the text back with that one box changed.
pub async fn toggle(
    client: &dyn HostingClient,
    project: &str,
    key: &ItemKey,
    request: &TaskToggle,
) -> Result<Toggled, TaskError> {
    let caps = client.conversation_caps(key.kind);
    // What can be refused before any request.
    if let Some(why) = blocked(key.kind, &caps, &request.target, MarkupFlavor::Gfm, None) {
        return Err(TaskError::Blocked(why));
    }
    let (text, flavor, can_edit) = current_text(client, project, key, &request.target).await?;
    if let Some(why) = blocked(key.kind, &caps, &request.target, flavor, can_edit) {
        return Err(TaskError::Blocked(why));
    }
    let index = request.index;
    let item = match &request.expect {
        Some(expect) => {
            task_list::locate(&text, index, &expect.text, expect.checked).map_err(|m| match m {
                Mismatch::Gone { count } => TaskError::Gone { index, count },
                Mismatch::Changed { now } => TaskError::Changed { index, now },
            })?
        }
        None => {
            let all = task_list::items(&text);
            let count = all.len();
            all.into_iter()
                .nth(index)
                .ok_or(TaskError::Gone { index, count })?
        }
    };
    let want = request.to.unwrap_or(!item.checked);
    if want == item.checked {
        return Ok(Toggled {
            item,
            body: text,
            changed: false,
            comment: None,
        });
    }
    let body = task_list::set(&text, index, want).ok_or(TaskError::Gone {
        index,
        count: task_list::items(&text).len(),
    })?;
    let comment = match &request.target {
        TaskTarget::Description => {
            client
                .edit_pull_request_body(project, key.number, &body)
                .await?;
            None
        }
        TaskTarget::Comment { id } => {
            Some(client.edit_item_comment(project, key, id, &body).await?)
        }
    };
    Ok(Toggled {
        item: TaskItem {
            checked: want,
            ..item
        },
        body,
        changed: true,
        comment,
    })
}

#[cfg(test)]
mod tests;
