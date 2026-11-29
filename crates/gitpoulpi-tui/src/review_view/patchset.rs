//! The patch-set combobox of a Gerrit review: a field on the view's top
//! border, next to the page tabs, that lists the change's patch sets
//! (newest first, the newest marked) and re-reads the review at the one
//! picked. Kept in its own file: it paints over the border after the view
//! has painted itself (`render_all`), so the view's own drawing code does
//! not know it exists.
//!
//! Keyboard twin: `P` and the palette row *Review: Choose Patch Set...*.
//! The hit rect is the one the field was painted in (`Combo::field_rect`).

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_link::review_patchset::{
    compare_choices, parse_pick, patch_set_choices, pick_compare, pick_patch_set, wanted_patch_set,
    Choices,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::combo::{Combo, ComboOption, ComboOutcome};
use crate::dialog_kit;
use crate::display_width;

use super::ReviewView;

/// Columns of the field (the popup may be wider).
const FIELD_WIDTH: u16 = 24;
/// Columns of the "compare with" field, left of it.
const COMPARE_WIDTH: u16 = 26;

impl ReviewView {
    /// Builds the combobox from the host data that just arrived.
    pub(super) fn sync_patch_sets(&mut self) {
        let choices = self
            .host
            .as_ref()
            .and_then(|h| patch_set_choices(&h.detail.patch_sets, h.detail.shown_patch_set));
        let Some(choices) = choices else {
            self.ps_combo = None;
            return;
        };
        self.ps_combo = Some(combo_of(msg::PATCH_SET_PLACEHOLDER.get(), choices));
        self.sync_compare();
    }

    /// The "compare with" combobox: the base, or an older patch set than the
    /// one shown.
    fn sync_compare(&mut self) {
        let Some(h) = &self.host else {
            self.cmp_combo = None;
            return;
        };
        let choices = compare_choices(
            &h.detail.patch_sets,
            h.detail.shown_patch_set,
            self.target.compare_patch_set,
        );
        self.cmp_combo = Some(combo_of(msg::COMPARE_PLACEHOLDER.get(), choices));
    }

    /// The patch set the git side should show: the one picked, else the one
    /// the list named (a Gerrit change ref), else what the host reports.
    pub(super) fn wanted_patch_set(&self) -> Option<u32> {
        wanted_patch_set(&self.target)
    }

    /// After the host's answer: the code must be the patch set the host
    /// described (the list may have been a patch set behind).
    pub(super) fn follow_shown_patch_set(&mut self) {
        let shown = self.host.as_ref().and_then(|h| h.detail.shown_patch_set);
        if let Some(shown) = shown {
            if self.git_ps != Some(shown) {
                self.git_ps = Some(shown);
                self.git_err = None;
                self.git = None;
                self.restart_git();
            }
        }
    }

    /// Reads the review again at patch set `number`.
    pub(super) fn pick_patch_set(&mut self, number: u32) {
        let shown = self.host.as_ref().and_then(|h| h.detail.shown_patch_set);
        if let Some(status) = pick_patch_set(&mut self.target, shown, number) {
            self.message = Some(status);
            self.refresh();
        }
    }

    /// Opens the list (the key and the palette row).
    pub(super) fn open_patch_sets(&mut self) {
        match self.ps_combo.as_mut() {
            Some(combo) => combo.open(),
            None => self.message = Some(msg::WHY_NO_PATCH_SETS.get().to_string()),
        }
    }

    /// Reads the review again with the diff starting from patch set `from`
    /// (`None`: the target branch).
    fn pick_compare(&mut self, from: Option<u32>) {
        if let Some(status) = pick_compare(&mut self.target, from) {
            self.message = Some(status);
            self.refresh();
        }
    }

    /// Opens the "compare with" list (the key and the palette row).
    pub(super) fn open_compare(&mut self) {
        match self.cmp_combo.as_mut() {
            Some(combo) => combo.open(),
            None => self.message = Some(msg::WHY_NO_PATCH_SETS.get().to_string()),
        }
    }

    pub(super) fn patch_sets_open(&self) -> bool {
        self.ps_combo.as_ref().is_some_and(Combo::is_open)
            || self.cmp_combo.as_ref().is_some_and(Combo::is_open)
    }

    /// Why the palette row does nothing, if it does not.
    pub(super) fn has_patch_sets(&self) -> bool {
        self.ps_combo.is_some()
    }

    fn on_ps_outcome(&mut self, outcome: ComboOutcome) {
        if let ComboOutcome::Picked(value) = outcome {
            if let Some(number) = parse_pick(&value) {
                self.pick_patch_set(number);
            }
        }
    }

    fn on_cmp_outcome(&mut self, outcome: ComboOutcome) {
        if let ComboOutcome::Picked(value) = outcome {
            if let Some(number) = parse_pick(&value) {
                self.pick_compare((number != 0).then_some(number));
            }
        }
    }

    pub(super) fn ps_key(&mut self, key: crossterm::event::KeyEvent) {
        if let Some(combo) = self.cmp_combo.as_mut().filter(|c| c.is_open()) {
            let outcome = combo.on_key(key);
            self.on_cmp_outcome(outcome);
        } else if let Some(combo) = self.ps_combo.as_mut() {
            let outcome = combo.on_key(key);
            self.on_ps_outcome(outcome);
        }
    }

    /// The mouse while a list is open, or on a field. `true`: used.
    pub(super) fn ps_mouse(&mut self, mouse: MouseEvent) -> bool {
        let ps_open = self.ps_combo.as_ref().is_some_and(Combo::is_open);
        let cmp_open = self.cmp_combo.as_ref().is_some_and(Combo::is_open);
        if !cmp_open {
            if let Some(combo) = self.ps_combo.as_mut() {
                if let Some(outcome) = drive(combo, self.ps_field, &mut self.ps_hover, mouse) {
                    self.on_ps_outcome(outcome);
                    return true;
                }
            }
        }
        if !ps_open {
            if let Some(combo) = self.cmp_combo.as_mut() {
                if let Some(outcome) = drive(combo, self.cmp_field, &mut self.cmp_hover, mouse) {
                    self.on_cmp_outcome(outcome);
                    return true;
                }
            }
        }
        false
    }

    /// [`Self::render`], then the combobox over the top border. The popup
    /// is painted last, over everything.
    pub(crate) fn render_all(&mut self, area: Rect, buf: &mut Buffer) {
        self.render(area, buf);
        self.ps_field = Rect::default();
        self.cmp_field = Rect::default();
        let popups = self.compose.is_some()
            || self.finish.is_some()
            || self.options.is_some()
            || self.confirm.is_some()
            || self.meta.is_some();
        let hover = self.ps_hover && !popups;
        let cmp_hover = self.cmp_hover && !popups;
        let Some(combo) = self.ps_combo.as_mut() else {
            return;
        };
        if popups {
            combo.close();
            if let Some(c) = self.cmp_combo.as_mut() {
                c.close();
            }
            return;
        }
        let r = dialog_kit::centered(
            area,
            area.width.saturating_sub(2),
            area.height.saturating_sub(2),
        );
        if r.width < 56 || r.height < 14 {
            return;
        }
        // Where the page tabs start (the same arithmetic as the border's).
        let tabs: u16 = [
            msg::TAB_OVERVIEW.get(),
            msg::TAB_FILES.get(),
            msg::TAB_COMMITS.get(),
        ]
        .iter()
        .map(|l| display_width(l) as u16 + 2)
        .sum();
        let close_x = r.right().saturating_sub(5);
        let tabs_x = close_x.saturating_sub(tabs + 1);
        // The title ` Review #12 ` sits at the left of the border.
        let title_end = r.x + 2 + display_width(&msg::title(&self.target.iid_label)) as u16 + 2;
        let width = FIELD_WIDTH.min(tabs_x.saturating_sub(title_end + 1));
        if width < 14 {
            return;
        }
        let rect = Rect::new(tabs_x - 1 - width, r.y, width, 1);
        combo.render_field(buf, rect, false, hover);
        self.ps_field = rect;
        // The "compare with" field to its left, when the border has room.
        let room = rect.x.saturating_sub(title_end + 2);
        let cmp_width = COMPARE_WIDTH.min(room);
        if let Some(c) = self.cmp_combo.as_mut() {
            if cmp_width >= 14 {
                let r = Rect::new(rect.x - 1 - cmp_width, rect.y, cmp_width, 1);
                c.render_field(buf, r, false, cmp_hover);
                self.cmp_field = r;
            } else {
                c.close();
            }
        }
        if let Some(c) = self.ps_combo.as_mut() {
            c.render_popup(buf, area);
        }
        if let Some(c) = self.cmp_combo.as_mut() {
            c.render_popup(buf, area);
        }
    }

    /// Asks before merging or abandoning the change (outward, no undo).
    pub(super) fn ask_change(&mut self, what: super::ConfirmFor) {
        let (prompt, yes) = match what {
            super::ConfirmFor::SubmitChange => (
                msg::submit_prompt(&self.target.iid_label),
                msg::SUBMIT_YES.get(),
            ),
            _ => (
                msg::abandon_prompt(&self.target.iid_label),
                msg::ABANDON_YES.get(),
            ),
        };
        // The title is the verb: "Discard review" over a submit is a lie.
        self.confirm = Some((what, super::popups::Confirm::new(yes, prompt, yes)));
    }
}

/// The combobox of a picker's choices.
fn combo_of(placeholder: &str, choices: Choices) -> Combo {
    let mut combo = Combo::new(placeholder);
    combo.set_options(
        choices
            .options
            .into_iter()
            .map(|o| ComboOption::new(o.label, o.value))
            .collect(),
    );
    combo.select(choices.selected);
    combo
}

/// One combobox's mouse: `Some` when it used the event (a list is open, or
/// the press was on its field), with what the combobox decided.
fn drive(
    combo: &mut Combo,
    field: Rect,
    hover: &mut bool,
    mouse: MouseEvent,
) -> Option<ComboOutcome> {
    let on_field = field.contains((mouse.column, mouse.row).into()) && field.width > 0;
    if combo.is_open() {
        return Some(combo.on_mouse(mouse));
    }
    match mouse.kind {
        MouseEventKind::Moved => {
            *hover = on_field;
            None
        }
        MouseEventKind::Down(MouseButton::Left) if on_field => Some(combo.on_mouse(mouse)),
        _ => None,
    }
}
