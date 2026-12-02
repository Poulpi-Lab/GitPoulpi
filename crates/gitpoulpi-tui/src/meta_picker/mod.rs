//! The metadata picker: one popup that chooses assignees, reviewers or
//! labels (a checkbox list with a substring filter) or the milestone (a
//! combobox), for a project's pull / merge request or issue on GitHub or
//! GitLab.
//!
//! Used in four places that share this code and nothing else:
//!
//! - the create-pull-request composer and the create-issue form (the choices
//!   ride along with the new request: [`MetaFields`]);
//! - an existing request or issue, from the sidebar row menus, the Radar
//!   and the palette (the choices are sent as an edit: [`MetaEdit`]).
//!
//! Keys: the filter has the focus first (a space types); `Down` enters the
//! list, where `Up`/`Down` move and `Space` toggles, and `Up` from the first
//! row returns to the filter; `Enter` applies, `Esc` cancels, `Tab` steps
//! filter, list and buttons. Mouse: a click on a row toggles
//! it, the wheel scrolls, the buttons click. Everything loads on a worker
//! thread; the popup opens at once and shows a spinner row after
//! [`SPIN_AFTER`] (maintainer rule: feedback after about 150 ms).
//!
//! Candidates and the item's current values are asked of the host when the
//! popup opens, never earlier: hosting is opt-in and a form nobody opens
//! costs no request.

mod edit;
mod fields;
mod render;
#[cfg(test)]
mod tests;

pub(crate) use edit::{MetaEdit, MetaEditOutcome};
pub(crate) use fields::MetaFields;
#[allow(unused_imports)]
pub(crate) use gitpoulpi_link::meta_model::{
    supports, supports_field, Applied, MetaField, MetaSelection, MetaTarget, MilestoneRef,
};

use std::sync::mpsc;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::combo::{Combo, ComboOption, ComboOutcome};
use crate::dialog_kit;
use gitpoulpi_link::meta_model::{self as model, Loaded, PickList};

/// A request in flight for longer than this shows a spinner.
pub(crate) const SPIN_AFTER: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, PartialEq)]
enum Status {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    /// The filter field: typing (a space included) filters, `Down` enters
    /// the list.
    Filter,
    /// The rows: arrows move, `Space` toggles, `Up` from the first row
    /// returns to the filter.
    List,
    Combo,
    Apply,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Filter,
    Row(usize),
    Combo,
    Apply,
    Cancel,
}

/// What a key or click did to the picker.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PickerOutcome {
    Stay,
    Cancel,
    Apply(Applied),
}

pub(crate) struct MetaPicker {
    /// The candidate rows, the checked values and the cursor window.
    list: PickList,
    target: MetaTarget,
    rx: Option<mpsc::Receiver<Loaded>>,
    since: Instant,
    status: Status,
    edit: crate::text_edit::FieldEditor<()>,
    /// What the window was last scrolled to the cursor for (cursor, rows): a
    /// wheel turn or a bar drag moves it away and it stays until that changes.
    followed: (usize, usize),
    focus: Focus,
    /// The milestone choice.
    combo: Combo,
    hover: Option<Hit>,
    hits: Vec<(Rect, Hit)>,
    bar: Option<crate::scrollbar::Track>,
    bar_drag: crate::scrollbar::BarDrag,
    message: Option<String>,
    /// The frame and its close cross as the last render painted them.
    frame: Rect,
    close: dialog_kit::CloseHit,
}

