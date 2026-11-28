//! Unread markers of a conversation: what the user last saw, and the next
//! entry after it.
//!
//! The mark is the time of the newest entry shown at the last visit
//! (`RepoState::conversation_seen`); an entry strictly after it, written by
//! someone else, is unread. A conversation visited for the first time has no
//! mark, so nothing in it is "new".
//!
//! How a frontend uses it: flag each timeline entry with [`is_unread`] (the
//! saved mark, the viewer's login from the posting identity), jump with
//! [`next_unread`], and on leaving the view save [`newest`] as the new mark.
//! [`entry_key`] is the stable key an entry's row is remembered under.

use gitpoulpi_hosting::conversation::{Actor, TimelineEntry};

/// A stable key for one timeline entry: `c<id>` for a comment, `r` a review,
/// `t` a code thread, `e` an event.
pub fn entry_key(entry: &TimelineEntry) -> String {
    match entry {
        TimelineEntry::Comment(c) => format!("c{}", c.id),
        TimelineEntry::Review(r) => format!("r{}", r.id),
        TimelineEntry::Thread(t) => format!("t{}", t.id),
        TimelineEntry::Event(e) => format!("e{}", e.id),
    }
}

fn is_me(me: &Option<String>, author: &Actor) -> bool {
    me.as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case(&author.login))
}

/// Whether the entry was written by the viewer `me` (a thread counts by its
/// last comment, an event by its actor).
pub fn entry_is_mine(entry: &TimelineEntry, me: &Option<String>) -> bool {
    match entry {
        TimelineEntry::Comment(c) => is_me(me, &c.author),
        TimelineEntry::Review(r) => is_me(me, &r.author),
        TimelineEntry::Thread(t) => t.comments.last().is_some_and(|c| is_me(me, &c.author)),
        TimelineEntry::Event(e) => e.actor.as_ref().is_some_and(|a| is_me(me, a)),
    }
}

/// Whether `entry` is unread: strictly after `seen_at` (`None`: nothing is)
/// and not written by the viewer.
pub fn is_unread(entry: &TimelineEntry, seen_at: Option<&str>, me: &Option<String>) -> bool {
    seen_at.is_some_and(|seen| entry.at() > seen) && !entry_is_mine(entry, me)
}

/// The next unread item after `from` among `len` items, wrapping around once;
/// `unread(i)` says whether item `i` is. `None` when no other item is unread.
pub fn next_unread(len: usize, from: usize, unread: impl Fn(usize) -> bool) -> Option<usize> {
    (1..=len)
        .map(|d| (from + d) % len.max(1))
        .find(|&i| i < len && unread(i) && i != from)
}

/// `(time, id)` of the newest entry: what a visit leaves as "seen".
pub fn newest(entries: &[TimelineEntry]) -> Option<(String, String)> {
    entries
        .iter()
        .max_by(|a, b| a.at().cmp(b.at()))
        .map(|e| (e.at().to_string(), entry_key(e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_hosting::conversation::{Comment, Markup, MarkupFlavor};

    fn comment(id: &str, login: &str, at: &str) -> TimelineEntry {
        TimelineEntry::Comment(Comment {
            id: id.into(),
            author: Actor {
                login: login.into(),
                ..Default::default()
            },
            body: Markup::new("", MarkupFlavor::PlainText),
            created_at: at.into(),
            updated_at: None,
            edited: false,
            reactions: Vec::new(),
            in_reply_to: None,
            discussion_id: None,
            internal: false,
            can_edit: None,
            can_delete: None,
            web_url: None,
        })
    }

    #[test]
    fn an_entry_after_the_mark_by_someone_else_is_unread() {
        let me = Some("Me".to_string());
        let theirs = comment("1", "other", "2026-01-02T00:00:00Z");
        let mine = comment("2", "me", "2026-01-02T00:00:00Z");
        let old = comment("3", "other", "2026-01-01T00:00:00Z");
        let seen = Some("2026-01-01T00:00:00Z");
        assert!(is_unread(&theirs, seen, &me));
        assert!(!is_unread(&mine, seen, &me), "own entries are never new");
        assert!(!is_unread(&old, seen, &me), "strictly after");
        assert!(!is_unread(&theirs, None, &me), "no mark: nothing is new");
    }

    #[test]
    fn next_unread_wraps_once_and_skips_the_current_item() {
        let flags = [true, false, true, false];
        assert_eq!(next_unread(4, 0, |i| flags[i]), Some(2));
        assert_eq!(next_unread(4, 2, |i| flags[i]), Some(0));
        assert_eq!(next_unread(4, 1, |i| flags[i]), Some(2));
        assert_eq!(next_unread(2, 0, |i| [true, false][i]), None);
        assert_eq!(next_unread(0, 0, |_| true), None);
    }

    #[test]
    fn the_newest_entry_is_the_mark_a_visit_leaves() {
        let entries = [
            comment("1", "a", "2026-01-01T00:00:00Z"),
            comment("2", "a", "2026-01-03T00:00:00Z"),
            comment("3", "a", "2026-01-02T00:00:00Z"),
        ];
        assert_eq!(
            newest(&entries),
            Some(("2026-01-03T00:00:00Z".to_string(), "c2".to_string()))
        );
        assert_eq!(newest(&[]), None);
    }
}
