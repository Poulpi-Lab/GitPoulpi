//! The sequence commands: `Sequence: <name>` (the rows and keys generated from the user's sequences),
//! `Sequence: Cancel` and `Continue`, `Create with AI...` and the three answers to the repository's own
//! `sequences.toml` (review, trust, ignore). The run itself is `crate::sequence_run`.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::sequences::SeqOp;
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Window};

use crate::sequence_run;

/// The ids of the generated families this module implements (the parity table counts them).
pub const FAMILIES_DONE: &[&str] = &["sequence.*"];

/// What a sequence command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceOp {
    /// Run the sequence in this keymap slot.
    Run(u16),
    Cancel,
    Continue,
    /// `Sequence: Create with AI...`: the Sequences page, with the request form.
    CreateAi,
    RepoReview,
    RepoTrust,
    RepoIgnore,
}

/// The op of a key action.
pub fn for_action(action: Action) -> Option<SequenceOp> {
    Some(match action {
        Action::Sequence(slot) => SequenceOp::Run(slot),
        Action::SequenceCancel => SequenceOp::Cancel,
        Action::SequenceContinue => SequenceOp::Continue,
        _ => return None,
    })
}

/// The op of a palette command.
pub fn for_palette(command: PaletteCommand) -> Option<SequenceOp> {
    Some(match command {
        PaletteCommand::Sequence(SeqOp::Run(slot)) => SequenceOp::Run(slot),
        PaletteCommand::SequenceCancel => SequenceOp::Cancel,
        PaletteCommand::SequenceContinue => SequenceOp::Continue,
        PaletteCommand::SequenceCreateAi if cfg!(feature = "ai") => SequenceOp::CreateAi,
        PaletteCommand::SequenceRepoReview => SequenceOp::RepoReview,
        PaletteCommand::SequenceRepoTrust => SequenceOp::RepoTrust,
        PaletteCommand::SequenceRepoIgnore => SequenceOp::RepoIgnore,
        _ => return None,
    })
}

/// Runs `op`.
pub fn run(op: SequenceOp, window: &mut Window, cx: &mut App) {
    match op {
        SequenceOp::Run(slot) => sequence_run::start_slot(slot, window, cx),
        SequenceOp::Cancel => sequence_run::request_cancel(),
        SequenceOp::Continue => sequence_run::request_continue(),
        SequenceOp::CreateAi => {
            #[cfg(feature = "ai")]
            {
                let view = crate::settings::open(
                    Some(gitpoulpi_app::settings::Page::Sequences),
                    window,
                    cx,
                );
                view.update(cx, |v, cx| v.sequence_ai_create(window, cx));
            }
        }
        SequenceOp::RepoReview => sequence_run::repo::review(window, cx),
        SequenceOp::RepoTrust => sequence_run::repo::trust_now(cx),
        SequenceOp::RepoIgnore => sequence_run::repo::ignore_now(cx),
    }
}
