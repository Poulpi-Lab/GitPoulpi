//! An agent's proposals (see the mcp-show-ui design section 11): what a
//! window remembers about them, so `ui state` can tell the agent what the user
//! decided, across a tab switch too.
//!
//! - the **active** proposal: the one whose dialog is open, pre-filled;
//! - the **records**: the last [`KEEP`] proposals and their status.
//!
//! A [`Proposals`] is one window's memory; the terminal UI keeps a single
//! process-wide instance, a desktop window owns its own. The dialogs' own
//! confirm paths call [`Proposals::confirmed`]; nothing here can submit
//! anything. The window watches the dialog each tick and settles the record
//! when it closes: confirmed (unchanged or edited) or rejected.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg::ui_intent as msg;
use gitpoulpi_ipc::ui::{Proposal, ProposalRecord, ProposalStatus};

/// How many proposals `ui state` lists.
pub const KEEP: usize = 8;

/// The inline branch/tag box ignores Enter this long after a proposal opened
/// it: a key already on its way cannot confirm it.
pub const ENTER_GUARD: Duration = Duration::from_millis(600);

/// The dialog a proposal opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Reword(Oid),
    CommitMessage,
    Branch(Oid),
    Tag(Oid),
    /// The split-commit editor over this commit.
    Split(Oid),
    /// The merge editor, open on the proposed file.
    Conflict,
    /// The history rewrite workbench, open on the proposed recipe.
    Rewrite,
    /// A proposed sequence run: a banner with Run and Dismiss, nothing runs
    /// until the user presses Run.
    Sequence,
}

/// The proposal whose dialog is open.
#[derive(Debug, Clone)]
pub struct Active {
    pub id: String,
    pub client: String,
    /// What the banner calls it ("a new message for commit 1a2b3c4d").
    pub what: String,
    pub dialog: Dialog,
    /// The repository of the window that opened it.
    pub repo: PathBuf,
    /// The text as the dialog first showed it (what "edited" compares to).
    pub proposed: String,
    /// An annotated tag's proposed message, for its second step.
    pub tag_message: Option<String>,
    pub opened_at: Instant,
    /// Set by the dialog's confirm path: the text the user confirmed.
    pub confirmed: Option<String>,
}

