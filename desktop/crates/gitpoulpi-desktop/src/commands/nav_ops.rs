//! The `Ctrl+N` commands that are not about focus or theme: the About window, the Update panel, the graph
//! row tints and the keys that size things (the Refs and right panes, the Refs sections, the commit
//! message block). The ids map to a [`NavOp`] here; the work is the window's (`app/workspace/nav.rs`),
//! the Refs panel's (`panels/refs/size.rs`) and the right pane's (`panels/right/message.rs`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::pane_layout::PaneResize;
use gitpoulpi_app::palette::vocab::updates::UpdatesCommand;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_config::GraphLaneBackground;
use gpui_kit::{App, Window};

use super::exec::with_workspace;
use super::status;
use crate::app::{SidePane, PANE_STEP};
use crate::prefs::PrefsStore;

/// What a navigation command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavOp {
    About,
    /// An `Updates:` command (the panel, the release notes, the check, the self-update...).
    Updates(UpdatesCommand),
    /// Row tints in the graph: off, or the lane colour behind each row.
    ToggleTints,
    /// A row more or fewer for the active Refs section.
    Section(i32),
    ResetSections,
    /// A row more or fewer for the commit message block.
    Message(i32),
    ResetMessage,
    /// The message block scrolled by rows, negative up.
    ScrollMessage(i32),
    /// A notch of a side pane's width, `true` for wider.
    Pane(SidePane, bool),
    /// Every size the user dragged or keyed back to its default.
    ResetLayout,
}

/// The op of a key action, if the desktop implements it as a navigation op.
pub fn for_action(action: Action) -> Option<NavOp> {
    Some(match action {
        Action::NavOpenAbout => NavOp::About,
        Action::NavShowUpdates => NavOp::Updates(UpdatesCommand::ShowPanel),
        Action::NavToggleGraphRowTints => NavOp::ToggleTints,
        Action::NavGrowSection => NavOp::Section(1),
        Action::NavShrinkSection => NavOp::Section(-1),
        Action::NavGrowMessage => NavOp::Message(1),
        Action::NavShrinkMessage => NavOp::Message(-1),
        Action::NavRefsWider => NavOp::Pane(SidePane::Refs, true),
        Action::NavRefsNarrower => NavOp::Pane(SidePane::Refs, false),
        Action::NavStatusWider => NavOp::Pane(SidePane::Status, true),
        Action::NavStatusNarrower => NavOp::Pane(SidePane::Status, false),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a navigation op.
pub fn for_palette(command: PaletteCommand) -> Option<NavOp> {
    use PaletteCommand as C;
    Some(match command {
        C::AboutGitPoulpi => NavOp::About,
        C::Updates(command) => NavOp::Updates(command),
        C::ToggleGraphRowTints => NavOp::ToggleTints,
        C::GrowRefsSection => NavOp::Section(1),
        C::ShrinkRefsSection => NavOp::Section(-1),
        C::ResetRefsSectionSizes => NavOp::ResetSections,
        C::GrowCommitMessage => NavOp::Message(1),
        C::ShrinkCommitMessage => NavOp::Message(-1),
        C::ResetCommitMessageSize => NavOp::ResetMessage,
        C::ScrollCommitMessageDown => NavOp::ScrollMessage(3),
        C::ScrollCommitMessageUp => NavOp::ScrollMessage(-3),
        C::ResetLayout => NavOp::ResetLayout,
        C::ResizePane(PaneResize::RefsWider) => NavOp::Pane(SidePane::Refs, true),
        C::ResizePane(PaneResize::RefsNarrower) => NavOp::Pane(SidePane::Refs, false),
        C::ResizePane(PaneResize::StatusWider) => NavOp::Pane(SidePane::Status, true),
        C::ResizePane(PaneResize::StatusNarrower) => NavOp::Pane(SidePane::Status, false),
        _ => return None,
    })
}

/// Flips the graph row tints between off and the lane-coloured row, and says which it is now.
pub fn toggle_tints(cx: &mut App) -> String {
    let now = PrefsStore::get(cx).ui().graph_lane_background;
    let next = if now == GraphLaneBackground::Off {
        GraphLaneBackground::RowTint
    } else {
        GraphLaneBackground::Off
    };
    match PrefsStore::set_setting(cx, "desktop.ui.graph_lane_background", next.as_str()) {
        Ok(()) => format!("ui.graph_lane_background = {}", next.as_str()),
        Err(why) => format!("ui.graph_lane_background: {why}"),
    }
}

/// Runs a navigation op.
pub fn run(op: NavOp, window: &mut Window, cx: &mut App) {
    match op {
        NavOp::About => crate::info::open_about(window, cx),
        NavOp::Updates(command) => crate::updates::run(command, window, cx),
        NavOp::ToggleTints => {
            let text = toggle_tints(cx);
            status::set(cx, text);
        }
        NavOp::Section(delta) => with_workspace(window, cx, move |ws, _, cx| {
            let text = ws.resize_refs_section(delta, cx);
            ws.say(text, cx);
        }),
        NavOp::ResetSections => with_workspace(window, cx, |ws, _, cx| {
            let text = ws.refs.update(cx, |r, cx| r.reset_section_sizes(cx));
            ws.say(text, cx);
        }),
        NavOp::Message(delta) => with_workspace(window, cx, move |ws, _, cx| {
            let text = ws.resize_commit_message(delta, cx);
            ws.say(text, cx);
        }),
        NavOp::ScrollMessage(rows) => with_workspace(window, cx, move |ws, _, cx| {
            let text = ws.right.update(cx, |r, cx| r.scroll_message(rows, cx));
            if !text.is_empty() {
                ws.say(text, cx);
            }
        }),
        NavOp::ResetMessage => with_workspace(window, cx, |ws, _, cx| {
            let text = ws.right.update(cx, |r, cx| r.reset_message(cx));
            ws.say(text, cx);
        }),
        NavOp::ResetLayout => with_workspace(window, cx, |ws, window, cx| {
            let text = ws.reset_layout(window, cx);
            ws.say(text, cx);
        }),
        NavOp::Pane(pane, wider) => with_workspace(window, cx, move |ws, window, cx| {
            let delta = if wider { PANE_STEP } else { -PANE_STEP };
            let text = ws.resize_side_pane(pane, delta, window, cx);
            ws.say(text, cx);
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_and_its_palette_twin_agree() {
        assert_eq!(
            for_action(Action::NavGrowSection),
            for_palette(PaletteCommand::GrowRefsSection)
        );
        assert_eq!(
            for_action(Action::NavRefsWider),
            for_palette(PaletteCommand::ResizePane(PaneResize::RefsWider))
        );
        assert_eq!(
            for_action(Action::NavOpenAbout),
            for_palette(PaletteCommand::AboutGitPoulpi)
        );
    }
}
