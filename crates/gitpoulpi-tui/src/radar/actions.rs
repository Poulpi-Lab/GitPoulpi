//! The Radar's Actions column: small buttons at the right of a request or
//! issue row. A primary button (Review on a request waiting for the user,
//! Start work on a cloned issue), one that opens the page on the host (the
//! remote glyph) and one that opens the conversation. They are the clicks of
//! the keys `e` / `n`, `o` and `i` (and of the palette), so a mouse action
//! always has its keyboard twin.
//!
//! Slots are fixed per frame (a row without a button leaves its cell empty),
//! so the same button sits in the same column on every row. Narrow, the
//! primary button's word becomes a glyph before any other column goes, and
//! the host buttons (Ready, Merge, Close, Clone) leave the column before the
//! title does: they stay in the row menu (`⋮`), which always lists them.

use super::{Act, Item};
use crate::display_width;
use gitpoulpi_link::radar::item_rules;

/// The globe the app already uses for "remote".
const BROWSER_GLYPH: &str = crate::theme::REMOTE_ICON;
const CONVERSATION_GLYPH: &str = "\u{2261}";
const REVIEW_GLYPH: &str = "\u{25CE}";
const START_GLYPH: &str = "\u{2192}";
const READY_GLYPH: &str = "\u{00BB}";
const MERGE_GLYPH: &str = "\u{2295}";
const CLOSE_GLYPH: &str = "\u{00D7}";
const CLONE_GLYPH: &str = "\u{21E3}";

pub(crate) use gitpoulpi_link::radar::item_rules::Slot;

/// One button of a row: the rule is `gitpoulpi_link::radar::item_rules`, the
/// glyph is the terminal's.
#[derive(Debug, Clone, Copy)]
pub(super) struct Button {
    pub(super) slot: Slot,
    pub(super) act: Act,
    glyph: &'static str,
    label: &'static str,
}

impl Button {
    /// The text on the button: its word when `icons` is off, else its glyph.
    pub(super) fn text(&self, icons: bool) -> String {
        if self.slot == Slot::Primary && !icons {
            format!(" {} ", self.label)
        } else {
            format!(" {} ", self.glyph)
        }
    }

    /// The tooltip: the action and its key.
    pub(super) fn tip(&self, item: &Item) -> String {
        item_rules::button_tip(
            &item_rules::ActionButton {
                slot: self.slot,
                act: self.act,
                label: self.label,
            },
            item,
        )
    }
}

fn glyph_of(slot: Slot, act: Act) -> &'static str {
    match slot {
        Slot::Primary if act == Act::Review => REVIEW_GLYPH,
        Slot::Primary => START_GLYPH,
        Slot::Browser => BROWSER_GLYPH,
        Slot::Conversation => CONVERSATION_GLYPH,
        Slot::Ready => READY_GLYPH,
        Slot::Merge => MERGE_GLYPH,
        Slot::Close => CLOSE_GLYPH,
        Slot::Clone => CLONE_GLYPH,
    }
}

/// The buttons a row offers, in column order.
pub(super) fn buttons(item: &Item) -> Vec<Button> {
    item_rules::action_buttons(item)
        .into_iter()
        .map(|b| Button {
            slot: b.slot,
            act: b.act,
            glyph: glyph_of(b.slot, b.act),
            label: b.label,
        })
        .collect()
}

/// What the column holds on at least one row of the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Spec {
    /// The widest primary word.
    pub(super) primary_word: usize,
    pub(super) primary: bool,
    pub(super) browser: bool,
    pub(super) conversation: bool,
    pub(super) ready: bool,
    pub(super) merge: bool,
    pub(super) close: bool,
    pub(super) clone: bool,
}

impl Spec {
    pub(super) fn of<'a>(items: impl Iterator<Item = &'a Item>) -> Self {
        let mut spec = Spec::default();
        for item in items {
            for b in buttons(item) {
                match b.slot {
                    Slot::Primary => {
                        spec.primary = true;
                        spec.primary_word = spec.primary_word.max(display_width(b.label));
                    }
                    Slot::Browser => spec.browser = true,
                    Slot::Conversation => spec.conversation = true,
                    Slot::Ready => spec.ready = true,
                    Slot::Merge => spec.merge = true,
                    Slot::Close => spec.close = true,
                    Slot::Clone => spec.clone = true,
                }
            }
        }
        spec
    }

    pub(super) fn any(&self) -> bool {
        self.primary || self.browser || self.conversation || self.has_extras()
    }

    /// Whether any row has a host button.
    pub(super) fn has_extras(&self) -> bool {
        self.ready || self.merge || self.close || self.clone
    }

    /// The same column without the host buttons (what a narrow window keeps).
    pub(super) fn core(self) -> Self {
        Self {
            ready: false,
            merge: false,
            close: false,
            clone: false,
            ..self
        }
    }

    /// The width of one slot (a space either side of its text).
    pub(super) fn slot_width(&self, slot: Slot, icons: bool) -> usize {
        match slot {
            Slot::Primary if !icons => self.primary_word + 2,
            Slot::Primary => 3,
            Slot::Browser => display_width(BROWSER_GLYPH) + 2,
            Slot::Conversation | Slot::Ready | Slot::Merge | Slot::Close | Slot::Clone => 3,
        }
    }

    /// The slots the column holds, left to right.
    pub(super) fn slots(&self) -> Vec<Slot> {
        let mut out = Vec::new();
        if self.primary {
            out.push(Slot::Primary);
        }
        if self.browser {
            out.push(Slot::Browser);
        }
        if self.conversation {
            out.push(Slot::Conversation);
        }
        for (on, slot) in [
            (self.ready, Slot::Ready),
            (self.merge, Slot::Merge),
            (self.close, Slot::Close),
            (self.clone, Slot::Clone),
        ] {
            if on {
                out.push(slot);
            }
        }
        out
    }

    /// The column's width: its slots and one cell between them.
    pub(super) fn width(&self, icons: bool) -> usize {
        let slots = self.slots();
        slots
            .iter()
            .map(|s| self.slot_width(*s, icons))
            .sum::<usize>()
            + slots.len().saturating_sub(1)
    }
}
