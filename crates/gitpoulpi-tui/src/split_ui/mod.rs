//! "Split commit": the editor that recomposes one existing commit into
//! several. This module is the model and its keys; `render.rs` paints it and
//! maps the mouse onto the same methods.
//!
//! The editor holds the commit's numbered changes (`SplitSource`, read once
//! by `GitBackend::split_source`) and a list of parts, oldest first. Every
//! assignable unit - a whole file that cannot be cut, or one changed line of
//! a hunk - is owned by at most one part, so a unit can never be assigned
//! twice by construction. A hunk is "all its changed lines", a whole text
//! file "all the lines of all its hunks": the model keeps lines, and
//! [`SplitForm::build_parts`] folds them back into the coarsest pieces
//! (`Hunk` when a part owns every changed line of a hunk, `Lines` otherwise,
//! `File` only for whole-only files). What the backend would refuse is
//! answered by the same pure check, `validate_split`, so the Split button
//! is enabled exactly when the backend will accept the plan.
//!
//! Applying runs [`Action::SplitCommit`]. The rewrite never touches the
//! index or the working tree and is one journaled step, so nothing here can
//! lose work (the split-commit design).

mod render;

pub(crate) use render::{split_hit_at, SplitHit};

use super::*;
use crate::combo::{Combo, ComboOption, ComboOutcome};
use crate::keymap::term::TermKeymap;
use crate::keymap::Action as Bind;
use crate::reword_ui::{RewordForm, RewordFormOutcome};
pub(crate) use gitpoulpi_app::split::{RowOwner, SplitModel, SplitPane, SplitRow};
use gitpoulpi_core::domain::{SplitPart, SplitRefusal, SplitSource};

/// The rebase popups that asked for a split editor, by the commit asked for:
/// the editor opens when the daemon answers, long after the popup was left.
static RETURNS: std::sync::Mutex<Vec<(Oid, Oid)>> = std::sync::Mutex::new(Vec::new());

/// Notes that the editor about to open on `commit` comes from the rebase
/// popup on `upstream`.
pub(crate) fn expect_return(commit: Oid, upstream: Oid) {
    if let Ok(mut held) = RETURNS.lock() {
        held.retain(|(c, _)| *c != commit);
        held.push((commit, upstream));
    }
}

/// The upstream of the rebase popup the editor on `commit` came from.
pub(crate) fn take_return(commit: Oid) -> Option<Oid> {
    let mut held = RETURNS.lock().ok()?;
    let at = held.iter().position(|(c, _)| *c == commit)?;
    Some(held.remove(at).1)
}

/// What a key asks of the caller.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SplitFormOutcome {
    Stay,
    Close,
    Submit(Action),
}

/// The split editor: the plan ([`SplitModel`], which the form derefs to), the
/// message editor open on a part and what the last paint learned.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SplitForm {
    model: SplitModel,
    /// The message editor, open on part `.0`.
    editing: Option<(usize, RewordForm)>,
    /// What the last paint learned, for the mouse and the list scrolling.
    view: render::View,
}

impl std::ops::Deref for SplitForm {
    type Target = SplitModel;
    fn deref(&self) -> &SplitModel {
        &self.model
    }
}

impl std::ops::DerefMut for SplitForm {
    fn deref_mut(&mut self) -> &mut SplitModel {
        &mut self.model
    }
}

impl SplitForm {
    /// The editor for `source` (see [`SplitModel::new`]).
    pub(crate) fn new(source: SplitSource) -> Self {
        Self::around(SplitModel::new(source))
    }

    /// The editor prefilled with `parts` (see [`SplitModel::with_parts`]).
    pub(crate) fn with_parts(source: SplitSource, parts: Vec<SplitPart>) -> Self {
        Self::around(SplitModel::with_parts(source, parts))
    }

    fn around(model: SplitModel) -> Self {
        Self {
            model,
            editing: None,
            view: render::View::default(),
        }
    }

    /// Remembers the rebase popup this editor was opened from (by its
    /// upstream), so leaving the editor returns to it.
    pub(crate) fn returning_to_rebase(mut self, upstream: Oid) -> Self {
        self.model.return_to = Some(upstream);
        self
    }

    // ---- reading the state (what the renderer draws from) ------------------

    #[cfg(test)]
    pub(crate) fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    /// The message editor open on a part, for the renderer.
    pub(crate) fn editing(&self) -> Option<(usize, &RewordForm)> {
        self.editing.as_ref().map(|(k, f)| (*k, f))
    }

    /// Why Split is disabled, in the UI language; `None` when it is not.
    pub(crate) fn validation_text(&self) -> Option<String> {
        self.validation().err().map(refusal_text)
    }

    /// What the footer says: the last refusal of an action, else the reason
    /// Split is disabled.
    pub(crate) fn status_text(&self) -> Option<String> {
        self.error.clone().or_else(|| self.validation_text())
    }

