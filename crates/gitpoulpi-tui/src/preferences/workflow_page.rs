//! The Workflow page (Settings > Repository > Workflow): the branching
//! workflow of this repository (`.gitpoulpi/workflow.toml`, plan
//! `branching-workflows.md`).
//!
//! It edits a **draft** (the effective workflow: the shared file with this
//! user's override on top) and writes nothing until a Save button is used:
//! "Save to .gitpoulpi/workflow.toml (shared)" writes the draft to the
//! shared file (and drops this user's override, which it now contains),
//! "Only for me" writes the difference from the shared file into the repo
//! state. Bases and topic types are edited one at a time (a select row, then
//! the rows of the selected one) so every control is the same one the other

use std::sync::Arc;

use gitpoulpi_app::settings::workflow as shared;
use gitpoulpi_core::workflow::{Imported, Workflow, WorkflowOverride};
use gitpoulpi_i18n::msg::settings_workflow as t;
use gitpoulpi_session::RepoState;

use super::editor_close::Act;

use super::*;
use crate::flow::view::FlowView;
use crate::text_edit::CaretKeys as _;
use crate::th;

#[cfg(test)]
pub(super) use shared::WfKind;
pub(super) use shared::{WfButton, WfTarget};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorButton {
    Save,
    Cancel,
}

/// The multi-line hook editor: the plain state (`shared::HookEdit`) and the
/// text widget around it.
struct HookEdit {
    edit: shared::HookEdit,
    field: crate::text_edit::FieldEditor<()>,
    close: super::editor_close::EditorClose,
}

#[derive(Default)]
pub(super) struct WorkflowPage {
    /// The draft, its selection and its commits (`gitpoulpi_app`).
    pub(super) draft: shared::WorkflowDraft,
    /// The window's report (branches, imports) and the version it had.
    view: Option<Arc<FlowView>>,
    view_version: u64,
    /// The branch names and imports of `view`, as the draft reads them.
    branches: Vec<String>,
    imports: Vec<Imported>,
    /// A status line for the window: a file was written.
    saved: Option<String>,
    editor: Option<HookEdit>,
    editor_hits: Vec<(Rect, EditorButton)>,
}

/// The draft's context, built from fields so the draft can be borrowed
/// mutably next to it.
macro_rules! wf_cx {
    ($self:ident) => {
        shared::WfCtx {
            repo_root: &$self.repo_root,
            state_dir: &$self.config.session.per_repo_state_dir,
            branches: &$self.workflow.branches,
            imports: &$self.workflow.imports,
        }
    };
}

impl PreferencesState {
    // -- loading ---------------------------------------------------------

    pub(super) fn wf_draft(&self) -> &Workflow {
        let cx = wf_cx!(self);
        self.workflow.draft.draft(&cx)
    }

    /// The daemon's report, pushed in by the window each frame.
    pub(crate) fn set_workflow_view(&mut self, view: Option<Arc<FlowView>>, version: u64) {
        if version != self.workflow.view_version {
            self.workflow.view_version = version;
            self.workflow.branches = shared::branch_names(
                view.iter()
                    .flat_map(|v| v.report.branches.iter().map(|b| b.name.as_str())),
            );
            self.workflow.imports = view
                .as_ref()
                .map(|v| v.report.imports.clone())
                .unwrap_or_default();
            self.workflow.view = view;
        }
    }

    /// A status line when a workflow file was written since the last call.
    pub(crate) fn take_workflow_saved(&mut self) -> Option<String> {
        self.workflow.saved.take()
    }

    /// Lands on the Workflow page (the Flow menu's "Workflow settings...").
    pub(crate) fn show_workflow(&mut self) {
        self.section = PrefSection::ALL
            .iter()
            .position(|s| *s == PrefSection::Workflow)
            .unwrap_or(0);
        self.remember_sub_tab(PrefSection::Workflow, SubTab::General);
        self.focus = PrefFocus::Fields;
        self.field = self.first_selectable();
        self.scroll = 0;
    }

    // -- the rows --------------------------------------------------------

