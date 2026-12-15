//! The order of the left pane's sections, chosen by the user: "Move up" / "Move down" in a section header's
//! menu, a drag of the header onto the line between two other sections, `Alt+Up` / `Alt+Down` in the pane and
//! the palette's rows. Remembered per repository like the folds (`folds.rs`): the stable titles in
//! `RepoState::sidebar_sections_order` of the repository's state file, empty for the built-in order, so a
//! restart opens the pane as it was left.
//!
//! The order covers every section the desktop draws, the hidden and empty ones too: a move steps over the
//! sections shown now, and a section that comes back later keeps the place it had among the others. The
//! PULL REQUESTS and ISSUES lists stay under the Refs sections.

use std::path::{Path, PathBuf};

use gitpoulpi_session::RepoState;
use gpui_kit::AppContext as _;

use super::model::Kind;

/// The order saved for the repository at `root`: the titles it lists, then any section it does not name in
/// the built-in order (unknown titles are dropped).
pub fn load(root: &Path) -> Vec<Kind> {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(root);
    let titles = RepoState::load(&path)
        .unwrap_or_default()
        .sidebar_sections_order;
    from_titles(&titles)
}

/// The full order a list of stored titles stands for.
pub fn from_titles(titles: &[String]) -> Vec<Kind> {
    let mut out: Vec<Kind> = Vec::new();
    for t in titles {
        if let Some(k) = Kind::ALL.into_iter().find(|k| k.section().title() == t) {
            if !out.contains(&k) {
                out.push(k);
            }
        }
    }
    for k in Kind::ALL {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// The stored form of `order`: its titles, or nothing when it is the built-in order.
pub fn titles(order: &[Kind]) -> Vec<String> {
    if order == Kind::ALL {
        return Vec::new();
    }
    order
        .iter()
        .map(|k| k.section().title().to_string())
        .collect()
}

/// `order` with `kind` moved one place among the `shown` sections (`delta` -1 up, 1 down): before the one
/// above it, or after the one below. `None` at the ends, or when `kind` is not shown.
pub fn moved(order: &[Kind], shown: &[Kind], kind: Kind, delta: isize) -> Option<Vec<Kind>> {
    let at = shown.iter().position(|k| *k == kind)?;
    let to = at as isize + delta.signum();
    if delta == 0 || to < 0 || to as usize >= shown.len() {
        return None;
    }
    // Right before or right after the neighbour: a hidden section between them stays where it was.
    let neighbour = shown[to as usize];
    let mut out: Vec<Kind> = order.iter().copied().filter(|k| *k != kind).collect();
    let at = out.iter().position(|k| *k == neighbour)?;
    out.insert(if delta < 0 { at } else { at + 1 }, kind);
    Some(out)
}

/// `order` with `kind` dropped in gap `gap` of the `shown` sections (0 above the first, `shown.len()` under
/// the last). `None` when that leaves it where it is.
pub fn dropped(order: &[Kind], shown: &[Kind], kind: Kind, gap: usize) -> Option<Vec<Kind>> {
    let at = shown.iter().position(|k| *k == kind)?;
    if gap > shown.len() || gap == at || gap == at + 1 {
        return None;
    }
    let mut out: Vec<Kind> = order.iter().copied().filter(|k| *k != kind).collect();
    let place = match shown.get(gap) {
        Some(before) => out.iter().position(|k| k == before)?,
        None => out.iter().position(|k| Some(k) == shown.last())? + 1,
    };
    out.insert(place, kind);
    Some(out)
}

/// Writes `order` to the repository's state file off the UI thread; the newest value wins.
pub(super) fn save(root: PathBuf, order: &[Kind], cx: &mut gpui_kit::App) {
    let titles = titles(order);
    cx.background_spawn(async move {
        let _guard = super::folds::STATE_WRITE.lock();
        let path = gitpoulpi_link::repo_state_path::repo_state_path(&root);
        let mut state = RepoState::load(&path).unwrap_or_default();
        if state.sidebar_sections_order == titles {
            return;
        }
        state.sidebar_sections_order = titles;
        let _ = state.save(&path);
    })
    .detach();
}

/// Whether a section can go up and down one place now (the menu's rows are grayed at the ends).
pub(super) fn can_move(shown: &[Kind], kind: Kind) -> (bool, bool) {
    match shown.iter().position(|k| *k == kind) {
        Some(at) => (at > 0, at + 1 < shown.len()),
        None => (false, false),
    }
}

/// A section header being carried to another place.
#[derive(Clone, Copy, Debug)]
pub struct DraggedSection(pub Kind);

impl super::RefsPanel {
    /// A carried header is over gap `gap`: the drop line is drawn there, unless the drop would leave the
    /// section where it is.
    pub(super) fn note_section_drop(
        &mut self,
        kind: Kind,
        gap: usize,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        let shown = self.shown_sections();
        let now = dropped(&self.order, &shown, kind, gap).map(|_| (kind, gap));
        if self.section_drop != now {
            self.section_drop = now;
            cx.notify();
        }
    }

    /// The carried header was let go over the pane: it lands where the drop line was.
    pub(super) fn end_section_drop(&mut self, cx: &mut gpui_kit::Context<Self>) {
        if let Some((kind, gap)) = self.section_drop.take() {
            self.drop_section(kind, gap, cx);
        }
        cx.notify();
    }

    /// The gap the drop line is drawn in while a header is carried, if any.
    pub fn section_drop_gap(&self) -> Option<usize> {
        self.section_drop.map(|(_, gap)| gap)
    }

    /// The sections' order, every one the desktop draws (the hidden ones included).
    pub fn section_order(&self) -> &[Kind] {
        &self.order
    }

    /// Whether the user changed the built-in order.
    pub fn has_custom_order(&self) -> bool {
        self.order != Kind::ALL
    }

    /// Moves `kind` one place up (`delta` -1) or down (1) among the shown sections. `false` when it is
    /// already at that end (or not shown).
    pub fn move_section(
        &mut self,
        kind: Kind,
        delta: isize,
        cx: &mut gpui_kit::Context<Self>,
    ) -> bool {
        let shown = self.shown_sections();
        match moved(&self.order, &shown, kind, delta) {
            Some(order) => {
                self.set_order(order, cx);
                true
            }
            None => false,
        }
    }

    /// Puts `kind` in gap `gap` of the shown sections (a header dropped on the line between two others).
    pub fn drop_section(
        &mut self,
        kind: Kind,
        gap: usize,
        cx: &mut gpui_kit::Context<Self>,
    ) -> bool {
        let shown = self.shown_sections();
        match dropped(&self.order, &shown, kind, gap) {
            Some(order) => {
                self.set_order(order, cx);
                true
            }
            None => false,
        }
    }

    /// Back to the built-in order. `false` when it already was.
    pub fn reset_section_order(&mut self, cx: &mut gpui_kit::Context<Self>) -> bool {
        if !self.has_custom_order() {
            return false;
        }
        self.set_order(Kind::ALL.to_vec(), cx);
        true
    }

    fn set_order(&mut self, order: Vec<Kind>, cx: &mut gpui_kit::Context<Self>) {
        self.order = order;
        self.apply_order();
        save(self.backend.repo_root(), &self.order, cx);
        cx.notify();
    }

    /// Sorts the built sections by the user's order.
    pub(super) fn apply_order(&mut self) {
        let order = self.order.clone();
        self.sections.sort_by_key(|s| {
            order
                .iter()
                .position(|k| *k == s.kind)
                .unwrap_or(usize::MAX)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    #[test]
    fn the_stored_titles_come_first_and_the_rest_keeps_the_built_in_order() {
        let order = from_titles(&[
            "TAGS".into(),
            "nonsense".into(),
            "LOCAL".into(),
            "TAGS".into(),
        ]);
        assert_eq!(
            order,
            vec![Tags, Local, Remote, Worktrees, Stashes, Submodules]
        );
        assert_eq!(from_titles(&[]), Kind::ALL.to_vec());
        assert!(
            titles(&Kind::ALL).is_empty(),
            "the built-in order is stored as nothing"
        );
        assert_eq!(titles(&order)[0], "TAGS");
    }

    #[test]
    fn a_move_steps_over_the_shown_sections_and_stops_at_the_ends() {
        let all = Kind::ALL.to_vec();
        // WORKTREES and SUBMODULES are not shown: TAGS goes up over STASHES only.
        let shown = [Local, Remote, Stashes, Tags];
        assert_eq!(
            moved(&all, &shown, Tags, -1).unwrap(),
            vec![Local, Remote, Worktrees, Tags, Stashes, Submodules]
        );
        assert_eq!(
            moved(&all, &shown, Local, 1).unwrap(),
            vec![Remote, Local, Worktrees, Stashes, Tags, Submodules]
        );
        assert_eq!(moved(&all, &shown, Local, -1), None);
        assert_eq!(moved(&all, &shown, Tags, 1), None);
        assert_eq!(moved(&all, &shown, Worktrees, 1), None, "not shown");
        assert_eq!(can_move(&shown, Local), (false, true));
        assert_eq!(can_move(&shown, Tags), (true, false));
    }

    #[test]
    fn a_drop_lands_in_its_gap_and_its_own_gaps_change_nothing() {
        let all = Kind::ALL.to_vec();
        let shown = [Local, Remote, Stashes, Tags];
        assert_eq!(
            dropped(&all, &shown, Tags, 0).unwrap(),
            vec![Tags, Local, Remote, Worktrees, Stashes, Submodules]
        );
        assert_eq!(
            dropped(&all, &shown, Local, 4).unwrap(),
            vec![Remote, Worktrees, Stashes, Tags, Local, Submodules]
        );
        assert_eq!(dropped(&all, &shown, Remote, 1), None);
        assert_eq!(dropped(&all, &shown, Remote, 2), None);
        assert_eq!(dropped(&all, &shown, Remote, 9), None);
    }
}
