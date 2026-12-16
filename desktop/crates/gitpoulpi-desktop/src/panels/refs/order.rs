//! The order of the left pane's sections, chosen by the user: "Move up" / "Move down" in a section header's
//! menu, a drag of the header onto the line between two other sections, `Ctrl+N Shift+Up` / `Shift+Down`,
//! `Alt+Up` / `Alt+Down` in the pane and the palette's rows. The model is the terminal UI's
//! (`gitpoulpi_app::sections_order`): the whole order of the shared sections, the PULL REQUESTS and ISSUES
//! lists and the hidden ones included, remembered per repository by title in
//! `RepoState::sidebar_sections_order` (empty for the built-in order). Both frontends read and write that
//! one field the same way: a section the stored order misses comes back right after its built-in
//! predecessor. The desktop draws every section of the pane in that order, the hosting lists included: they
//! move like the Refs sections (the terminal UI arranges them with the others too).

use std::path::{Path, PathBuf};

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_app::sections_order;
use gitpoulpi_link::hosting_rows::HostingList;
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

/// The hosting list a shared section stands for.
pub fn hosting_list(section: SidebarSection) -> Option<HostingList> {
    match section {
        SidebarSection::PullRequests => Some(HostingList::Pulls),
        SidebarSection::Issues => Some(HostingList::Issues),
        _ => None,
    }
}

/// The shared section of a hosting list.
pub fn hosting_section(list: HostingList) -> SidebarSection {
    match list {
        HostingList::Pulls => SidebarSection::PullRequests,
        HostingList::Issues => SidebarSection::Issues,
    }
}

/// `order` with `section` moved one place among the `shown` sections (`delta` -1 up, 1 down): before the
/// one above it, or after the one below (`sections_order::move_section`). `None` at the ends, or when
/// `section` is not shown.
pub fn moved(
    order: &[SidebarSection],
    shown: &[SidebarSection],
    section: SidebarSection,
    delta: isize,
) -> Option<Vec<SidebarSection>> {
    if delta == 0 {
        return None;
    }
    let mut out = sections_order::full_order(order);
    sections_order::move_section(&mut out, shown, section, delta < 0).then_some(out)
}

/// `order` with `section` dropped in gap `gap` of the `shown` sections (0 above the first, `shown.len()`
/// under the last; `sections_order::drop_at`). `None` when that leaves it where it is.
pub fn dropped(
    order: &[SidebarSection],
    shown: &[SidebarSection],
    section: SidebarSection,
    gap: usize,
) -> Option<Vec<SidebarSection>> {
    let mut out = sections_order::full_order(order);
    sections_order::drop_at(&mut out, shown, section, gap).then_some(out)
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
pub(super) fn can_move(shown: &[SidebarSection], section: SidebarSection) -> (bool, bool) {
    (
        sections_order::can_move(shown, section, true),
        sections_order::can_move(shown, section, false),
    )
}

/// A section header (a Refs section's or a hosting list's) being carried to another place.
#[derive(Clone, Copy, Debug)]
pub struct DraggedSection(pub SidebarSection);

/// What sits at one place of the pane's stack: a Refs section (its index in `sections`) or a hosting list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Refs(usize),
    Hosting(HostingList),
}

impl super::RefsPanel {
    /// The pane's stack in drawing order: the Refs sections and the hosting lists shown, in the user's order.
    pub(super) fn stack(&self, cx: &gpui_kit::App) -> Vec<(SidebarSection, Entry)> {
        let mut out: Vec<(SidebarSection, Entry)> = self
            .sections
            .iter()
            .enumerate()
            .map(|(si, s)| (s.kind.section(), Entry::Refs(si)))
            .collect();
        out.extend(
            self.hosting
                .read(cx)
                .visible_lists()
                .into_iter()
                .map(|l| (hosting_section(l), Entry::Hosting(l))),
        );
        let order = sections_order::full_order(&self.order);
        out.sort_by_key(|(s, _)| order.iter().position(|o| o == s).unwrap_or(usize::MAX));
        out
    }

    /// Every section shown in the pane, in drawing order (the hosting lists included).
    pub fn shown_stack(&self, cx: &gpui_kit::App) -> Vec<SidebarSection> {
        self.stack(cx).into_iter().map(|(s, _)| s).collect()
    }

    /// The place of `section` in the stack, if it is shown.
    pub(super) fn stack_pos(&self, section: SidebarSection, cx: &gpui_kit::App) -> Option<usize> {
        self.stack(cx).iter().position(|(s, _)| *s == section)
    }

    /// A carried header is over gap `gap`: the drop line is drawn there, unless the drop would leave the
    /// section where it is.
    pub(crate) fn note_section_drop(
        &mut self,
        section: SidebarSection,
        gap: usize,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        let shown = self.shown_stack(cx);
        let now = dropped(&self.order, &shown, section, gap).map(|_| (section, gap));
        if self.section_drop != now {
            self.section_drop = now;
            cx.notify();
        }
    }

