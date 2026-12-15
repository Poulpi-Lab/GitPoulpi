//! How the left pane's sections share its height, in whole rows: the pure
//! half of the stack, so the terminal UI and the desktop size the same way.
//!
//! - A *flexible* section (open, with rows) takes part in the sharing: the
//!   open ones split what the fixed ones (folded to their header, or open
//!   with nothing in them) leave, in proportion to their weights, so nothing
//!   is left blank under the last one. Each keeps at least its `min`.
//! - A section's weight is the size the user gave it (a drag on the line
//!   between two sections, `Ctrl+N +` / `-`), else what its rows ask for up
//!   to a limit; so a fold, a new section or a taller window gives the others
//!   room in proportion.
//! - A drag on the line between two sections grows the open one above it and
//!   shrinks the open ones below, the nearest first, each down to its least
//!   ([`cascade`]); upwards the other way round. The total never changes.
//!
//! The units are the frontend's (rows in the terminal); nothing here knows
//! what a section holds.

/// One section of the stack, in drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Open with rows: it takes part in the sharing.
    pub flexible: bool,
    /// The height of a section that does not take part.
    pub fixed: u16,
    /// Its share of the room against the other flexible ones.
    pub weight: u16,
    /// The least a flexible section keeps.
    pub min: u16,
}

/// The height of every part, in order, for `avail` rows. The flexible parts
/// fill what the fixed ones leave exactly (largest remainders first, the
/// earlier part on a tie). When nothing is flexible the fixed parts keep
/// their own height and the rest stays empty; when even the least of each
/// does not fit, every flexible part gets its least (the caller clips).
pub fn share(avail: u16, parts: &[Part]) -> Vec<u16> {
    let mut out: Vec<u16> = parts
        .iter()
        .map(|p| if p.flexible { 0 } else { p.fixed })
        .collect();
    let flex: Vec<usize> = (0..parts.len()).filter(|i| parts[*i].flexible).collect();
    if flex.is_empty() {
        return out;
    }
    let fixed: u32 = out.iter().map(|h| u32::from(*h)).sum();
    let rest = u32::from(avail).saturating_sub(fixed);
    let least: u32 = flex.iter().map(|i| u32::from(parts[*i].min)).sum();
    if rest <= least {
        for i in flex {
            out[i] = parts[i].min;
        }
        return out;
    }
    // Proportional, with the parts that would fall under their least pinned
    // there and the rest shared again among the others.
    let mut active = flex;
    let mut remaining = rest;
    loop {
        let total: u64 = active
            .iter()
            .map(|i| u64::from(parts[*i].weight.max(1)))
            .sum();
        let under: Vec<usize> = active
            .iter()
            .copied()
            .filter(|i| {
                u64::from(remaining) * u64::from(parts[*i].weight.max(1))
                    < u64::from(parts[*i].min) * total
            })
            .collect();
        if under.is_empty() {
            break;
        }
        for i in &under {
            out[*i] = parts[*i].min;
            remaining -= u32::from(parts[*i].min);
        }
        active.retain(|i| !under.contains(i));
    }
    let total: u64 = active
        .iter()
        .map(|i| u64::from(parts[*i].weight.max(1)))
        .sum();
    let mut given = 0u32;
    let mut fractions: Vec<(u64, usize)> = Vec::with_capacity(active.len());
    for i in &active {
        let exact = u64::from(remaining) * u64::from(parts[*i].weight.max(1));
        let whole = (exact / total) as u32;
        out[*i] = whole.min(u32::from(u16::MAX)) as u16;
        given += whole;
        fractions.push((exact % total, *i));
    }
    // Largest remainder first; on a tie the earlier part.
    fractions.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, i) in fractions
        .into_iter()
        .take(remaining.saturating_sub(given) as usize)
    {
        out[i] = out[i].saturating_add(1);
    }
    out
}

/// The sizes after the line under flexible part `boundary` moved by `delta`
/// rows (down when positive). Down: the part above grows by what the parts
/// below give, the nearest first, each down to its least; up: the part below
/// grows by what the ones above give, the nearest first. What none can give
/// is not moved, so the total stays the same.
pub fn cascade(sizes: &[u16], mins: &[u16], boundary: usize, delta: i32) -> Vec<u16> {
    let n = sizes.len();
    let mut out = sizes.to_vec();
    if boundary + 1 >= n || delta == 0 {
        return out;
    }
    let (grow, givers): (usize, Vec<usize>) = if delta > 0 {
        (boundary, (boundary + 1..n).collect())
    } else {
        (boundary + 1, (0..=boundary).rev().collect())
    };
    let mut want = delta.unsigned_abs();
    let mut taken = 0u32;
    for i in givers {
        let least = mins.get(i).copied().unwrap_or(0);
        let give = u32::from(out[i].saturating_sub(least)).min(want);
        out[i] -= give as u16;
        want -= give;
        taken += give;
        if want == 0 {
            break;
        }
    }
    out[grow] = out[grow].saturating_add(taken.min(u32::from(u16::MAX)) as u16);
    out
}

