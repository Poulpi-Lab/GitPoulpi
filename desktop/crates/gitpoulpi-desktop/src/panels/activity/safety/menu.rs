//! The row menu of the undo-safety panel, as the terminal UI's (`safety_panel::input::open_menu`): `.`, the
//! menu key or Shift+F10 open it on the selected row, a right-click on a row selects it and opens it under
//! the pointer. It lists the actions of the selected row in the button row's order, labelled as the terminal
//! UI's menu (`act_label_static`); each one runs as its `Safety: ...` palette command.

use gitpoulpi_app::palette::vocab::safety_cmd::SafetyCmd;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_i18n::msg::undo_safety as m;
use gpui_kit::{AppContext as _, Context, Entity, Pixels, Point, Window};

use super::SafetyView;
use crate::commands::catalog::Command;
use crate::panels::activity::safety_model::{Act, Tab};
use crate::panels::log::menu::CommitMenu;
use crate::panels::log::menu_items::{Item, Kind};

/// The words of `act` in the menu (the terminal UI's `act_label_static`).
pub fn menu_label(act: Act) -> &'static str {
    match act {
        Act::UndoTo => m::BTN_UNDO_TO.get(),
        Act::RedoTo => m::BTN_REDO_TO.get(),
        Act::UndoSequence => m::BTN_UNDO_SEQUENCE.get(),
        Act::RestoreOnly => m::BTN_RESTORE_ONLY.get(),
        Act::Offer => m::MENU_OFFER.get(),
        Act::ShowInLog => m::BTN_SHOW_IN_LOG.get(),
        Act::CreateBranch => m::BTN_CREATE_BRANCH.get(),
        Act::RestoreRef => m::MENU_RESTORE_REF.get(),
        Act::CherryPick => m::BTN_CHERRY_PICK.get(),
        Act::CreateTag => m::BTN_CREATE_TAG.get(),
        Act::ApplyToWorktree => m::BTN_APPLY.get(),
        Act::SaveAsStash => m::BTN_STASH.get(),
        Act::LoadMore => m::BTN_LOAD_MORE.get(),
    }
}

/// The palette command that runs `act` in view `tab`.
fn command_of(tab: Tab, act: Act) -> SafetyCmd {
    let lost = tab == Tab::Lost;
    match act {
        Act::UndoTo => SafetyCmd::UndoTo,
        Act::RedoTo => SafetyCmd::RedoTo,
        Act::UndoSequence => SafetyCmd::UndoSequence,
        Act::RestoreOnly => SafetyCmd::RestoreOnly,
        Act::Offer => SafetyCmd::Offer,
        Act::ShowInLog => SafetyCmd::ReflogShow,
        Act::RestoreRef => SafetyCmd::ReflogRestore,
        Act::LoadMore => SafetyCmd::ReflogMore,
        Act::CherryPick => SafetyCmd::LostPick,
        Act::CreateBranch if lost => SafetyCmd::LostBranch,
        Act::CreateBranch => SafetyCmd::ReflogBranch,
        Act::CreateTag if lost => SafetyCmd::LostTag,
        Act::CreateTag => SafetyCmd::ReflogTag,
        Act::ApplyToWorktree if lost => SafetyCmd::LostApply,
        Act::ApplyToWorktree => SafetyCmd::ReflogApply,
        Act::SaveAsStash if lost => SafetyCmd::LostStash,
        Act::SaveAsStash => SafetyCmd::ReflogStash,
    }
}

impl SafetyView {
    /// The open row menu, if any.
    pub fn row_menu(&self) -> Option<&Entity<CommitMenu>> {
        self.menu.as_ref()
    }

    /// Opens the row menu of the selected row at `at` (the pointer), or beside the row when the keyboard
    /// asked. Nothing opens when the row has no action (a heading, an empty view).
    pub fn open_row_menu(
        &mut self,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let acts = self.actions();
        if acts.is_empty() {
            return;
        }
        let tab = self.tab;
        let items: Vec<Item> = acts
            .into_iter()
            .map(|act| Item {
                label: menu_label(act).to_string(),
                kind: Kind::Run(Command::Palette(PaletteCommand::Safety(command_of(
                    tab, act,
                )))),
                danger: false,
                disabled: None,
                shortcut: String::new(),
                glyph: None,
            })
            .collect();
        let at = at.unwrap_or_else(|| self.selected_row_anchor());
        let back_to = self.focus.clone();
        let menu = cx.new(|cx| CommitMenu::new(String::new(), items, at, back_to, window, cx));
        self._menu_sub = Some(cx.subscribe(
            &menu,
            |this, _, _: &crate::panels::log::menu::Closed, cx| {
                this.menu = None;
                this._menu_sub = None;
                cx.notify();
            },
        ));
        self.menu = Some(menu);
        cx.notify();
    }

    /// Beside the selected row: four cells in from the list's left edge, on the row (the terminal UI's
    /// `(list x + 4, row y)`).
    fn selected_row_anchor(&self) -> Point<Pixels> {
        let handle = self.scroll.0.borrow();
        let b = handle.base_handle.bounds();
        let offset = handle.base_handle.offset().y;
        let ix = match self.tab {
            Tab::History => self.history.selected,
            Tab::Reflog => self.reflog.cursor.selected,
            Tab::Lost => self.lost.cursor.selected,
        };
        let row = crate::zoom::scale(super::super::safety_render::ROW_H);
        let y = b.origin.y + offset + gpui_kit::px(row * (ix as f32 + 1.0));
        let y = y.clamp(b.origin.y, (b.origin.y + b.size.height).max(b.origin.y));
        gpui_kit::point(b.origin.x + crate::zoom::zpx(32.0), y)
    }
}
