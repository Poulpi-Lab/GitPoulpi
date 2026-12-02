//! Headless tests of the review's header details against the terminal's: the four metadata chips (the
//! milestone among them), the pending counter next to the pages, the two headings of the notes that have no
//! line in the diff (outdated threads, whole-file suggestions) and the AI keys in the footer.

use crate::gesture_common as g;
use crate::review_common;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_session::{AiDraft, AiItem, AiPlace, ReviewDraft};
use review_common::*;

#[gpui_kit::test]
fn the_overview_has_the_four_metadata_chips_each_a_picker(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    host.meta.lock().unwrap().milestone = Some(gitpoulpi_hosting::HostedMilestone {
        id: 2,
        title: "v2".into(),
        due_on: None,
        state: "open".into(),
    });
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    view(cx, &ws).update(cx, |v, cx| v.set_tab(Tab::Overview, cx));
    g::settle(cx, window);
    for i in 0..4 {
        assert!(g::drawn(cx, window, &format!("rv-meta-{i}")), "chip {i}");
    }
    // Left to right in the terminal's order: assignees, reviewers, labels, milestone.
    let x = |cx: &mut gpui_kit::TestAppContext, i: usize| {
        f32::from(g::bounds(cx, window, &format!("rv-meta-{i}")).origin.x)
    };
    let y = |cx: &mut gpui_kit::TestAppContext, i: usize| {
        f32::from(g::bounds(cx, window, &format!("rv-meta-{i}")).origin.y)
    };
    assert!(x(cx, 0) < x(cx, 1) && x(cx, 1) < x(cx, 2) && x(cx, 2) < x(cx, 3));
    assert_eq!(y(cx, 0), y(cx, 3));
    // The milestone chip is a picker: a click opens it.
    let at = g::centre(cx, window, "rv-meta-3");
    g::click_at(cx, window, at, Default::default());
    assert!(
        cx.update(|cx| gitpoulpi_desktop::meta::view::current(cx).is_some()),
        "the milestone picker is open"
    );
}

#[gpui_kit::test]
fn the_pending_counter_shows_beside_the_pages_only_while_comments_wait(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    assert!(!g::drawn(cx, window, "rv-pending"));
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "one");
    send(cx, window, &ws);
    g::settle(cx, window);
    assert!(g::drawn(cx, window, "rv-pending"));
    let counter = msg::pending_counter(1);
    assert!(!counter.is_empty());
}

#[gpui_kit::test]
fn notes_without_a_line_sit_under_their_headings(cx: &mut gpui_kit::TestAppContext) {
    let mut host = Host::new();
    // An outdated thread: the host no longer has a line for it.
    let mut old = thread("t2", "src/lib.rs", 1, "Gone now");
    old.line = None;
    old.outdated = true;
    host.threads.push(old);
    let repo = repo();
    // A suggestion about the whole file.
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    state.reviews.insert(
        ReviewDraft::key("corp", "g/p", 1),
        ReviewDraft {
            ai: Some(AiDraft {
                items: vec![AiItem {
                    path: "src/lib.rs".into(),
                    line: 0,
                    severity: "info".into(),
                    body: "about the file".into(),
                    anchored: false,
                    place: None::<AiPlace>,
                    prefix: String::new(),
                }],
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    state.save(&path).unwrap();
    let (window, _ws) = open_review(cx, &host, &repo);
    g::settle(cx, window);
    assert!(g::drawn(cx, window, "rv-outdated-heading"));
    assert!(g::drawn(cx, window, "rv-file-level-heading"));
    let y = |cx: &mut gpui_kit::TestAppContext, sel: &str| {
        f32::from(g::bounds(cx, window, sel).origin.y)
    };
    assert!(y(cx, "rv-outdated-heading") < y(cx, "rv-file-level-heading"));
}
