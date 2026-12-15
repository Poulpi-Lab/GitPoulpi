//! The task boxes (`- [ ]` / `- [x]`) of a conversation as every frontend
//! ticks them: which texts of an entry hold boxes, why a text's boxes cannot
//! be ticked now (worded for the user), the toggle that ticks one, and the
//! write itself over the shared flow
//! (`gitpoulpi_hosting::conversation::tasks::toggle`: the text is read again,
//! nothing is written when the item changed meanwhile). The frontends keep
//! only where a box is drawn and which one the keyboard is on.
//!
//! The box numbering is the text's own (`gitpoulpi_core::task_list`), the
//! one the Markdown render counts, so box N on screen is item N of the text
//! the host edits. A tick is outward like a comment: not journaled, the same
//! tick again is the way back (`undo_ui::note_outward_task`).

use gitpoulpi_core::task_list;
use gitpoulpi_hosting::conversation::tasks::{
    self as host, Blocked, TaskError, TaskExpect, TaskTarget, TaskToggle,
};
use gitpoulpi_hosting::conversation::{
    Comment, ConversationCaps, ItemKey, ItemKind, Markup, TimelineEntry,
};
use gitpoulpi_hosting::HostingClient;
use gitpoulpi_i18n::msg::item_view as m;

use crate::conversation_write::is_pending;

/// Whose text a box is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskOwner {
    /// The item's description.
    Description,
    /// A comment, alone or in a thread; `can_edit` is the host's word on it.
    Comment { id: String, can_edit: Option<bool> },
    /// A review's summary: never ticked here (the hosts do not edit it).
    Review,
}

impl TaskOwner {
    /// What the host edits for a box of this text (`None`: a review).
    pub fn target(&self) -> Option<TaskTarget> {
        match self {
            Self::Description => Some(TaskTarget::Description),
            Self::Comment { id, .. } => Some(TaskTarget::Comment { id: id.clone() }),
            Self::Review => None,
        }
    }
}

/// One task box of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRef {
    pub owner: TaskOwner,
    /// Its index in that text.
    pub index: usize,
    pub checked: bool,
    /// Its words, as read (what the write expects to find again).
    pub words: String,
}

/// The texts of a timeline entry that may hold boxes, in reading order.
pub fn entry_texts(entry: &TimelineEntry) -> Vec<(TaskOwner, &Markup)> {
    fn comment(c: &Comment) -> (TaskOwner, &Markup) {
        (
            TaskOwner::Comment {
                id: c.id.clone(),
                can_edit: c.can_edit,
            },
            &c.body,
        )
    }
    match entry {
        TimelineEntry::Comment(c) => vec![comment(c)],
        TimelineEntry::Thread(t) => t.comments.iter().map(comment).collect(),
        TimelineEntry::Review(r) => vec![(TaskOwner::Review, &r.body)],
        _ => Vec::new(),
    }
}

/// The boxes of `text`, in screen order.
pub fn boxes(owner: &TaskOwner, text: &str) -> Vec<TaskRef> {
    task_list::items(text)
        .into_iter()
        .map(|t| TaskRef {
            owner: owner.clone(),
            index: t.index,
            checked: t.checked,
            words: t.text,
        })
        .collect()
}

/// Why a host refuses this kind of text, worded for the user.
pub fn blocked_text(b: Blocked) -> &'static str {
    match b {
        Blocked::NotARequest => m::WHY_TASK_NOT_REQUEST.get(),
        Blocked::DescriptionReadOnly => m::WHY_TASK_DESCRIPTION.get(),
        Blocked::CommentsReadOnly => m::WHY_TASK_COMMENTS.get(),
        Blocked::NoPermission => m::WHY_TASK_PERMISSION.get(),
        Blocked::NotMarkdown => m::WHY_TASK_MARKUP.get(),
    }
}

/// A refused or failed tick, worded for the user.
pub fn error_text(e: &TaskError) -> String {
    match e {
        TaskError::Blocked(b) => blocked_text(*b).to_string(),
        TaskError::NoComment(_) | TaskError::Gone { .. } => m::TASK_GONE.get().to_string(),
        TaskError::Changed { .. } => m::TASK_CHANGED.get().to_string(),
        TaskError::Host(e) => crate::hosting_task::error_text(e),
    }
}

/// What the view knows when it asks whether a text's boxes can be ticked.
#[derive(Debug, Clone, Copy)]
pub struct TaskState<'a> {
    pub kind: ItemKind,
    /// `None` while the host's capabilities are not known yet.
    pub caps: Option<&'a ConversationCaps>,
    /// The saved copy is on show because the host cannot be reached.
    pub offline: bool,
    /// A write is on its way out.
    pub writing: bool,
}

