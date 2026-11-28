//! Unread markers: what the user last saw, and the next entry after it. The
//! rules are `gitpoulpi_link::conversation_unread`; this adapts them to the
//! laid-out items.

use gitpoulpi_hosting::conversation::TimelineEntry;
use gitpoulpi_link::conversation_unread as rules;

use super::rows::Item;

/// The next unread item after `from`, wrapping around once.
pub(super) fn next(items: &[Item], from: usize) -> Option<usize> {
    rules::next_unread(items.len(), from, |i| items[i].unread)
}

/// `(time, id)` of the newest entry: what a visit leaves as "seen".
pub(super) fn newest(entries: &[TimelineEntry]) -> Option<(String, String)> {
    rules::newest(entries)
}