impl MetaPicker {
    /// Opens the picker for `field` of `target` and starts loading its
    /// candidates (and, for an existing item, its current values).
    /// `preselected` is what a create form has chosen so far.
    pub(crate) fn open(
        factory: std::sync::Arc<dyn crate::hosting_task::ClientFactory>,
        target: MetaTarget,
        field: MetaField,
        preselected: &MetaSelection,
    ) -> Self {
        let free_entry = target.integration.kind.capabilities().local_folder && !field.is_single();
        let rx = model::start_load(factory, &target, field);
        let mut combo =
            Combo::new(gitpoulpi_i18n::msg::meta_picker::MILESTONE_PLACEHOLDER.get()).with_search();
        combo.loading = true;
        let checked = match field {
            MetaField::Milestone => preselected
                .milestone
                .iter()
                .map(|m| m.id.to_string())
                .collect(),
            other => preselected.list(other).to_vec(),
        };
        let list = PickList::new(field, free_entry, checked);
        Self {
            list,
            target,
            rx: Some(rx),
            since: Instant::now(),
            status: Status::Loading,
            edit: Default::default(),
            followed: (usize::MAX, 0),
            focus: if field.is_single() {
                Focus::Combo
            } else {
                Focus::Filter
            },
            combo,
            hover: None,
            hits: Vec::new(),
            bar: None,
            bar_drag: Default::default(),
            message: None,
            frame: Rect::default(),
            close: Default::default(),
        }
    }

    /// Waiting for the host (drives the spinner's redraws).
    pub(crate) fn busy(&self) -> bool {
        self.rx.is_some()
    }

    /// The values checked now (a test and the milestone's id).
    #[cfg(test)]
    pub(crate) fn checked(&self) -> &[String] {
        &self.checked
    }

    /// Drains the load. True when the popup changed.
    pub(crate) fn poll(&mut self) -> bool {
        let Some(rx) = &self.rx else {
            return false;
        };
        let Ok(loaded) = rx.try_recv() else {
            return false;
        };
        self.rx = None;
        match loaded.items {
            Ok(items) => {
                self.list.receive(items, loaded.current);
                self.status = Status::Ready;
                if self.field.is_single() {
                    self.fill_combo();
                }
            }
            Err(why) => {
                self.message = Some(why.clone());
                self.status = Status::Failed(why);
                self.combo.loading = false;
            }
        }
        true
    }

    fn fill_combo(&mut self) {
        let options = self
            .list
            .milestone_options()
            .into_iter()
            .map(|(label, value)| ComboOption::new(label, value))
            .collect();
        self.combo.set_options(options);
        self.combo.loading = false;
        // The checked milestone, else "no milestone" when there is a
        // current value that is none.
        let current = self.checked.first().cloned();
        self.combo.select(Some(current.unwrap_or_default()));
        self.combo.open();
    }

    fn toggle_at(&mut self, shown_index: usize) {
        if self.list.toggle_at(shown_index) {
            self.message = None;
        }
    }

    /// What `Apply` sends.
    fn applied(&self) -> Applied {
        self.list.applied(self.combo.selected())
    }

    /// Whether the user may apply now: the host answered (or failed with
    /// something an empty choice can still be applied over is not offered).
    fn can_apply(&self) -> bool {
        matches!(self.status, Status::Ready)
    }

    fn apply(&mut self) -> PickerOutcome {
        if !self.can_apply() {
            self.message = Some(match &self.status {
                Status::Loading => gitpoulpi_i18n::msg::meta_picker::STILL_LOADING.get().into(),
                Status::Failed(why) => why.clone(),
                Status::Ready => String::new(),
            });
            return PickerOutcome::Stay;
        }
        PickerOutcome::Apply(self.applied())
    }

    pub(crate) fn paste(&mut self, text: &str) {
        if self.field.is_single() {
            self.combo.paste(text);
            return;
        }
        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
        self.edit.sync(Some(()));
        let mut query = std::mem::take(&mut self.query);
        self.edit.caret_mut(()).insert(&mut query, &clean);
        self.query = query;
        self.refilter();
    }

    fn order(&self) -> Vec<Focus> {
        if self.field.is_single() {
            vec![Focus::Combo, Focus::Apply, Focus::Cancel]
        } else {
            vec![Focus::Filter, Focus::List, Focus::Apply, Focus::Cancel]
        }
    }

