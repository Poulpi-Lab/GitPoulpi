//! The hosting commands: which registry ids the desktop implements as a [`HostingOp`] and how one is run.
//! Following `refs_ops.rs`: the ids map to an op here, `ops.rs` carries one dispatch line per direction and
//! `exec.rs` one line to run it. The work itself is `Workspace::run_hosting_op`
//! (`app/workspace/hosting.rs`), the same code a menu row, a toolbar button, a click and a key reach.

use gitpoulpi_app::keymap::Action;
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
    )
}

/// The conversation commands the view runs (the unread, links, diagram, code, preview and split ones
/// need parts the desktop does not have yet).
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
    )
}

/// The op of a key action, if the desktop implements it as a hosting op.
pub fn for_action(action: Action) -> Option<HostingOp> {
    Some(match action {
        Action::GitOpenLinkedPr => HostingOp::Command(HostingCommand::OpenLinkedPr),
        Action::RefsNewPullRequest => HostingOp::CreateHere,
        Action::RefsHostingFilter => HostingOp::FilterHere,
        Action::RefsHostingEdit => HostingOp::EditHere,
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
    if let Some(ws) = workspace_of(cx) {
        ws.update(cx, |ws, cx| ws.run_hosting_op(op, window, cx));
    }
}
