//! The AI commands: which registry ids the desktop implements as an [`AiOp`] and how one is run. The
//! work is in `crate::ai` and the window's side in `app/workspace/ai.rs`; this file is the table the
//! dispatcher reads. Behind the `ai` cargo feature: a build without it maps nothing here.
//!
//! The Markdown editor's "Write with AI" and its context refresh are the text box's (`hosting_ops`, the
//! item view's `ai.rs`); "Insert Prompt Variable" is `ai::instructions`. The rewrite-script drafting, the
//! sequence drafting and the review's drafts are in their own areas. The rewrite-rules drafting is the workbench's
//! (`history/rewrite/ai_rules.rs`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::PaletteCommand;
#[cfg(feature = "ai")]
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};

#[cfg_attr(not(feature = "ai"), allow(unused_imports))]
use super::exec::with_workspace;

/// What an AI command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiOp {
    /// Draft the commit message of what is staged into the commit form.
    CommitMessage,
    /// Open the stash form and draft its message.
    StashMessage,
    /// Explain the selected commit, else the working changes (`Ctrl+G w`).
    Explain,
    ExplainWip,
    ExplainCommit,
    /// Propose a split of the working changes into commits.
    Compose,
    /// Create the commits of the open plan (`compose.apply`).
    ComposeApply,
    /// Suggest a resolution of the merge view's conflict.
    MergeSuggest,
    /// Propose a split of the selected commit and open the split editor on it.
    SplitCommit,
    /// Copy the result the popup shows.
    PopupCopy,
    /// Settings on the AI profiles.
    EditProfile,
    /// The global instructions with the list of prompt variables.
    InsertPromptVariable,
}

/// The op of a key action.
pub fn for_action(action: Action) -> Option<AiOp> {
    if !cfg!(feature = "ai") {
        return None;
    }
    Some(match action {
        Action::GitAiCommitMessage => AiOp::CommitMessage,
        Action::GitAiExplain => AiOp::Explain,
        Action::GitAiCompose => AiOp::Compose,
        Action::ComposeApply => AiOp::ComposeApply,
        Action::MergeAiSuggest => AiOp::MergeSuggest,
        Action::AiPopupCopy => AiOp::PopupCopy,
        // The stash form's own key is the form's (`Ctrl+G`): see `form_dialog`.
        Action::PromptAiStashMessage => AiOp::StashMessage,
        _ => return None,
    })
}

/// The op of a palette command.
pub fn for_palette(command: PaletteCommand) -> Option<AiOp> {
    if !cfg!(feature = "ai") {
        return None;
    }
    use PaletteCommand as C;
    Some(match command {
        C::AiGenerateCommitMessage => AiOp::CommitMessage,
        C::AiGenerateStashMessage => AiOp::StashMessage,
        C::AiExplainWip => AiOp::ExplainWip,
        C::AiExplainSelectedCommit => AiOp::ExplainCommit,
        C::AiComposeCommits => AiOp::Compose,
        C::AiEditProfile => AiOp::EditProfile,
        C::AiInsertPromptVariable => AiOp::InsertPromptVariable,
        C::AiSplitSelectedCommit => AiOp::SplitCommit,
        C::Merge(gitpoulpi_app::palette::vocab::merge_view::MergeCmd::AiSuggest) => {
            AiOp::MergeSuggest
        }
        _ => return None,
    })
}

/// Runs `op` on the main window.
#[cfg(feature = "ai")]
pub fn run(op: AiOp, window: &mut Window, cx: &mut App) {
    match op {
        AiOp::PopupCopy => crate::ai::apply::copy_shown(cx),
        AiOp::EditProfile => {
            crate::settings::open(Some(gitpoulpi_app::settings::Page::Ai), window, cx);
        }
        AiOp::InsertPromptVariable => crate::ai::instructions::open(window, cx),
        AiOp::ComposeApply => match crate::ai::compose::current(cx) {
            Some(view) => view.update(cx, |v, cx| v.create(window, cx)),
            None => super::status::set(cx, msg::desktop::AI_NO_RESULT.get()),
        },
        other => with_workspace(window, cx, move |ws, window, cx| {
            ws.run_ai_op(other, window, cx)
        }),
    }
}

#[cfg(not(feature = "ai"))]
pub fn run(_: AiOp, _: &mut Window, _: &mut App) {}
