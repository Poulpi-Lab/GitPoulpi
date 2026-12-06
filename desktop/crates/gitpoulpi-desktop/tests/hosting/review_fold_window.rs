//! Threads in the review's diff as the terminal UI shows them: a resolved thread is folded to one line
//! (when the request is read, and as soon as `x` resolves it; reopening unfolds it), and the threads
//! with no line in the diff sit under a bold heading in the warning colour. A fake host stands in for the
//! server; the config and the repository are temporary.

use crate::review_common;

use gitpoulpi_desktop::panels::review::heading_color;
use gitpoulpi_desktop::theme::Skin;
use review_common::*;

use crate::gesture_common::{bounds, drawn};

#[gpui_kit::test]
fn a_resolved_thread_is_folded_to_one_line_and_x_folds_or_unfolds_it(
    cx: &mut gpui_kit::TestAppContext,
) {
    let mut host = Host::new();
    let mut done = thread("t2", "src/lib.rs", 3, "Settled long ago.");
    done.resolved = true;
    host.threads.push(done);
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    let v = view(cx, &ws);
    // Read from the host: the resolved one is folded, the open one is not.
    assert!(v.read_with(cx, |v, _| v.is_folded("t2") && !v.is_folded("t1")));
    // `x` on the open thread resolves it and folds it to one line; `x` again reopens and unfolds it.
    focus_review(cx, window, &ws);
    let tall = bounds(cx, window, "rv-note-0").size.height;
    key(cx, window, "tab x");
    wait_until(cx, "the resolve", |cx| {
        v.read_with(cx, |v, _| v.loaded().unwrap().host.threads[0].resolved)
    });
    assert!(v.read_with(cx, |v, _| v.is_folded("t1")), "resolving folds");
    let short = bounds(cx, window, "rv-note-0").size.height;
    assert!(short < tall, "one line: {short:?} < {tall:?}");
    key(cx, window, "x");
    wait_until(cx, "the reopen", |cx| {
        v.read_with(cx, |v, _| !v.loaded().unwrap().host.threads[0].resolved)
    });
    assert!(
        v.read_with(cx, |v, _| !v.is_folded("t1")),
        "reopening unfolds"
    );
}

#[gpui_kit::test]
fn the_threads_outside_the_lines_shown_sit_under_a_heading_in_the_warning_colour(
    cx: &mut gpui_kit::TestAppContext,
) {
    let mut host = Host::new();
    host.threads
        .push(thread("t9", "src/lib.rs", 40, "About a line far below."));
    let repo = repo();
    let (window, _ws) = open_review(cx, &host, &repo);
    assert!(drawn(cx, window, "rv-outdated-heading"));
    let skin = cx.update(|cx| cx.global::<Skin>().clone());
    assert_eq!(heading_color(&skin), skin.warning);
    assert_ne!(heading_color(&skin), skin.muted);
}

/// Bold where the terminal UI is bold: the review's panel title, and an entry's author (the rest of its
/// head plain, `conversation_ui/paint.rs`); the file list's block title is plain (`draw.rs` `block`).
///
/// Falsified: with the old semibold title or the old one-piece semibold head, the title and the author
/// are not bold; with the old semibold list title, it is not plain.
#[gpui_kit::test]
fn the_title_and_the_authors_are_bold_and_the_list_title_plain(cx: &mut gpui_kit::TestAppContext) {
    use crate::gesture_common::is_bold;
    let host = Host::new();
    let repo = repo();
    let (window, _ws) = open_review_on_overview(cx, &host, &repo);
    assert!(is_bold(cx, window, "rv-title"));
    assert!(is_bold(cx, window, "item-opening-author"));
    let (window, _ws) = open_review(cx, &host, &repo);
    assert!(!is_bold(cx, window, "rv-files-title"));
}
