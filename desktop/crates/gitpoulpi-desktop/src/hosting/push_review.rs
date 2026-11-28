//! "Push for review": a Gerrit change is created by pushing `HEAD` to `refs/for/<branch>`, never by an API
//! call. With the PULL REQUESTS section linked to a Gerrit project, the section's `+` button and the palette
//! rows *Hosting: Create Pull Request...* and *Hosting: Push for Review...* land here: a list of the
//! branches a change can target (the ones the listed changes already target, else `main` / `master`), and
//! the pick starts the push as an ordinary action. The push is not undoable from the app: abandon the
//! change in Gerrit. Restated from the terminal UI's `hosting_ui::push_review`.

use gitpoulpi_i18n::msg;

use super::act::Effect;
use super::state::HostingUi;

impl HostingUi {
    /// The branches a change can target, most used first.
    pub fn review_branches(&self) -> Vec<String> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        if let Some(snap) = self.linked_snapshot() {
            for pr in &snap.prs {
                match counts.iter_mut().find(|(b, _)| *b == pr.target_branch) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((pr.target_branch.clone(), 1)),
                }
            }
        }
        counts.sort_by_key(|c| std::cmp::Reverse(c.1));
        let mut out: Vec<String> = counts.into_iter().map(|(b, _)| b).collect();
        if out.is_empty() {
            out = vec!["main".to_string(), "master".to_string()];
        }
        out
    }

    /// The pick: push to that branch's review ref on the project's remote.
    pub fn push_review_effect(&self, branch: String) -> Effect {
        let Some(snap) = self.linked_snapshot() else {
            return Effect::Message(msg::hosting_ui::WHY_NO_PUSH_REVIEW.get().to_string());
        };
        let remote = match snap.remote.as_str() {
            "" => "origin".to_string(),
            r => r.to_string(),
        };
        Effect::PushForReview { remote, branch }
    }
}
