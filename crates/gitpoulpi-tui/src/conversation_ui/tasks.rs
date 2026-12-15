//! The task boxes (`- [ ]` / `- [x]`) of the description and the comments:
//! which one the keyboard ticks, whether a text may be ticked here (and the
//! reason when not), and the write that ticks one.
//!
//! The box numbering is the text's own (`gitpoulpi_core::task_list`), the
//! same the Markdown render counts, so box N on screen is item N of the text
//! the host edits. The write goes through the shared flow
//! (`gitpoulpi_hosting::conversation::tasks::toggle`): the text is read
//! again, and nothing is written when the item changed meanwhile. A tick is
//! outward like a comment: not journaled, the same tick again is the way
//! back (`undo_ui::note_outward_task`).

use gitpoulpi_core::task_list;
use gitpoulpi_hosting::conversation::tasks::{
    self as host, Blocked, TaskError, TaskExpect, TaskTarget, TaskToggle,
};
use gitpoulpi_hosting::conversation::{Markup, TimelineEntry};
use gitpoulpi_i18n::msg::item_view as m;

use super::rows::{Text, What};
use super::write::{is_pending, WriteOp};
use super::Conversation;

/// One task box of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TaskRef {
    pub(crate) text: Text,
    /// Its index in that text.
    pub(crate) index: usize,
    pub(crate) checked: bool,
    /// Its words, as read (what the write expects to find again).
    pub(crate) words: String,
}

/// What a text is, for a tick: its markup, what the host edits, and the
/// host's word on editing it.
struct Source<'a> {
    markup: &'a Markup,
    target: TaskTarget,
    can_edit: Option<bool>,
}

/// Why a host refuses this kind of text, worded for the user.
pub(crate) fn blocked_text(b: Blocked) -> &'static str {
    match b {
        Blocked::NotARequest => m::WHY_TASK_NOT_REQUEST.get(),
        Blocked::DescriptionReadOnly => m::WHY_TASK_DESCRIPTION.get(),
        Blocked::CommentsReadOnly => m::WHY_TASK_COMMENTS.get(),
        Blocked::NoPermission => m::WHY_TASK_PERMISSION.get(),
        Blocked::NotMarkdown => m::WHY_TASK_MARKUP.get(),
    }
}

/// A refused or failed tick, worded for the user.
pub(crate) fn error_text(e: &TaskError) -> String {
    match e {
        TaskError::Blocked(b) => blocked_text(*b).to_string(),
        TaskError::NoComment(_) | TaskError::Gone { .. } => m::TASK_GONE.get().to_string(),
        TaskError::Changed { .. } => m::TASK_CHANGED.get().to_string(),
        TaskError::Host(e) => crate::hosting_task::error_text(e),
    }
}

