//! The section header's menu (the terminal UI's `section_menu_entries`) and what its rows do: "Maximize this
//! section" / "Restore sections" (a view mode, never saved) and "Hide all" / "Show all" of a LOCAL, REMOTE or
//! TAGS section, which write the same hidden-ref set as the per-ref eye (`gitpoulpi_app::refs_tree`).

use super::*;
use gitpoulpi_app::refs_tree::{all_hidden, any_hidden, group_refs_kind, set_all_hidden};

/// What a maximized section remembers: which one, and the folds to put back.
pub(super) struct Maximized {
    kind: Kind,
    parked: HashSet<Kind>,
    parked_hosting: HashSet<u8>,
}

impl Maximized {
    /// The folds a maximized section parked: what the repository keeps meanwhile (`folds.rs`).
    pub(super) fn parked(&self) -> (&HashSet<Kind>, &HashSet<u8>) {
        (&self.parked, &self.parked_hosting)
    }
}

/// What the section menu needs to know about its section (the terminal UI's `SectionMenuState`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SectionMenuState {
    /// The section has folders: the Expand all / Collapse all rows are shown.
    pub has_folders: bool,
    /// A section is maximized: the row reads "Restore sections".
    pub maximized: bool,
    /// For a LOCAL / REMOTE / TAGS section: `(every ref hidden, some ref hidden)`; `None` for a section with
    /// no refs to hide.
    pub hidden: Option<(bool, bool)>,
    /// The section can go one place up / down among the shown ones (the rows are grayed at the ends).
    pub can_move: (bool, bool),
    /// The user changed the sections' order: "Reset section order" is offered.
    pub custom_order: bool,
}

impl RefsPanel {
    /// The menu of `kind`'s header, or of the empty space under its rows.
    pub fn section_menu(&self, kind: Kind, cx: &App) -> PaneMenu {
        let has_folders = kind.ref_kind().is_some()
            && self.section(kind).is_some_and(|s| {
                s.rows
                    .iter()
                    .any(|r| matches!(r.kind, RowKind::Folder { .. }))
            });
        // The bulk hide acts on every ref of the section, whatever the search box filters out of the drawing.
        let hidden = kind.ref_kind().map(|rk| {
            let all = group_refs_kind(&self.refs, "", rk);
            (
                all_hidden(&self.hidden, &all, rk),
                any_hidden(&self.hidden, &all, rk),
            )
        });
        PaneMenu::Section {
            kind,
            state: SectionMenuState {
                has_folders,
                maximized: self.maximized.is_some(),
                hidden,
                can_move: super::order::can_move(&self.shown_stack(cx), kind.section()),
                custom_order: self.has_custom_order(),
            },
        }
    }

    /// Whether a section is maximized.
    pub fn is_maximized(&self) -> bool {
        self.maximized.is_some()
    }

    /// The maximized section, if any.
    pub fn maximized_kind(&self) -> Option<Kind> {
        self.maximized.as_ref().map(|m| m.kind)
    }

    /// "Maximize this section" / "Restore sections": the section takes the whole pane and every other one
    /// folds to its header line; the same call again puts the previous folds back. A view mode: nothing about
    /// it is saved, so another tab or a restart starts with the usual layout.
    pub fn toggle_maximize(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if self.restore_sections(cx) {
            return;
        }
        let parked = std::mem::take(&mut self.closed);
        self.closed = Kind::ALL.into_iter().filter(|k| *k != kind).collect();
        let parked_hosting = self.hosting.update(cx, |h, cx| h.fold_all_sections(cx));
        self.maximized = Some(Maximized {
            kind,
            parked,
            parked_hosting,
        });
        cx.notify();
    }

    /// Puts the folds back when a section is maximized; whether one was.
    pub fn restore_sections(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(m) = self.maximized.take() else {
            return false;
        };
        self.closed = m.parked;
        self.hosting
            .update(cx, |h, cx| h.set_closed_sections(m.parked_hosting, cx));
        cx.notify();
        true
    }

    /// "Hide all" / "Show all" of `kind`: the per-ref eye in bulk (the hidden set the eye writes, sent to the
    /// daemon the same way; the solo set is not touched). `false` for a section that lists no refs.
    pub fn set_section_hidden(&mut self, kind: Kind, hide: bool, cx: &mut Context<Self>) -> bool {
        let Some(rk) = kind.ref_kind() else {
            return false;
        };
        // Unfiltered, like the folder menu: the search box filters what is drawn, not what a bulk hide reaches.
        let names = group_refs_kind(&self.refs, "", rk);
        set_all_hidden(&mut self.hidden, &names, rk, hide);
        self.note = None;
        self.visibility_changed(cx);
        true
    }
}
