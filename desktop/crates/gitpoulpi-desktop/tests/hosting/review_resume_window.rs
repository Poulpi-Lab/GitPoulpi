//! Coming back to a review in progress after a restart, as the terminal UI's `review_view::resume`: the
//! review writes its place as the repository's marker, the next window on the repository reopens the
//! request and lands on the page and the file it was left on, and closing the review clears the marker.
//! A fake host stands in for the server; the config and the repository are temporary.

use crate::review_common;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_desktop::app;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::panels::review::ReviewView;
use gpui_kit::{Entity, TestAppContext};
use review_common::*;

use crate::gesture_common::{centre, click_at, settle};

fn mark(repo: &gitpoulpi_testkit::FixtureRepo) -> Option<gitpoulpi_session::ReviewResume> {
    gitpoulpi_link::review_resume::repo_mark(repo.root())
}

fn place(cx: &mut TestAppContext, v: &Entity<ReviewView>) -> (Tab, Option<String>) {
    v.read_with(cx, |v, cx| (v.tab(), v.current_path(cx)))
}

#[gpui_kit::test]
fn a_review_left_open_reopens_on_its_page_and_file_and_closing_it_forgets_it(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    // The second file, clicked in the Files page's list.
    let at = centre(cx, window, "rv-file-status-1");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    settle(cx, window);
    let v = view(cx, &ws);
    let left = place(cx, &v);
    assert_eq!(left.0, Tab::Files);
    let file = left.1.clone().expect("a file is selected");
    let m = mark(&repo).expect("the open review is marked");
    assert_eq!((m.number, m.pos.tab.as_str()), (1, "files"));
    assert_eq!(m.pos.file, file);
    // "A restart": a new window on the repository, its Log only.
    let backend = Backend::start(repo.root()).unwrap();
    let (window2, ws2) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    wait_until(cx, "the review back", |cx| {
        review(cx, &ws2)
            .is_some_and(|v| v.read_with(cx, |v, _| v.loaded().is_some() && !v.resume_pending()))
    });
    settle(cx, window2);
    let v2 = view(cx, &ws2);
    assert_eq!(place(cx, &v2), (Tab::Files, Some(file)));
    // Closing it (Esc from the list) clears the marker: the next start shows the Log.
    focus_review(cx, window2, &ws2);
    key(cx, window2, "escape");
    settle(cx, window2);
    assert!(review(cx, &ws2).is_none(), "Esc closed the review");
    assert!(mark(&repo).is_none(), "nothing to reopen");
}