impl Conversation {
    /// The text `text` of item `item`, when it is one a tick can edit.
    fn task_source(&self, item: usize, text: Text) -> Option<Source<'_>> {
        let what = self.layout.items.get(item)?.what;
        match (what, text) {
            (What::Body, Text::Description) => Some(Source {
                markup: &self.header.as_ref()?.body,
                target: TaskTarget::Description,
                can_edit: None,
            }),
            (What::Entry(i), Text::Comment) => match self.entries.get(i)? {
                TimelineEntry::Comment(c) => Some(Source {
                    markup: &c.body,
                    target: TaskTarget::Comment { id: c.id.clone() },
                    can_edit: c.can_edit,
                }),
                _ => None,
            },
            (What::Entry(i), Text::ThreadComment(ci)) => match self.entries.get(i)? {
                TimelineEntry::Thread(t) => {
                    let c = t.comments.get(ci)?;
                    Some(Source {
                        markup: &c.body,
                        target: TaskTarget::Comment { id: c.id.clone() },
                        can_edit: c.can_edit,
                    })
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The task boxes of item `item`, in screen order.
    pub(crate) fn item_tasks(&self, item: usize) -> Vec<TaskRef> {
        let Some(it) = self.layout.items.get(item) else {
            return Vec::new();
        };
        let texts: Vec<(Text, &Markup)> = match it.what {
            What::Body => match &self.header {
                Some(h) => vec![(Text::Description, &h.body)],
                None => Vec::new(),
            },
            What::Entry(i) => match self.entries.get(i) {
                Some(TimelineEntry::Comment(c)) => vec![(Text::Comment, &c.body)],
                Some(TimelineEntry::Review(r)) => vec![(Text::Review, &r.body)],
                Some(TimelineEntry::Thread(t)) => t
                    .comments
                    .iter()
                    .enumerate()
                    .map(|(ci, c)| (Text::ThreadComment(ci), &c.body))
                    .collect(),
                _ => Vec::new(),
            },
        };
        texts
            .into_iter()
            .flat_map(|(text, markup)| {
                task_list::items(&super::rows::markdown_of(markup))
                    .into_iter()
                    .map(move |t| TaskRef {
                        text,
                        index: t.index,
                        checked: t.checked,
                        words: t.text,
                    })
            })
            .collect()
    }

    /// The box the keyboard ticks: the one picked on the selected entry,
    /// else its first.
    pub(crate) fn focused_task(&self) -> Option<TaskRef> {
        let mut tasks = self.item_tasks(self.sel);
        if tasks.is_empty() {
            return None;
        }
        let at = if self.task_at.0 == self.sel_key {
            self.task_at.1.min(tasks.len() - 1)
        } else {
            0
        };
        Some(tasks.swap_remove(at))
    }

    /// The keyboard moves to box `index` of `text` on the selected entry.
    pub(crate) fn focus_task(&mut self, text: Text, index: usize) {
        let tasks = self.item_tasks(self.sel);
        if let Some(at) = tasks
            .iter()
            .position(|t| t.text == text && t.index == index)
        {
            self.task_at = (self.sel_key.clone(), at);
        }
    }

    /// The keyboard moves to the next box of the selected entry (wrapping).
    /// `false`: it has none.
    pub(crate) fn next_task(&mut self) -> bool {
        let n = self.item_tasks(self.sel).len();
        if n == 0 {
            return false;
        }
        let at = if self.task_at.0 == self.sel_key {
            (self.task_at.1 + 1) % n
        } else {
            1 % n
        };
        self.task_at = (self.sel_key.clone(), at);
        true
    }

    /// Why the boxes of `text` in item `item` cannot be ticked now (`None`:
    /// they can).
    pub(crate) fn task_reason(&self, item: usize, text: Text) -> Option<&'static str> {
        let Some(caps) = &self.caps else {
            return Some(m::WHY_NOT_LOADED.get());
        };
        if text == Text::Review {
            return Some(m::WHY_TASK_COMMENTS.get());
        }
        let src = self.task_source(item, text)?;
        if let TaskTarget::Comment { id } = &src.target {
            if is_pending(id) {
                return Some(m::WHY_UNSENT.get());
            }
        }
        if let Some(b) = host::blocked(
            self.source.key.kind,
            caps,
            &src.target,
            src.markup.flavor,
            src.can_edit,
        ) {
            return Some(blocked_text(b));
        }
        if self.is_offline() {
            return Some(m::WHY_OFFLINE.get());
        }
        if self.writing.is_some() {
            return Some(m::WHY_SENDING.get());
        }
        None
    }

    /// Why the keyboard's box cannot be ticked (`None`: it can).
    pub(crate) fn focused_task_reason(&self) -> Option<&'static str> {
        match self.focused_task() {
            None => Some(m::WHY_NO_TASK.get()),
            Some(t) => self.task_reason(self.sel, t.text),
        }
    }

    /// Ticks or unticks box `index` of `text` in item `item`: shown at once,
    /// sent with the words read so a changed item is refused by the host
    /// flow. `Err`: the reason nothing was sent.
    pub(crate) fn toggle_task(
        &mut self,
        item: usize,
        text: Text,
        index: usize,
    ) -> Result<(), &'static str> {
        if let Some(why) = self.task_reason(item, text) {
            return Err(why);
        }
        let Some(src) = self.task_source(item, text) else {
            return Err(m::WHY_NO_TASK.get());
        };
        let body = super::rows::markdown_of(src.markup);
        let Some(task) = task_list::items(&body).into_iter().nth(index) else {
            return Err(m::TASK_GONE.get());
        };
        let toggle = TaskToggle {
            target: src.target,
            index,
            expect: Some(TaskExpect {
                text: task.text,
                checked: Some(task.checked),
            }),
            to: Some(!task.checked),
        };
        if self.submit(WriteOp::Task(toggle)) {
            Ok(())
        } else {
            Err(m::WHY_SENDING.get())
        }
    }
}
