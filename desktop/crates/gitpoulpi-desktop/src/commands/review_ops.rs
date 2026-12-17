//! The review's commands: which registry ids the desktop implements as a [`ReviewOp`] and how one is run.
//! Following `hosting_ops.rs`: the palette's `Review:` rows map to an op here, `ops.rs` carries one
//! dispatch line per direction and `exec.rs` one line to run it. They act on the review that is on screen
//! (the window's, or the one the Radar tab shows); with none open the palette's availability says so.
//!
//! The Commits page, the way back to a comment, the Gerrit submit / abandon and the encoding row run too
//! (`panels/review/extra.rs`). The ✦ rows (draft, use, edit text, summary, discard) run
//! only in a build with the `ai` feature.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::review::ReviewCmd;
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Entity, Window};

use crate::app::workspace_of;
use crate::panels::review::ReviewView;

/// What the review does for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewOp {
    Cmd(ReviewCmd),
}

/// The op of a key action: the review's keys are its own context's, no registry action maps here.
pub fn for_action(_: Action) -> Option<ReviewOp> {
    None
}

/// The op of a palette command, if the desktop implements it as a review op.
pub fn for_palette(command: PaletteCommand) -> Option<ReviewOp> {
    match command {
        PaletteCommand::Review(c) if ReviewView::implements(c) => Some(ReviewOp::Cmd(c)),
        _ => None,
    }
}

/// The review the Radar tab shows, while it is on screen.
pub fn hosted_review(cx: &App) -> Option<Entity<ReviewView>> {
    super::radar_ops::showing_view(cx)?
        .read(cx)
        .review()
        .cloned()
}

/// Runs `op` on the open review.
pub fn run(op: ReviewOp, window: &mut Window, cx: &mut App) {
    let ReviewOp::Cmd(cmd) = op;
    if let Some(view) = hosted_review(cx) {
        view.update(cx, |v, cx| {
            v.run_cmd(cmd, window, cx);
        });
        return;
    }
    match workspace_of(cx) {
        Some(ws) => ws.update(cx, |ws, cx| ws.run_review_cmd(cmd, window, cx)),
        None => super::status::set(cx, gitpoulpi_i18n::msg::review_view::WHY_NO_VIEW.get()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_the_view_runs_map_to_ops_and_the_rest_do_not() {
        assert_eq!(
            for_palette(PaletteCommand::Review(ReviewCmd::FinishReview)),
            Some(ReviewOp::Cmd(ReviewCmd::FinishReview))
        );
        assert_eq!(
            for_palette(PaletteCommand::Review(ReviewCmd::TabCommits)),
            Some(ReviewOp::Cmd(ReviewCmd::TabCommits))
        );
        assert_eq!(
            for_palette(PaletteCommand::Review(ReviewCmd::SubmitChange)),
            Some(ReviewOp::Cmd(ReviewCmd::SubmitChange))
        );
        assert_eq!(
            for_palette(PaletteCommand::Review(ReviewCmd::PickPatchSet)),
            Some(ReviewOp::Cmd(ReviewCmd::PickPatchSet))
        );
    }
}
