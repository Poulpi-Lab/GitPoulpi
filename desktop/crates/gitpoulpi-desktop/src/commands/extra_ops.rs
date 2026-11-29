//! The palette commands that open a window or dialog of their own and need no module of theirs:
//! Sparse Checkout (Settings' page), Change Profile, Licenses and Credits, Review security check. The ids
//! map to an [`ExtraOp`] here; each one runs on the window it was started from.

use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_app::settings::Page;
use gpui_kit::{App, Window};

/// What one of these commands does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtraOp {
    /// `Repository: Sparse Checkout...`: Settings on the sparse checkout page of the repository.
    SparseCheckout,
    /// `Repository: Change Profile...`.
    ChangeProfile,
    /// `Help: Licenses and Credits`.
    Licenses,
    /// `Integrations: Review security check`.
    TrustReview,
}

/// The op of a palette command, if it is one of these.
pub fn for_palette(command: PaletteCommand) -> Option<ExtraOp> {
    Some(match command {
        PaletteCommand::SparseCheckout => ExtraOp::SparseCheckout,
        PaletteCommand::ChangeProfile => ExtraOp::ChangeProfile,
        PaletteCommand::AboutLicenses => ExtraOp::Licenses,
        PaletteCommand::TrustReview => ExtraOp::TrustReview,
        _ => return None,
    })
}

/// Runs `op`.
pub fn run(op: ExtraOp, window: &mut Window, cx: &mut App) {
    match op {
        ExtraOp::SparseCheckout => {
            crate::settings::open(Some(Page::SparseCheckout), window, cx);
        }
        ExtraOp::ChangeProfile => crate::profile::change(window, cx),
        ExtraOp::Licenses => {
            crate::licenses::open(window, cx);
        }
        ExtraOp::TrustReview => crate::trust_review::review(window, cx),
    }
}
