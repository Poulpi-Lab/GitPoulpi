//! Headless tests of the review's header details against the terminal's: the four metadata chips (the
//! milestone among them), the pending counter next to the pages, the two headings of the notes that have no
//! line in the diff (outdated threads, whole-file suggestions) and the AI keys in the footer.

use crate::gesture_common as g;
use crate::review_common;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_session::{AiDraft, AiItem, AiPlace, ReviewDraft};
use review_common::*;

/// The review's buttons are the terminal UI's `dialog_kit::button`s: filled cells, no frame.
///
/// Falsified: with the framed buttons back, the frame check fails. (The frames around the body and the
/// timeline, also gone, are not in the headless scene's border quads, so they are not checked here.)
#[gpui_kit::test]
fn the_review_buttons_are_filled_cells(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, _ws) = open_review_on_overview(cx, &host, &repo);
    g::settle(cx, window);
    let skin = g::window_skin(cx);
    for sel in ["rv-refresh", "rv-checkout", "rv-close"] {
        let b = g::bounds(cx, window, sel);
        let fill = g::fills(cx, window)
            .into_iter()
            .filter(|p| g::within(&p.bounds, &b) && p.bounds.size.width >= b.size.width * 0.9)
            .find(|p| p.color == skin.button);
        assert!(fill.is_some(), "{sel} is a filled cell");
        let from = fill.map_or(0, |p| p.index);
        let frames = g::border_lines(cx, window)
            .into_iter()
            .filter(|p| p.index >= from && g::within(&p.bounds, &b))
            .count();
        assert_eq!(frames, 0, "{sel} has no frame");
    }
}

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
fn where_nothing_can_be_edited_the_four_are_plain_muted_text(cx: &mut gpui_kit::TestAppContext) {
    // The terminal UI draws them as buttons only where the host takes edits; a Gerrit change's are plain
    // muted text, no frame, and a click opens nothing.
    let host = Host::gerrit();
    let gerrit_repo = repo();
    let gerrit = gitpoulpi_config::Integration::new(
        "corp",
        gitpoulpi_config::IntegrationKind::Gerrit,
        "https://gitlab.example.com",
    );
    let (window, ws) = open_review_on_overview_as(cx, &host, &gerrit_repo, gerrit);
    let skin = g::window_skin(cx);
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.can_edit_meta()));
    for i in 0..4 {
        assert_eq!(
            g::text_color_of(cx, window, &format!("rv-meta-{i}")),
            skin.muted
        );
        let frame = gitpoulpi_desktop::weight::drawn_color(&format!("rv-meta-{i}-frame"));
        assert_eq!(frame.map(|c| c.a), Some(0.0), "no frame on {i}");
    }
    let at = g::centre(cx, window, "rv-meta-0");
    g::click_at(cx, window, at, Default::default());
    assert!(cx.update(|cx| gitpoulpi_desktop::meta::view::current(cx).is_none()));
    // Where the host takes edits, each is a framed button.
    let host = Host::new();
    let repo2 = repo();
    let (window, _ws) = open_review_on_overview(cx, &host, &repo2);
    gitpoulpi_desktop::weight::forget();
    g::settle(cx, window);
    let frame = gitpoulpi_desktop::weight::drawn_color("rv-meta-0-frame");
    assert_eq!(frame, Some(skin.border));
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

/// The header (facts, pending counter, chips) belongs to the view, not to the Overview: every page shows
/// the same one, as the terminal draws it above all three pages.
#[gpui_kit::test]
fn the_facts_the_pending_counter_and_the_chips_are_one_header_over_every_page(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "one");
    send(cx, window, &ws);
    g::settle(cx, window);
    let mut seen = Vec::new();
    for tab in [Tab::Overview, Tab::Files, Tab::Commits] {
        view(cx, &ws).update(cx, |v, cx| v.set_tab(tab, cx));
        g::settle(cx, window);
        for sel in [
            "rv-header",
            "rv-facts",
            "rv-pending",
            "rv-meta-0",
            "rv-meta-3",
        ] {
            assert!(g::drawn(cx, window, sel), "{sel} on {tab:?}");
        }
        // The counter is the right end of the facts row; the chips are under it.
        let (facts, pending, chip) = (
            g::bounds(cx, window, "rv-facts"),
            g::bounds(cx, window, "rv-pending"),
            g::bounds(cx, window, "rv-meta-0"),
        );
        assert!(pending.right() <= facts.right() + gpui_kit::px(1.0));
        assert!(pending.left() > facts.left() + facts.size.width / 2.0);
        assert!(chip.top() >= facts.bottom() - gpui_kit::px(1.0));
        seen.push(g::bounds(cx, window, "rv-header").size);
    }
    assert!(seen.windows(2).all(|w| w[0] == w[1]), "{seen:?}");
}

/// The headings of the notes that have no line sit in the diff's own row list, after the hunks (the
/// terminal's `trailing` rows), not in a panel of their own.
#[gpui_kit::test]
fn the_outdated_and_file_level_headings_are_rows_of_the_diff_after_its_hunks(
    cx: &mut gpui_kit::TestAppContext,
) {
    let mut host = Host::new();
    let mut old = thread("t2", "src/lib.rs", 1, "Gone now");
    old.line = None;
    old.outdated = true;
    host.threads.push(old);
    let repo = repo();
    let (window, _ws) = open_review(cx, &host, &repo);
    g::settle(cx, window);
    assert!(g::drawn(cx, window, "rv-outdated-heading"));
    let (heading, body) = (
        g::bounds(cx, window, "rv-outdated-heading"),
        g::bounds(cx, window, "diff-body"),
    );
    assert!(
        heading.top() >= body.top() && heading.bottom() <= body.bottom(),
        "{heading:?} inside {body:?}"
    );
    // After the last hunk line, not before it.
    let last_row = g::bounds(cx, window, "drow-0");
    assert!(heading.top() > last_row.top());
}

/// Esc on the comment box asks "Discard changes?" when it holds text that differs from what it opened with
/// (the terminal's `ComposeBox`, `Guard::ConfirmWhenDirty`); an untouched box closes at once. Keep
/// editing is the answer that leaves everything as it was.
#[gpui_kit::test]
fn escape_on_a_typed_comment_asks_to_discard_and_an_untouched_box_closes_at_once(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    let composing = |cx: &mut gpui_kit::TestAppContext| {
        view(cx, &ws).read_with(cx, |v, _| v.composing().is_some())
    };
    let asked = |cx: &mut gpui_kit::TestAppContext| {
        cx.update(|cx| gitpoulpi_desktop::dialogs::any_open(cx))
    };
    // Untouched: no question.
    key(cx, window, "c");
    assert!(composing(cx));
    key(cx, window, "escape");
    assert!(!asked(cx) && !composing(cx), "closed at once");
    // Typed: the question, Keep editing leaves the text, Discard closes the box.
    key(cx, window, "c");
    type_composer(cx, window, &ws, "half a thought");
    key(cx, window, "escape");
    assert!(asked(cx), "asks first");
    assert!(composing(cx), "nothing is thrown away yet");
    answer_question(cx, window, 0);
    assert!(composing(cx));
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, cx| v.composer_text(cx)),
        "half a thought"
    );
    key(cx, window, "escape");
    assert!(asked(cx));
    answer_question(cx, window, 1);
    assert!(!composing(cx), "Discard closes the box");
    assert!(!asked(cx));
}
