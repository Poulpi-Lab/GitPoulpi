//! The order of the left pane's sections: [`SidebarSection::ORDER`] until
//! the user moves one (the section menu's Move up / Move down, a drag of its
//! header, `Ctrl+N Shift+Up` / `Shift+Down`, the palette). Pure, so a second
//! frontend orders the same way.
//!
//! The order is kept whole: every section has a place in it, the hidden and
//! absent ones too, so a section that comes back (a first stash, a hosting
//! profile) shows where it was left. A move acts on the sections shown: Move
//! up puts a section before the shown one above it, whatever hidden ones sit
//! between them. It is remembered per repository by section title
//! (`RepoState::sidebar_sections_order`, shared with the desktop); an empty list is the
//! default order, and a title a later version drops is ignored.

use crate::palette::vocab::refs_sidebar::SidebarSection;

/// The whole order from a stored one: its known sections first, in its order,
/// then every section it misses, each right after the section that precedes it
/// in the default order (at the top when none does).
pub fn full_order(stored: &[SidebarSection]) -> Vec<SidebarSection> {
    let mut out: Vec<SidebarSection> = Vec::with_capacity(SidebarSection::ORDER.len());
    for s in stored {
        if SidebarSection::ORDER.contains(s) && !out.contains(s) {
            out.push(*s);
        }
    }
    for (i, s) in SidebarSection::ORDER.iter().enumerate() {
        if out.contains(s) {
            continue;
        }
        let at = SidebarSection::ORDER[..i]
            .iter()
            .rev()
            .find_map(|p| out.iter().position(|o| o == p))
            .map_or(0, |p| p + 1);
        out.insert(at, *s);
    }
    out
}

/// The order stored as titles (`TAGS`, `LOCAL`, ...); unknown ones are ignored.
pub fn from_titles(titles: &[String]) -> Vec<SidebarSection> {
    let known: Vec<SidebarSection> = titles
        .iter()
        .filter_map(|t| {
            SidebarSection::ORDER
                .into_iter()
                .find(|s| s.title() == t.as_str())
        })
        .collect();
    full_order(&known)
}

/// The titles to store: empty for the default order.
pub fn to_titles(order: &[SidebarSection]) -> Vec<String> {
    let order = full_order(order);
    if is_default(&order) {
        return Vec::new();
    }
    order.iter().map(|s| s.title().to_string()).collect()
}

/// Whether `order` is the default one.
pub fn is_default(order: &[SidebarSection]) -> bool {
    full_order(order) == SidebarSection::ORDER
}

/// `shown` (sections in the default order, as `refs_sections` lists them)
/// in the user's order.
pub fn arrange(mut shown: Vec<SidebarSection>, order: &[SidebarSection]) -> Vec<SidebarSection> {
    let order = full_order(order);
    shown.sort_by_key(|s| order.iter().position(|o| o == s).unwrap_or(usize::MAX));
    shown
}

/// Whether `section` can move up (`up`) or down among the `shown` sections:
/// it is shown and not already at that end.
pub fn can_move(shown: &[SidebarSection], section: SidebarSection, up: bool) -> bool {
    match shown.iter().position(|s| *s == section) {
        Some(at) if up => at > 0,
        Some(at) => at + 1 < shown.len(),
        None => false,
    }
}

/// Moves `section` one place up (`up`) or down among the `shown` sections
/// (in the user's order). Whether it moved.
pub fn move_section(
    order: &mut Vec<SidebarSection>,
    shown: &[SidebarSection],
    section: SidebarSection,
    up: bool,
) -> bool {
    let Some(at) = shown.iter().position(|s| *s == section) else {
        return false;
    };
    let slot = if up {
        match at.checked_sub(1) {
            Some(slot) => slot,
            None => return false,
        }
    } else if at + 1 < shown.len() {
        at + 2
    } else {
        return false;
    };
    drop_at(order, shown, section, slot)
}

/// Puts `section` at `slot` among the `shown` sections (`0` before the first,
/// `shown.len()` after the last), the place a dragged header is dropped on.
/// Whether the order changed.
pub fn drop_at(
    order: &mut Vec<SidebarSection>,
    shown: &[SidebarSection],
    section: SidebarSection,
    slot: usize,
) -> bool {
    let Some(from) = shown.iter().position(|s| *s == section) else {
        return false;
    };
    if slot == from || slot == from + 1 || slot > shown.len() {
        return false;
    }
    let mut full = full_order(order);
    full.retain(|s| *s != section);
    let at = match shown.get(slot) {
        Some(before) => full.iter().position(|s| s == before).unwrap_or(0),
        None => shown
            .last()
            .and_then(|last| full.iter().position(|s| s == last))
            .map_or(full.len(), |p| p + 1),
    };
    full.insert(at, section);
    let changed = full != full_order(order);
    *order = full;
    changed
}

