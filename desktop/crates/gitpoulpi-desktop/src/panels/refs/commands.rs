//! What the Refs commands that are not row moves do to the panel: clear the name filter, switch the
//! branch hierarchy, fold the folders below the selected one, move between sections, and the hidden
//! sections. The keyboard, the palette and the menus all reach these.

use super::*;

/// The folders under (and including) `path` of `kind` in `all`: what an "expand / collapse below" covers.
fn below(all: &CollapsedFolders, kind: RefRowKind, path: &str) -> Vec<(RefRowKind, String)> {
    let prefix = format!("{path}/");
    all.iter()
        .filter(|(k, p)| *k == kind && (p == path || p.starts_with(&prefix)))
        .cloned()
        .collect()
}

impl RefsPanel {
    /// The text in the Filter box.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Empties the Filter box (the filter is cleared with it).
    pub fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.is_empty() {
            return;
        }
        self.set_filter("", window, cx);
    }

    /// Puts `text` in the Filter box and applies it, as typing it and pressing Enter does.
    pub fn set_filter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let value = text.to_string();
        self.filter
            .update(cx, |f, cx| f.set_value(value, window, cx));
        self.apply_query(text.to_string(), cx);
    }

    /// What the Filter box holds, applied or still being typed.
    pub fn filter_text(&self, cx: &App) -> String {
        self.filter.read(cx).value().to_string()
    }

    /// Whether the Filter box has the keyboard.
    pub fn filter_focused(&self, window: &Window, cx: &App) -> bool {
        self.filter.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Whether the rows have the keyboard.
    pub fn rows_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// Filters the rows by `query` (nothing to do when it is already the one applied).
    pub(super) fn apply_query(&mut self, query: String, cx: &mut Context<Self>) {
        if query == self.query {
            return;
        }
        self.query = query;
        self.rebuild(cx);
    }

    /// Enter in the Filter box (the terminal UI's `FilteringRefs`): the typed text becomes the filter and
    /// the rows get the keyboard back.
    pub(super) fn apply_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.filter_text(cx);
        self.apply_query(typed, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Down in the Filter box: the typed text is applied as Enter applies it and the first row it leaves,
    /// across the open sections, is selected with the keyboard on the rows. When it leaves no row, nothing
    /// happens: the filter applied before stays and the box keeps the keyboard.
    pub(super) fn filter_down(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.query.clone();
        let typed = self.filter_text(cx);
        self.apply_query(typed, cx);
        let Some(&(kind, ix)) = self.visible().first() else {
            self.apply_query(before, cx);
            return;
        };
        self.select(kind, ix, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Up on the first row the pane shows: the keyboard goes back to the Filter box, its text selected so
    /// typing replaces it. `false` (nothing done) anywhere else.
    pub(super) fn up_to_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let first = self.visible().first().copied();
        let on_first = match (first, &self.cursor) {
            (Some((kind, ix)), Some((at, key))) => {
                kind == *at
                    && self
                        .section(kind)
                        .and_then(|s| s.rows.get(ix))
                        .is_some_and(|r| &r.key == key)
            }
            _ => false,
        };
        if !on_first {
            return false;
        }
        self.filter.update(cx, |f, cx| {
            f.focus_handle(cx).focus(window, cx);
            f.select_all(window, cx);
        });
        cx.notify();
        true
    }

    /// Esc in the Filter box: what was typed is dropped (the filter applied before stays) and the rows get
    /// the keyboard back.
    pub(super) fn cancel_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let applied = self.query.clone();
        self.filter
            .update(cx, |f, cx| f.set_value(applied, window, cx));
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Whether the branch names are split into folders on `/`.
    pub fn is_hierarchical(&self) -> bool {
        self.hierarchical
    }

    /// Flips the hierarchy view (the caller saves it as `ui.ref_tree`). Returns the new state.
    pub fn toggle_hierarchy(&mut self, cx: &mut Context<Self>) -> bool {
        self.hierarchical = !self.hierarchical;
        self.rebuild(cx);
        self.hierarchical
    }

    /// `*` / `_` on a folder: unfolds or folds the folder and every folder inside it. `false` when the
    /// selection is not a folder.
    pub fn fold_below(&mut self, expand: bool, cx: &mut Context<Self>) -> bool {
        let Some((section, row)) = self.cursor_row() else {
            return false;
        };
        let (Some(kind), RowKind::Folder { path, .. }) = (section.kind.ref_kind(), &row.kind)
        else {
            return false;
        };
        let covered = if expand {
            below(&self.collapsed, kind, path)
        } else {
            below(
                &model::all_folders(&self.refs, self.hierarchical),
                kind,
                path,
            )
        };
        for key in covered {
            if expand {
                self.collapsed.remove(&key);
            } else {
                self.collapsed.insert(key);
            }
        }
        save_collapsed(&self.backend.repo_root(), &self.collapsed);
        self.rebuild(cx);
        true
    }

    /// The sections shown now, in order.
    pub fn shown_sections(&self) -> Vec<Kind> {
        self.sections.iter().map(|s| s.kind).collect()
    }

    /// Whether the selection is in `kind`'s section.
    pub fn selected_section(&self) -> Option<Kind> {
        self.cursor.as_ref().map(|(k, _)| *k)
    }

    /// Puts the selection on the first row of `kind` (the section is opened first). `false` when the
    /// section is not shown or holds no row.
    pub fn focus_section(&mut self, kind: Kind, cx: &mut Context<Self>) -> bool {
        if self.section(kind).is_none() {
            return false;
        }
        self.closed.remove(&kind);
        if self.section(kind).is_some_and(|s| s.rows.is_empty()) {
            cx.notify();
            return false;
        }
        self.select(kind, 0, cx);
        true
    }

    /// The next (`delta` 1) or previous (-1) shown section that has a row, from the selection's.
    pub fn step_section(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let order: Vec<Kind> = self
            .sections
            .iter()
            .filter(|s| !s.rows.is_empty())
            .map(|s| s.kind)
            .collect();
        if order.is_empty() {
            return false;
        }
        let at = self
            .selected_section()
            .and_then(|k| order.iter().position(|o| *o == k));
        let to = match at {
            Some(p) => (p as isize + delta).rem_euclid(order.len() as isize) as usize,
            None if delta >= 0 => 0,
            None => order.len() - 1,
        };
        self.focus_section(order[to], cx)
    }

    /// The sections hidden now (the stored set, with its "worktrees shown while empty" mark).
    pub fn hidden_sections(&self) -> &HashSet<SidebarSection> {
        &self.hidden_sections
    }

    /// Replaces the hidden sections (already stored by the caller) and redraws.
    pub fn set_hidden_sections(&mut self, hidden: HashSet<SidebarSection>, cx: &mut Context<Self>) {
        self.hidden_sections = hidden;
        let shown = self.hidden_sections.clone();
        self.hosting.update(cx, |h, cx| h.set_hidden(shown, cx));
        if let Some((kind, _)) = &self.cursor {
            if self.section(*kind).is_none() {
                self.cursor = None;
            }
        }
        self.rebuild(cx);
    }

    /// The number of worktrees besides the main one (what decides whether WORKTREES shows when empty).
    pub fn linked_worktrees(&self) -> usize {
        gitpoulpi_app::refs_sections::linked_worktree_count(&self.worktrees)
    }

    /// The sections that exist in this repository now: what the show/hide list can act on.
    pub fn available_sections(&self, hosting: (bool, bool)) -> Vec<SidebarSection> {
        gitpoulpi_app::refs_sections::available_sections(
            self.linked_worktrees(),
            self.stashes.len(),
            hosting,
            self.submodules.len(),
        )
    }
}
