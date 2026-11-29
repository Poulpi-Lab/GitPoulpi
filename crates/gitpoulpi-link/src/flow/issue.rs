//! The non-visual half of the host-driven flows ("Flow: New Issue", "Flow:
//! Pick Up", the "a branch appeared" card): the integration and project a
//! call talks to, how a typed reference is read, the watched-issue record in
//! the repository state, and the pick-up as daemon requests (a fetch, then the
//! `pick_up` flow action, journaled like every flow action).

use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use gitpoulpi_hosting::Integration;

/// The integration and project one half of the flow talks to.
#[derive(Clone)]
pub struct Target {
    pub integration: Integration,
    pub project: String,
}

/// What takes a branch over: fetch, track, record the parent, check out.
/// Production sends daemon requests; tests answer by hand. The answer is the
/// status line, or why it failed.
pub trait PickUp: Send + Sync {
    fn pick_up(
        &self,
        remote: &str,
        branch: &str,
        parent: Option<&str>,
    ) -> Receiver<Result<String, String>>;
}

/// `#12`, `12`, `!5` or a branch name.
pub enum Reference {
    Issue(u64),
    Request(u64),
    Branch(String),
}

pub fn parse_reference(text: &str) -> Option<Reference> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(n) = t
        .strip_prefix('#')
        .or(Some(t).filter(|s| s.bytes().all(|b| b.is_ascii_digit())))
    {
        if let Ok(n) = n.trim().parse::<u64>() {
            return Some(Reference::Issue(n));
        }
    }
    if let Some(n) = t.strip_prefix('!') {
        if let Ok(n) = n.trim().parse::<u64>() {
            return Some(Reference::Request(n));
        }
    }
    Some(Reference::Branch(t.to_string()))
}

/// Records / forgets a watched issue in the repository state file.
pub fn watch(
    path: &std::path::Path,
    issue: Option<gitpoulpi_session::WatchedIssue>,
    forget: Option<u64>,
) {
    if let Ok(mut state) = gitpoulpi_session::RepoState::load(path) {
        if let Some(i) = issue {
            state.watch_issue(i);
        }
        if let Some(n) = forget {
            state.unwatch_issue(n);
        }
        let _ = state.save(path);
    }
}

/// Production [`PickUp`]: a fetch, then the `pick_up` flow action, as daemon
/// requests. A thread polls the replies (they are polled, not awaited), so
/// the render thread never waits.
pub struct DaemonPickUp {
    pub requester: crate::client::Requester,
}

fn wait_reply<T>(reply: &crate::client::Reply<T>) -> Result<T, String> {
    let give_up = Instant::now() + Duration::from_secs(600);
    loop {
        if let Some(answer) = reply.take() {
            return answer.map_err(|e| e.to_string());
        }
        if Instant::now() > give_up {
            return Err(gitpoulpi_i18n::msg::flow::LOST.get().to_string());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl PickUp for DaemonPickUp {
    fn pick_up(
        &self,
        remote: &str,
        branch: &str,
        parent: Option<&str>,
    ) -> Receiver<Result<String, String>> {
        let (tx, rx) = channel();
        let requester = self.requester.clone();
        let (remote, branch, parent) = (
            remote.to_string(),
            branch.to_string(),
            parent.map(str::to_string),
        );
        std::thread::spawn(move || {
            use gitpoulpi_core::domain::{FetchOutcome, OperationKind};
            use gitpoulpi_core::workflow::{FlowOutcome, FlowStatus};
            let result = (|| {
                let fetch = requester.call::<FetchOutcome>(
                    OperationKind::Fetch,
                    serde_json::json!({ "remote": remote, "opts": crate::live_settings::fetch_options() }),
                );
                wait_reply(&fetch)?;
                let run = requester.call::<FlowOutcome>(
                    OperationKind::FlowRun,
                    serde_json::json!({
                        "action": "pick_up",
                        "branch": branch,
                        "parent": parent,
                        "remote": remote,
                    }),
                );
                let outcome = wait_reply(&run)?;
                match outcome.status {
                    FlowStatus::Done | FlowStatus::NothingToDo => {
                        Ok(gitpoulpi_i18n::msg::flow::issue_picked(&branch))
                    }
                    _ => Err(outcome.message),
                }
            })();
            let _ = tx.send(result);
            crate::redraw::poke();
        });
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_issues_requests_or_branches() {
        assert!(matches!(parse_reference("#12"), Some(Reference::Issue(12))));
        assert!(matches!(parse_reference("12"), Some(Reference::Issue(12))));
        assert!(matches!(parse_reference("!5"), Some(Reference::Request(5))));
        assert!(matches!(
            parse_reference("feature/x"),
            Some(Reference::Branch(b)) if b == "feature/x"
        ));
        assert!(parse_reference("  ").is_none());
    }
}