    fn step_focus(&mut self, forward: bool) {
        let order = self.order();
        let at = order.iter().position(|f| *f == self.focus).unwrap_or(0);
        let next = if forward {
            (at + 1) % order.len()
        } else {
            (at + order.len() - 1) % order.len()
        };
        self.focus = order[next];
    }

    pub(crate) fn on_key(&mut self, key: KeyEvent) -> PickerOutcome {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        // The milestone's dropdown is modal while it is open.
        if self.field.is_single() && self.combo.is_open() {
            let outcome = self.combo.on_key(key);
            if let ComboOutcome::Picked(_) = outcome {
                self.focus = Focus::Apply;
            }
            return PickerOutcome::Stay;
        }
        match key.code {
            KeyCode::Esc => return PickerOutcome::Cancel,
            KeyCode::Tab => {
                self.step_focus(true);
                return PickerOutcome::Stay;
            }
            KeyCode::BackTab => {
                self.step_focus(false);
                return PickerOutcome::Stay;
            }
            _ => {}
        }
        match self.focus {
            Focus::Cancel => match key.code {
                KeyCode::Enter | KeyCode::Char(' ') => return PickerOutcome::Cancel,
                KeyCode::Left | KeyCode::Up => self.focus = Focus::Apply,
                _ => {}
            },
            Focus::Apply => match key.code {
                KeyCode::Enter | KeyCode::Char(' ') => return self.apply(),
                KeyCode::Right | KeyCode::Down => self.focus = Focus::Cancel,
                KeyCode::Up | KeyCode::Left => {
                    self.focus = if self.field.is_single() {
                        Focus::Combo
                    } else {
                        Focus::List
                    }
                }
                _ => {}
            },
            Focus::Combo => {
                if key.code == KeyCode::Enter && !ctrl {
                    // Enter on the field opens the list; a second Enter on
                    // Apply applies.
                    self.combo.open();
                } else {
                    self.combo.on_key(key);
                }
            }
            Focus::Filter => {
                let down = matches!(key.code, KeyCode::Down)
                    || (ctrl && matches!(key.code, KeyCode::Char('j' | 'J')));
                if down {
                    if !self.shown.is_empty() {
                        self.focus = Focus::List;
                    }
                    return PickerOutcome::Stay;
                }
                if key.code == KeyCode::Enter {
                    // Enter on the offer of the typed text takes it.
                    if let Some(free) = self.free {
                        if self.shown.first() == Some(&free)
                            && !self.checked.contains(&self.items[free].value)
                        {
                            self.toggle_at(0);
                        }
                    }
                    return self.apply();
                }
                self.edit.sync(Some(()));
                let mut query = std::mem::take(&mut self.query);
                let handled = self.edit.dialog_key((), &mut query, &key);
                self.query = query;
                if handled.is_some() {
                    self.refilter();
                }
            }
            Focus::List => {
                if key.code == KeyCode::Up && self.cursor == 0 {
                    self.focus = Focus::Filter;
                    return PickerOutcome::Stay;
                }
                if let Some(to) =
                    crate::popup_list::nav(&key, self.cursor, self.shown.len(), self.rows_visible)
                {
                    if !self.shown.is_empty() {
                        self.cursor = to;
                        self.keep_visible();
                    }
                    return PickerOutcome::Stay;
                }
                match key.code {
                    KeyCode::Enter => return self.apply(),
                    KeyCode::Char(' ') if !ctrl => self.toggle_at(self.cursor),
                    _ => {}
                }
            }
        }
        let _ = shift;
        PickerOutcome::Stay
    }

