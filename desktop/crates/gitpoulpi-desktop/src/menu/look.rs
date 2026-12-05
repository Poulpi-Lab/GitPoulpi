//! What every menu of the window shares with the terminal UI's `context_menu.rs`, so the commit, ref, file,
//! tab, pane and WIP menus, the toolbar dropdowns and the menu bar cannot drift apart:
//!
//! - a grayed row says why inline, `Label (reason)` (`Entry::disabled`), and is never selected: the arrows
//!   step over it;
//! - the caption is the menu's frame title (a short SHA, a branch, "Pull"), with no close cross: a menu
//!   closes by Esc or by a click outside (where-we-are, "Closing a surface");
//! - a submenu's caption is the path into it, `a1b2c3d › Reset`.

use crate::theme::Skin;
use crate::zoom::zpx;
use gpui_kit::{div, Div, ParentElement as _, SharedString, Styled as _};

/// The terminal UI's submenu mark (`SUBMENU_MARK`), between a caption and the submenu it drilled into.
pub const SUBMENU_MARK: &str = "\u{203A}";

/// A grayed row's text: its label and, when there is one, its reason in brackets (the terminal UI's
/// `Entry::disabled`). An empty reason is a placeholder still waiting for git: the label alone.
pub fn disabled_label(label: &str, why: Option<&str>) -> String {
    match why.filter(|w| !w.is_empty()) {
        Some(why) => format!("{label} ({why})"),
        None => label.to_string(),
    }
}

/// The caption of a menu drilled into `path` (the labels of the submenus opened, outermost first): the
/// terminal UI's `Menu::title`.
pub fn caption_path<'a>(caption: &str, path: impl IntoIterator<Item = &'a str>) -> String {
    let mut out = caption.to_string();
    for label in path {
        if out.is_empty() {
            out = label.to_string();
        } else {
            out.push_str(&format!(" {SUBMENU_MARK} {label}"));
        }
    }
    out
}

/// The caption row over a menu's rows: muted, small, never a control.
pub fn caption(text: impl Into<SharedString>, skin: &Skin) -> Div {
    div()
        .px_3()
        .pb(zpx(3.0))
        .text_xs()
        .text_color(skin.muted)
        .truncate()
        .child(text.into())
}

/// The next row the arrows reach from `from`, `delta` rows away in the walking order, over the rows
/// `pickable` accepts; `None` when there is none that way (`wrap`: from the other end).
pub fn step(
    count: usize,
    from: usize,
    delta: isize,
    wrap: bool,
    pickable: impl Fn(usize) -> bool,
) -> Option<usize> {
    let rows: Vec<usize> = (0..count).filter(|&i| pickable(i)).collect();
    if rows.is_empty() {
        return None;
    }
    match rows.iter().position(|&i| i == from) {
        Some(at) => {
            let next = at as isize + delta;
            if wrap {
                Some(rows[next.rem_euclid(rows.len() as isize) as usize])
            } else if next < 0 || next >= rows.len() as isize {
                None
            } else {
                Some(rows[next as usize])
            }
        }
        // The cursor sits on a row that cannot be picked (a row grayed since): the nearest pickable row
        // in the direction of travel.
        None if delta >= 0 => rows
            .iter()
            .copied()
            .find(|&i| i > from)
            .or(wrap.then_some(rows[0])),
        None => rows
            .iter()
            .rev()
            .copied()
            .find(|&i| i < from)
            .or(wrap.then(|| *rows.last().unwrap())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grayed_row_says_why_in_brackets_and_a_placeholder_says_nothing() {
        assert_eq!(
            disabled_label("Fast-forward main", Some("already there")),
            "Fast-forward main (already there)"
        );
        assert_eq!(disabled_label("Waiting", Some("")), "Waiting");
        assert_eq!(disabled_label("Live", None), "Live");
    }

    #[test]
    fn a_submenu_caption_is_the_path_into_it() {
        assert_eq!(caption_path("a1b2c3d", ["Reset"]), "a1b2c3d \u{203A} Reset");
        assert_eq!(caption_path("", ["Copy"]), "Copy");
        assert_eq!(caption_path("main", []), "main");
    }

    #[test]
    fn the_arrows_step_over_rows_that_cannot_be_picked() {
        let ok = |i: usize| i != 1 && i != 3;
        assert_eq!(step(5, 0, 1, false, ok), Some(2));
        assert_eq!(step(5, 2, -1, false, ok), Some(0));
        assert_eq!(step(5, 4, 1, false, ok), None);
        assert_eq!(step(5, 4, 1, true, ok), Some(0));
        assert_eq!(step(5, 0, -1, true, ok), Some(4));
        assert_eq!(step(5, 1, 1, false, ok), Some(2), "from a grayed row");
    }
}
