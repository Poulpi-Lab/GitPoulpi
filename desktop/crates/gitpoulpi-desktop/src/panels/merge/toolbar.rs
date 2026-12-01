//! The merge editor's toolbar plan, the terminal UI's own (`merge_view::layout::toolbar_at`): the row under
//! the title with the conflict walker and counter, Take all, Reset, Base, Full file and the AI button on
//! the left, Save, Save & resolve and the close cross on the right. The room (in character cells) picks the
//! first of four levels whose two groups fit: the long labels, shorter ones, the `...` menu in place of the
//! buttons that no longer fit, and the bare minimum.

use gitpoulpi_app::palette::vocab::merge_view::MergeCmd;
use gitpoulpi_i18n::msg::merge as tr;

/// What a toolbar button is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Normal,
    /// The primary action (Save & resolve).
    Primary,
    /// A bare glyph with no fill at rest (the close cross).
    Plain,
    /// A toggle that is on.
    Toggled,
    /// The AI button, drawn with the spark in the AI colour.
    Ai,
}

/// What a button does: a merge command, or opening the `...` menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Cmd(MergeCmd),
    More,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Button {
        /// The selector suffix (`merge-<id>`).
        id: &'static str,
        label: String,
        act: Act,
        kind: Kind,
    },
    Text(String),
    Separator,
}

impl Item {
    /// The cells the item takes in the terminal UI's grid.
    pub fn width(&self) -> usize {
        match self {
            Item::Button { label, .. } => cells(label) + 2,
            Item::Text(t) => cells(t),
            Item::Separator => 3,
        }
    }
}

/// The two groups at one level.
pub struct Plan {
    pub left: Vec<Item>,
    pub right: Vec<Item>,
}

/// What the toolbar needs to know about the model.
pub struct Input {
    pub counter_long: String,
    pub counter_short: String,
    pub base_on: bool,
    pub full_file: bool,
    pub ai: bool,
}

const GAP: usize = 1;

/// Display cells of `s` (wide characters take two).
fn cells(s: &str) -> usize {
    s.chars()
        .map(|c| {
            if (c as u32) >= 0x1100 && is_wide(c) {
                2
            } else {
                1
            }
        })
        .sum()
}

fn is_wide(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF)
}

fn btn(id: &'static str, label: &str, cmd: MergeCmd, kind: Kind) -> Item {
    Item::Button {
        id,
        label: label.to_string(),
        act: Act::Cmd(cmd),
        kind,
    }
}

/// The toolbar at `level` (0 = everything, 3 = the least that still works). Take all and Base move into the
/// `...` menu from level 2 on.
pub fn at(level: u8, input: &Input) -> Plan {
    let mut left = vec![
        btn(
            "prev-conflict",
            "\u{25B2}",
            MergeCmd::PrevConflict,
            Kind::Normal,
        ),
        btn(
            "next-conflict",
            "\u{25BC}",
            MergeCmd::NextConflict,
            Kind::Normal,
        ),
        Item::Text(format!(
            " {} ",
            if level >= 3 {
                &input.counter_short
            } else {
                &input.counter_long
            }
        )),
    ];
    if level <= 1 {
        left.push(Item::Separator);
        left.push(Item::Text(
            if level == 0 {
                tr::TAKE_ALL.get()
            } else {
                tr::TAKE_ALL_SHORT.get()
            }
            .to_string(),
        ));
        left.push(btn(
            "all-a",
            if level == 0 { tr::TAKE_A.get() } else { "A" },
            MergeCmd::TakeAllA,
            Kind::Normal,
        ));
        left.push(btn(
            "all-b",
            if level == 0 { tr::TAKE_B.get() } else { "B" },
            MergeCmd::TakeAllB,
            Kind::Normal,
        ));
        left.push(btn(
            "reset",
            tr::RESET_ALL.get(),
            MergeCmd::Reset,
            Kind::Normal,
        ));
        left.push(Item::Separator);
        left.push(btn(
            "base",
            tr::BASE.get(),
            MergeCmd::ToggleBase,
            if input.base_on {
                Kind::Toggled
            } else {
                Kind::Normal
            },
        ));
        left.push(btn(
            "full",
            tr::FULL_FILE.get(),
            MergeCmd::ToggleFullFile,
            if input.full_file {
                Kind::Toggled
            } else {
                Kind::Normal
            },
        ));
        if input.ai {
            left.push(btn(
                "ai",
                &format!("\u{2726} {}", tr::AI_SUGGEST.get()),
                MergeCmd::AiSuggest,
                Kind::Ai,
            ));
        }
    } else {
        left.push(Item::Button {
            id: "more",
            label: "\u{2026}".to_string(),
            act: Act::More,
            kind: Kind::Normal,
        });
    }
    let mut right = Vec::new();
    if level <= 1 {
        right.push(btn("save", tr::SAVE.get(), MergeCmd::Save, Kind::Normal));
    }
    right.push(btn(
        "save-resolve",
        &match level {
            0 => tr::SAVE_RESOLVE_LONG.get().to_string(),
            1 | 2 => tr::SAVE_RESOLVE.get().to_string(),
            _ => format!("\u{2713} {}", tr::SAVE_SHORT.get()),
        },
        MergeCmd::SaveResolve,
        Kind::Primary,
    ));
    right.push(btn("close", "\u{2715}", MergeCmd::Close, Kind::Plain));
    Plan { left, right }
}

fn plan_width(items: &[Item]) -> usize {
    let mut w = 0;
    let mut prev_button = false;
    for it in items {
        let is_button = matches!(it, Item::Button { .. });
        if prev_button && is_button {
            w += GAP;
        }
        w += it.width();
        prev_button = is_button;
    }
    w
}

/// The first level whose two groups fit in `width` cells (the last one when none does).
pub fn for_width(width: usize, input: &Input) -> Plan {
    let mut plan = at(3, input);
    for level in 0..=3 {
        let p = at(level, input);
        let need = 1 + plan_width(&p.left) + 2 + plan_width(&p.right) + 1;
        let fits = need <= width;
        plan = p;
        if fits {
            break;
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(ai: bool) -> Input {
        Input {
            counter_long: "Conflict 2 / 5 \u{b7} 3 left".into(),
            counter_short: "2/5".into(),
            base_on: false,
            full_file: false,
            ai,
        }
    }

    fn ids(items: &[Item]) -> Vec<&'static str> {
        items
            .iter()
            .filter_map(|i| match i {
                Item::Button { id, .. } => Some(*id),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_levels_drop_buttons_as_the_room_shrinks() {
        let wide = for_width(400, &input(true));
        assert_eq!(
            ids(&wide.left),
            [
                "prev-conflict",
                "next-conflict",
                "all-a",
                "all-b",
                "reset",
                "base",
                "full",
                "ai"
            ]
        );
        assert_eq!(ids(&wide.right), ["save", "save-resolve", "close"]);
        let narrow = for_width(60, &input(true));
        assert_eq!(
            ids(&narrow.left),
            ["prev-conflict", "next-conflict", "more"]
        );
        assert_eq!(ids(&narrow.right), ["save-resolve", "close"]);
        assert!(!for_width(400, &input(false))
            .left
            .iter()
            .any(|i| matches!(i, Item::Button { id: "ai", .. })));
    }
}
