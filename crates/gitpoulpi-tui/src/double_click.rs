//! The time between two presses, as the hand made them.
//!
//! A terminal does not say when a button went down: the app stamps a press
//! when it handles it. A frame that took long (a big diff, a loaded machine)
//! then adds its own time to the gap, and a quick double click read after it
//! counted as two single clicks. The event loop notes when it last found no
//! input waiting ([`queue_empty`]): a press handled now came after that
//! moment, so the time since then is the stall, not the hand's, and [`gap`]
//! takes it off.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// The most a stall takes off a gap: two slow clicks (600 ms and more) stay
/// two clicks even when the app froze over them.
const MAX_STALL: Duration = Duration::from_millis(200);

thread_local! {
    static EMPTY_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// The event loop looked for input at `now` and none was waiting.
pub(crate) fn queue_empty(now: Instant) {
    EMPTY_AT.set(Some(now));
}

/// The time between the press handled at `first` and the one handled `now`,
/// less what the app may have spent not reading input.
pub(crate) fn gap(first: Instant, now: Instant) -> Duration {
    let stall = EMPTY_AT
        .get()
        .map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
    now.saturating_duration_since(first)
        .saturating_sub(stall.min(MAX_STALL))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane_layout::DOUBLE_CLICK_WINDOW;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Falsified: without the stall taken off the first pair reads 470 ms.
    #[test]
    fn a_stall_between_two_quick_presses_does_not_split_the_double_click() {
        let first = Instant::now();
        // The queue was empty 180 ms after the first press, then a frame took
        // 290 ms with the second press waiting behind it.
        queue_empty(first + ms(180));
        assert!(gap(first, first + ms(470)) < DOUBLE_CLICK_WINDOW);
        // The same gap with the loop reading all along is two clicks.
        queue_empty(first + ms(465));
        assert!(gap(first, first + ms(470)) >= DOUBLE_CLICK_WINDOW);
        // Two slow clicks behind one long freeze stay two clicks.
        queue_empty(first);
        assert!(gap(first, first + ms(700)) >= DOUBLE_CLICK_WINDOW);
    }
}
