//! A window left open on a repository nobody touches: the link's 2 s poll reads it again and again, and a
//! refresh that read nothing new wakes no one, so the window takes nothing. Those refreshes must not pile
//! up in the link, each holding the whole Log: they did, about 1 MB a second on a repository of a few
//! thousand commits (tens of GB overnight). The window is opened and drawn, what the first load left is
//! taken, then the window stays idle for four polls without being woken; at most one refresh may wait
//! then. Afterwards a change in the working tree still reaches the window.
//!
//! Falsified: with `OutcomeSender::send_quiet` queueing every quiet refresh on the channel again
//! (`gitpoulpi-link`), four or five refreshes wait.

use crate::commit_ops_common::wait_until;
use crate::log_audit_common::*;

use gpui_kit::TestAppContext;
use std::time::{Duration, Instant};

fn take_waiting(cx: &mut TestAppContext, win: &Win) -> usize {
    win.ws.read_with(cx, |ws, _| {
        ws.backend()
            .with_link(|link| link.outcome_rx.try_iter().count())
    })
}

#[gpui_kit::test]
fn an_idle_window_does_not_pile_up_the_polls_refreshes(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    // The first load's follow-ups and a first poll, then a clean start.
    std::thread::sleep(Duration::from_millis(2500));
    cx.run_until_parked();
    redraw(cx, &mut win);
    take_waiting(cx, &win);

    // Idle: nothing runs the window, the link keeps polling on its own thread.
    let idle = Instant::now();
    std::thread::sleep(Duration::from_millis(8500));
    let waiting = take_waiting(cx, &win);
    assert!(
        waiting <= 1,
        "{waiting} refreshes wait after {:?} idle (a poll every 2 s)",
        idle.elapsed()
    );

    // Still live: a new file shows up in the working tree the window reads.
    std::fs::write(win.repo.root().join("fresh.txt"), "fresh\n").unwrap();
    let before = win.ws.read_with(cx, |ws, _| ws.live_refreshes());
    wait_until(cx, "the refresh that sees the new file", |cx| {
        win.ws.read_with(cx, |ws, _| ws.live_refreshes()) > before
    });
}
