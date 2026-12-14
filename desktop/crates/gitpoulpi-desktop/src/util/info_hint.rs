//! A title's key hint as a small info icon. The terminal UI writes its hints into a title ("Changed files
//! (3)  click: open, j/k browse...", "Blame - path  Enter: go to commit", "Keybindings - type to filter,
//! ... ? closes"); the desktop shows the title alone with an info icon right after it, and the hint in the
//! icon's tooltip. Every such title goes through here, so they all look and behave the same.

use gpui_kit::component::Icon;
use gpui_kit::{
    div, Div, Hsla, InteractiveElement as _, ParentElement as _, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _,
};

use crate::zoom::zpx;

/// The icon's size at the built-in zoom: a little under the text it follows.
const ICON_PX: f32 = 12.0;

/// The info icon after a title, in `color`, whose tooltip is `hint`; `sel` is its element id and debug
/// selector.
pub fn icon(sel: &'static str, hint: String, color: Hsla) -> Stateful<Div> {
    div()
        .id(SharedString::from(sel))
        .debug_selector(move || sel.to_string())
        .flex_none()
        .flex()
        .items_center()
        .text_color(color)
        .child(Icon::new(gpui_kit::assets::IconName::Info).size(zpx(ICON_PX)))
        .tooltip(crate::util::path_label::owned_tip(hint))
}

/// A terminal title split into the title and its hint at the first two blanks, the gap the terminal UI
/// leaves before a hint (`{name} ({n})  Enter to browse`); the whole text and no hint when there is none.
pub fn split_at_gap(full: &str) -> (String, Option<String>) {
    match full.split_once("  ") {
        Some((title, hint)) if !hint.trim().is_empty() => {
            (title.trim_end().to_string(), Some(hint.trim().to_string()))
        }
        _ => (full.to_string(), None),
    }
}

/// A terminal title split into the title and its hint at the dash before the hint (`Keybindings - type to
/// filter, ... ? closes`): the first ` - ` of a plain title, the last `- ` of a title that names its filter
/// (the filter sits between the two dashes, the hint after the last one).
pub fn split_at_dash(full: &str, filtered: bool) -> (String, Option<String>) {
    let parts = if filtered {
        full.rsplit_once("- ")
    } else {
        full.split_once(" - ")
    };
    match parts {
        Some((title, hint)) if !hint.trim().is_empty() && !title.trim().is_empty() => {
            (title.trim_end().to_string(), Some(hint.trim().to_string()))
        }
        _ => (full.to_string(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_splits_at_its_gap_or_its_dash() {
        assert_eq!(
            split_at_gap("Changed files (3)  Enter to browse"),
            (
                "Changed files (3)".to_string(),
                Some("Enter to browse".to_string())
            )
        );
        assert_eq!(
            split_at_gap("Changed files (3)"),
            ("Changed files (3)".into(), None)
        );
        assert_eq!(
            split_at_dash("Keybindings - type to filter, ? closes", false),
            (
                "Keybindings".to_string(),
                Some("type to filter, ? closes".to_string())
            )
        );
        assert_eq!(
            split_at_dash("Help - filter \"a - b\" - Esc clears, ? closes", true),
            (
                "Help - filter \"a - b\"".to_string(),
                Some("Esc clears, ? closes".to_string())
            )
        );
        // The terminal's CJK titles close the count's bracket right before the dash.
        assert_eq!(
            split_at_dash("键位绑定 - 筛选“x”（2 行）- Esc 清除，? 关闭", true),
            (
                "键位绑定 - 筛选“x”（2 行）".to_string(),
                Some("Esc 清除，? 关闭".to_string())
            )
        );
    }
}
