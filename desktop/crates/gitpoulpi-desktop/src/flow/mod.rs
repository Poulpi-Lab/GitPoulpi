//! Branching workflows on the desktop: the same Flow the terminal UI has, over the shared models in
//! `gitpoulpi_link::flow` and `gitpoulpi_app::flow`.
//!
//! | Module   | Role |
//! |----------|------|
//! | `store`  | the active tab's workflow report, kept where the palette's plain function pointers can read it |
//! | `cmd`    | what each Flow command needs (its reasons), the `Flow` menu's rows, the generated `Flow: Start <Type>` rows |
//! | `dialog` | the Start / Finish / Sync / Promote / Set parent / Resume dialog and its hook-trust question |
//! | `issue`  | the host-driven flows: New issue and Pick up |
//!
//! The commands never touch the repository: they open a dialog, which previews and runs through
//! `FlowActions` (the daemon's `FlowPlan` and `FlowRun`, one undo entry per run) and polls the channels it
//! gets back on the window's wake, so the render thread never waits.

pub mod cmd;
pub mod dialog;
pub mod issue;
pub mod store;

/// A finished merge-request run wants its Create Pull Request form opened: the tab on screen watches for
/// the pushed branch and opens it.
pub fn offer_merge_request(
    spec: gitpoulpi_core::workflow::MergeRequestSpec,
    cx: &mut gpui_kit::App,
) {
    if let Some(ws) = crate::app::workspace_of(cx) {
        ws.update(cx, |ws, cx| ws.offer_flow_merge_request(spec, cx));
    }
}

/// A workflow file was written (the Settings page, an import): the tab on screen reads its report again.
pub fn reload(cx: &mut gpui_kit::App) {
    if let Some(ws) = crate::app::workspace_of(cx) {
        ws.update(cx, |ws, cx| ws.ask_flow_report(cx));
    }
}
