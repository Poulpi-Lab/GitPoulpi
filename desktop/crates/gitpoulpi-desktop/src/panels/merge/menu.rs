//! The context menu of a conflict: a right click on its header or on one of its lines opens the terminal
//! UI's rows (take A / B / A then B / B then A / nothing, unpick, edit in the Output), acting on that
//! conflict.

use gitpoulpi_app::palette::vocab::merge_view::MergeCmd;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_i18n::msg::merge as tr;
use gpui_kit::{AppContext as _, Context, Pixels, Point, Window};

use super::MergePanel;
use crate::commands::Command;
use crate::panels::log::menu::{Closed, CommitMenu};
use crate::panels::log::menu_items::{Item, Kind};

/// The AI suggestion row of both menus, with the AI on (the terminal UI marks it with the spark).
#[cfg(feature = "ai")]
fn ai_row(row: &dyn Fn(&str, MergeCmd) -> Item) -> Option<Item> {
    crate::ai::enabled().then(|| {
        row(
            &format!("\u{2726} {}", tr::MENU_AI_SUGGEST.get()),
            MergeCmd::AiSuggest,
        )
    })
}

#[cfg(not(feature = "ai"))]
fn ai_row(_: &dyn Fn(&str, MergeCmd) -> Item) -> Option<Item> {
    None
}

impl MergePanel {
    /// Opens the menu of conflict `c` at `at`: the view goes to that conflict first, so the rows act on it.
    pub fn open_chunk_menu(
        &mut self,
        c: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.is_outside() || c >= self.model.conflict_count() {
            return;
        }
        self.model_go_to(c);
        let row = |label: &str, cmd: MergeCmd| Item {
            label: label.to_string(),
            kind: Kind::Run(Command::Palette(PaletteCommand::Merge(cmd))),
            danger: false,
            disabled: None,
            shortcut: String::new(),
            glyph: None,
        };
        let mut items = vec![
            row(tr::MENU_TAKE_A.get(), MergeCmd::TakeA),
            row(tr::MENU_TAKE_B.get(), MergeCmd::TakeB),
            row(tr::MENU_A_THEN_B.get(), MergeCmd::TakeBoth),
            row(tr::MENU_B_THEN_A.get(), MergeCmd::TakeBothReversed),
            row(tr::MENU_NONE.get(), MergeCmd::Clear),
            row(tr::MENU_UNPICK.get(), MergeCmd::Unpick),
            row(tr::MENU_EDIT.get(), MergeCmd::EditInOutput),
        ];
        items.extend(ai_row(&row));
        self.show_menu(tr::conflict_n(c as u64 + 1), items, at, window, cx);
    }

    /// The `...` menu of the narrow header: what no longer fits beside the counter (the terminal UI's rows).
    pub fn open_more_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let row = |label: &str, cmd: MergeCmd| Item {
            label: label.to_string(),
            kind: Kind::Run(Command::Palette(PaletteCommand::Merge(cmd))),
            danger: false,
            disabled: None,
            shortcut: String::new(),
            glyph: None,
        };
        let mut items = vec![
            row(tr::MENU_TAKE_ALL_A.get(), MergeCmd::TakeAllA),
            row(tr::MENU_TAKE_ALL_B.get(), MergeCmd::TakeAllB),
            row(tr::MENU_BASE.get(), MergeCmd::ToggleBase),
            row(tr::MENU_FULL_FILE.get(), MergeCmd::ToggleFullFile),
            row(tr::MENU_RESET.get(), MergeCmd::Reset),
            row(tr::MENU_USE_A_FILE.get(), MergeCmd::UseFileA),
            row(tr::MENU_USE_B_FILE.get(), MergeCmd::UseFileB),
        ];
        items.extend(ai_row(&row));
        self.show_menu(String::new(), items, at, window, cx);
    }

    fn show_menu(
        &mut self,
        title: String,
        items: Vec<Item>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let back_to = self.sides_focus.clone();
        let menu = cx.new(|cx| CommitMenu::new(title, items, at, back_to, window, cx));
        self._menu_sub = Some(cx.subscribe(&menu, |this, _, _: &Closed, cx| {
            this.menu = None;
            this._menu_sub = None;
            cx.notify();
        }));
        self.menu = Some(menu);
        cx.notify();
    }

    /// The labels of the open menu's rows (tests).
    pub fn menu_labels(&self, cx: &gpui_kit::App) -> Option<Vec<String>> {
        self.menu.as_ref().map(|m| m.read(cx).labels())
    }
}
