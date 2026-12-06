//! The palette commands that open a window or dialog of their own and need no module of theirs:
//! Sparse Checkout (Settings' page), Change Profile, Licenses and Credits, Review security check, Open the
//! Agent, Show in File (the sensitive-files question) and Move File to Commit (the composer). The ids
//! map to an [`ExtraOp`] here; each one runs on the window it was started from.

use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_app::settings::Page;
use gpui_kit::{App, Window};

use super::status;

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
    /// `AI: Open the Agent...`: the default profile's agent, once, in a visible terminal.
    OpenAgent,
    /// `Sensitive Files: Show in File`.
    StageGuardShow,
    /// `Composer: Move File to Commit...`.
    ComposerMove,
}

/// The op of a palette command, if it is one of these.
pub fn for_palette(command: PaletteCommand) -> Option<ExtraOp> {
    Some(match command {
        PaletteCommand::SparseCheckout => ExtraOp::SparseCheckout,
        PaletteCommand::ChangeProfile => ExtraOp::ChangeProfile,
        PaletteCommand::AboutLicenses => ExtraOp::Licenses,
        PaletteCommand::TrustReview => ExtraOp::TrustReview,
        PaletteCommand::AiOpenAgent if cfg!(feature = "ai") => ExtraOp::OpenAgent,
        PaletteCommand::StageGuardShowInFile => ExtraOp::StageGuardShow,
        PaletteCommand::ComposerMoveFile if cfg!(feature = "ai") => ExtraOp::ComposerMove,
        _ => return None,
    })
}

/// Runs `op`.
pub fn run(op: ExtraOp, window: &mut Window, cx: &mut App) {
    match op {
        // Not reached: `repo_ops` claims the palette command first (the terminal UI's dialog).
        ExtraOp::SparseCheckout => {
            crate::settings::open(Some(Page::SparseCheckout), window, cx);
        }
        ExtraOp::ChangeProfile => match crate::app::workspace_of(cx) {
            Some(ws) => ws.update(cx, |ws, cx| ws.open_profile_combo(window, cx)),
            None => crate::commands::status::set(
                cx,
                gitpoulpi_i18n::msg::desktop::OPEN_A_REPOSITORY_FIRST.get(),
            ),
        },
        ExtraOp::Licenses => {
            crate::info::open_licenses(window, cx);
        }
        ExtraOp::TrustReview => crate::trust_review::review(window, cx),
        ExtraOp::OpenAgent => open_agent(cx),
        ExtraOp::StageGuardShow => {
            if !crate::sensitive::show_in_file(window, cx) {
                status::set(
                    cx,
                    gitpoulpi_i18n::msg::palette::WHY_NO_SENSITIVE_FILES_QUESTION.get(),
                );
            }
        }
        ExtraOp::ComposerMove => composer_move(window, cx),
    }
}

/// `Composer: Move File to Commit...` on the open review of the commit composer.
#[cfg(feature = "ai")]
fn composer_move(window: &mut Window, cx: &mut App) {
    match crate::ai::compose::current(cx) {
        // The palette row wants a selected file, as the terminal UI's (`compose_file`); the key `m` also
        // takes a selected proposal's first file.
        Some(view) if !view.read(cx).file_selected() => status::set(
            cx,
            gitpoulpi_i18n::msg::palette::WHY_SELECT_A_FILE_IN_THE_REVIEW_FIRST.get(),
        ),
        Some(view) => {
            view.update(cx, |v, cx| v.start_move(window, cx));
        }
        None => status::set(
            cx,
            gitpoulpi_i18n::msg::palette::WHY_OPEN_THE_COMMIT_COMPOSER_REVIEW_FIRST_AI_SPLIT.get(),
        ),
    }
}

#[cfg(not(feature = "ai"))]
fn composer_move(_: &mut Window, _: &mut App) {}

/// `AI: Open the Agent...`: the default profile's agent (else the first profile), in the folder GitPoulpi
/// runs it in, so the first-run questions are answered by hand. The status line says what happened.
#[cfg(feature = "ai")]
fn open_agent(cx: &mut App) {
    let config = crate::prefs::PrefsStore::get(cx).common().clone();
    let profile = config
        .ai
        .profile(&config.ai.default_profile)
        .or_else(|| config.ai.profiles.first())
        .cloned();
    let root = crate::app::workspace_of(cx)
        .map(|ws| ws.read(cx).backend().repo_root())
        .unwrap_or_default();
    let text = match profile {
        Some(profile) => match crate::launch::open_agent(&config, &profile, &root) {
            Ok(done) | Err(done) => done,
        },
        None => gitpoulpi_i18n::msg::ai_page::OPEN_AGENT_NO_AGENT
            .get()
            .to_string(),
    };
    status::set(cx, text);
}

#[cfg(not(feature = "ai"))]
fn open_agent(_: &mut App) {}