    /// Workflow > General: the template, hooks, issue flow and where it is
    /// saved, none of them a rule's own.
    pub(super) fn workflow_general_fields(&self) -> Vec<Field> {
        let cx = wf_cx!(self);
        self.workflow
            .draft
            .general_rows(&cx)
            .into_iter()
            .map(Field::from)
            .collect()
    }

    /// Workflow > the rules tab: the rows of the selected base, topic type
    /// or finish rule.
    pub(super) fn workflow_item_fields(&self) -> Vec<Field> {
        let cx = wf_cx!(self);
        self.workflow
            .draft
            .item_rows(&cx)
            .into_iter()
            .map(Field::from)
            .collect()
    }

    /// How many trailing rows the page pins under the scrolling ones.
    pub(super) fn wf_sticky_rows() -> usize {
        1
    }

    /// Whether the page was ever opened (the draft is read on first use).
    pub(super) fn workflow_draft_loaded(&self) -> bool {
        self.workflow.draft.is_loaded()
    }

    /// Whether the draft differs from what was loaded.
    pub(super) fn wf_dirty(&self) -> bool {
        let cx = wf_cx!(self);
        self.workflow.draft.dirty(&cx)
    }

    // -- committing --------------------------------------------------------

    pub(super) fn wf_commit_bool(&mut self, target: WfTarget, on: bool) {
        let cx = wf_cx!(self);
        self.workflow.draft.commit_bool(&cx, target, on);
    }

    pub(super) fn wf_commit_combo(&mut self, target: WfTarget, value: &str) {
        let cx = wf_cx!(self);
        self.workflow.draft.commit_combo(&cx, target, value);
    }

    /// A typed value. `false`: refused (the message says why).
    pub(super) fn wf_commit_text(&mut self, target: WfTarget, draft: &str) -> bool {
        let cx = wf_cx!(self);
        match self.workflow.draft.commit_text(&cx, target, draft) {
            Ok(()) => true,
            Err(refusal) => {
                self.message = Some(refusal);
                false
            }
        }
    }

    pub(super) fn wf_button(&mut self, button: WfButton) {
        let cx = wf_cx!(self);
        match self.workflow.draft.button(&cx, button) {
            shared::ButtonOutcome::Done => {}
            shared::ButtonOutcome::SaveShared => self.wf_save_shared(),
            shared::ButtonOutcome::SaveMine => self.wf_save_mine(),
        }
    }

    fn wf_save_shared(&mut self) {
        let cx = wf_cx!(self);
        match self.workflow.draft.save_shared(&cx) {
            Ok(said) => {
                // The shared file now holds what the draft says, this user's
                // layer included: it is dropped so it cannot shadow a
                // teammate's later edit of the file.
                self.wf_set_override(None);
                self.workflow.saved = Some(said.clone());
                self.message = Some(said);
                self.workflow.draft.reload();
            }
            Err(err) => self.message = Some(err),
        }
    }

    /// Writes this user's override into the repo state (`None` drops it),
    /// starting from what is on disk so nothing else in the file is lost.
    fn wf_set_override(&mut self, ovr: Option<WorkflowOverride>) {
        let mut state = RepoState::load(&self.repo_state_path).unwrap_or_default();
        if state.workflow == ovr && self.repo_state.workflow == ovr {
            return;
        }
        state.workflow = ovr;
        self.repo_state = state;
        self.write_repo_state();
    }

    fn wf_save_mine(&mut self) {
        let cx = wf_cx!(self);
        let ovr = self.workflow.draft.mine_override(&cx);
        self.wf_set_override(ovr);
        let said = shared::WorkflowDraft::saved_mine_text();
        self.workflow.saved = Some(said.clone());
        self.message = Some(said);
        self.workflow.draft.reload();
    }

    // -- the list (master-detail) -----------------------------------------------

    #[cfg(test)]
    pub(super) fn wf_kind(&self) -> WfKind {
        let cx = wf_cx!(self);
        self.workflow.draft.kind(&cx)
    }

