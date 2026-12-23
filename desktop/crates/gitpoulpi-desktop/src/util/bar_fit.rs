//! The terminal UI's `button_bar::fit_bar` for a row of buttons that can run out of width: the ones that do
//! not fit go behind a `...`, least important first. Shared by the toolbar, the view bar and the right pane's
//! Path / Tree row.

/// The width `text` takes as a bar button draws it: the text style in force where the bar is built (its
/// family and weight), at `text_xs` (0.75 of the window's rem, so a larger or smaller Interface font is
/// measured as drawn), bold when `bold`. Measure the label the button shows (a hunk arrow is its glyph,
/// not its menu row's words): an over-estimate folds buttons behind the `...` while the bar has room.
pub fn label_width(window: &gpui_kit::Window, text: &str, bold: bool) -> f32 {
    text_width(window, text, bold, 0.75)
}

/// The width `text` takes in the text style in force, at `rems` of the window's rem (`text_xs` is 0.75,
/// `text_sm` 0.875), bold when `bold`.
pub fn text_width(window: &gpui_kit::Window, text: &str, bold: bool, rems: f32) -> f32 {
    let mut font = window.text_style().font();
    if bold {
        font.weight = gpui_kit::FontWeight::BOLD;
    }
    let run = gpui_kit::TextRun {
        len: text.len(),
        font,
        color: gpui_kit::Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(
            text.to_string().into(),
            window.rem_size() * rems,
            &[run],
            None,
        )
        .width
        .as_f32()
}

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

/// [`fit_bar`] for a bar whose `...` is always there (its menu has rows no button stands for, such as the
/// Diff's Ignore whitespace): the room of the `...` is kept even when every button fits (the terminal UI's
/// `fit_with_menu`).
pub fn fit_bar_with_menu(items: &[(f32, u8)], width: f32, gap: f32, more: f32) -> Fit {
    let all: f32 = items.iter().map(|(w, _)| w + gap).sum::<f32>();
    if all + more <= width {
        return Fit::all(items.len());
    }
    let fit = fit_bar(items, width, gap, more);
    if fit.kept.iter().all(|k| *k) {
        // The buttons fit alone but not beside the `...`: the least important one goes behind it (the
        // first `fit_bar` would hide, the highest priority number, the further right among equals).
        let mut kept = fit.kept;
        let least = (0..items.len()).max_by(|&a, &b| items[a].1.cmp(&items[b].1).then(a.cmp(&b)));
        if let Some(least) = least {
            kept[least] = false;
        }
        return Fit { kept };
    }
    fit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a menu-only row the `...` is always drawn, so its room is kept: the buttons fit beside it, and
    /// when they would only fit without it the least important one goes behind it.
    #[test]
    fn a_bar_with_a_menu_keeps_room_for_its_more_button() {
        let items = [(10.0, 0), (10.0, 5), (10.0, 1)];
        assert!(fit_bar_with_menu(&items, 50.0, 2.0, 8.0)
            .kept
            .iter()
            .all(|k| *k));
        // The three buttons and their gaps take 34: they fit alone in 40, not with the `...` beside them.
        assert!(fit_bar(&items, 40.0, 2.0, 8.0).kept.iter().all(|k| *k));
        assert_eq!(
            fit_bar_with_menu(&items, 40.0, 2.0, 8.0).kept,
            vec![true, false, true]
        );
    }
}
