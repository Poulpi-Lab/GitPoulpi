//! Moving the selection and opening, closing and activating rows, sections and folders.

use super::*;

impl RefsPanel {
    // -- selection and keys ---------------------------------------------------

    pub(super) fn select(&mut self, kind: Kind, ix: usize, cx: &mut Context<Self>) {
        let Some(row) = self.section(kind).and_then(|s| s.rows.get(ix)) else {
            return;
        };
        self.cursor = Some((kind, row.key.clone()));
        self.reveal_section(kind, cx);
        self.scrolls
            .entry(kind)
            .or_default()
            .scroll_to_item(ix, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Moves the selection by `delta` rows across the open sections (the first move selects the first
    /// row).
    pub fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let vis = self.visible();
        if vis.is_empty() {
            return;
        }
        let at = self.cursor.as_ref().and_then(|(kind, key)| {
            vis.iter().position(|(k, i)| {
                k == kind
                    && self
                        .section(*k)
                        .and_then(|s| s.rows.get(*i))
                        .is_some_and(|r| &r.key == key)
            })
        });
        let next = match at {
            Some(p) => (p as isize + delta).clamp(0, vis.len() as isize - 1) as usize,
            None if delta >= 0 => 0,
            None => vis.len() - 1,
        };
        let (kind, ix) = vis[next];
        self.select(kind, ix, cx);
    }

    /// The keyboard comes to the pane: as in the terminal UI, the pane always has a selected row then (the
    /// first one when nothing was selected yet).
    pub fn ensure_cursor(&mut self, cx: &mut Context<Self>) {
        if self.cursor.is_none() {
            self.move_selection(0, cx);
        }
    }

    /// Enter: reveals the selected ref (or stash) in the Log, folds or unfolds a folder.
    pub fn activate(&mut self, cx: &mut Context<Self>) {
        let Some((section, row)) = self.cursor_row() else {
            return;
        };
        match &row.kind {
            RowKind::Folder { .. } => self.toggle_folder(&section, &row, None, cx),
            _ => {
                if let Some(oid) = row.target() {
                    cx.emit(RefsEvent::Selected(oid));
                }
            }
        }
    }

    /// Left: folds the selected folder, else moves to the folder around the row.
    pub fn collapse_selected(&mut self, cx: &mut Context<Self>) {
        let Some((section, row)) = self.cursor_row() else {
            return;
        };
        if matches!(row.kind, RowKind::Folder { expanded: true, .. }) {
            self.toggle_folder(&section, &row, Some(false), cx);
            return;
        }
        let at = section
            .rows
            .iter()
            .position(|r| r.key == row.key)
            .unwrap_or(0);
        let parent = section.rows[..at]
            .iter()
            .rposition(|r| r.depth < row.depth && matches!(r.kind, RowKind::Folder { .. }));
        if let Some(p) = parent {
            self.select(section.kind, p, cx);
        }
    }

    /// Right: unfolds the selected folder, else moves into it.
    pub fn expand_selected(&mut self, cx: &mut Context<Self>) {
        let Some((section, row)) = self.cursor_row() else {
            return;
        };
        match row.kind {
            RowKind::Folder {
                expanded: false, ..
            } => self.toggle_folder(&section, &row, Some(true), cx),
            RowKind::Folder { .. } => self.move_selection(1, cx),
            _ => {}
        }
    }

    /// Folds or unfolds a folder row (`want` forces the state) and remembers it for the repository.
    pub(super) fn toggle_folder(
        &mut self,
        section: &Section,
        row: &Row,
        want: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        let (Some(kind), RowKind::Folder { path, expanded, .. }) =
            (section.kind.ref_kind(), &row.kind)
        else {
            return;
        };
        if want.is_some_and(|w| w == *expanded) {
            return;
        }
        let key = (kind, path.clone());
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
        save_collapsed(&self.backend.repo_root(), &self.collapsed);
        self.rebuild(cx);
    }

    /// `=`, the palette's "Expand All Folders" and a section menu's "Expand all": unfolds every folder of
    /// one section, `section` or else the one the selection is in (the terminal UI's `fold_refs` on its
    /// active section). The other sections keep their folds.
    pub fn expand_all_in(&mut self, section: Option<Kind>, cx: &mut Context<Self>) {
        let Some(kind) = self.fold_section(section).ref_kind() else {
            return;
        };
        self.collapsed.retain(|(k, _)| *k != kind);
        save_collapsed(&self.backend.repo_root(), &self.collapsed);
        self.rebuild(cx);
    }

    /// `-`, the palette's "Collapse All Folders" and a section menu's "Collapse all": folds every folder of
    /// one section, as [`Self::expand_all_in`] picks it.
    pub fn collapse_all_in(&mut self, section: Option<Kind>, cx: &mut Context<Self>) {
        let Some(kind) = self.fold_section(section).ref_kind() else {
            return;
        };
        let folders = model::all_folders(&self.refs, self.hierarchical);
        self.collapsed
            .extend(folders.into_iter().filter(|(k, _)| *k == kind));
        save_collapsed(&self.backend.repo_root(), &self.collapsed);
        self.rebuild(cx);
    }

    /// The section a fold of every folder acts on: the one named, else the selection's, else LOCAL (the
    /// terminal UI's first active section).
    fn fold_section(&self, section: Option<Kind>) -> Kind {
        section
            .or_else(|| self.cursor.as_ref().map(|(k, _)| *k))
            .unwrap_or(Kind::Local)
    }

    /// Folds or unfolds the section the selection is in.
    pub fn toggle_selected_section(&mut self, cx: &mut Context<Self>) {
        if let Some((kind, _)) = self.cursor.clone() {
            self.toggle_section(kind, cx);
        }
    }

    /// Alt+Left / Alt+Right (`refs.scroll_left` / `refs.scroll_right`): the selection's section moves
    /// sideways by the terminal UI's step (`hscroll::STEP`, four cells), stopping at either end.
    pub fn scroll_sideways(&mut self, right: bool, cx: &mut Context<Self>) {
        const STEP_CELLS: f32 = 4.0;
        let Some((kind, _)) = self.cursor.clone() else {
            return;
        };
        let Some(scroll) = self.scrolls.get(&kind) else {
            return;
        };
        let handle = scroll.0.borrow().base_handle.clone();
        let (offset, max) = (handle.offset(), handle.max_offset().x);
        let step = crate::zoom::scale(crate::settings::layout::CELL * STEP_CELLS);
        let x = if right {
            offset.x - gpui_kit::px(step)
        } else {
            offset.x + gpui_kit::px(step)
        };
        let x = x.clamp(-max, gpui_kit::px(0.0));
        if x != offset.x {
            handle.set_offset(gpui_kit::point(x, offset.y));
            cx.notify();
        }
    }

    /// How far the section `kind` is scrolled sideways, in pixels (0 at the start of its names).
    pub fn section_scrolled_x(&self, kind: Kind) -> f32 {
        self.scrolls
            .get(&kind)
            .map_or(0.0, |s| -s.0.borrow().base_handle.offset().x.as_f32())
    }

    pub(super) fn toggle_section(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if !self.closed.remove(&kind) {
            self.closed.insert(kind);
        }
        cx.notify();
    }
}
