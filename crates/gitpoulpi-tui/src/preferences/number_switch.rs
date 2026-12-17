//! The checkbox just before a number box (`Control::Number`'s `switch`, the
//! AI limits): `[x] [ 200000 ]`. Ticked, the number applies; unticked, the
//! box is greyed out and cannot be typed in, and the number is kept (the
//! switch is its own boolean key, `<key>_enabled`).
//!
//! Keyboard: Space toggles the checkbox of the selected row, like every
//! checkbox of the page; Enter types the number (nothing while it is off).
//! Mouse: a click on the checkbox toggles it, a click on the box (or on the
//! row) types the number while it is on. The two cells are the row's
//! `btn_cells`, from the walk that paints them: part [`PART_SWITCH`] and part
//! [`PART_NUMBER`].

use super::*;
use crate::th;

/// The part of the row a click lands on.
pub(super) const PART_SWITCH: usize = 0;
pub(super) const PART_NUMBER: usize = 1;
/// Cells the checkbox takes before the box: `[x]` and a blank.
pub(super) const SWITCH_CELLS: usize = 4;

impl PreferencesState {
    /// The selected row's checkbox, when it is a number with one.
    pub(super) fn selected_number_switch(&self) -> Option<NumberSwitch> {
        if self.focus != PrefFocus::Fields {
            return None;
        }
        self.fields()
            .get(self.field)
            .and_then(|f| f.control.number_switch())
    }

    /// Ticks or unticks the checkbox of the row `index`: writes its own key,
    /// never the number.
    pub(super) fn toggle_number_switch(&mut self, index: usize) {
        let Some(switch) = self
            .fields()
            .get(index)
            .and_then(|f| f.control.number_switch())
        else {
            return;
        };
        self.field = index;
        self.commit_bool(&Target::Global(switch.key), !switch.on);
    }

    /// The checkbox's spans and the blank after it; records its hit cell.
    pub(super) fn number_switch_spans(
        &self,
        switch: NumberSwitch,
        index: usize,
        selected: bool,
        value_col: usize,
        control_dy: u16,
    ) -> Vec<Span<'static>> {
        self.btn_cells.borrow_mut().push((
            index,
            PART_SWITCH,
            usize::from(control_dy),
            value_col as u16,
            3,
        ));
        let ink = if selected {
            th().ui.text
        } else {
            th().ui.accent
        };
        vec![
            Span::styled(
                crate::dialog_kit::checkbox_mark(switch.on),
                Style::default().fg(ink),
            ),
            Span::raw(" "),
        ]
    }

    /// Records the number box's hit cell (only while the number is on: a
    /// greyed box is no target).
    pub(super) fn number_box_cell(
        &self,
        switch: NumberSwitch,
        index: usize,
        at: usize,
        control_dy: u16,
        band_w: usize,
    ) {
        if switch.on {
            self.btn_cells.borrow_mut().push((
                index,
                PART_NUMBER,
                usize::from(control_dy),
                at as u16,
                band_w as u16,
            ));
        }
    }

    /// The look of a greyed (off) number box.
    pub(super) fn number_off_style() -> Style {
        Style::default()
            .fg(th().ui.disabled)
            .bg(th().chrome.disabled_button_bg)
    }

    /// A click on a part of a number row with a checkbox. `true` when the
    /// click was the row's.
    pub(super) fn number_switch_click(&mut self, field: usize, part: usize) -> bool {
        let Some(switch) = self
            .fields()
            .get(field)
            .and_then(|f| f.control.number_switch())
        else {
            return false;
        };
        self.focus = PrefFocus::Fields;
        self.field = field;
        match part {
            PART_SWITCH => self.toggle_number_switch(field),
            _ if switch.on => self.activate(),
            _ => {}
        }
        true
    }
}
