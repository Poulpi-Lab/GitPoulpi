//! Rewriting history from the Log: reword and amend a commit, the interactive rebase, splitting a commit and
//! the history-rewrite workbench. Each is the terminal UI's feature at parity, over the shared models.
//!
//! | Module    | Role |
//! |-----------|------|
//! | `facts`   | the questions asked of the loaded commits before a popup opens (is the commit loaded, on the checked-out branch, a merge; the rows a rebase from it replays) |
//! | `message` | the summary and description fields every message editor shares |
//! | `reword`  | "Edit commit message" and "Amend": the popup, the already-pushed warning, the question for a commit another branch holds |
//! | `rebase`  | the interactive-rebase popup over `gitpoulpi_link::rebase_plan` |
//! | `split`   | the split editor, in the centre of the window, over `gitpoulpi_app::split::SplitModel` |
//! | `rewrite` | the workbench over `gitpoulpi_link::rewrite_rules` and `gitpoulpi_app::rewrite_rules::form` (`history-rewrite`) |
//!
//! Every action goes through the dispatcher (`commands::history_ops`); the popups take their keys from the
//! keystroke interceptor (`on_keystroke`), which resolves them in the registry's `rebase` and `reword`
//! contexts, so a key, a button and a palette row end in the same place.

pub mod facts;
pub mod message;
pub mod rebase;
pub mod reword;
#[cfg(feature = "history-rewrite")]
pub mod rewrite;
pub mod split;

use gitpoulpi_app::keymap::{self, Ctx};
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_core::domain::Oid;
use gpui_kit::{AnyWindowHandle, App, AppContext as _, KeystrokeEvent, Window};

use crate::commands::keys::chord_of;
use crate::commands::{self, Command};

/// Whether a key context belongs to one of the popups this module owns.
pub fn owns_context(context: &gpui_kit::KeyContext) -> bool {
    context.contains(reword::CONTEXT) || context.contains(rebase::CONTEXT)
}

/// A keystroke inside the reword or rebase popup: the registry's `reword.*` / `rebase.*` actions (and the
/// rebase popup's arrows, Space, Enter and Esc) run through the dispatcher. `true` when it was used; text
/// typed into a field is left alone.
pub fn on_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
    let Some(chord) = chord_of(&event.keystroke) else {
        return false;
    };
    let in_field = event.context_stack.iter().any(|c| c.contains("Input"));
    let command =
        chord.mods.ctrl || chord.mods.alt || matches!(chord.key, keymap::chord::Key::F(_));
    if event
        .context_stack
        .iter()
        .any(|c| c.contains(rebase::CONTEXT))
    {
        return rebase::on_key(chord, in_field && !command, window, cx);
    }
    if in_field && !command {
        return false;
    }
    let km = keymap::current();
    match km.action_exact(Ctx::Reword, chord) {
        Some(action) => {
            commands::run(Command::Action(action), window, cx);
            true
        }
        None => false,
    }
}

/// Selects `commit` in the main window's Log and runs the palette command on it (what an answer of a
/// question does when it has no window of its own).
pub fn run_on_commit(handle: AnyWindowHandle, commit: Oid, command: PaletteCommand, cx: &mut App) {
    let _ = cx.update_window(handle, |_, window, cx| {
        if let Some(ws) = crate::app::workspace_of(cx) {
            ws.update(cx, |ws, cx| {
                ws.log.update(cx, |l, cx| l.select_oid(commit, cx))
            });
        }
        commands::run(Command::Palette(command), window, cx);
    });
}

/// "Modify History Deeper...": the workbench from `commit`.
pub fn open_rewrite_from(commit: Oid, window: &mut Window, cx: &mut App) {
    if let Some(ws) = crate::app::workspace_of(cx) {
        ws.update(cx, |ws, cx| {
            ws.log.update(cx, |l, cx| l.select_oid(commit, cx))
        });
    }
    #[cfg(feature = "history-rewrite")]
    commands::run(
        Command::Palette(PaletteCommand::Rewrite(
            gitpoulpi_app::palette::vocab::rewrite_view::RewriteEntry::FromSelectedCommit,
        )),
        window,
        cx,
    );
    #[cfg(not(feature = "history-rewrite"))]
    let _ = window;
}
