//! The hosting commands: which registry ids the desktop implements as a [`HostingOp`] and how one is run.
//! Following `refs_ops.rs`: the ids map to an op here, `ops.rs` carries one dispatch line per direction and
//! `exec.rs` one line to run it. The work itself is `Workspace::run_hosting_op`
//! (`app/workspace/hosting.rs`), the same code a menu row, a toolbar button, a click and a key reach.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::board::BoardCmd;
use gitpoulpi_app::palette::vocab::composer::ComposerCmd;
use gitpoulpi_app::palette::vocab::hosting_command::HostingCommand;
use gitpoulpi_app::palette::vocab::item::ItemCmd;
use gitpoulpi_app::palette::{palette_entry, PaletteCommand};
use gpui_kit::{App, Window};

use crate::app::workspace_of;

/// What a hosting command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostingOp {
    /// A command of the palette's hosting vocabulary.
    Command(HostingCommand),
    /// `n` in the Refs sidebar: creates in the list the cursor is in.
    CreateHere,
    /// `v` in the Refs sidebar: the filter of the list the cursor is in.
    FilterHere,
    /// `e` on a request row: its edit page on the host.
    EditHere,
    /// A command of the open conversation.
    Item(ItemCmd),
    /// A command of the open Kanban board.
    Board(BoardCmd),
    /// `Alt+E`, `Markdown Editor: Write with AI` and `Refresh the AI Context`: the text box's AI help.
    Composer(ComposerCmd),
    /// `Ctrl+S` in a form: submits the open one.
    SubmitForm,
    /// `Ctrl+B`, `Alt+S`, `Alt+W` in a form: its Browse, Sources or web form tool.
    FormTool(crate::form_dialog::Tool),
}

/// The hosting commands the desktop runs.
fn implemented(cmd: HostingCommand) -> bool {
    use HostingCommand as C;
    matches!(
        cmd,
        C::OpenLinkedPr
            | C::EditLinkedPr
            | C::CopyLinkedPrUrl
            | C::RefreshHosting
            | C::CheckoutPullRequest
            | C::OpenIssue
            | C::OpenIssueConversation
            | C::ReviewPullRequest
            | C::UseProfile
            | C::CreatePullRequest
            | C::CreateIssue
            | C::SearchPullRequests
            | C::SearchIssues
            | C::ChoosePullRequestFilter
            | C::ChooseIssueFilter
            | C::ChoosePullProvider
            | C::ChoosePullRepository
            | C::ChooseIssueProvider
            | C::ChooseIssueRepository
            | C::UnlinkPullSource
            | C::UnlinkIssueSource
            | C::UnlinkProfile
            | C::InsertIssueRef
            | C::OpenCommitReference
    ) || crate::panels::hosting::is_extra(cmd)
}

/// The conversation commands the view runs.
fn item_implemented(cmd: ItemCmd) -> bool {
    use ItemCmd as I;
    matches!(
        cmd,
        I::Back
            | I::Refresh
            | I::LoadOlder
            | I::PrevEntry
            | I::NextEntry
            | I::Reply
            | I::Quote
            | I::NewComment
            | I::CopyLink
            | I::CopyText
            | I::OpenBrowser
            | I::Edit
            | I::Delete
            | I::ToggleEvents
            | I::Send
            | I::ToggleInternal
            | I::Close
            | I::NextUnread
            | I::Links
            | I::OpenDiagram
            | I::OpenCode
            | I::TogglePreview
            | I::ToggleSplit
            | I::ToggleTask
            | I::NextTask
    )
}

/// The op of a key action, if the desktop implements it as a hosting op.
pub fn for_action(action: Action) -> Option<HostingOp> {
    Some(match action {
        Action::GitOpenLinkedPr => HostingOp::Command(HostingCommand::OpenLinkedPr),
        Action::RefsNewPullRequest => HostingOp::CreateHere,
        Action::RefsHostingFilter => HostingOp::FilterHere,
        Action::RefsHostingEdit => HostingOp::EditHere,
        Action::ComposerInsertIssueRef => HostingOp::Command(HostingCommand::InsertIssueRef),
        Action::MdEditorPreview => HostingOp::Item(ItemCmd::TogglePreview),
        Action::MdEditorSplit => HostingOp::Item(ItemCmd::ToggleSplit),
        Action::MdEditorSubmit => HostingOp::Item(ItemCmd::Send),
        Action::MdEditorAi if cfg!(feature = "ai") => HostingOp::Composer(ComposerCmd::WriteWithAi),
        Action::DialogSubmit => HostingOp::SubmitForm,
        Action::DialogBrowse | Action::DialogSources | Action::DialogWeb => {
            HostingOp::FormTool(crate::form_dialog::Tool::of(action)?)
        }
        // A palette command bound to a key of its own.
        Action::Palette(_) => return palette_entry(action).and_then(|e| for_palette(e.command)),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a hosting op.
pub fn for_palette(command: PaletteCommand) -> Option<HostingOp> {
    match command {
        PaletteCommand::Hosting(h) if implemented(h) => Some(HostingOp::Command(h)),
        PaletteCommand::Item(i) if item_implemented(i) => Some(HostingOp::Item(i)),
        PaletteCommand::Board(b) => Some(HostingOp::Board(b)),
        PaletteCommand::Composer(c) if cfg!(feature = "ai") => Some(HostingOp::Composer(c)),
        _ => None,
    }
}

/// Runs `op` on the window.
pub fn run(op: HostingOp, window: &mut Window, cx: &mut App) {
    // The conversation the Radar tab shows takes the `Conversation:` commands.
    if let (HostingOp::Item(cmd), Some(view)) = (op, super::radar_ops::hosted_item(cx)) {
        view.update(cx, |v, cx| {
            v.run_cmd(cmd, window, cx);
        });
        return;
    }
    if let (HostingOp::Composer(cmd), Some(view)) = (op, super::radar_ops::hosted_review(cx)) {
        if view.read(cx).has_composer(cx) {
            view.update(cx, |v, cx| v.run_composer(cmd, window, cx));
            return;
        }
    }
    if let (HostingOp::Composer(cmd), Some(view)) = (op, super::radar_ops::hosted_item(cx)) {
        view.update(cx, |v, cx| v.run_composer(cmd, window, cx));
        return;
    }
    if let HostingOp::FormTool(tool) = op {
        if let Some(form) = crate::form_dialog::current(cx) {
            crate::form_dialog::run_tool(&form, tool, window, cx);
        }
        return;
    }
    if op == HostingOp::SubmitForm {
        if let Some(form) = crate::form_dialog::current(cx) {
            form.update(cx, |f, cx| f.submit(window, cx));
        }
        return;
    }
    if let Some(ws) = workspace_of(cx) {
        ws.update(cx, |ws, cx| ws.run_hosting_op(op, window, cx));
    }
}
