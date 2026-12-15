//! The order of the left pane's sections, chosen by the user: "Move up" / "Move down" in a section header's
//! menu, a drag of the header onto the line between two other sections, `Ctrl+N Shift+Up` / `Shift+Down`,
//! `Alt+Up` / `Alt+Down` in the pane and the palette's rows. The model is the terminal UI's
//! (`gitpoulpi_app::sections_order`): the whole order of the shared sections, the PULL REQUESTS and ISSUES
//! lists and the hidden ones included, remembered per repository by title in
//! `RepoState::sidebar_sections_order` (empty for the built-in order). Both frontends read and write that
//! one field the same way: a section the stored order misses comes back right after its built-in
//! predecessor. The desktop draws the Refs sections in that order; the hosting lists stay under them.

use std::path::{Path, PathBuf};

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_app::sections_order;
use gitpoulpi_session::RepoState;
use gpui_kit::AppContext as _;

use super::model::Kind;

/// The order saved for the repository at `root`, whole (`sections_order::from_titles`).
pub fn load(root: &Path) -> Vec<SidebarSection> {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(root);
    let titles = RepoState::load(&path)
        .unwrap_or_default()
        .sidebar_sections_order;
    sections_order::from_titles(&titles)
}

/// The desktop's sections of a whole order, in that order.
pub fn kinds(order: &[SidebarSection]) -> Vec<Kind> {
    sections_order::full_order(order)
        .into_iter()
        .filter_map(Kind::of_section)
        .collect()
}

fn sections(shown: &[Kind]) -> Vec<SidebarSection> {
    shown.iter().map(|k| k.section()).collect()
}

/// `order` with `kind` moved one place among the `shown` sections (`delta` -1 up, 1 down): before the one
/// above it, or after the one below (`sections_order::move_section`). `None` at the ends, or when `kind`
/// is not shown.
pub fn moved(
    order: &[SidebarSection],
    shown: &[Kind],
    kind: Kind,
    delta: isize,
) -> Option<Vec<SidebarSection>> {
    if delta == 0 {
        return None;
    }
    let mut out = sections_order::full_order(order);
    sections_order::move_section(&mut out, &sections(shown), kind.section(), delta < 0)
        .then_some(out)
}

/// `order` with `kind` dropped in gap `gap` of the `shown` sections (0 above the first, `shown.len()` under
/// the last; `sections_order::drop_at`). `None` when that leaves it where it is.
pub fn dropped(
    order: &[SidebarSection],
    shown: &[Kind],
    kind: Kind,
    gap: usize,
) -> Option<Vec<SidebarSection>> {
    let mut out = sections_order::full_order(order);
    sections_order::drop_at(&mut out, &sections(shown), kind.section(), gap).then_some(out)
}

/// Writes `order` to the repository's state file off the UI thread; the newest value wins.
pub(super) fn save(root: PathBuf, order: &[SidebarSection], cx: &mut gpui_kit::App) {
    let titles = sections_order::to_titles(order);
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
    let shown = sections(shown);
    (
        sections_order::can_move(&shown, kind.section(), true),
        sections_order::can_move(&shown, kind.section(), false),
    )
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
    pub fn section_order(&self) -> Vec<Kind> {
        kinds(&self.order)
    }

    /// What the palette grays its order rows by: the section with the keyboard can move up, down; the order
    /// is not the built-in one.
    pub fn order_facts(&self) -> (bool, bool, bool) {
        let (up, down) = self
            .active_kind()
            .map_or((false, false), |k| can_move(&self.shown_sections(), k));
        (up, down, self.has_custom_order())
    }

    /// Whether the order is not the built-in one (the terminal UI's test, on the shared field).
    pub fn has_custom_order(&self) -> bool {
        !sections_order::is_default(&self.order)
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
        self.set_order(SidebarSection::ORDER.to_vec(), cx);
        true
    }

    fn set_order(&mut self, order: Vec<SidebarSection>, cx: &mut gpui_kit::Context<Self>) {
        self.order = order;
        self.apply_order();
        save(self.backend.repo_root(), &self.order, cx);
        cx.notify();
    }

    /// Sorts the built sections by the user's order.
    pub(super) fn apply_order(&mut self) {
        let order = self.section_order();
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
    fn the_stored_titles_come_first_and_a_missing_section_follows_its_built_in_predecessor() {
        let order = sections_order::from_titles(&[
            "TAGS".into(),
            "nonsense".into(),
            "LOCAL".into(),
            "TAGS".into(),
        ]);
        // The terminal UI's rule: each missing section comes back after its built-in predecessor.
        assert_eq!(
            kinds(&order),
            vec![Tags, Submodules, Local, Remote, Worktrees, Stashes]
        );
        assert_eq!(kinds(&[]), Kind::ALL.to_vec());
        assert!(sections_order::to_titles(&SidebarSection::ORDER).is_empty());
        assert_eq!(sections_order::to_titles(&order)[0], "TAGS");
    }

    #[test]
    fn a_move_steps_over_the_shown_sections_and_stops_at_the_ends() {
        let all = SidebarSection::ORDER.to_vec();
        // WORKTREES and SUBMODULES are not shown: TAGS goes up over STASHES only.
        let shown = [Local, Remote, Stashes, Tags];
        assert_eq!(
            kinds(&moved(&all, &shown, Tags, -1).unwrap()),
            vec![Local, Remote, Worktrees, Tags, Stashes, Submodules]
        );
        // Down lands just before the next shown section but one (the shared rule): the hidden WORKTREES
        // stays where it was among the shown ones.
        assert_eq!(
            kinds(&moved(&all, &shown, Local, 1).unwrap()),
            vec![Remote, Worktrees, Local, Stashes, Tags, Submodules]
        );
        assert_eq!(moved(&all, &shown, Local, -1), None);
        assert_eq!(moved(&all, &shown, Tags, 1), None);
        assert_eq!(moved(&all, &shown, Worktrees, 1), None, "not shown");
        assert_eq!(can_move(&shown, Local), (false, true));
        assert_eq!(can_move(&shown, Tags), (true, false));
        // The hosting lists, drawn apart on the desktop, keep their place in the stored order.
        let pr = |o: &[SidebarSection]| o.iter().position(|s| *s == SidebarSection::PullRequests);
        assert_eq!(pr(&moved(&all, &shown, Local, 1).unwrap()), pr(&all));
    }

    #[test]
    fn a_drop_lands_in_its_gap_and_its_own_gaps_change_nothing() {
        let all = SidebarSection::ORDER.to_vec();
        let shown = [Local, Remote, Stashes, Tags];
        assert_eq!(
            kinds(&dropped(&all, &shown, Tags, 0).unwrap()),
            vec![Tags, Local, Remote, Worktrees, Stashes, Submodules]
        );
        assert_eq!(
            kinds(&dropped(&all, &shown, Local, 4).unwrap())[..4],
            [Remote, Worktrees, Stashes, Tags]
        );
        assert_eq!(dropped(&all, &shown, Remote, 1), None);
        assert_eq!(dropped(&all, &shown, Remote, 2), None);
        assert_eq!(dropped(&all, &shown, Remote, 9), None);
    }
}
