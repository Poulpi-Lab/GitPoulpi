//! The Radar's commands: which registry ids the desktop implements as a [`RadarOp`] and how one is run.
//! Following `tab_ops.rs`: the ids map to an op here, `ops.rs` carries one dispatch line per direction and
//! `exec.rs` one line to run it. `Alt+R` (`global.radar`) and `Radar: Open` open the tab; every other
//! command acts on the Radar tab while it is on screen, with the palette's availability reasons saying
//! when it is not.
//!
//! Not implemented yet (they stay "to do" in the parity table): the sizing of the list's columns, and the
//! actions that need the repository's own window (check out, worktree, show, start work, the metadata
//! pickers) and the clone of a request's repository (so the review that clones first).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::radar::{Act, RadarCommand};
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Entity, Window};

use crate::app::tabs::model::Which;
use crate::app::tabs::shell_of;
use crate::commands::status;
use crate::panels::radar::RadarView;

/// What the Radar does for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadarOp {
    /// Show the Radar tab (`Alt+R`).
    Open,
    /// A command of the open Radar.
    Command(RadarCommand),
}

/// Whether the desktop runs `act` (the row menu grays the others).
pub fn act_implemented(act: Act) -> bool {
    matches!(
        act,
        Act::OpenBrowser
            | Act::OpenRepo
            | Act::Checkout
            | Act::Worktree
            | Act::Show
            | Act::StartWork
            | Act::CloneRepo
            | Act::CloneReview
            | Act::Pin
            | Act::Snooze
            | Act::Unsnooze
            | Act::Link
            | Act::Reconnect
            | Act::Review
            | Act::ReviewApi
            | Act::Conversation
            | Act::Merge
            | Act::CloseItem
            | Act::Ready
            | Act::TurnOn
            | Act::EditAssignees
            | Act::EditReviewers
            | Act::EditLabels
            | Act::SetMilestone
    )
}

/// Whether the desktop runs the Radar command.
fn command_implemented(command: RadarCommand) -> bool {
    match command {
        RadarCommand::Act(act) => act_implemented(act),
        _ => true,
    }
}

/// The op of a key action, if the desktop implements it as a Radar op.
pub fn for_action(action: Action) -> Option<RadarOp> {
    match action {
        Action::GlobalRadar => Some(RadarOp::Open),
        _ => None,
    }
}

/// The op of a palette command, if the desktop implements it as a Radar op.
pub fn for_palette(command: PaletteCommand) -> Option<RadarOp> {
    match command {
        PaletteCommand::Radar(RadarCommand::Open) => Some(RadarOp::Open),
        PaletteCommand::Radar(c) if command_implemented(c) => Some(RadarOp::Command(c)),
        _ => None,
    }
}

/// The Radar view while it is the tab on screen (the review commands reach the review it shows).
pub(super) fn showing_view(cx: &App) -> Option<Entity<RadarView>> {
    showing(cx)
}

/// The Radar view while it is the tab on screen.
fn showing(cx: &App) -> Option<Entity<RadarView>> {
    let shell = shell_of(cx)?;
    let s = shell.read(cx);
    (s.active_tab() == Which::Radar)
        .then(|| s.radar().cloned())
        .flatten()
}

/// The conversation the Radar tab shows, while it is on screen.
pub fn hosted_item(cx: &App) -> Option<Entity<crate::panels::item::ItemView>> {
    showing(cx)?.read(cx).item().cloned()
}

/// The review the Radar tab shows, while it is on screen.
pub fn hosted_review(cx: &App) -> Option<Entity<crate::panels::review::ReviewView>> {
    showing(cx)?.read(cx).review().cloned()
}

/// Whether the Radar is the tab on screen (the window's Refresh reloads it).
pub fn radar_showing(cx: &App) -> bool {
    showing(cx).is_some()
}

/// Runs a Radar op.
pub fn run(op: RadarOp, window: &mut Window, cx: &mut App) {
    match op {
        RadarOp::Open => {
            let Some(shell) = shell_of(cx) else { return };
            shell.update(cx, |s, cx| s.open_radar(window, cx));
        }
        RadarOp::Command(RadarCommand::CloseTab) => {
            let Some(shell) = shell_of(cx) else { return };
            shell.update(cx, |s, cx| s.close_radar(window, cx));
        }
        RadarOp::Command(command) => match showing(cx) {
            Some(view) => view.update(cx, |v, cx| v.command(command, window, cx)),
            None => status::set(cx, gitpoulpi_i18n::msg::palette::WHY_RADAR_CLOSED.get()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_and_palette_rows_of_the_radar_map_to_ops() {
        assert_eq!(for_action(Action::GlobalRadar), Some(RadarOp::Open));
        assert_eq!(
            for_palette(PaletteCommand::Radar(RadarCommand::Open)),
            Some(RadarOp::Open)
        );
        assert_eq!(
            for_palette(PaletteCommand::Radar(RadarCommand::Refresh)),
            Some(RadarOp::Command(RadarCommand::Refresh))
        );
        assert_eq!(
            for_palette(PaletteCommand::Radar(RadarCommand::Act(Act::CloneReview))),
            Some(RadarOp::Command(RadarCommand::Act(Act::CloneReview)))
        );
        assert!(act_implemented(Act::Merge) && act_implemented(Act::Worktree));
    }
}
