//! The full path behind a file row that was cut in the middle.
//!
//! A row whose path does not fit shows `dir/sub…/name.rs`; hovering it for a
//! moment shows the whole path in the usual tooltip. The row builders
//! [`record`] the hovered row while a frame is drawn, and the overlay pass of
//! the same frame [`take`]s it, so a row that is no longer hovered (or no
//! longer cut) leaves nothing behind. Draw runs on the UI thread only.

use std::cell::RefCell;
use std::hash::{Hash, Hasher};

/// `(path, column, row)` of the hovered, cut row.
type Tip = (String, u16, u16);

thread_local! {
    static TIP: RefCell<Option<Tip>> = const { RefCell::new(None) };
}

/// The row at `(col, row)` shows a cut form of `full`.
pub(crate) fn record(full: String, col: u16, row: u16) {
    TIP.with(|t| *t.borrow_mut() = Some((full, col, row)));
}

/// The recorded row of this frame, once: `(tooltip key, path, col, row)`.
pub(crate) fn take() -> Option<(u64, String, u16, u16)> {
    let (full, col, row) = TIP.with(|t| t.borrow_mut().take())?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    full.hash(&mut h);
    Some((h.finish(), full, col, row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taken_once_and_keyed_by_the_path() {
        record("a/b.rs".into(), 3, 4);
        let (k1, full, col, row) = take().unwrap();
        assert_eq!((full.as_str(), col, row), ("a/b.rs", 3, 4));
        assert!(take().is_none());
        record("a/c.rs".into(), 3, 4);
        assert_ne!(take().unwrap().0, k1);
    }
}
