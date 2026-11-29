//! The ✦ draft of a review, frontend-neutral: what the suggestion worker
//! brings back ([`Done`]), the thread digest it is given ([`BriefThread`],
//! [`brief_threads`]) and the draft a review view keeps until the reviewer
//! decides ([`Draft`]: the suggestions, the review text, the recommended
//! verdict and the head it was written against).
//!
//! Maintainer rules this follows: the AI runs only on the explicit "Suggest
//! review" action; the answer is never sent anywhere - an accepted
//! suggestion becomes an ordinary pending comment and nothing reaches the
//! host before the reviewer submits the review.
//!
//! The worker that asks the model is [`crate::review_ai_worker`] (feature
//! `ai`); this file does not depend on it.

use gitpoulpi_hosting::{ReviewEvent, ReviewThread};
use gitpoulpi_i18n::msg::review_ai as msg;
use gitpoulpi_session::AiDraft;

use crate::review_model::{item_from_session, item_to_session, Item};

/// A thread the model should not repeat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BriefThread {
    pub path: String,
    pub line: Option<u32>,
    pub resolved: bool,
    /// `(author, text)`.
    pub comments: Vec<(String, String)>,
}

/// The digests of `threads`, the way the model is told about them.
pub fn brief_threads(threads: &[ReviewThread]) -> Vec<BriefThread> {
    threads
        .iter()
        .map(|t| BriefThread {
            path: t.path.clone(),
            line: t.line.or(t.original_line),
            resolved: t.resolved,
            comments: t
                .comments
                .iter()
                .map(|c| (c.author.clone(), c.body.clone()))
                .collect(),
        })
        .collect()
}

/// What the worker brings back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub items: Vec<Item>,
    pub summary: String,
    /// The review text the model wrote (the summary when it wrote none).
    pub body: String,
    pub verdict: ReviewEvent,
    /// Files the model saw shortened / not at all.
    pub cut: usize,
    pub left_out: usize,
    /// What the context files could not give (an unreadable extra file) and
    /// which of them were shortened, for the draft card.
    pub context_notes: Vec<String>,
}

/// `Err(String::new())`: canceled.
pub type Answer = Result<Done, String>;

/// The suggestions and the text of one open review.
#[derive(Debug, Clone)]
pub struct Draft {
    pub items: Vec<Item>,
    pub summary: String,
    /// The review text of the ✦ draft, editable before it is used.
    pub body: String,
    /// The verdict the model recommends.
    pub verdict: ReviewEvent,
    /// The head the draft was written against (empty: unknown).
    pub head_sha: String,
    pub notes: Vec<String>,
    /// A run finished (so "nothing to point out" can be said).
    pub done: bool,
    next_id: u64,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            summary: String::new(),
            body: String::new(),
            verdict: ReviewEvent::Comment,
            head_sha: String::new(),
            notes: Vec::new(),
            done: false,
            next_id: 1,
        }
    }
}

impl Draft {
    /// Gives each item of `items` the next id of this draft.
    fn number(&mut self, items: &mut [Item]) {
        for item in items {
            item.id = self.next_id;
            self.next_id += 1;
        }
    }

    /// Takes in what a run brought back, written against `head_sha`.
    /// Returns the number of suggestions.
    pub fn apply(&mut self, done: Done, head_sha: String) -> usize {
        let mut items = done.items;
        self.number(&mut items);
        self.notes.clear();
        if done.cut > 0 {
            self.notes.push(msg::cut_note(done.cut as u64));
        }
        if done.left_out > 0 {
            self.notes.push(msg::left_out_note(done.left_out as u64));
        }
        self.notes.extend(done.context_notes);
        let n = items.len();
        self.items = items;
        self.summary = done.summary;
        self.body = done.body;
        self.verdict = done.verdict;
        self.head_sha = head_sha;
        self.done = true;
        n
    }

    /// The model wrote a text or suggestions the reviewer has not dealt with.
    pub fn has_draft(&self) -> bool {
        self.done && (!self.body.trim().is_empty() || !self.items.is_empty())
    }

