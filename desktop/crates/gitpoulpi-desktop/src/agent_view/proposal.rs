//! An agent's proposals (`ui propose ...`): what the window remembers about them, so `ui state` can tell
//! the agent what the user decided. The terminal UI's `ui_intent/proposal.rs` is the reference.
//!
//! - the **active** proposal: the one whose dialog (or editor, or banner) is open, pre-filled;
//! - the **records**: the last [`KEEP`] proposals and their status.
//!
//! Nothing here can submit anything. A dialog's own confirm path calls [`Mark::confirm`] with what the user
//! confirmed; the window watches the surface each tick (`app/tabs/agent_propose.rs`) and settles the record
//! when it is gone: confirmed (unchanged or edited) or rejected.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::Oid;
use gitpoulpi_ipc::ui::{ProposalRecord, ProposalStatus};

/// How many proposals `ui state` lists.
pub const KEEP: usize = 8;

/// How long after a proposal opened a dialog an Enter that confirms it is ignored: a key already on its way
/// (the user was typing when it appeared) cannot accept it.
pub const ENTER_GUARD: Duration = Duration::from_millis(600);

/// The surface a proposal opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Reword(Oid),
    CommitMessage,
    Branch(Oid),
    Tag(Oid),
    /// The split editor over this commit.
    Split(Oid),
    /// The merge editor, open on the proposed file.
    Conflict,
    /// The history rewrite workbench, open on the proposed recipe.
    Rewrite,
    /// A proposed sequence run: a banner with Run and Dismiss; nothing runs until the user presses Run.
    Sequence,
}

#[derive(Default)]
struct MarkState {
    client: String,
    /// The text as the surface first showed it (what "edited" compares to).
    proposed: String,
    /// Set by the surface's confirm path: the text the user confirmed.
    confirmed: Option<String>,
    opened_at: Option<Instant>,
}

/// The tie between a proposal and the surface that shows it: the surface holds a clone and calls
/// [`Mark::confirm`]; the window holds the other and reads the answer.
#[derive(Clone, Default)]
pub struct Mark(Rc<RefCell<MarkState>>);

impl Mark {
    pub fn new(client: &str) -> Self {
        Mark(Rc::new(RefCell::new(MarkState {
            client: client.to_string(),
            opened_at: Some(Instant::now()),
            ..MarkState::default()
        })))
    }

    pub fn client(&self) -> String {
        self.0.borrow().client.clone()
    }

    /// Sets the text the surface first showed.
    pub fn set_proposed(&self, text: &str) {
        self.0.borrow_mut().proposed = text.to_string();
    }

    pub fn proposed(&self) -> String {
        self.0.borrow().proposed.clone()
    }

    /// The user confirmed `text` (the surface's own confirm path).
    pub fn confirm(&self, text: &str) {
        self.0.borrow_mut().confirmed = Some(text.to_string());
    }

    pub fn confirmed(&self) -> Option<String> {
        self.0.borrow().confirmed.clone()
    }

    /// Whether Enter must still be ignored: the proposal opened its surface a moment ago.
    pub fn guards_enter(&self) -> bool {
        self.0
            .borrow()
            .opened_at
            .is_some_and(|at| at.elapsed() < ENTER_GUARD)
    }
}

/// The proposal whose surface is open.
pub struct Active {
    pub id: String,
    pub client: String,
    /// What the banner calls it ("a new message for commit 1a2b3c4d").
    pub what: String,
    pub kind: Kind,
    /// The repository of the tab that opened it.
    pub repo: PathBuf,
    pub mark: Mark,
}

/// What the window knows of its proposals.
#[derive(Default)]
pub struct Proposals {
    active: Option<Active>,
    records: VecDeque<ProposalRecord>,
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl Proposals {
    /// Sets (or adds) proposal `id`'s status.
    pub fn record(&mut self, id: &str, kind: &str, client: &str, status: ProposalStatus) {
        self.records.retain(|r| r.id != id);
        self.records.push_front(ProposalRecord {
            id: id.to_string(),
            kind: kind.to_string(),
            client: client.to_string(),
            status,
            at: now_unix(),
        });
        self.records.truncate(KEEP);
    }

    /// Changes the status of a recorded proposal. A settled proposal stays settled.
    pub fn settle(&mut self, id: &str, status: ProposalStatus) {
        if let Some(r) = self.records.iter_mut().find(|r| r.id == id) {
            if !r.status.is_final() {
                r.status = status;
                r.at = now_unix();
            }
        }
    }

    /// The records, newest first (`ui state`).
    pub fn records(&self) -> Vec<ProposalRecord> {
        self.records.iter().cloned().collect()
    }

    pub fn open(&mut self, active: Active) {
        self.active = Some(active);
    }

    pub fn active(&self) -> Option<&Active> {
        self.active.as_ref()
    }

    /// Ends the active proposal (the window settled it).
    pub fn close(&mut self) -> Option<Active> {
        self.active.take()
    }

    /// Whether a proposed sequence run waits for the user's answer.
    pub fn sequence_pending(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|a| a.kind == Kind::Sequence && a.mark.confirmed().is_none())
    }
}

/// How the user's confirmed text compares with the proposal.
pub fn verdict(proposed: &str, confirmed: &str) -> ProposalStatus {
    let norm = |s: &str| {
        s.lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string()
    };
    if norm(proposed) == norm(confirmed) {
        ProposalStatus::Accepted
    } else {
        ProposalStatus::AcceptedEdited
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_keep_the_newest_and_a_settled_status_sticks() {
        let mut p = Proposals::default();
        for i in 0..10 {
            p.record(&format!("t-{i}"), "branch", "agent", ProposalStatus::Open);
        }
        let all = p.records();
        assert!(all.len() <= KEEP);
        assert_eq!(all[0].id, "t-9");
        p.settle("t-9", ProposalStatus::Rejected);
        p.settle("t-9", ProposalStatus::Accepted);
        assert_eq!(p.records()[0].status, ProposalStatus::Rejected);
    }

    #[test]
    fn a_mark_carries_the_confirmed_text_from_the_surface_to_the_window() {
        let mark = Mark::new("agent");
        mark.set_proposed("v1");
        assert!(mark.confirmed().is_none());
        assert!(mark.guards_enter(), "just opened");
        mark.clone().confirm("v2");
        assert_eq!(mark.confirmed().as_deref(), Some("v2"));
        assert_eq!(
            verdict(&mark.proposed(), "v2"),
            ProposalStatus::AcceptedEdited
        );
    }

    #[test]
    fn verdict_ignores_trailing_spaces_only() {
        assert_eq!(verdict("a\n\nb", "a  \n\nb\n"), ProposalStatus::Accepted);
        assert_eq!(verdict("a", "b"), ProposalStatus::AcceptedEdited);
    }
}
