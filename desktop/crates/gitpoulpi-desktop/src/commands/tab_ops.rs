//! The tab, Home and "open a repository" commands: which registry ids the desktop implements as a
//! [`TabOp`] and how one is run. Following `refs_ops.rs`: the ids map to an op here, `ops.rs` carries one
//! dispatch line per direction and `exec.rs` one line to run it. The work is the window shell's
//! (`app/tabs`) and the Home view's (`panels/home`), the same code a tab click, a menu row, a button and a
//! key reach.
//!
//! On the Home tab the repository the commands act on is the selected row, on a repository tab it is the
//! tab itself. A Home command run from a repository tab brings the Home up first.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::repo_menu::RepoMenuAction;
use gitpoulpi_app::palette::{palette_entry, ManagementCommand, PaletteCommand};
use gpui_kit::{App, Window};

use crate::app::tabs::model::{CloseKind, Which};
use crate::app::tabs::shell_of;
use crate::panels::home::HomeOp;
use crate::panels::workspaces::WsOp;

/// What a tab, Home or open command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabOp {
    /// Show the Home tab (`Ctrl+O`).
    Home,
    /// A fresh Home with the search ready (`Alt+T`, the `+`).
    NewTab,
    /// `Tab: New...`: the `+` menu (New tab, Radar, Workspaces).
    NewMenu,
    /// The menu of the current tab (`Ctrl+T`).
    TabMenu,
    /// One row of the tab menu, on the current tab.
    Menu(RepoMenuAction),
    /// The popup of "Open in" entries for the current tab (`Alt+O`).
    OpenInPopup,
    /// The first "Open in" entry on the current tab (`Ctrl+Alt+O`).
    OpenInDefault,
    CloseTab,
    /// The next (`true`) or previous tab.
    Cycle(bool),
    /// Move the current tab right (`true`) or left.
    Move(bool),
    /// The searchable list of the open tabs (`t`).
    SelectTab,
    /// "Open a repository": a typed path with completion, and the folder chooser.
    Browse,
    Clone,
    Init,
    /// A command of the Home list (the selected row, search, folding).
    HomeList(HomeOp),
}