/// The slot (`0..=shown.len()`) a pointer on row `row` points at, from the
/// top row and height of each shown section in drawing order: before the
/// first section whose upper half (its header for a one-row section) the
/// pointer is in or above.
pub fn slot_at(spans: &[(u16, u16)], row: u16) -> usize {
    spans
        .iter()
        .take_while(|(top, height)| row > top + height.saturating_sub(1) / 2)
        .count()
}

/// The index a section picked up at `from` lands at when dropped on `slot`
/// (a place between the sections of the order before the move).
pub fn index_after_drop(from: usize, slot: usize) -> usize {
    if slot > from {
        slot - 1
    } else {
        slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SidebarSection::*;

    #[test]
    fn an_empty_store_is_the_default_order_and_stores_nothing() {
        assert_eq!(full_order(&[]), SidebarSection::ORDER);
        assert!(to_titles(&SidebarSection::ORDER).is_empty());
        assert!(is_default(&[]));
    }

    #[test]
    fn a_missing_section_comes_back_after_its_default_predecessor() {
        let order = full_order(&[Tags, Local, Remote]);
        assert_eq!(
            order,
            vec![
                Tags,
                PullRequests,
                Issues,
                Submodules,
                Local,
                Remote,
                Worktrees,
                Stashes
            ]
        );
    }

    #[test]
    fn titles_round_trip_and_unknown_ones_are_ignored() {
        let mut order = full_order(&[]);
        let shown = [Local, Remote, Tags];
        assert!(move_section(&mut order, &shown, Tags, true));
        let names = to_titles(&order);
        assert_eq!(names[0], "LOCAL");
        let mut with_unknown = names.clone();
        with_unknown.insert(0, "nope".into());
        assert_eq!(from_titles(&with_unknown), order);
    }

    #[test]
    fn move_up_passes_the_shown_section_above_whatever_is_hidden_between() {
        let mut order = full_order(&[]);
        let shown = arrange(vec![Local, Remote, Tags], &order);
        assert!(move_section(&mut order, &shown, Tags, true));
        // Before REMOTE, so before the hidden WORKTREES and STASHES too.
        assert_eq!(
            arrange(vec![Local, Remote, Tags], &order),
            vec![Local, Tags, Remote]
        );
        assert_eq!(&order[..3], &[Local, Tags, Remote]);
    }

    #[test]
    fn the_ends_do_not_move() {
        let mut order = full_order(&[]);
        let shown = [Local, Remote, Tags];
        assert!(!can_move(&shown, Local, true));
        assert!(!can_move(&shown, Tags, false));
        assert!(can_move(&shown, Remote, true) && can_move(&shown, Remote, false));
        assert!(!move_section(&mut order, &shown, Local, true));
        assert!(!move_section(&mut order, &shown, Tags, false));
        assert!(!can_move(&shown, Stashes, true));
    }

    #[test]
    fn move_down_and_a_drop_at_the_end() {
        let mut order = full_order(&[]);
        let shown = [Local, Remote, Tags];
        assert!(move_section(&mut order, &shown, Local, false));
        assert_eq!(arrange(shown.to_vec(), &order), vec![Remote, Local, Tags]);
        let shown = arrange(shown.to_vec(), &order);
        assert!(drop_at(&mut order, &shown, Remote, 3));
        assert_eq!(arrange(shown.to_vec(), &order), vec![Local, Tags, Remote]);
        // Dropped where it already is: nothing to do.
        let shown = arrange(shown.to_vec(), &order);
        assert!(!drop_at(&mut order, &shown, Tags, 1));
        assert!(!drop_at(&mut order, &shown, Tags, 2));
    }

    #[test]
    fn the_slot_under_the_pointer_and_where_the_section_lands() {
        // LOCAL rows 5..15, REMOTE folded on row 15, TAGS rows 16..20.
        let spans = [(5, 10), (15, 1), (16, 4)];
        assert_eq!(slot_at(&spans, 5), 0);
        assert_eq!(slot_at(&spans, 9), 0);
        assert_eq!(slot_at(&spans, 10), 1);
        assert_eq!(slot_at(&spans, 15), 1);
        assert_eq!(slot_at(&spans, 16), 2);
        assert_eq!(slot_at(&spans, 19), 3);
        assert_eq!(index_after_drop(0, 3), 2);
        assert_eq!(index_after_drop(2, 0), 0);
    }
}
