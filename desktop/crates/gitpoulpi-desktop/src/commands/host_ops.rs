//! The palette's way to the machine rows of Settings > Launcher and Agents & MCP: `Launcher: Create
//! Shortcut`, `Create Command Alias`, `Add to PATH`, `Become the Primary Installation`, `MCP: Suggest a
//! free port` and their removals. Each opens the page that holds the row and presses its button, so the
//! palette and the page do the same work (`settings::host_page`).

use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_app::settings::Page;
use gitpoulpi_config::desktop::Place;
use gitpoulpi_config::open_in::Os;
use gpui_kit::{App, Window};

use crate::settings::host_page as hp;

/// What a machine command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOp {
    /// Create the shortcut of the OS's first place, or the Desktop one.
    CreateShortcut {
        desktop: bool,
    },
    RemoveShortcuts,
    AliasCreate,
    AliasRemove,
    PathAdd,
    PathRemove,
    SuggestPort,
    BecomePrimary,
    FolderMenu {
        install: bool,
    },
    RemoveLegacy,
    ForgetGone,
}

/// The op of a palette command.
pub fn for_palette(command: PaletteCommand) -> Option<HostOp> {
    use PaletteCommand as C;
    Some(match command {
        C::LauncherCreate => HostOp::CreateShortcut { desktop: false },
        C::LauncherCreateDesktop => HostOp::CreateShortcut { desktop: true },
        C::LauncherRemove => HostOp::RemoveShortcuts,
        C::LauncherAliasCreate => HostOp::AliasCreate,
        C::LauncherAliasRemove => HostOp::AliasRemove,
        C::LauncherPathAdd => HostOp::PathAdd,
        C::LauncherPathRemove => HostOp::PathRemove,
        C::McpSuggestPort => HostOp::SuggestPort,
        C::LauncherBecomePrimary => HostOp::BecomePrimary,
        C::LauncherFolderMenuInstall => HostOp::FolderMenu { install: true },
        C::LauncherFolderMenuRemove => HostOp::FolderMenu { install: false },
        C::LauncherRemoveLegacy => HostOp::RemoveLegacy,
        C::LauncherForgetGone => HostOp::ForgetGone,
        _ => return None,
    })
}

fn place_name(place: Place, create: bool) -> &'static str {
    let i = match place {
        Place::Launcher => 0,
        Place::Desktop => 1,
        Place::StartMenu => 2,
    };
    if create {
        hp::CREATE[i]
    } else {
        hp::REMOVE[i]
    }
}

/// Runs `op`: the page opens on the row, then the button is pressed.
pub fn run(op: HostOp, window: &mut Window, cx: &mut App) {
    let page = if op == HostOp::SuggestPort {
        Page::AgentsMcp
    } else {
        Page::Launcher
    };
    let view = crate::settings::open(Some(page), window, cx);
    view.update(cx, |v, cx| {
        let places = Place::for_os(Os::current());
        match op {
            HostOp::CreateShortcut { desktop } => {
                let place = if desktop { Place::Desktop } else { places[0] };
                v.press_host(place_name(place, true), window, cx);
            }
            HostOp::RemoveShortcuts => {
                // One job takes every place away; a second press queues behind it.
                for place in places {
                    v.press_host(place_name(*place, false), window, cx);
                }
            }
            HostOp::AliasCreate => {
                v.press_host(hp::ALIAS_CREATE, window, cx);
            }
            HostOp::AliasRemove => {
                v.press_host(hp::ALIAS_REMOVE, window, cx);
            }
            HostOp::PathAdd => {
                v.press_host(hp::PATH_ADD, window, cx);
            }
            HostOp::PathRemove => {
                v.press_host(hp::PATH_REMOVE, window, cx);
            }
            HostOp::SuggestPort => {
                v.press_host(hp::MCP_SUGGEST, window, cx);
            }
            HostOp::BecomePrimary => v.set_primary(true, window, cx),
            HostOp::FolderMenu { install } => {
                v.press_host(
                    if install {
                        hp::FOLDER_INSTALL
                    } else {
                        hp::FOLDER_REMOVE
                    },
                    window,
                    cx,
                );
            }
            HostOp::RemoveLegacy => {
                v.press_host(hp::LEGACY_REMOVE, window, cx);
            }
            HostOp::ForgetGone => {
                v.press_host(hp::FORGET_GONE, window, cx);
            }
        }
    });
}