    /// The request's head (`current_head`) moved since the draft was written.
    pub fn is_stale(&self, current_head: Option<&str>) -> bool {
        !self.head_sha.is_empty() && current_head.is_some_and(|h| h != self.head_sha)
    }

    /// What `RepoState` keeps of the draft (`None`: nothing to keep).
    pub fn to_session(&self) -> Option<AiDraft> {
        if !self.done || (self.body.trim().is_empty() && self.items.is_empty()) {
            return None;
        }
        Some(AiDraft {
            body: self.body.clone(),
            verdict: self.verdict.as_str().to_string(),
            summary: self.summary.clone(),
            items: self.items.iter().map(item_to_session).collect(),
            head_sha: self.head_sha.clone(),
        })
    }

    /// Takes back a draft kept by an earlier visit.
    pub fn restore(&mut self, draft: AiDraft) {
        let mut items: Vec<Item> = draft.items.iter().map(item_from_session).collect();
        self.number(&mut items);
        self.items = items;
        self.body = draft.body;
        self.summary = draft.summary;
        self.verdict = ReviewEvent::parse(&draft.verdict).unwrap_or(ReviewEvent::Comment);
        self.head_sha = draft.head_sha;
        self.done = true;
    }

    /// The draft is spent (submitted) or thrown away.
    pub fn clear(&mut self) {
        self.items.clear();
        self.body.clear();
        self.summary.clear();
        self.notes.clear();
        self.verdict = ReviewEvent::Comment;
        self.head_sha.clear();
        self.done = false;
    }

    /// The reviewer's own words for the review text.
    pub fn set_body(&mut self, text: &str) {
        self.body = text.trim().to_string();
    }

    /// Drops suggestion `index`; false when there is none.
    pub fn dismiss(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.items.remove(index);
            true
        } else {
            false
        }
    }

    /// Where suggestion `id` is in the list.
    pub fn position_of(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    /// `(index, suggestion)` of the suggestions about `path`.
    pub fn about(&self, path: &str) -> Vec<(usize, &Item)> {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.path == path)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review_model::Sev;

    fn item(path: &str) -> Item {
        Item {
            id: 0,
            path: path.into(),
            line: 3,
            severity: Sev::Info,
            body: "x".into(),
            anchored: false,
            place: None,
            prefix: String::new(),
        }
    }

    fn done(items: Vec<Item>) -> Done {
        Done {
            items,
            summary: "s".into(),
            body: "text".into(),
            verdict: ReviewEvent::RequestChanges,
            cut: 2,
            left_out: 0,
            context_notes: vec!["note".into()],
        }
    }

    #[test]
    fn a_run_numbers_the_suggestions_and_notes_what_was_cut() {
        let mut d = Draft::default();
        assert!(!d.has_draft());
        assert_eq!(d.apply(done(vec![item("a"), item("b")]), "h1".into()), 2);
        assert_eq!(d.items.iter().map(|i| i.id).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(d.notes.len(), 2, "the cut note and the context note");
        assert!(d.has_draft());
        assert!(!d.is_stale(Some("h1")));
        assert!(d.is_stale(Some("h2")));
        assert!(!d.is_stale(None));
        assert_eq!(d.about("b").len(), 1);
    }

    #[test]
    fn the_draft_round_trips_through_the_session_and_clears() {
        let mut d = Draft::default();
        d.apply(done(vec![item("a")]), "h".into());
        let kept = d.to_session().expect("something to keep");
        let mut back = Draft::default();
        back.restore(kept);
        assert_eq!(back.body, "text");
        assert_eq!(back.verdict, ReviewEvent::RequestChanges);
        assert_eq!(back.items.len(), 1);
        assert_eq!(back.head_sha, "h");
        back.clear();
        assert!(!back.has_draft());
        assert!(back.to_session().is_none());
    }

    #[test]
    fn dismiss_and_set_body() {
        let mut d = Draft::default();
        d.apply(done(vec![item("a")]), String::new());
        assert!(!d.dismiss(5));
        assert!(d.dismiss(0));
        d.set_body("  mine \n");
        assert_eq!(d.body, "mine");
    }
}