    /// The carried header was let go over the pane: it lands where the drop line was.
    pub(super) fn end_section_drop(&mut self, cx: &mut gpui_kit::Context<Self>) {
        if let Some((section, gap)) = self.section_drop.take() {
            self.drop_section(section, gap, cx);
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

    /// The section the order keys act on: the hosting list with the keyboard when the hosting lists have it,
    /// else the Refs section the keys act on.
    pub fn active_section(
        &self,
        hosting_focused: bool,
        cx: &gpui_kit::App,
    ) -> Option<SidebarSection> {
        if hosting_focused {
            if let Some(list) = self.hosting.read(cx).keyed_list() {
                return Some(hosting_section(list));
            }
        }
        self.active_kind().map(Kind::section)
    }

    /// Whether the hosting lists have the keyboard now.
    pub fn hosting_focused(&self, window: &gpui_kit::Window, cx: &gpui_kit::App) -> bool {
        self.hosting.read(cx).has_focus(window, cx)
    }

    /// What the palette grays its order rows by: the section with the keyboard can move up, down; the order
    /// is not the built-in one. The keyboard as of the last frame drawn.
    pub fn order_facts(&self, cx: &gpui_kit::App) -> (bool, bool, bool) {
        let (up, down) = self
            .active_section(self.hosting_had_focus, cx)
            .map_or((false, false), |s| can_move(&self.shown_stack(cx), s));
        (up, down, self.has_custom_order())
    }

    /// Whether the order is not the built-in one (the terminal UI's test, on the shared field).
    pub fn has_custom_order(&self) -> bool {
        !sections_order::is_default(&self.order)
    }

    /// Moves `section` one place up (`delta` -1) or down (1) among the shown sections. `false` when it is
    /// already at that end (or not shown).
    pub fn move_section(
        &mut self,
        section: SidebarSection,
        delta: isize,
        cx: &mut gpui_kit::Context<Self>,
    ) -> bool {
        let shown = self.shown_stack(cx);
        match moved(&self.order, &shown, section, delta) {
            Some(order) => {
                self.set_order(order, cx);
                true
            }
            None => false,
        }
    }

    /// Puts `section` in gap `gap` of the shown sections (a header dropped on the line between two others).
    pub fn drop_section(
        &mut self,
        section: SidebarSection,
        gap: usize,
        cx: &mut gpui_kit::Context<Self>,
    ) -> bool {
        let shown = self.shown_stack(cx);
        match dropped(&self.order, &shown, section, gap) {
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
        self.share_hosting_order(cx);
        save(self.backend.repo_root(), &self.order, cx);
        cx.notify();
    }

    /// Hands the hosting lists their order (their keyboard walks them as they are drawn).
    pub(super) fn share_hosting_order(&mut self, cx: &mut gpui_kit::Context<Self>) {
        let lists: Vec<HostingList> = sections_order::full_order(&self.order)
            .into_iter()
            .filter_map(hosting_list)
            .collect();
        self.hosting.update(cx, |h, cx| h.set_list_order(lists, cx));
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

    fn secs(shown: &[Kind]) -> Vec<SidebarSection> {
        shown.iter().map(|k| k.section()).collect()
    }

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
            kinds(&moved(&all, &secs(&shown), Tags.section(), -1).unwrap()),
            vec![Local, Remote, Worktrees, Tags, Stashes, Submodules]
        );
        // Down lands just before the next shown section but one (the shared rule): the hidden WORKTREES
        // stays where it was among the shown ones.
        assert_eq!(
            kinds(&moved(&all, &secs(&shown), Local.section(), 1).unwrap()),
            vec![Remote, Worktrees, Local, Stashes, Tags, Submodules]
        );
        assert_eq!(moved(&all, &secs(&shown), Local.section(), -1), None);
        assert_eq!(moved(&all, &secs(&shown), Tags.section(), 1), None);
        assert_eq!(
            moved(&all, &secs(&shown), Worktrees.section(), 1),
            None,
            "not shown"
        );
        assert_eq!(can_move(&secs(&shown), Local.section()), (false, true));
        assert_eq!(can_move(&secs(&shown), Tags.section()), (true, false));
        // The hosting lists, not shown here, keep their place in the stored order.
        let pr = |o: &[SidebarSection]| o.iter().position(|s| *s == SidebarSection::PullRequests);
        assert_eq!(
            pr(&moved(&all, &secs(&shown), Local.section(), 1).unwrap()),
            pr(&all)
        );
    }

    #[test]
    fn a_drop_lands_in_its_gap_and_its_own_gaps_change_nothing() {
        let all = SidebarSection::ORDER.to_vec();
        let shown = [Local, Remote, Stashes, Tags];
        assert_eq!(
            kinds(&dropped(&all, &secs(&shown), Tags.section(), 0).unwrap()),
            vec![Tags, Local, Remote, Worktrees, Stashes, Submodules]
        );
        assert_eq!(
            kinds(&dropped(&all, &secs(&shown), Local.section(), 4).unwrap())[..4],
            [Remote, Worktrees, Stashes, Tags]
        );
        assert_eq!(dropped(&all, &secs(&shown), Remote.section(), 1), None);
        assert_eq!(dropped(&all, &secs(&shown), Remote.section(), 2), None);
        assert_eq!(dropped(&all, &secs(&shown), Remote.section(), 9), None);
    }
}