    pub(crate) fn on_mouse(&mut self, mouse: MouseEvent) -> PickerOutcome {
        if self.field.is_single() && self.combo.is_open() {
            if let ComboOutcome::Picked(_) = self.combo.on_mouse(mouse) {
                self.focus = Focus::Apply;
            }
            return PickerOutcome::Stay;
        }
        // The list's scrollbar: thumb drag, track jump, end arrows.
        if let Some(top) = self
            .bar_drag
            .on_mouse(self.bar, mouse, self.shown.len(), self.offset)
        {
            self.offset = top.min(self.shown.len().saturating_sub(self.rows_visible));
            return PickerOutcome::Stay;
        }
        let hit = dialog_kit::hit_at(&self.hits, mouse.column, mouse.row);
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            // The cross and a click outside ask the one close rule: outside
            // is swallowed (the cross flashes) once the selection changed.
            let kind = if self.close.hit(mouse.column, mouse.row) {
                Some(dialog_kit::DismissKind::Cross)
            } else if !self.frame.contains((mouse.column, mouse.row).into()) {
                Some(dialog_kit::DismissKind::Outside)
            } else {
                None
            };
            if let Some(kind) = kind {
                return match dialog_kit::dismiss(&*self, kind) {
                    dialog_kit::DismissAction::Swallow => {
                        self.close.request_flash();
                        PickerOutcome::Stay
                    }
                    _ => PickerOutcome::Cancel,
                };
            }
        }
        match mouse.kind {
            MouseEventKind::Moved | MouseEventKind::Drag(_) => {
                self.close.set_hover(mouse.column, mouse.row);
                if !self.edit.is_dragging() {
                    self.hover = hit;
                } else {
                    self.edit.dialog_mouse(
                        Some(()),
                        &self.list.query,
                        mouse.kind,
                        mouse.column,
                        mouse.row,
                    );
                }
            }
            MouseEventKind::ScrollUp => self.scroll(-(crate::popup_list::WHEEL_STEP as isize)),
            MouseEventKind::ScrollDown => self.scroll(crate::popup_list::WHEEL_STEP as isize),
            MouseEventKind::Up(MouseButton::Left) => {
                self.edit.dialog_mouse(
                    Some(()),
                    &self.list.query,
                    mouse.kind,
                    mouse.column,
                    mouse.row,
                );
            }
            MouseEventKind::Down(MouseButton::Left) => match hit {
                Some(Hit::Row(i)) => {
                    self.focus = Focus::List;
                    self.toggle_at(i);
                }
                Some(Hit::Filter) => {
                    self.focus = Focus::Filter;
                    self.edit.sync(Some(()));
                    self.edit.dialog_mouse(
                        Some(()),
                        &self.list.query,
                        mouse.kind,
                        mouse.column,
                        mouse.row,
                    );
                }
                Some(Hit::Combo) => {
                    self.focus = Focus::Combo;
                    self.combo.open();
                }
                Some(Hit::Apply) => {
                    self.focus = Focus::Apply;
                    return self.apply();
                }
                Some(Hit::Cancel) => return PickerOutcome::Cancel,
                // A click inside the frame but on no control does nothing.
                None => {}
            },
            _ => {}
        }
        PickerOutcome::Stay
    }

    fn scroll(&mut self, delta: isize) {
        let max = self.shown.len().saturating_sub(self.rows_visible);
        self.offset = (self.offset as isize + delta).clamp(0, max as isize) as usize;
    }
}

impl dialog_kit::Dismiss for MetaPicker {
    /// The selection was changed since the picker opened.
    fn is_dirty(&self) -> bool {
        self.touched
    }

    fn close_hit(&self) -> &dialog_kit::CloseHit {
        &self.close
    }

    fn close_hit_mut(&mut self) -> &mut dialog_kit::CloseHit {
        &mut self.close
    }
}

impl std::ops::Deref for MetaPicker {
    type Target = PickList;

    fn deref(&self) -> &PickList {
        &self.list
    }
}

impl std::ops::DerefMut for MetaPicker {
    fn deref_mut(&mut self) -> &mut PickList {
        &mut self.list
    }
}
