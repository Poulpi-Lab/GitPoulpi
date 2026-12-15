//! The task boxes (`- [ ]` / `- [x]`) of a request's description and comments, as the terminal UI ticks
//! them (`conversation_ui/tasks.rs`): a click on a box, `Space` on the selected entry's box the keyboard is
//! on, `T` to the next box, the palette's "Conversation: Toggle Task Item" / "Next Task Item". Which texts
//! hold boxes, why a text's boxes cannot be ticked, the toggle and the write are the shared ones
//! (`gitpoulpi_link::conversation_tasks`, over `gitpoulpi_hosting::conversation::tasks::toggle`); this
//! file keeps only which box the keyboard is on and the view's side of a write (shown at once, taken back
//! when the host refuses, read again either way).
//!
//! A tick is outward like a comment: not journaled, the same tick again is the way back.

use gitpoulpi_hosting::conversation::Markup;
use gitpoulpi_i18n::msg::item_view as m;
use gitpoulpi_link::conversation_tasks::{self as shared, TaskOwner, TaskRef, TaskState};
use gitpoulpi_link::conversation_write::apply_task;
use gpui_kit::Context;

use super::worker::{self, Write};
use super::ItemView;

/// The texts of the selected item that may hold boxes: the description on the opening, else the entry's.
fn texts_of<'a>(view: &'a ItemView) -> Vec<(TaskOwner, &'a Markup)> {
    let Some(page) = view.page.as_ref() else {
        return Vec::new();
    };
    match view.cursor {
        None => vec![(TaskOwner::Description, &page.header.body)],
        Some(ix) => view
            .shown()
            .get(ix)
            .map(|e| shared::entry_texts(e))
            .unwrap_or_default(),
    }
}

impl ItemView {
    /// What the item the keyboard is on is called for the box it remembers.
    fn task_key(&self) -> Option<usize> {
        self.cursor
    }

    /// The task boxes of the selected item, in screen order.
    pub fn selected_tasks(&self) -> Vec<TaskRef> {
        texts_of(self)
            .into_iter()
            .flat_map(|(owner, markup)| shared::boxes(&owner, &markup.text))
            .collect()
    }

    /// The box the keyboard ticks: the one picked on the selected item, else its first.
    pub fn focused_task(&self) -> Option<TaskRef> {
        let mut tasks = self.selected_tasks();
        if tasks.is_empty() {
            return None;
        }
        let at = match self.task_at {
            Some((key, at)) if key == self.task_key() => at.min(tasks.len() - 1),
            _ => 0,
        };
        Some(tasks.swap_remove(at))
    }

    /// The keyboard moves to the selected item's next box (wrapping); its words are said, the way the
    /// terminal UI's reversed box shows which one `Space` ticks. `false`: the item has none.
    pub fn next_task(&mut self, cx: &mut Context<Self>) -> bool {
        let tasks = self.selected_tasks();
        if tasks.is_empty() {
            return false;
        }
        let at = match self.task_at {
            Some((key, at)) if key == self.task_key() => (at + 1) % tasks.len(),
            _ => 1 % tasks.len(),
        };
        self.task_at = Some((self.task_key(), at));
        let t = &tasks[at];
        let mark = if t.checked { "[x]" } else { "[ ]" };
        self.say(format!("{mark} {}", t.words), cx);
        cx.notify();
        true
    }

    fn task_state(&self) -> TaskState<'_> {
        TaskState {
            kind: self.target.key.kind,
            caps: self.caps.as_ref(),
            offline: self.offline_banner().is_some(),
            writing: self.sending,
        }
    }

    /// Why the boxes of `owner`'s text cannot be ticked now (`None`: they can).
    pub fn task_reason(&self, owner: &TaskOwner, markup: &Markup) -> Option<&'static str> {
        shared::reason(self.task_state(), Some((owner, markup)))
    }

    /// Why the keyboard's box cannot be ticked (`None`: it can).
    pub fn focused_task_reason(&self) -> Option<&'static str> {
        let Some(t) = self.focused_task() else {
            return Some(m::WHY_NO_TASK.get());
        };
        let texts = texts_of(self);
        let markup = texts
            .iter()
            .find(|(o, _)| *o == t.owner)
            .map(|(_, mk)| *mk)?;
        self.task_reason(&t.owner, markup)
    }

    /// `Space` / the palette: ticks the keyboard's box. `false` when the selected item has none (the key
    /// is then the surface's).
    pub fn toggle_focused_task(&mut self, cx: &mut Context<Self>) -> bool {
        match self.focused_task() {
            Some(t) => {
                self.toggle_task(t.owner, t.index, cx);
                true
            }
            None => false,
        }
    }

    /// A click on box `index` of `owner`'s text in entry `entry` (`None`: the description): the entry
    /// becomes the selected one, the keyboard goes to that box, and it is ticked.
    pub fn click_task(
        &mut self,
        entry: Option<usize>,
        owner: TaskOwner,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        match entry {
            Some(ix) => self.select(ix, cx),
            None => self.select_opening(cx),
        }
        if let Some(at) = self
            .selected_tasks()
            .iter()
            .position(|t| t.owner == owner && t.index == index)
        {
            self.task_at = Some((self.task_key(), at));
        }
        self.toggle_task(owner, index, cx);
    }

    /// Ticks or unticks box `index` of `owner`'s text: shown at once, sent with the words read so a changed
    /// item is refused by the shared flow; the reason is said when nothing can be sent.
    pub fn toggle_task(&mut self, owner: TaskOwner, index: usize, cx: &mut Context<Self>) {
        let text = texts_of(self)
            .into_iter()
            .find(|(o, _)| *o == owner)
            .map(|(_, mk)| mk.clone());
        let Some(markup) = text else {
            return self.say(m::TASK_GONE.get().to_string(), cx);
        };
        if let Some(why) = self.task_reason(&owner, &markup) {
            return self.say(why.to_string(), cx);
        }
        let toggle = match shared::toggle_of(&owner, &markup.text, index) {
            Ok(t) => t,
            Err(why) => return self.say(why.to_string(), cx),
        };
        let backup = self.page.clone();
        if let Some(page) = self.page.as_mut() {
            apply_task(Some(&mut page.header), &mut page.entries, &toggle);
        }
        self.task_backup = Some(backup);
        self.sending = true;
        self.write_rx = Some(worker::write(
            self.factory.clone(),
            self.source(),
            Write::Task(toggle),
        ));
        self.message = None;
        cx.notify();
    }

    /// A tick's answer: kept (the host has it) or taken back with the reason; the text is read again either
    /// way, the host's whole text may differ beyond the box.
    pub(super) fn task_done(&mut self, result: Result<(), String>, cx: &mut Context<Self>) {
        let backup = self.task_backup.take();
        match result {
            Ok(()) => gitpoulpi_link::undo_ui::note_outward_task(),
            Err(why) => {
                if let Some(page) = backup {
                    self.page = page;
                }
                self.say(m::task_failed(&why), cx);
            }
        }
        self.reload(cx);
    }
}
