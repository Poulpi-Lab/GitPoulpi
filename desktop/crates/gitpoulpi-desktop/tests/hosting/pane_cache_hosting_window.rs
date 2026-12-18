//! The PULL REQUESTS and ISSUES lists are drawn inside the Refs pane but are an entity of their own: a
//! change of theirs (an answer of the host, their cursor) notifies them, not the pane. The pane, drawn from
//! its cache in the Log's frames (`util::pane_cache`), must still show it.
//!
//! Falsified: without the Refs pane observing its hosting lists (`RefsPanel::new`), the moved cursor is
//! left behind (the frame with the pane's cache differs from a fresh one).

use crate::hosting_common::*;
use crate::pane_cache_common::fresh_cached;

use gitpoulpi_link::hosting_rows::{HostingList, HostingRow, PrGroup};
use gpui_kit::{AppContext as _, TestAppContext};

#[gpui_kit::test]
fn a_change_of_the_hosting_lists_alone_is_drawn_in_the_cached_refs_pane(cx: &mut TestAppContext) {
    gitpoulpi_desktop::util::pane_cache::set_enabled(true);
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "at start");

    // The lists' cursor moves (their own update: no command, no notify of the pane).
    let h = hosting(cx, &ws);
    let (list, row) = h
        .read_with(cx, |h, _| h.find_item("Fix the thing 11"))
        .expect("the issue is listed");
    h.update(cx, |h, cx| h.select(list, row, cx));
    fresh_cached(cx, window, &ws, "after the issues' cursor moved");

    // It moves to the requests' folded group, which unfolds (the requests are listed).
    h.update(cx, |h, cx| {
        h.select(HostingList::Pulls, HostingRow::Group(PrGroup::All), cx)
    });
    fresh_cached(
        cx,
        window,
        &ws,
        "after the cursor went to the requests' group",
    );
    cx.update_window(window, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    assert!(
        !item_labels(cx, &ws, HostingList::Pulls).is_empty(),
        "the group unfolded"
    );
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after the requests' group unfolded");
}