/// Why the boxes of a text (its owner and markup) cannot be ticked now
/// (`None`: they can; the host still has the last word on permissions).
pub fn reason(state: TaskState<'_>, text: Option<(&TaskOwner, &Markup)>) -> Option<&'static str> {
    let Some(caps) = state.caps else {
        return Some(m::WHY_NOT_LOADED.get());
    };
    if matches!(text, Some((TaskOwner::Review, _))) {
        return Some(m::WHY_TASK_COMMENTS.get());
    }
    let (owner, markup) = text?;
    let target = owner.target()?;
    if let TaskTarget::Comment { id } = &target {
        if is_pending(id) {
            return Some(m::WHY_UNSENT.get());
        }
    }
    let can_edit = match owner {
        TaskOwner::Comment { can_edit, .. } => *can_edit,
        _ => None,
    };
    if let Some(b) = host::blocked(state.kind, caps, &target, markup.flavor, can_edit) {
        return Some(blocked_text(b));
    }
    if state.offline {
        return Some(m::WHY_OFFLINE.get());
    }
    if state.writing {
        return Some(m::WHY_SENDING.get());
    }
    None
}

/// The toggle that flips box `index` of `text` (the words read are sent, so
/// a changed item is refused by the host flow). `Err`: the box is gone.
pub fn toggle_of(owner: &TaskOwner, text: &str, index: usize) -> Result<TaskToggle, &'static str> {
    let target = owner.target().ok_or(m::WHY_TASK_COMMENTS.get())?;
    let task = task_list::items(text)
        .into_iter()
        .nth(index)
        .ok_or(m::TASK_GONE.get())?;
    Ok(TaskToggle {
        target,
        index,
        expect: Some(TaskExpect {
            text: task.text,
            checked: Some(task.checked),
        }),
        to: Some(!task.checked),
    })
}

/// Sends `toggle` through the shared flow and, when the text changed, tells
/// the other windows (`hosting_notify`). The answer is the host's new comment
/// (a comment's box), or the reason worded for the user.
pub async fn send(
    client: &dyn HostingClient,
    integration_id: &str,
    project: &str,
    key: &ItemKey,
    toggle: &TaskToggle,
) -> Result<Option<Comment>, String> {
    match host::toggle(client, project, key, toggle).await {
        Ok(done) => {
            if done.changed {
                crate::hosting_notify::notify_item(
                    integration_id,
                    project,
                    key,
                    crate::conversation_write::WriteOp::Task(toggle.clone()).change(),
                );
            }
            Ok(done.comment)
        }
        Err(e) => Err(error_text(&e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_hosting::conversation::MarkupFlavor;

    fn state(caps: &ConversationCaps) -> TaskState<'_> {
        TaskState {
            kind: ItemKind::PullRequest,
            caps: Some(caps),
            offline: false,
            writing: false,
        }
    }

    #[test]
    fn the_reasons_follow_the_host_and_the_view() {
        let gh = ConversationCaps::github(ItemKind::PullRequest);
        let md = Markup::new("- [ ] a", MarkupFlavor::Gfm);
        let desc = TaskOwner::Description;
        assert_eq!(reason(state(&gh), Some((&desc, &md))), None);
        let mut s = state(&gh);
        s.caps = None;
        assert_eq!(reason(s, Some((&desc, &md))), Some(m::WHY_NOT_LOADED.get()));
        let mut s = state(&gh);
        s.kind = ItemKind::Issue;
        assert_eq!(
            reason(s, Some((&desc, &md))),
            Some(m::WHY_TASK_NOT_REQUEST.get())
        );
        let gerrit = ConversationCaps::gerrit(ItemKind::PullRequest);
        assert_eq!(
            reason(state(&gerrit), Some((&desc, &md))),
            Some(m::WHY_TASK_DESCRIPTION.get())
        );
        assert_eq!(
            reason(state(&gh), Some((&TaskOwner::Review, &md))),
            Some(m::WHY_TASK_COMMENTS.get())
        );
        let theirs = TaskOwner::Comment {
            id: "c1".into(),
            can_edit: Some(false),
        };
        assert_eq!(
            reason(state(&gh), Some((&theirs, &md))),
            Some(m::WHY_TASK_PERMISSION.get())
        );
        let unsent = TaskOwner::Comment {
            id: format!("{}1", crate::conversation_write::PENDING),
            can_edit: None,
        };
        assert_eq!(
            reason(state(&gh), Some((&unsent, &md))),
            Some(m::WHY_UNSENT.get())
        );
        let mut s = state(&gh);
        s.writing = true;
        assert_eq!(reason(s, Some((&desc, &md))), Some(m::WHY_SENDING.get()));
    }

    #[test]
    fn a_toggle_carries_the_words_read_and_flips_the_box() {
        let text = "- [ ] sorted by planet\n- [x] tested";
        let owner = TaskOwner::Description;
        let all = boxes(&owner, text);
        assert_eq!(all.len(), 2);
        assert!(all[1].checked);
        let t = toggle_of(&owner, text, 1).unwrap();
        assert_eq!(t.to, Some(false));
        assert_eq!(t.expect.unwrap().text, "tested");
        assert!(toggle_of(&owner, text, 2).is_err());
        assert!(toggle_of(&TaskOwner::Review, text, 0).is_err());
    }
}