    /// Replaces a selection that points at nothing by the first rule (the
    /// list has no General row: that is the other tab).
    pub(super) fn wf_normalise(&mut self) {
        let cx = wf_cx!(self);
        self.workflow.draft.normalise(&cx);
    }

    /// The list index of the current selection.
    pub(super) fn wf_list_selected(&self) -> usize {
        let cx = wf_cx!(self);
        self.workflow.draft.list_selected(&cx)
    }

    pub(super) fn wf_select_index(&mut self, i: usize) {
        let cx = wf_cx!(self);
        self.workflow.draft.select_index(&cx, i);
    }

    /// The list: the bases, the topic types, and the finish rules of
    /// the topic type in play, each group under its header.
    pub(super) fn wf_list_spec(&self) -> super::list_editor::ListSpec {
        let cx = wf_cx!(self);
        self.workflow.draft.list_spec(&cx)
    }

    /// One list operation on the draft (nothing is written: Save does that).
    pub(super) fn wf_list_op(&mut self, op: super::list_editor::ListOp) {
        let cx = wf_cx!(self);
        if let Err(refusal) = self.workflow.draft.list_op(&cx, &op) {
            self.message = Some(refusal);
        }
    }

    // -- the hook editor (multi-line) ------------------------------------------

    pub(super) fn wf_open_editor(&mut self, target: WfTarget) {
        let Some(edit) = shared::HookEdit::open(self.wf_draft(), target) else {
            return;
        };
        self.workflow.editor = Some(HookEdit {
            close: super::editor_close::EditorClose::new(&edit.text),
            edit,
            field: {
                let mut field = crate::text_edit::FieldEditor::default();
                field.caret_mut(());
                field
            },
        });
    }

    pub(super) fn wf_editor_open(&self) -> bool {
        self.workflow.editor.is_some()
    }

    fn wf_editor_save(&mut self) {
        self.workflow.editor_hits.clear();
        let Some(edit) = self.workflow.editor.take() else {
            return;
        };
        let cx = wf_cx!(self);
        self.workflow.draft.apply_hook_edit(&cx, &edit.edit);
    }

    fn wf_editor_cancel(&mut self) {
        self.workflow.editor = None;
        self.workflow.editor_hits.clear();
    }

    pub(super) fn wf_editor_key(&mut self, key: KeyEvent) -> bool {
        let Some(edit) = self.workflow.editor.as_mut() else {
            return true;
        };
        match edit.close.key(key, &edit.edit.text) {
            Act::Close => {
                self.wf_editor_cancel();
                return true;
            }
            Act::Spent => return true,
            Act::Pass => {}
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('s' | 'S' | '\u{13}') if ctrl || key.code == KeyCode::Char('\u{13}') => {
                self.wf_editor_save()
            }
            KeyCode::Enter => edit.field.caret_mut(()).insert(&mut edit.edit.text, "\n"),
            _ => {
                edit.field
                    .caret_mut(())
                    .on_key(&mut edit.edit.text, &key, true);
            }
        }
        true
    }

    pub(super) fn wf_editor_paste(&mut self, text: &str) {
        if let Some(edit) = self.workflow.editor.as_mut() {
            edit.field.caret_mut(()).insert(&mut edit.edit.text, text);
        }
    }

    pub(super) fn wf_editor_mouse(
        &mut self,
        kind: MouseEventKind,
        col: u16,
        row: u16,
        shift: bool,
    ) {
        let Some(edit) = self.workflow.editor.as_mut() else {
            return;
        };
        let event = crossterm::event::MouseEvent {
            kind,
            column: col,
            row,
            modifiers: KeyModifiers::NONE,
        };
        match edit.close.mouse(event, &edit.edit.text) {
            Act::Close => return self.wf_editor_cancel(),
            Act::Spent => return,
            Act::Pass => {}
        }
        if edit.close.asking() {
            return;
        }
        if edit
            .field
            .area_mouse((), &edit.edit.text, kind, (col, row), shift)
        {
            return;
        }
        if kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        match crate::dialog_kit::hit_at(&self.workflow.editor_hits, col, row) {
            Some(EditorButton::Save) => self.wf_editor_save(),
            Some(EditorButton::Cancel)
                if edit.close.cancel_button(&edit.edit.text) == Act::Close =>
            {
                self.wf_editor_cancel()
            }
            _ => {}
        }
    }

