//! The Radar's writes on the host, without a screen: why a write cannot run
//! on a row, and the call itself.
//!
//! How a frontend uses it: ask [`why_not`] for the refusal of an action on a
//! row (the menu graying, the button tip, the key and the palette all read
//! this one answer); for Merge and Close, confirm with the user first (the
//! words are `msg::radar`); then build a [`HostCall`] from the row and
//! [`start_call`] it. The receiver answers once, `Ok` or the host's reason;
//! on `Ok` ask the lists again, so the row changes (a merged or closed
//! request leaves the list, a ready one loses its draft chip).

use std::sync::mpsc;

use gitpoulpi_app::palette::vocab::radar::Act;
use gitpoulpi_hosting::{HostingClient, MergeMethod};
use gitpoulpi_i18n::msg;

use super::model::{Item, ItemKind};

/// The write to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAct {
    Merge(MergeMethod),
    Close,
    Ready,
}

/// Everything the thread needs, as plain text.
#[derive(Debug, Clone)]
pub struct HostCall {
    pub act: HostAct,
    pub host_id: String,
    pub project: String,
    pub number: u64,
    /// A request rather than an issue.
    pub pr: bool,
    pub label: String,
}

/// Why `act` cannot run on `item` now; `None` when it can. Pure, so the menu,
/// the buttons, the keys and the palette read one answer.
pub fn why_not(item: &Item, act: Act) -> Option<String> {
    let unsupported = || {
        Some(if item.host_label.is_empty() {
            msg::radar::WHY_NO_HOST.get().to_string()
        } else {
            msg::radar::why_not_supported(item.host_label.clone())
        })
    };
    match act {
        Act::Merge => {
            if item.kind != ItemKind::Pr {
                return Some(msg::radar::MSG_NOT_PR.get().to_string());
            }
            if item.host_id.is_empty() || !item.acts.merge {
                return unsupported();
            }
            if item.draft {
                return Some(msg::radar::WHY_MERGE_DRAFT.get().to_string());
            }
            if item.has_conflicts == Some(true) {
                return Some(msg::radar::why_merge_conflicts(item.target.clone()));
            }
            if item.checks == Some(gitpoulpi_hosting::ChecksState::Failing) {
                return Some(msg::radar::WHY_MERGE_CHECKS.get().to_string());
            }
            None
        }
        Act::CloseItem => {
            if item.kind == ItemKind::Wip {
                return Some(msg::radar::MSG_SELECT_ROW.get().to_string());
            }
            if item.host_id.is_empty() || !item.acts.close {
                return unsupported();
            }
            None
        }
        Act::Ready => {
            if item.kind != ItemKind::Pr {
                return Some(msg::radar::MSG_NOT_PR.get().to_string());
            }
            if !item.draft {
                return Some(msg::radar::WHY_NOT_DRAFT.get().to_string());
            }
            if item.host_id.is_empty() || !item.acts.ready {
                return unsupported();
            }
            None
        }
        Act::CloneRepo => {
            if item.kind == ItemKind::Wip {
                return Some(msg::radar::MSG_SELECT_ROW.get().to_string());
            }
            if let Some(path) = &item.repo {
                return Some(msg::radar::why_already_cloned(path.display()));
            }
            if item.clone_url.is_empty() || item.integration.is_empty() {
                return Some(msg::radar::msg_no_clone_url(&item.host_project));
            }
            None
        }
        _ => None,
    }
}

/// Runs `call` on a thread of its own; the answer arrives once on the
/// receiver. Pokes [`crate::redraw`] when it does.
pub fn start_call(call: HostCall) -> mpsc::Receiver<Result<(), String>> {
    use crate::redraw::NotifySend as _;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send_notify(run_call(&call));
    });
    rx
}

/// Runs the call on the host, blocking: on a thread of its own, with its own
/// runtime (see [`start_call`]).
pub fn run_call(call: &HostCall) -> Result<(), String> {
    use crate::hosting_task::ClientFactory as _;
    let all = crate::pr_seed::load_integrations();
    let integration = all
        .iter()
        .find(|i| i.id == call.host_id)
        .ok_or_else(|| msg::radar::why_no_integration(&call.host_id))?;
    let client = crate::hosting_task::DefaultFactory
        .client(integration, &all)
        .map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime
        .block_on(call_host(client.as_ref(), call))
        .map_err(|e| e.to_string())
}

async fn call_host(client: &dyn HostingClient, call: &HostCall) -> gitpoulpi_hosting::Result<()> {
    match (call.act, call.pr) {
        (HostAct::Merge(method), _) => {
            client
                .merge_pull_request(&call.project, call.number, method)
                .await
        }
        (HostAct::Ready, _) => {
            client
                .mark_pull_request_ready(&call.project, call.number)
                .await
        }
        (HostAct::Close, true) => client.close_pull_request(&call.project, call.number).await,
        (HostAct::Close, false) => {
            client
                .set_issue_state(&call.project, call.number, true)
                .await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radar::test_items::{issue, request};

    #[test]
    fn a_draft_cannot_be_merged_and_a_ready_request_cannot_be_marked_ready() {
        let mut item = request();
        item.host_id = "gh".into();
        item.acts.merge = true;
        item.acts.ready = true;
        item.draft = true;
        assert_eq!(
            why_not(&item, Act::Merge).as_deref(),
            Some(msg::radar::WHY_MERGE_DRAFT.get())
        );
        assert_eq!(why_not(&item, Act::Ready), None);
        item.draft = false;
        assert_eq!(why_not(&item, Act::Merge), None);
        assert_eq!(
            why_not(&item, Act::Ready).as_deref(),
            Some(msg::radar::WHY_NOT_DRAFT.get())
        );
    }

    #[test]
    fn conflicts_and_failing_checks_block_a_merge() {
        let mut item = request();
        item.host_id = "gh".into();
        item.acts.merge = true;
        item.has_conflicts = Some(true);
        assert_eq!(
            why_not(&item, Act::Merge),
            Some(msg::radar::why_merge_conflicts(item.target.clone()))
        );
        item.has_conflicts = None;
        item.checks = Some(gitpoulpi_hosting::ChecksState::Failing);
        assert_eq!(
            why_not(&item, Act::Merge).as_deref(),
            Some(msg::radar::WHY_MERGE_CHECKS.get())
        );
    }

    #[test]
    fn a_host_that_cannot_do_it_says_so_and_an_issue_is_not_a_request() {
        let mut item = issue();
        assert_eq!(
            why_not(&item, Act::Merge).as_deref(),
            Some(msg::radar::MSG_NOT_PR.get())
        );
        item.host_id = "gh".into();
        item.acts.close = false;
        item.host_label = "Bitbucket".into();
        assert_eq!(
            why_not(&item, Act::CloseItem),
            Some(msg::radar::why_not_supported("Bitbucket".to_string()))
        );
        item.acts.close = true;
        assert_eq!(why_not(&item, Act::CloseItem), None);
    }

    #[test]
    fn a_cloned_repository_cannot_be_cloned_again() {
        let mut item = request();
        item.repo = Some(std::path::PathBuf::from("/repos/app"));
        assert!(why_not(&item, Act::CloneRepo).is_some());
        item.repo = None;
        item.clone_url = "https://github.com/acme/app.git".into();
        item.integration = "gh".into();
        assert_eq!(why_not(&item, Act::CloneRepo), None);
    }
}
