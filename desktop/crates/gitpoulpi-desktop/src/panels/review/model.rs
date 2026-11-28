//! The review's plain data: what hangs on a file (threads, pending comments, suggestions), the
//! conversions between the host's pending comment and the one kept in the draft file, and the verdicts.
//! No window in here, so the rules are tested without one.

use gitpoulpi_hosting::{DiffSide, PendingComment, ReviewEvent, ReviewThread};
use gitpoulpi_session::{AiItem, DraftComment, DraftSide, ReviewDraft};

/// What can hang on a line of a file, in the order they are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    /// Index into the host's threads.
    Thread(usize),
    /// Index into the draft's pending comments.
    Pending(usize),
    /// Index into the draft's open suggestions.
    Suggestion(usize),
}

/// One entry of the notes under a file's diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    /// The line it hangs on (`0`: about the file), and which column of the diff.
    pub line: u32,
    pub side: DiffSide,
}

/// The notes of `path`: its threads, its pending comments and its suggestions, by line.
pub fn notes_for(path: &str, threads: &[ReviewThread], draft: &ReviewDraft) -> Vec<Note> {
    let mut notes: Vec<Note> = Vec::new();
    for (i, t) in threads.iter().enumerate().filter(|(_, t)| t.path == path) {
        let (side, line) = t.anchor().unwrap_or((t.side, 0));
        notes.push(Note {
            kind: NoteKind::Thread(i),
            line,
            side,
        });
    }
    for (i, c) in draft
        .comments
        .iter()
        .enumerate()
        .filter(|(_, c)| c.path == path)
    {
        notes.push(Note {
            kind: NoteKind::Pending(i),
            line: c.line,
            side: side_of(c.side),
        });
    }
    if let Some(ai) = &draft.ai {
        for (i, s) in ai.items.iter().enumerate().filter(|(_, s)| s.path == path) {
            let place = s.place.as_ref();
            notes.push(Note {
                kind: NoteKind::Suggestion(i),
                line: place.map_or(s.line, |p| p.line),
                side: place.map_or(DiffSide::New, |p| side_of(p.side)),
            });
        }
    }
    // Stable: on one line the threads come first, then pending, then suggestions.
    notes.sort_by_key(|n| n.line);
    notes
}

pub fn side_of(side: DraftSide) -> DiffSide {
    match side {
        DraftSide::Old => DiffSide::Old,
        DraftSide::New => DiffSide::New,
    }
}

/// A pending comment as the host call takes it.
pub fn pending_of(c: &DraftComment) -> PendingComment {
    PendingComment {
        path: c.path.clone(),
        previous_path: c.previous_path.clone(),
        line: c.line,
        side: side_of(c.side),
        start_line: c.start_line,
        other_line: c.other_line,
        body: c.body.clone(),
    }
}

/// A comment of the pending review as the draft file keeps it.
pub fn draft_of(c: &PendingComment) -> DraftComment {
    DraftComment {
        path: c.path.clone(),
        previous_path: c.previous_path.clone(),
        line: c.line,
        side: match c.side {
            DiffSide::Old => DraftSide::Old,
            DiffSide::New => DraftSide::New,
        },
        start_line: c.start_line,
        other_line: c.other_line,
        body: c.body.clone(),
    }
}

/// The comment an accepted suggestion becomes: the model's words with the prefix it asked for, at its
/// place (a suggestion with no place in the diff is not acceptable).
pub fn accepted(item: &AiItem, body: Option<&str>) -> Option<DraftComment> {
    let place = item.place.as_ref()?;
    let words = body.unwrap_or(&item.body);
    Some(DraftComment {
        path: item.path.clone(),
        previous_path: None,
        line: place.line,
        side: place.side.clone(),
        start_line: place.start_line,
        other_line: place.other_line,
        body: format!("{}{}", item.prefix, words),
    })
}

/// The verdicts, in the order the dialog offers them.
pub const VERDICTS: [ReviewEvent; 3] = [
    ReviewEvent::Comment,
    ReviewEvent::Approve,
    ReviewEvent::RequestChanges,
];

/// `12` or `10-12`: what a pending comment's heading shows.
pub fn range_label(c: &DraftComment) -> String {
    match c.start_line {
        Some(s) if s != c.line => format!("{s}-{}", c.line),
        _ => c.line.to_string(),
    }
}

/// The verdict a draft recommends (`approve`, `request-changes`, `comment`).
pub fn verdict_of(word: &str) -> ReviewEvent {
    ReviewEvent::parse(word).unwrap_or(ReviewEvent::Comment)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_session::{AiDraft, AiPlace};

    fn comment(path: &str, line: u32) -> DraftComment {
        DraftComment {
            path: path.into(),
            previous_path: None,
            line,
            side: "new".into(),
            start_line: None,
            other_line: None,
            body: "why?".into(),
        }
    }

    #[test]
    fn notes_are_the_files_own_and_ordered_by_line() {
        let draft = ReviewDraft {
            comments: vec![comment("a.rs", 9), comment("b.rs", 1), comment("a.rs", 3)],
            ..Default::default()
        };
        let notes = notes_for("a.rs", &[], &draft);
        assert_eq!(
            notes.iter().map(|n| (n.kind, n.line)).collect::<Vec<_>>(),
            vec![(NoteKind::Pending(2), 3), (NoteKind::Pending(0), 9)]
        );
    }

    #[test]
    fn a_pending_comment_survives_the_trip_through_the_draft() {
        let mut c = comment("a.rs", 12);
        c.start_line = Some(10);
        c.other_line = Some(7);
        assert_eq!(draft_of(&pending_of(&c)), c);
        assert_eq!(range_label(&c), "10-12");
        assert_eq!(range_label(&comment("a.rs", 4)), "4");
    }

    #[test]
    fn an_accepted_suggestion_keeps_its_place_and_prefix() {
        let item = AiItem {
            path: "a.rs".into(),
            line: 3,
            severity: "issue".into(),
            body: "bug".into(),
            anchored: true,
            place: Some(AiPlace {
                side: "old".into(),
                line: 3,
                other_line: None,
                start_line: None,
            }),
            prefix: "(about line 3) ".into(),
        };
        let c = accepted(&item, None).unwrap();
        assert_eq!((c.side.as_str(), c.line), ("old", 3));
        assert_eq!(c.body, "(about line 3) bug");
        let mut nowhere = item.clone();
        nowhere.place = None;
        assert!(accepted(&nowhere, None).is_none());
        let _ = AiDraft::default();
    }
}
