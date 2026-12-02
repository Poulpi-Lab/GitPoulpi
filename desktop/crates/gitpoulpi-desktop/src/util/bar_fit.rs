//! The terminal UI's `button_bar::fit_bar` for a row of buttons that can run out of width: the ones that do
//! not fit go behind a `...`, least important first. Shared by the toolbar, the view bar and the right pane's
//! Path / Tree row.

/// Which buttons are kept: `kept[i]` for the `i`th, in bar order.
pub struct Fit {
    pub kept: Vec<bool>,
}

impl Fit {
    pub fn all(n: usize) -> Self {
        Fit {
            kept: vec![true; n],
        }
    }
}

/// The terminal UI's `fit_bar`: when the buttons do not all fit in `width`, the least important go behind a
/// `...` (highest priority number first, the one further right among equals) until the kept ones, the gaps
/// and the `...` fit. The kept buttons keep their order.
pub fn fit_bar(items: &[(f32, u8)], width: f32, gap: f32, more: f32) -> Fit {
    let extent = |kept: &[bool]| -> (f32, usize) {
        let mut x = 0.0;
        let mut n = 0;
        for ((w, _), keep) in items.iter().zip(kept) {
            if *keep {
                if n > 0 {
                    x += gap;
                }
                x += w;
                n += 1;
            }
        }
        (x, n)
    };
    let mut kept = vec![true; items.len()];
    if extent(&kept).0 <= width {
        return Fit { kept };
    }
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| items[b].1.cmp(&items[a].1).then_with(|| b.cmp(&a)));
    for i in order {
        kept[i] = false;
        let (end, n) = extent(&kept);
        let more_x = if n == 0 { 0.0 } else { end + gap };
        if more_x + more <= width {
            return Fit { kept };
        }
    }
    Fit {
        kept: vec![false; items.len()],
    }
}