    /// Draws the hook editor over the page, when it is open.
    pub(super) fn render_workflow_editor(&mut self, frame: &mut Frame, area: Rect) {
        self.workflow.editor_hits.clear();
        let mouse = self.mouse_pos;
        let Some(edit) = self.workflow.editor.as_mut() else {
            return;
        };
        let width = (area.width * 4 / 5).max(30).min(area.width);
        let height = (area.height / 2).max(8).min(area.height);
        let rect = WIN.place(
            area,
            Rect::new(
                area.x + (area.width - width) / 2,
                area.y + (area.height - height) / 2,
                width,
                height,
            ),
        );
        let title = edit.edit.title();
        edit.close
            .framed(frame.buffer_mut(), rect, title, &WIN, true);
        super::editor_close::footer(
            frame.buffer_mut(),
            rect,
            &t::editor_footer(crate::dialog_kit::ctrl_key('s')),
        );
        let inner = rect.inner(ratatui::layout::Margin::new(1, 1));
        let text_area = Rect::new(
            inner.x,
            inner.y + 1,
            inner.width,
            inner.height.saturating_sub(3),
        );
        // The warning stays on screen while editing.
        crate::dialog_kit::put(
            frame.buffer_mut(),
            inner.x,
            inner.y,
            t::HOOKS_WARNING.get(),
            inner.width,
            Style::default().fg(th().status.warning),
        );
        let look = crate::text_field::EditLook::new(
            Style::default()
                .fg(th().ui.text)
                .bg(crate::input_focus_bg()),
            "\u{2588}",
        );
        let lines = crate::text_field::edit_lines(
            &edit.edit.text,
            edit.field.caret(()),
            text_area.width.saturating_sub(1) as usize,
            text_area.height as usize,
            true,
            look,
        );
        frame.render_widget(Paragraph::new(lines), text_area);
        // The field's click rect: the same width `edit_lines` wrapped to.
        edit.field.begin_frame();
        edit.field.drawn(
            (),
            Rect::new(
                text_area.x,
                text_area.y,
                text_area.width.saturating_sub(1),
                text_area.height,
            ),
            true,
        );
        // Save / Cancel.
        use crate::dialog_kit::{self, ButtonState};
        let y = inner.bottom().saturating_sub(1);
        let cancel_label = gitpoulpi_i18n::msg::dialog::CANCEL.get();
        let save_label = t::EDITOR_SAVE.get();
        let cancel_w = dialog_kit::button_width(cancel_label);
        let save_w = dialog_kit::button_width(save_label);
        let cancel_x = inner.right().saturating_sub(cancel_w);
        let save_x = cancel_x.saturating_sub(save_w + 1);
        let hovered = |r: Rect| mouse.is_some_and(|(c, row)| r.contains((c, row).into()));
        let save_rect = Rect::new(save_x, y, save_w, 1);
        let cancel_rect = Rect::new(cancel_x, y, cancel_w, 1);
        let buf = frame.buffer_mut();
        dialog_kit::button(
            buf,
            save_x,
            y,
            save_label,
            ButtonState::Primary {
                hovered: hovered(save_rect),
                focused: false,
            },
        );
        dialog_kit::button(
            buf,
            cancel_x,
            y,
            cancel_label,
            ButtonState::Normal {
                hovered: hovered(cancel_rect),
                focused: false,
            },
        );
        self.workflow.editor_hits = vec![
            (save_rect, EditorButton::Save),
            (cancel_rect, EditorButton::Cancel),
        ];
        if let Some(edit) = self.workflow.editor.as_mut() {
            edit.close.render(frame.buffer_mut());
        }
    }
}

/// The editor resizes: its text area takes the whole rect, so it grows and
/// shrinks with it.
const WIN: crate::dialog_kit::Win =
    crate::dialog_kit::Win::resizable("settings_workflow_editor", 40, 10);