    // ---- editing the plan ---------------------------------------------------

    /// Deletes part `k` (see [`SplitModel::try_remove_part`]); the last two
    /// cannot be deleted, which the status line says.
    pub(crate) fn remove_part(&mut self, k: usize) {
        if let Err(refusal) = self.model.try_remove_part(k) {
            self.model.error = Some(refusal_text(refusal));
        }
    }

    /// Back to what the editor opened with.
    pub(crate) fn reset(&mut self) {
        self.model.reset();
        self.editing = None;
    }

    // ---- the assignment list (the keyboard twin of the per-row `[N v]`) -------

    /// Opens the list of commits the selected rows can be given to.
    pub(crate) fn open_assign_combo(&mut self) {
        let Some(row) = self.cursor_row() else { return };
        let mut combo = Combo::new("").with_click_picks();
        let mut options = vec![ComboOption::new(
            crate::split_ui::msg::COMBO_UNASSIGNED.get(),
            "-",
        )];
        for k in 0..self.part_count() {
            options.push(ComboOption::new(self.part_label(k), k.to_string()));
        }
        options.push(ComboOption::new(
            crate::split_ui::msg::COMBO_NEW.get(),
            "new",
        ));
        combo.set_options(options);
        match self.row_owner(row) {
            RowOwner::Part(k) => combo.select(Some(k.to_string())),
            RowOwner::Unassigned => combo.select(Some("-".into())),
            RowOwner::Mixed => {}
        }
        combo.open();
        *self.view.combo.get_mut() = Some(combo);
    }

    pub(crate) fn assign_combo_open(&self) -> bool {
        self.view.combo.borrow().is_some()
    }

    fn finish_combo(&mut self, outcome: ComboOutcome) {
        let open = self
            .view
            .combo
            .get_mut()
            .as_ref()
            .is_some_and(Combo::is_open);
        match outcome {
            ComboOutcome::Picked(value) => {
                *self.view.combo.get_mut() = None;
                match value.as_str() {
                    "-" => self.assign_selection(None),
                    "new" => self.new_part_from_selection(),
                    v => {
                        if let Ok(k) = v.parse::<usize>() {
                            self.assign_selection(Some(k));
                        }
                    }
                }
            }
            _ if !open => *self.view.combo.get_mut() = None,
            _ => {}
        }
    }

    /// A mouse event while the list is open: it is modal.
    pub(crate) fn on_combo_mouse(&mut self, mouse: crossterm::event::MouseEvent) {
        let Some(combo) = self.view.combo.get_mut().as_mut() else {
            return;
        };
        let outcome = combo.on_mouse(mouse);
        self.finish_combo(outcome);
    }

    fn on_combo_key(&mut self, key: KeyEvent) {
        let Some(combo) = self.view.combo.get_mut().as_mut() else {
            return;
        };
        let outcome = combo.on_key(key);
        self.finish_combo(outcome);
    }

    /// The changes list's scrollbar took this mouse event.
    pub(crate) fn changes_bar_mouse(&self, mouse: crossterm::event::MouseEvent) -> bool {
        self.view.bar_mouse(mouse)
    }

    /// Scrolls the changes list by `delta` rows (the wheel).
    pub(crate) fn scroll_changes(&mut self, delta: isize) {
        self.view.scroll(delta);
    }

    // ---- closing and applying -----------------------------------------------

    /// A close request from the cross, Cancel or a click outside: one rule
    /// for all (`dialog_kit::dismiss`). An outside click on an edited plan
    /// is swallowed and makes the cross flash.
    pub(crate) fn request_dismiss(
        &mut self,
        kind: crate::dialog_kit::DismissKind,
    ) -> SplitFormOutcome {
        use crate::dialog_kit::{dismiss, DismissAction};
        match dismiss(&render::Probe::new(self.is_dirty()), kind) {
            DismissAction::Close => SplitFormOutcome::Close,
            DismissAction::Swallow | DismissAction::Confirm => {
                self.view.flash_cross();
                SplitFormOutcome::Stay
            }
        }
    }

    /// The message editor, for the mouse (drag, release).
    pub(crate) fn editing_mut(&mut self) -> Option<&mut RewordForm> {
        self.editing.as_mut().map(|(_, f)| f)
    }

    // ---- the message editor (the Reword popup, embedded) ----------------------

    pub(crate) fn start_edit(&mut self, k: usize) {
        if k < self.part_count() {
            let form = RewordForm::new(self.source.commit, self.part_message(k), None).embedded();
            self.editing = Some((k, form));
        }
    }

