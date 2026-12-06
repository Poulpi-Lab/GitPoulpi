//! A narrow window: the side panes yield before the centre. The terminal UI sizes its three panes in
//! percentages of the terminal (`pane_layout`), so a narrow terminal shrinks them all and the Log keeps its
//! share; the desktop keeps the side panes at the widths the user chose (pixels) while there is room, and
//! when there is not, both shrink in proportion so the centre keeps [`centre_min`] (down to their floors,
//! below the schema's own minimums). Nothing is hidden and nothing saved changes: the user's widths come
//! back as the window widens again.

/// The width the centre (the Log, a diff) keeps before a side pane may shrink further, in pixels at 100 %.
pub const CENTRE_MIN: f32 = 320.0;
/// The share of the panes area the centre keeps at least (the terminal UI's Log is about 45 % of a
/// terminal below 1000 px): below about 1180 px the side panes give way to it, so the Log keeps the columns
/// the terminal UI keeps at the same window width.
pub const CENTRE_SHARE: f32 = 0.45;

/// What the centre keeps in a panes area `avail` wide: [`CENTRE_MIN`] (zoomed), or [`CENTRE_SHARE`] of the
/// area when that is more.
pub fn centre_min(avail: f32, scale: f32) -> f32 {
    (CENTRE_MIN * scale).max(avail * CENTRE_SHARE)
}
/// How narrow the Refs and the right pane may get in a narrow window, in pixels at 100 %.
pub const LEFT_FLOOR: f32 = 140.0;
pub const RIGHT_FLOOR: f32 = 260.0;

/// A side pane: its width and its schema range (`None`: hidden).
pub type Side = Option<(f32, (f32, f32))>;
/// A size range given to a pane.
pub type Range = Option<(f32, f32)>;

/// The `size_range` each shown side pane is given for a panes area `avail` wide: `left` / `right` are the
/// pane's width (`None`: hidden) and its schema range, `scale` the zoom factor of the minimums. The range's
/// end is what the pane may take now, its start never more than that.
pub fn side_ranges(avail: f32, left: Side, right: Side, scale: f32) -> (Range, Range) {
    let want = |side: Side| side.map_or(0.0, |(w, (lo, hi))| w.clamp(lo, hi));
    let (want_l, want_r) = (want(left), want(right));
    let room = (avail - centre_min(avail, scale)).max(0.0);
    let fits = want_l + want_r <= room;
    let share = if fits || want_l + want_r <= 0.0 {
        1.0
    } else {
        room / (want_l + want_r)
    };
    if fits {
        return (left.map(|(_, r)| r), right.map(|(_, r)| r));
    }
    let (floor_l, floor_r) = (LEFT_FLOOR * scale, RIGHT_FLOOR * scale);
    let (mut cap_l, mut cap_r) = (want_l * share, want_r * share);
    // A side held at its floor takes more than its share: the other gives it back, down to its own floor.
    if left.is_some() && cap_l < floor_l {
        cap_l = floor_l;
        cap_r = (room - floor_l).max(floor_r);
    } else if right.is_some() && cap_r < floor_r {
        cap_r = floor_r;
        cap_l = (room - floor_r).max(floor_l);
    }
    let fit = |side: Side, cap: f32, floor: f32| {
        side.map(|(_, (lo, hi))| {
            let cap = cap.max(floor).min(hi);
            (lo.min(cap), cap)
        })
    };
    (fit(left, cap_l, floor_l), fit(right, cap_r, floor_r))
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: (f32, f32) = (180.0, 520.0);
    const R: (f32, f32) = (280.0, 760.0);

    #[test]
    fn a_wide_window_keeps_the_schema_ranges() {
        let (l, r) = side_ranges(1600.0, Some((260.0, L)), Some((380.0, R)), 1.0);
        assert_eq!((l, r), (Some(L), Some(R)));
    }

    #[test]
    fn a_narrow_window_shrinks_both_sides_in_proportion_and_keeps_the_centre() {
        // 900 px: what the centre leaves for the sides instead of 640.
        let (l, r) = side_ranges(900.0, Some((260.0, L)), Some((380.0, R)), 1.0);
        let (l, r) = (l.unwrap(), r.unwrap());
        assert!(
            (l.1 + r.1 - (900.0 - centre_min(900.0, 1.0))).abs() < 0.01,
            "{l:?} {r:?}"
        );
        assert!((l.1 / r.1 - 260.0 / 380.0).abs() < 0.01);
        assert!(l.0 <= l.1 && r.0 <= r.1, "a start never above the end");
    }

    #[test]
    fn a_very_narrow_window_stops_the_sides_at_their_floors_and_hides_nothing() {
        // 700 px: the right pane at its floor, the Refs pane gives back what that costs.
        let (l, r) = side_ranges(700.0, Some((260.0, L)), Some((380.0, R)), 1.0);
        assert_eq!(r.map(|r| r.1), Some(RIGHT_FLOOR));
        assert_eq!(
            l.map(|r| r.1),
            Some((700.0 - CENTRE_MIN - RIGHT_FLOOR).max(LEFT_FLOOR))
        );
        let (l, r) = side_ranges(500.0, Some((260.0, L)), Some((380.0, R)), 1.0);
        assert_eq!(l, Some((LEFT_FLOOR, LEFT_FLOOR)));
        assert_eq!(r, Some((RIGHT_FLOOR, RIGHT_FLOOR)));
        // Zoomed, the floors and the centre's share grow with it.
        let (l, _) = side_ranges(500.0, Some((260.0, L)), Some((380.0, R)), 1.5);
        assert_eq!(l.map(|r| r.1), Some(LEFT_FLOOR * 1.5));
    }

    #[test]
    fn a_hidden_side_leaves_its_room_to_the_other() {
        let (l, r) = side_ranges(800.0, None, Some((380.0, R)), 1.0);
        assert_eq!(l, None);
        assert_eq!(r, Some(R), "380 fits beside the centre in 800");
        let (_, r) = side_ranges(650.0, None, Some((380.0, R)), 1.0);
        assert_eq!(r, Some((280.0, 650.0 - CENTRE_MIN)));
    }
}