/// The flexible boundary of the line under part `item` (its place among the
/// flexible parts, for [`cascade`]): `None` when that line cannot move space,
/// because no flexible part is at or above it, or none below.
pub fn line_boundary(flexible: &[bool], item: usize) -> Option<usize> {
    let above = flexible.iter().take(item + 1).filter(|f| **f).count();
    let below = flexible.iter().skip(item + 1).any(|f| *f);
    (above > 0 && below).then(|| above - 1)
}

/// Where a keyboard resize of flexible part `at` by `delta` rows moves the
/// space: from (or to) the next flexible part, or for the last one the one
/// above. `None` when it is the only flexible part.
pub fn step(sizes: &[u16], mins: &[u16], at: usize, delta: i32) -> Option<Vec<u16>> {
    if at + 1 < sizes.len() {
        Some(cascade(sizes, mins, at, delta))
    } else if at > 0 && at < sizes.len() {
        Some(cascade(sizes, mins, at - 1, -delta))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flex(weight: u16) -> Part {
        Part {
            flexible: true,
            fixed: 0,
            weight,
            min: 3,
        }
    }

    fn fixed(h: u16) -> Part {
        Part {
            flexible: false,
            fixed: h,
            weight: 0,
            min: 0,
        }
    }

    #[test]
    fn the_open_sections_fill_the_whole_height_in_proportion() {
        let h = share(30, &[flex(10), fixed(1), flex(5)]);
        assert_eq!(h.iter().sum::<u16>(), 30);
        assert_eq!(h, vec![19, 1, 10]);
    }

    #[test]
    fn a_folded_or_empty_section_keeps_its_own_height() {
        let h = share(20, &[fixed(1), flex(4), fixed(3)]);
        assert_eq!(h, vec![1, 16, 3]);
    }

    #[test]
    fn a_small_weight_never_goes_under_its_least() {
        let h = share(40, &[flex(100), flex(1)]);
        assert_eq!(h, vec![37, 3]);
    }

    #[test]
    fn too_little_room_gives_every_open_section_its_least() {
        assert_eq!(share(5, &[flex(10), flex(10)]), vec![3, 3]);
    }

    #[test]
    fn nothing_open_leaves_the_fixed_heights() {
        assert_eq!(share(20, &[fixed(1), fixed(1)]), vec![1, 1]);
    }

    #[test]
    fn weights_that_add_up_to_the_room_are_kept_exactly() {
        // What a drag stores: the sizes it drew, so the next frame agrees.
        assert_eq!(share(24, &[flex(7), fixed(1), flex(16)]), vec![7, 1, 16]);
    }

    #[test]
    fn a_drag_down_grows_the_one_above_and_shrinks_the_next() {
        let out = cascade(&[10, 10, 10], &[3; 3], 0, 3);
        assert_eq!(out, vec![13, 7, 10]);
    }

    #[test]
    fn a_neighbour_at_its_least_passes_the_rest_to_the_next() {
        assert_eq!(cascade(&[10, 10, 10], &[3; 3], 0, 9), vec![19, 3, 8]);
        assert_eq!(cascade(&[10, 10, 10], &[3; 3], 1, -9), vec![8, 3, 19]);
    }

    #[test]
    fn nothing_left_to_give_stops_the_line_and_the_total_holds() {
        let out = cascade(&[10, 4, 5], &[3; 3], 0, 50);
        assert_eq!(out, vec![13, 3, 3]);
        assert_eq!(cascade(&[10], &[3], 0, 1), vec![10]);
    }

    #[test]
    fn a_line_moves_space_only_between_open_sections() {
        let f = [true, false, true];
        assert_eq!(line_boundary(&f, 0), Some(0));
        assert_eq!(line_boundary(&f, 1), Some(0));
        assert_eq!(line_boundary(&f, 2), None);
        assert_eq!(line_boundary(&[false, true], 0), None);
    }

    #[test]
    fn a_keyboard_step_takes_from_the_next_or_for_the_last_from_the_one_above() {
        assert_eq!(step(&[10, 10], &[3, 3], 0, 1), Some(vec![11, 9]));
        assert_eq!(step(&[10, 10], &[3, 3], 1, 1), Some(vec![9, 11]));
        assert_eq!(step(&[10, 10], &[3, 3], 1, -1), Some(vec![11, 9]));
        assert_eq!(step(&[10], &[3], 0, 1), None);
    }
}