    fn finish_editing(&mut self, outcome: RewordFormOutcome) -> SplitFormOutcome {
        match outcome {
            RewordFormOutcome::Stay => {}
            RewordFormOutcome::Close | RewordFormOutcome::ModifyDeeper => self.editing = None,
            RewordFormOutcome::Submit(Action::Reword { message, .. }) => {
                if let Some((k, _)) = self.editing.take() {
                    self.model.set_part_message(k, message);
                }
            }
            RewordFormOutcome::Submit(_) => self.editing = None,
        }
        SplitFormOutcome::Stay
    }

    pub(crate) fn on_paste(&mut self, text: &str) {
        if let Some((_, form)) = self.editing.as_mut() {
            form.on_paste(text);
        }
    }

    // ---- apply ---------------------------------------------------------------

    /// Submits the split when the plan is valid; otherwise says why not.
    pub(crate) fn try_apply(&mut self) -> SplitFormOutcome {
        if self.applying {
            return SplitFormOutcome::Stay;
        }
        match self.validation() {
            Ok(()) => SplitFormOutcome::Submit(Action::SplitCommit {
                req: self.request(),
            }),
            Err(why) => {
                self.model.error = Some(refusal_text(why));
                SplitFormOutcome::Stay
            }
        }
    }

    // ---- keys ----------------------------------------------------------------

    pub(crate) fn on_key(&mut self, key: KeyEvent) -> SplitFormOutcome {
        if self.applying {
            // Waiting for the daemon: only Esc leaves (the answer is then
            // reported on the status line, as for any action).
            return if key.code == KeyCode::Esc {
                SplitFormOutcome::Close
            } else {
                SplitFormOutcome::Stay
            };
        }
        self.error = None;
        if self.assign_combo_open() {
            self.on_combo_key(key);
            return SplitFormOutcome::Stay;
        }
        if let Some((_, form)) = self.editing.as_mut() {
            let outcome = form.on_key(key);
            return self.finish_editing(outcome);
        }
        let km = crate::keymap::current();
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match key.code {
            KeyCode::Esc => return SplitFormOutcome::Close,
            _ if km.is(Bind::ComposeApply, &key) => return self.try_apply(),
            KeyCode::Tab | KeyCode::BackTab => self.toggle_pane(),
            _ if km.is(Bind::SplitReset, &key) => self.reset(),
            _ if km.is(Bind::SplitMoveUp, &key) => {
                let k = self.selected_part();
                self.move_part(k, -1)
            }
            _ if km.is(Bind::SplitMoveDown, &key) => {
                let k = self.selected_part();
                self.move_part(k, 1)
            }
            _ if km.is(Bind::SplitLineMode, &key) => {
                if self.pane == SplitPane::Changes {
                    self.toggle_line_mode();
                }
            }
            _ => match self.pane {
                SplitPane::Parts => self.on_parts_key(key, plain),
                SplitPane::Changes => self.on_changes_key(key, plain),
            },
        }
        SplitFormOutcome::Stay
    }

    fn on_parts_key(&mut self, key: KeyEvent, plain: bool) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') if plain => self.move_part_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') if plain => self.move_part_cursor(1),
            KeyCode::Char('e') | KeyCode::Enter if plain => {
                let k = self.selected_part();
                self.start_edit(k)
            }
            KeyCode::Char('d') | KeyCode::Delete if plain => {
                let k = self.selected_part();
                self.remove_part(k)
            }
            KeyCode::Char('n') if plain => {
                self.add_part();
            }
            KeyCode::Char('s') if plain => self.sign = !self.sign,
            KeyCode::Char(c @ '1'..='9') if plain => self.select_part(c as usize - '1' as usize),
            _ => {}
        }
    }

    fn on_changes_key(&mut self, key: KeyEvent, plain: bool) {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            KeyCode::Up if !key.modifiers.contains(KeyModifiers::ALT) => {
                self.move_cursor(-1, shift);
            }
            KeyCode::Down if !key.modifiers.contains(KeyModifiers::ALT) => {
                self.move_cursor(1, shift);
            }
            KeyCode::Char('k') if plain => self.move_cursor(-1, false),
            KeyCode::Char('j') if plain => self.move_cursor(1, false),
            KeyCode::Char(c @ '1'..='9') if plain => {
                self.assign_selection(Some(c as usize - '1' as usize));
            }
            KeyCode::Char('0') if plain => self.assign_selection(None),
            KeyCode::Char('n') if plain => self.new_part_from_selection(),
            KeyCode::Char('s') if plain => self.sign = !self.sign,
            KeyCode::Enter | KeyCode::Char('m') if plain => self.open_assign_combo(),
            _ => {}
        }
    }
}

pub(crate) use gitpoulpi_i18n::msg::split_ui as msg;

/// A refusal in the UI language: the words the typed error uses.
pub(crate) fn refusal_text(refusal: SplitRefusal) -> String {
    crate::daemon_link::error_text::split_refusal(refusal)
        .get()
        .to_string()
}

#[cfg(test)]
mod tests;