/// The op of a key action, if the desktop implements it as a tab op.
pub fn for_action(action: Action) -> Option<TabOp> {
    Some(match action {
        Action::GlobalHome => TabOp::Home,
        Action::GlobalNewTab => TabOp::NewTab,
        Action::GlobalTabMenu => TabOp::TabMenu,
        Action::TabOpenInPopup => TabOp::OpenInPopup,
        Action::TabOpenInDefault => TabOp::OpenInDefault,
        Action::GlobalCloseTab => TabOp::CloseTab,
        Action::GlobalNextTab => TabOp::Cycle(true),
        Action::GlobalPrevTab => TabOp::Cycle(false),
        Action::GlobalSelectTab | Action::NavSelectTab => TabOp::SelectTab,
        Action::GlobalClone | Action::HomeClone => TabOp::Clone,
        Action::HomeBrowse => TabOp::Browse,
        Action::HomeInit => TabOp::Init,
        Action::HomeFavorite => TabOp::HomeList(HomeOp::ToggleFavorite),
        Action::HomeCloseRepo => TabOp::HomeList(HomeOp::CloseOrRemove),
        Action::HomeCopyPath => TabOp::HomeList(HomeOp::CopyPath),
        Action::HomeOpenIn => TabOp::HomeList(HomeOp::OpenIn),
        Action::HomeCollapseAll => TabOp::HomeList(HomeOp::CollapseAll),
        Action::HomeExpandAll => TabOp::HomeList(HomeOp::ExpandAll),
        Action::HomeSearch => TabOp::HomeList(HomeOp::Search),
        // A palette command bound to a key of its own.
        Action::Palette(_) => return palette_entry(action).and_then(|e| for_palette(e.command)),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a tab op.
pub fn for_palette(command: PaletteCommand) -> Option<TabOp> {
    use PaletteCommand as C;
    Some(match command {
        C::OpenRepository => TabOp::Home,
        C::NewTab => TabOp::NewTab,
        C::OpenNewMenu => TabOp::NewMenu,
        C::OpenTabMenu => TabOp::TabMenu,
        C::TabMenu(act) => TabOp::Menu(act),
        C::TabOpenIn => TabOp::OpenInPopup,
        C::TabOpenInDefault => TabOp::OpenInDefault,
        C::CloseRepositoryTab => TabOp::CloseTab,
        C::CycleRepositoryTab(forward) => TabOp::Cycle(forward),
        C::MoveRepositoryTab(forward) => TabOp::Move(forward),
        C::SelectTab => TabOp::SelectTab,
        C::BrowseRepository => TabOp::Browse,
        C::CloneRepository => TabOp::Clone,
        C::CreateRepository => TabOp::Init,
        C::Management(m) => TabOp::HomeList(match m {
            ManagementCommand::OpenSelected => HomeOp::OpenSelected,
            ManagementCommand::ToggleSelectedFavorite => HomeOp::ToggleFavorite,
            ManagementCommand::CloseOrRemoveSelected => HomeOp::CloseOrRemove,
            ManagementCommand::SelectedMenu => HomeOp::Menu,
            ManagementCommand::CopySelectedPath => HomeOp::CopyPath,
            ManagementCommand::OpenSelectedIn => HomeOp::OpenIn,
            ManagementCommand::Search => HomeOp::Search,
            ManagementCommand::CollapseAll => HomeOp::CollapseAll,
            ManagementCommand::ExpandAll => HomeOp::ExpandAll,
            ManagementCommand::CloseAllTabs => HomeOp::CloseAllTabs,
            ManagementCommand::RemoveAllRecent => HomeOp::RemoveAllRecent,
            ManagementCommand::RemoveSelectedFromList => HomeOp::RemoveFromList,
        }),
        _ => return None,
    })
}

/// Runs a tab op on the window's shell.
pub fn run(op: TabOp, window: &mut Window, cx: &mut App) {
    let Some(shell) = shell_of(cx) else {
        return;
    };
    shell.update(cx, |s, cx| match op {
        TabOp::Home => s.activate(Which::Home, window, cx),
        TabOp::NewTab => s.new_tab(window, cx),
        TabOp::NewMenu => {
            let at = window.mouse_position();
            s.open_new_menu(at, window, cx)
        }
        TabOp::TabMenu => s.open_current_tab_menu(window, cx),
        TabOp::Menu(act) => match s.active_path().or_else(|| s.selected_home_path(cx)) {
            Some(path) => s.run_menu_action(act, path, window, cx),
            None => s.say_no_tab(cx),
        },
        TabOp::OpenInPopup => s.open_in_popup(window, cx),
        TabOp::OpenInDefault => match s.active_path().or_else(|| s.selected_home_path(cx)) {
            Some(path) => s.open_in_default_entry(&path, cx),
            None => s.say_no_tab(cx),
        },
        // A repository tab asks first; the tabs that are no repository close as their cross does, with no
        // question (the terminal UI's `Ctrl+W` on them). The fixed Home tab says it stays.
        TabOp::CloseTab => match s.active_tab() {
            Which::Repo(i) => s.close_kind(CloseKind::This, i, window, cx),
            Which::Radar => s.close_radar(window, cx),
            Which::Workspaces => s.close_workspaces(window, cx),
            Which::Notes => s.close_notes(window, cx),
            Which::Home if s.new_tab_open() => s.close_new_tab(window, cx),
            Which::Home => s.say_no_tab(cx),
        },
        TabOp::Cycle(forward) => s.cycle(forward, window, cx),
        TabOp::Move(forward) => s.move_current(forward, window, cx),
        TabOp::SelectTab => {
            s.pick_tab(window, cx);
        }
        TabOp::Browse => s.browse(window, cx),
        TabOp::Clone => s.clone_dialog(window, cx),
        TabOp::Init => s.init_dialog(window, cx),
        // The same Home commands on the Workspaces tab act on its rows; the ones it has no row form of
        // (favourite, the Home's own list keys) act on the Home tab, which comes to the front.
        TabOp::HomeList(h) if workspaces_op(s, h).is_some() => {
            if let (Some(op), Some(view)) = (workspaces_op(s, h), s.workspaces().cloned()) {
                view.update(cx, |v, cx| v.run(op, window, cx))
            }
        }
        TabOp::HomeList(h) => {
            if s.active_tab() != Which::Home {
                s.activate(Which::Home, window, cx);
            }
            s.home().update(cx, |home, cx| home.run(h, window, cx));
        }
    });
}

/// The Workspaces row command a Home list command stands for while the Workspaces tab is on screen (and
/// its view exists).
fn workspaces_op(s: &crate::app::tabs::Shell, h: HomeOp) -> Option<WsOp> {
    if s.active_tab() != Which::Workspaces || s.workspaces().is_none() {
        return None;
    }
    match h {
        HomeOp::OpenSelected => Some(WsOp::OpenSelected),
        HomeOp::CloseOrRemove | HomeOp::RemoveFromList => Some(WsOp::CloseOrRemove),
        HomeOp::Menu => Some(WsOp::Menu),
        HomeOp::CollapseAll => Some(WsOp::CollapseAll),
        HomeOp::ExpandAll => Some(WsOp::ExpandAll),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_keys_and_their_palette_twins_agree() {
        assert_eq!(for_action(Action::GlobalNextTab), Some(TabOp::Cycle(true)));
        assert_eq!(
            for_palette(PaletteCommand::CycleRepositoryTab(true)),
            Some(TabOp::Cycle(true))
        );
        assert_eq!(for_action(Action::GlobalCloseTab), Some(TabOp::CloseTab));
        assert_eq!(
            for_palette(PaletteCommand::CloseRepositoryTab),
            Some(TabOp::CloseTab)
        );
        assert_eq!(for_action(Action::GlobalNewTab), Some(TabOp::NewTab));
        assert_eq!(for_palette(PaletteCommand::NewTab), Some(TabOp::NewTab));
        assert_eq!(for_action(Action::GlobalQuit), None);
    }

    #[test]
    fn every_management_command_maps() {
        for m in [
            ManagementCommand::OpenSelected,
            ManagementCommand::ToggleSelectedFavorite,
            ManagementCommand::CloseOrRemoveSelected,
            ManagementCommand::SelectedMenu,
            ManagementCommand::CopySelectedPath,
            ManagementCommand::OpenSelectedIn,
            ManagementCommand::Search,
            ManagementCommand::CollapseAll,
            ManagementCommand::ExpandAll,
            ManagementCommand::CloseAllTabs,
            ManagementCommand::RemoveAllRecent,
            ManagementCommand::RemoveSelectedFromList,
        ] {
            assert!(for_palette(PaletteCommand::Management(m)).is_some());
        }
    }
}
