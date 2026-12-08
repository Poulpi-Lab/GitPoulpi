//! The vim-style count prefix (`3j`, `10k`, `4` then Down): the terminal UI's `pending_count`
//! (`chrome::is_count_digit` / `accumulate_count`).
//!
//! A bare digit typed while a list pane has the keyboard (and no text field, popup or dialog does) is not
//! a key of its own: it starts or extends the count (`0` only once a count is pending). The next key of
//! any other kind spends it: the interceptor moves the pending count into `Armed` before that key is
//! dispatched, the pane's move handler asks [`take`] for it, and the key after that finds nothing armed,
//! so a count never leaks into a later `j`.

use gpui_kit::{App, Global, KeystrokeEvent};

/// Upper bound of a count (the terminal UI's `MAX_PENDING_COUNT`).
const MAX: u32 = 9999;

/// The contexts of the panes whose rows a count moves over.
const PANES: [&str; 4] = ["GpLog", "GpRefs", "GpCommitColumn", "GpHosting"];

#[derive(Default)]
struct Count {
    /// The digits typed so far.
    pending: Option<u32>,
    /// The count the key now being dispatched carries.
    armed: Option<u32>,
}
impl Global for Count {}

fn is_count_digit(c: char, pending: Option<u32>) -> bool {
    c.is_ascii_digit() && (c != '0' || pending.is_some())
}

/// The interceptor's turn for a plain key (no prefix waits, no popup or dialog has it). True when the key
/// was a count digit and is used up.
pub fn on_key(event: &KeystrokeEvent, cx: &mut App) -> bool {
    let ks = &event.keystroke;
    let in_pane = event
        .context_stack
        .iter()
        .any(|c| PANES.iter().any(|p| c.contains(p)))
        && !event.context_stack.iter().any(|c| c.contains("Input"));
    let state = cx.default_global::<Count>();
    let plain = !(ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform);
    if in_pane && plain && !ks.modifiers.shift {
        if let Some(c) = ks.key.chars().next().filter(|_| ks.key.len() == 1) {
            if is_count_digit(c, state.pending) {
                let digit = c.to_digit(10).unwrap_or(0);
                state.pending = Some(
                    state
                        .pending
                        .unwrap_or(0)
                        .saturating_mul(10)
                        .saturating_add(digit)
                        .min(MAX),
                );
                return true;
            }
        }
    }
    state.armed = state.pending.take();
    false
}

/// The count the key being dispatched carries, once (1 when none was typed).
pub fn take(cx: &mut App) -> isize {
    let state = cx.default_global::<Count>();
    state.armed.take().unwrap_or(1).max(1) as isize
}

/// Drops a count typed and not used (a prefix chord or a popup took the next key).
pub fn clear(cx: &mut App) {
    let state = cx.default_global::<Count>();
    state.pending = None;
    state.armed = None;
}

/// The digits typed so far (tests and the status line).
pub fn pending(cx: &App) -> Option<u32> {
    cx.try_global::<Count>().and_then(|c| c.pending)
}