/// One window's proposals: the open one and the recent records.
#[derive(Default)]
pub struct Proposals {
    active: Mutex<Option<Active>>,
    records: Mutex<VecDeque<ProposalRecord>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl Proposals {
    /// An empty memory (const, so a frontend can keep it in a `static`).
    pub const fn new() -> Self {
        Self {
            active: Mutex::new(None),
            records: Mutex::new(VecDeque::new()),
        }
    }

    /// Sets (or adds) proposal `id`'s status.
    pub fn record(&self, id: &str, kind: &str, client: &str, status: ProposalStatus) {
        let mut records = lock(&self.records);
        records.retain(|r| r.id != id);
        records.push_front(ProposalRecord {
            id: id.to_string(),
            kind: kind.to_string(),
            client: client.to_string(),
            status,
            at: now_unix(),
        });
        records.truncate(KEEP);
    }

    /// Changes the status of a recorded proposal, keeping its kind and client.
    /// A settled proposal stays settled.
    pub fn settle(&self, id: &str, status: ProposalStatus) {
        let mut records = lock(&self.records);
        if let Some(r) = records.iter_mut().find(|r| r.id == id) {
            if !r.status.is_final() {
                r.status = status;
                r.at = now_unix();
            }
        }
    }

    /// The records, newest first (`ui state`).
    pub fn records(&self) -> Vec<ProposalRecord> {
        lock(&self.records).iter().cloned().collect()
    }

    /// A proposal's dialog just opened.
    pub fn open(&self, active: Active) {
        *lock(&self.active) = Some(active);
    }

    /// Sets the text the open proposal's dialog first showed (the merge editor
    /// only knows it once the file has been read and the picks applied).
    pub fn set_proposed(&self, text: &str) {
        if let Some(active) = lock(&self.active).as_mut() {
            active.proposed = text.to_string();
        }
    }

    /// The proposal whose dialog is open, if any.
    pub fn active(&self) -> Option<Active> {
        lock(&self.active).clone()
    }

    /// Ends the active proposal (the window settled it).
    pub fn close(&self) -> Option<Active> {
        lock(&self.active).take()
    }

    /// A dialog's confirm path: when the open proposal is this dialog's, the
    /// user confirmed `text`.
    pub fn confirmed(&self, dialog: Dialog, text: &str) {
        if let Some(active) = lock(&self.active).as_mut() {
            if active.dialog == dialog {
                active.confirmed = Some(text.to_string());
            }
        }
    }

    /// The message an open tag proposal suggests for the annotated tag at `at`
    /// (its second step).
    pub fn tag_message(&self, at: Oid) -> Option<String> {
        lock(&self.active)
            .as_ref()
            .filter(|a| a.dialog == Dialog::Tag(at))
            .and_then(|a| a.tag_message.clone())
    }

    /// Whether Enter in the ref-name box must be ignored: a proposal opened it
    /// a moment ago.
    pub fn guards_enter(&self) -> bool {
        lock(&self.active).as_ref().is_some_and(|a| {
            matches!(a.dialog, Dialog::Branch(_) | Dialog::Tag(_))
                && a.opened_at.elapsed() < ENTER_GUARD
        })
    }

    /// Whether a proposed sequence run waits for the user's answer.
    pub fn sequence_pending(&self) -> bool {
        lock(&self.active)
            .as_ref()
            .is_some_and(|a| a.dialog == Dialog::Sequence && a.confirmed.is_none())
    }

    /// The user pressed Run on the sequence banner: the window starts it on
    /// its next tick.
    pub fn run_sequence(&self) {
        if let Some(active) = lock(&self.active).as_mut() {
            if active.dialog == Dialog::Sequence {
                active.confirmed = Some(active.proposed.clone());
            }
        }
        crate::redraw::poke();
    }

    /// The user dismissed the sequence banner: nothing runs, the proposal is
    /// settled as rejected.
    pub fn dismiss_sequence(&self) {
        let closed = {
            let mut slot = lock(&self.active);
            if slot.as_ref().is_some_and(|a| a.dialog == Dialog::Sequence) {
                slot.take()
            } else {
                None
            }
        };
        if let Some(active) = closed {
            self.settle(&active.id, ProposalStatus::Rejected);
            crate::redraw::poke();
        }
    }
}

/// What the split editor's plan reads as, for "edited" to compare: the plan
/// itself (messages and pieces), so moving a change is an edit too.
pub fn split_text(parts: &[gitpoulpi_core::domain::SplitPart]) -> String {
    serde_json::to_string(parts).unwrap_or_default()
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

/// What the chip and the banner call a proposal. `sequence_name` resolves a
/// sequence id to its name (the frontend's registry); `None` shows the id.
pub fn describe_proposal(
    proposal: &Proposal,
    sequence_name: impl FnOnce(&str) -> Option<String>,
) -> String {
    let short = |oid: &Oid| oid.to_string().chars().take(8).collect::<String>();
    match proposal {
        Proposal::ConflictResolution { path, .. } => msg::prop_resolution(path),
        Proposal::Reword { commit, .. } => msg::prop_reword(short(commit)),
        Proposal::SplitCommit { commit, .. } => msg::prop_split(short(commit)),
        Proposal::Rewrite { recipe } => msg::prop_rewrite(recipe.rules.len() as u64),
        Proposal::CommitMessage { .. } => msg::PROP_COMMIT_MESSAGE.get().into(),
        Proposal::Branch { name, start_point } => msg::prop_branch(name, short(start_point)),
        Proposal::Tag { name, target, .. } => msg::prop_tag(name, short(target)),
        Proposal::SequenceRun { id } => {
            msg::prop_sequence(sequence_name(id).unwrap_or_else(|| id.clone()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str, dialog: Dialog) -> Active {
        Active {
            id: id.into(),
            client: "agent".into(),
            what: "x".into(),
            dialog,
            repo: PathBuf::from("/r"),
            proposed: "v1".into(),
            tag_message: Some("release".into()),
            opened_at: Instant::now(),
            confirmed: None,
        }
    }

    #[test]
    fn records_keep_the_newest_and_a_settled_status_sticks() {
        let p = Proposals::new();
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
    fn the_active_proposal_takes_its_own_dialogs_confirm_only() {
        let p = Proposals::new();
        let oid = Oid([7; 20]);
        p.open(sample("t-a", Dialog::Tag(oid)));
        assert_eq!(p.tag_message(oid).as_deref(), Some("release"));
        assert!(p.tag_message(Oid([8; 20])).is_none());
        assert!(p.guards_enter(), "just opened");
        p.confirmed(Dialog::Branch(oid), "x");
        assert!(p.active().unwrap().confirmed.is_none(), "another dialog");
        p.confirmed(Dialog::Tag(oid), "v1");
        assert_eq!(p.close().unwrap().confirmed.as_deref(), Some("v1"));
        assert!(p.active().is_none());
    }

    #[test]
    fn two_windows_keep_their_own_proposals() {
        let (a, b) = (Proposals::new(), Proposals::new());
        a.open(sample("t-a", Dialog::CommitMessage));
        assert!(a.active().is_some());
        assert!(b.active().is_none());
    }

    #[test]
    fn dismissing_the_sequence_banner_settles_it_rejected() {
        let p = Proposals::new();
        p.record("t-seq", "sequence_run", "agent", ProposalStatus::Open);
        p.open(sample("t-seq", Dialog::Sequence));
        assert!(p.sequence_pending());
        p.run_sequence();
        assert!(!p.sequence_pending(), "answered");
        assert_eq!(p.active().unwrap().confirmed.as_deref(), Some("v1"));
        p.close();
        p.open(sample("t-seq", Dialog::Sequence));
        p.dismiss_sequence();
        assert!(p.active().is_none());
        assert_eq!(
            p.records().iter().find(|r| r.id == "t-seq").unwrap().status,
            ProposalStatus::Rejected
        );
        p.open(sample("t-tag", Dialog::Tag(Oid([1; 20]))));
        p.dismiss_sequence();
        assert!(p.active().is_some());
    }

    #[test]
    fn verdict_ignores_trailing_spaces_only() {
        assert_eq!(verdict("a\n\nb", "a  \n\nb\n"), ProposalStatus::Accepted);
        assert_eq!(verdict("a", "b"), ProposalStatus::AcceptedEdited);
    }
}
