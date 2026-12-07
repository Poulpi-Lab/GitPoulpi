//! Headless tests of the review view on the real main window, against a fake host (no socket, no token,
//! a temporary config folder and a fixture repository): opening it from a request's row and its menu, the
//! pages, the files with their viewed marks, a comment on a line or on selected lines (pending, kept in
//! the draft file the terminal UI reads), editing and deleting it, replying to a thread and resolving it
//! (posted at once), the suggestions of a draft, Finish review with a verdict, discarding the pending
//! review (asked first), the keys and the palette, and closing. Nothing a review does is journaled.

use crate::review_common;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_desktop::panels::review::model::NoteKind;
use gitpoulpi_desktop::panels::review::{Compose, Phase};
use gitpoulpi_hosting::{DiffSide, ReviewEvent};
use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_session::{AiDraft, AiItem, AiPlace, DraftComment, ReviewDraft};
use gpui_kit::AppContext as _;
use review_common::*;

fn pending_texts(
    cx: &mut gpui_kit::TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Vec<String> {
    view(cx, ws).read_with(cx, |v, _| {
        v.draft().comments.iter().map(|c| c.body.clone()).collect()
    })
}

#[gpui_kit::test]
fn enter_on_a_request_opens_its_review_in_place_of_the_log(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (_window, ws) = open_review(cx, &host, &repo);
    assert!(ws.read_with(cx, |ws, _| ws.review_is_open()));
    let v = view(cx, &ws);
    v.read_with(cx, |v, _| {
        assert_eq!(*v.phase(), Phase::Ready);
        assert_eq!(v.tab(), Tab::Files);
        assert_eq!(v.file_count(), 2);
        assert_eq!(v.target().number, 1);
        assert_eq!(v.target().source_branch, "topic");
        assert_eq!(v.loaded().unwrap().host.threads.len(), 1);
        assert!(v.draft().comments.is_empty());
    });
    assert_eq!(host.saw("detail 1"), 1);
    // The review reads the host once and posts nothing.
    assert_eq!(host.saw("submit"), 0);
}

#[gpui_kit::test]
fn the_request_menu_has_a_review_row_that_opens_it(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open(cx, &repo, &host);
    hosting::focus_sections(cx, window, &ws);
    hosting::select_item(cx, &ws, "Add the topic");
    key(cx, window, ".");
    let labels = hosting::menu_labels(cx, &ws);
    assert_eq!(
        labels.first().map(String::as_str),
        Some(gitpoulpi_i18n::msg::hosting_ui::REVIEW.get()),
        "the review row comes first: {labels:?}"
    );
    hosting::menu_run(cx, &ws, gitpoulpi_i18n::msg::hosting_ui::REVIEW.get());
    wait_until(cx, "the review", |cx| review(cx, &ws).is_some());
    assert!(ws.read_with(cx, |ws, _| ws.review_is_open()));
}

#[gpui_kit::test]
fn the_palette_row_chooses_a_request_to_review(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open(cx, &repo, &host);
    run(cx, window, "palette.hosting_review_pull_request");
    hosting::choose(cx, window, "Add the topic");
    wait_until(cx, "the review", |cx| review(cx, &ws).is_some());
}

#[gpui_kit::test]
fn the_overview_shows_the_request_and_its_conversation(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    run(cx, window, "palette.review_tab_overview");
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.tab()), Tab::Overview);
    key(cx, window, "alt-2");
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.tab()), Tab::Files);
    // A comment of the conversation is posted at once, not kept: the host answers it here.
    focus_review(cx, window, &ws);
    key(cx, window, "shift-c");
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::Conversation)
    );
    type_composer(cx, window, &ws, "Looks fine overall");
    send(cx, window, &ws);
    wait_until(cx, "the post", |_| host.saw("post 1") == 1);
    assert!(host
        .calls()
        .iter()
        .any(|c| c.contains("Looks fine overall")));
    assert!(view(cx, &ws).read_with(cx, |v, _| v.draft().comments.is_empty()));
}

#[gpui_kit::test]
fn a_comment_on_a_line_is_pending_until_the_review_is_finished(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    let composing = view(cx, &ws).read_with(cx, |v, _| v.composing().cloned());
    match composing {
        Some(Compose::Line { path, anchor }) => {
            assert_eq!(path, "src/lib.rs");
            assert_eq!(
                (anchor.side, anchor.line, anchor.start_line),
                (DiffSide::New, 3, None)
            );
        }
        other => panic!("a line comment is being written: {other:?}"),
    }
    type_composer(cx, window, &ws, "Name this better");
    send(cx, window, &ws);
    assert_eq!(pending_texts(cx, &ws), ["Name this better"]);
    assert!(notice(cx).contains("1 pending"), "{}", notice(cx));
    // Kept where the terminal UI reads it too; nothing went to the host.
    let draft = stored(&repo);
    assert_eq!(draft.comments.len(), 1);
    assert_eq!(
        (draft.comments[0].line, draft.comments[0].side.as_str()),
        (3, "new")
    );
    assert_eq!(draft.head_sha, "abc123");
    assert_eq!(host.saw("submit") + host.saw("reply") + host.saw("post"), 0);
    // The comment is a note of the file, listed with the thread, by line.
    let kinds: Vec<NoteKind> =
        view(cx, &ws).read_with(cx, |v, cx| v.notes(cx).iter().map(|n| n.kind).collect());
    assert_eq!(kinds, [NoteKind::Thread(0), NoteKind::Pending(0)]);
}

#[gpui_kit::test]
fn a_selection_comments_a_range_and_a_context_line_keeps_both_numbers(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let diff = view(cx, &ws).read_with(cx, |v, _| v.diff().clone());
    // The selection runs from line 2 to line 3 of the new side.
    go_to(cx, &ws, 2);
    diff.update(cx, |d, cx| d.toggle_selection(cx));
    go_to_extend(cx, &diff, 3);
    key(cx, window, "c");
    match view(cx, &ws).read_with(cx, |v, _| v.composing().cloned()) {
        Some(Compose::Line { anchor, .. }) => {
            assert_eq!((anchor.start_line, anchor.line), (Some(2), 3));
        }
        other => panic!("{other:?}"),
    }
    key(cx, window, "escape");
    assert!(
        view(cx, &ws).read_with(cx, |v, _| v.composing().is_none()),
        "Esc cancels the composer"
    );
    // An unchanged line carries its line number of the other side too.
    go_to(cx, &ws, 4);
    key(cx, window, "c");
    match view(cx, &ws).read_with(cx, |v, _| v.composing().cloned()) {
        Some(Compose::Line { anchor, .. }) => {
            assert_eq!((anchor.line, anchor.other_line), (4, Some(3)))
        }
        other => panic!("{other:?}"),
    }
}

fn go_to_extend(
    cx: &mut gpui_kit::TestAppContext,
    diff: &gpui_kit::Entity<gitpoulpi_desktop::panels::diff::DiffPane>,
    line: u32,
) {
    let row = diff.read_with(cx, |d, _| {
        (0..d.row_count()).find(|r| d.row_numbers(*r).is_some_and(|n| n[1] == Some(line)))
    });
    let row = row.expect("the line is in the diff");
    diff.update(cx, |d, cx| d.set_cursor(row, true, cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_pending_comment_can_be_edited_and_deleted(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "first");
    send(cx, window, &ws);
    let v = view(cx, &ws);
    v.update(cx, |v, cx| v.select_note(NoteKind::Pending(0), cx));
    key(cx, window, "e");
    assert_eq!(v.read_with(cx, |v, cx| v.composer_text(cx)), "first");
    type_composer(cx, window, &ws, "second");
    send(cx, window, &ws);
    assert_eq!(pending_texts(cx, &ws), ["second"]);
    assert_eq!(stored(&repo).comments[0].body, "second");
    focus_review(cx, window, &ws);
    key(cx, window, "d");
    assert!(pending_texts(cx, &ws).is_empty());
    assert!(
        stored(&repo).comments.is_empty(),
        "an empty review leaves no entry"
    );
}

#[gpui_kit::test]
fn tab_steps_through_the_notes_and_a_reply_is_posted_at_once(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    // The thread is on the first file: Tab selects it and shows its line.
    key(cx, window, "tab");
    let v = view(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, _| v.selected_note()),
        Some(NoteKind::Thread(0))
    );
    let cursor_line = v.read_with(cx, |v, cx| {
        let d = v.diff().read(cx);
        d.row_numbers(d.cursor_row()).map(|n| n[1])
    });
    assert_eq!(cursor_line, Some(Some(2)), "the diff followed the thread");
    key(cx, window, "r");
    assert!(matches!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::Reply { .. })
    ));
    type_composer(cx, window, &ws, "Because it was wrong");
    send(cx, window, &ws);
    wait_until(cx, "the reply", |_| host.saw("reply t1") == 1);
    wait_until(cx, "the thread", |cx| {
        v.read_with(cx, |v, _| {
            v.loaded().unwrap().host.threads[0].comments.len() == 2
        })
    });
    assert!(host
        .calls()
        .iter()
        .any(|c| c.contains("Because it was wrong")));
    assert!(
        v.read_with(cx, |v, _| v.draft().comments.is_empty()),
        "a reply is not pending"
    );
}

#[gpui_kit::test]
fn x_resolves_the_thread_and_reopens_it(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let v = view(cx, &ws);
    // Not on a thread yet: the key says why and posts nothing.
    key(cx, window, "x");
    assert_eq!(notice(cx), msg::WHY_NOT_ON_THREAD.get());
    assert_eq!(host.saw("resolve"), 0);
    key(cx, window, "tab x");
    wait_until(cx, "the resolve", |_| host.saw("resolve t1 true") == 1);
    wait_until(cx, "the thread", |cx| {
        v.read_with(cx, |v, _| v.loaded().unwrap().host.threads[0].resolved)
    });
    key(cx, window, "x");
    wait_until(cx, "the reopen", |_| host.saw("resolve t1 false") == 1);
    wait_until(cx, "the thread", |cx| {
        v.read_with(cx, |v, _| !v.loaded().unwrap().host.threads[0].resolved)
    });
    // z folds the thread to its first comment and opens it again.
    key(cx, window, "z");
    assert!(v.read_with(cx, |v, _| v.is_folded("t1")));
    key(cx, window, "z");
    assert!(v.read_with(cx, |v, _| !v.is_folded("t1")));
}

#[gpui_kit::test]
fn v_marks_files_viewed_and_the_brackets_move_between_files(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let v = view(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, cx| v.current_path(cx)).as_deref(),
        Some("src/lib.rs")
    );
    key(cx, window, "v");
    assert_eq!(v.read_with(cx, |v, _| v.viewed_count()), 1);
    assert_eq!(stored(&repo).viewed, ["src/lib.rs"]);
    key(cx, window, "]");
    cx.run_until_parked();
    assert_eq!(
        v.read_with(cx, |v, cx| v.current_path(cx)).as_deref(),
        Some("README.md")
    );
    run(cx, window, "palette.review_prev_file");
    assert_eq!(
        v.read_with(cx, |v, cx| v.current_path(cx)).as_deref(),
        Some("src/lib.rs")
    );
    key(cx, window, "v");
    assert_eq!(v.read_with(cx, |v, _| v.viewed_count()), 0);
    assert!(stored(&repo).viewed.is_empty());
}

#[gpui_kit::test]
fn finish_review_with_nothing_to_say_is_refused_and_an_approval_is_not(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    key(cx, window, "f");
    let v = view(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::Finish)
    );
    send(cx, window, &ws);
    assert_eq!(notice(cx), msg::NOTHING_TO_SUBMIT.get());
    assert_eq!(host.saw("submit"), 0);
}

#[gpui_kit::test]
fn finish_review_with_a_verdict_clears_the_draft_and_posts_nothing_else(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "Name this better");
    send(cx, window, &ws);
    focus_review(cx, window, &ws);
    run(cx, window, "palette.review_finish_review");
    let v = view(cx, &ws);
    v.update(cx, |v, cx| v.set_verdict(ReviewEvent::RequestChanges, cx));
    type_composer(cx, window, &ws, "Please fix");
    send(cx, window, &ws);
    wait_until(cx, "the submit", |_| host.saw("submit") == 1);
    let call = host
        .calls()
        .into_iter()
        .find(|c| c.starts_with("submit"))
        .unwrap();
    assert!(call.starts_with("submit request-changes"), "{call}");
    assert!(call.contains("body=\"Please fix\""), "{call}");
    assert!(call.contains("head=Some(\"abc123\")"), "{call}");
    assert!(
        call.contains("src/lib.rs:new:3-3:Name this better"),
        "{call}"
    );
    wait_until(cx, "the draft", |cx| {
        v.read_with(cx, |v, _| v.draft().comments.is_empty() && !v.is_busy())
    });
    assert!(stored(&repo).comments.is_empty());
    assert!(notice(cx).contains("1 comment"), "{}", notice(cx));
}

#[gpui_kit::test]
fn a_refused_review_keeps_the_pending_comments(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "Name this better");
    send(cx, window, &ws);
    *host.refuse.lock().unwrap() = Some("the host said no".into());
    focus_review(cx, window, &ws);
    key(cx, window, "f");
    type_composer(cx, window, &ws, "Summary");
    send(cx, window, &ws);
    // The refusal stays in the Finish box (the terminal's `FinishDialog` message).
    let v = view(cx, &ws);
    wait_until(cx, "the refusal", |cx| {
        v.read_with(cx, |v, cx| v.finish_status(cx))
            .is_some_and(|(text, _)| text.contains("the host said no"))
    });
    assert_eq!(stored(&repo).comments.len(), 1, "nothing was lost");
    assert_eq!(pending_texts(cx, &ws).len(), 1);
}

#[gpui_kit::test]
fn the_verdicts_follow_what_the_host_allows(cx: &mut gpui_kit::TestAppContext) {
    let mut host = Host::new();
    host.caps.request_changes = false;
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    key(cx, window, "f");
    let v = view(cx, &ws);
    v.update(cx, |v, cx| v.set_verdict(ReviewEvent::RequestChanges, cx));
    assert_eq!(
        v.read_with(cx, |v, _| v.verdict()),
        ReviewEvent::Comment,
        "not offered, not set"
    );
    v.update(cx, |v, cx| v.set_verdict(ReviewEvent::Approve, cx));
    assert_eq!(v.read_with(cx, |v, _| v.verdict()), ReviewEvent::Approve);
    // An approval needs no words.
    send(cx, window, &ws);
    wait_until(cx, "the submit", |_| host.saw("submit approve") == 1);
}

#[gpui_kit::test]
fn discarding_the_pending_review_asks_first_and_keep_is_the_safe_answer(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    run(cx, window, "palette.review_discard_review");
    assert_eq!(notice(cx), msg::WHY_NO_PENDING.get(), "nothing to discard");
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "keep me");
    send(cx, window, &ws);
    run(cx, window, "palette.review_discard_review");
    // Keep (the second answer): nothing changed.
    answer_question(cx, window, 1);
    assert_eq!(pending_texts(cx, &ws), ["keep me"]);
    run(cx, window, "palette.review_discard_review");
    answer_question(cx, window, 0);
    assert!(pending_texts(cx, &ws).is_empty());
    assert!(stored(&repo).comments.is_empty());
    assert_eq!(host.saw("submit"), 0, "discarding sends nothing");
}

#[gpui_kit::test]
fn the_suggestions_of_a_draft_are_accepted_edited_or_dismissed(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    // A run of the terminal UI left three suggestions in the draft file.
    let place = |line: u32| AiPlace {
        side: gitpoulpi_session::DraftSide::New,
        line,
        other_line: None,
        start_line: None,
    };
    let item = |line: u32, body: &str, placed: bool| AiItem {
        path: "src/lib.rs".into(),
        line,
        severity: "warning".into(),
        body: body.into(),
        anchored: placed,
        place: placed.then(|| place(line)),
        prefix: String::new(),
    };
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    state.reviews.insert(
        ReviewDraft::key("corp", "g/p", 1),
        ReviewDraft {
            ai: Some(AiDraft {
                items: vec![
                    item(1, "one", true),
                    item(3, "three", true),
                    item(4, "four", true),
                ],
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    state.save(&path).unwrap();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let v = view(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, cx| v.notes(cx).len()),
        4,
        "the thread and three suggestions"
    );
    // Accept the first: it becomes a pending comment at its place.
    v.update(cx, |v, cx| v.select_note(NoteKind::Suggestion(0), cx));
    key(cx, window, "y");
    assert_eq!(pending_texts(cx, &ws), ["one"]);
    assert_eq!(stored(&repo).ai.unwrap().items.len(), 2);
    // Edit the next one's words, then accept it.
    v.update(cx, |v, cx| v.select_note(NoteKind::Suggestion(0), cx));
    key(cx, window, "e");
    type_composer(cx, window, &ws, "three, reworded");
    send(cx, window, &ws);
    assert_eq!(pending_texts(cx, &ws), ["one", "three, reworded"]);
    // Dismiss the last: nothing becomes pending and the draft is gone.
    v.update(cx, |v, cx| v.select_note(NoteKind::Suggestion(0), cx));
    key(cx, window, "n");
    assert_eq!(pending_texts(cx, &ws).len(), 2);
    assert!(stored(&repo).ai.is_none(), "an emptied draft goes away");
    assert_eq!(host.saw("submit") + host.saw("reply"), 0);
}

#[gpui_kit::test]
fn accept_all_and_dismiss_all_decide_every_suggestion(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let items = |n: u32| -> Vec<AiItem> {
        (1..=n)
            .map(|line| AiItem {
                path: "src/lib.rs".into(),
                line,
                severity: "info".into(),
                body: format!("s{line}"),
                anchored: true,
                place: Some(AiPlace {
                    side: gitpoulpi_session::DraftSide::New,
                    line,
                    other_line: None,
                    start_line: None,
                }),
                prefix: String::new(),
            })
            .collect()
    };
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    state.reviews.insert(
        ReviewDraft::key("corp", "g/p", 1),
        ReviewDraft {
            ai: Some(AiDraft {
                items: items(3),
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    state.save(&path).unwrap();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    key(cx, window, "shift-a");
    assert_eq!(pending_texts(cx, &ws), ["s1", "s2", "s3"]);
    assert!(stored(&repo).ai.is_none());
    // Dismiss all with nothing left says so.
    key(cx, window, "shift-n");
    assert_eq!(
        notice(cx),
        gitpoulpi_i18n::msg::review_ai::WHY_NO_SUGGESTION.get()
    );
}

#[gpui_kit::test]
fn the_pending_review_of_the_terminal_ui_is_loaded_and_a_moved_head_says_so(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    state.reviews.insert(
        ReviewDraft::key("corp", "g/p", 1),
        ReviewDraft {
            comments: vec![DraftComment {
                path: "README.md".into(),
                previous_path: None,
                line: 2,
                side: gitpoulpi_session::DraftSide::New,
                start_line: None,
                other_line: None,
                body: "from the terminal".into(),
            }],
            viewed: vec!["README.md".into()],
            head_sha: "older".into(),
            ai: None,
        },
    );
    state.save(&path).unwrap();
    let (_window, ws) = open_review(cx, &host, &repo);
    assert_eq!(pending_texts(cx, &ws), ["from the terminal"]);
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.viewed_count()), 1);
    assert_eq!(notice(cx), msg::MOVED_SINCE.get());
    assert_eq!(
        stored(&repo).head_sha,
        "abc123",
        "the draft follows the head the reviewer read"
    );
}

#[gpui_kit::test]
fn the_view_closes_with_its_cross_esc_and_the_palette_and_open_in_browser_says_so(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    key(cx, window, "o");
    assert!(notice(cx).contains("!1"), "{}", notice(cx));
    key(cx, window, "escape");
    assert!(review(cx, &ws).is_none(), "Esc closes the review");
    assert!(!ws.read_with(cx, |ws, _| ws.review_is_open()));
    // Reopen and close with the palette row, then with the close control (its event).
    hosting::focus_sections(cx, window, &ws);
    hosting::select_item(cx, &ws, "Add the topic");
    key(cx, window, "enter");
    wait_until(cx, "the review", |cx| review(cx, &ws).is_some());
    run(cx, window, "palette.review_close");
    assert!(review(cx, &ws).is_none());
    hosting::focus_sections(cx, window, &ws);
    key(cx, window, "enter");
    wait_until(cx, "the review", |cx| review(cx, &ws).is_some());
    let v = view(cx, &ws);
    // The cross emits the same event Esc does.
    use gitpoulpi_desktop::panels::review::ReviewViewEvent;
    v.update(cx, |_, cx| cx.emit(ReviewViewEvent::Close));
    cx.run_until_parked();
    assert!(review(cx, &ws).is_none());
}

#[gpui_kit::test]
fn the_palette_grays_out_review_rows_with_the_shared_reasons_and_reaches_the_rest(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let avail = view(cx, &ws).read_with(cx, |v, cx| v.avail(cx));
    assert!(avail.loaded && avail.diff_ready);
    use gitpoulpi_app::palette::vocab::review::ReviewCmd as C;
    assert_eq!(
        C::Reply.unavailable(Some(avail)),
        Some(msg::WHY_NOT_ON_THREAD.get())
    );
    assert_eq!(
        C::DiscardReview.unavailable(Some(avail)),
        Some(msg::WHY_NO_PENDING.get())
    );
    assert_eq!(C::FinishReview.unavailable(Some(avail)), None);
    // A row that cannot run now says why instead of doing nothing (nothing opened the code from a comment).
    run(cx, window, "palette.review_back_to_comment");
    assert_eq!(notice(cx), msg::WHY_NO_RETURN.get());
    // The layout, whitespace and wrap toggles act on the review's own diff, not the window's.
    let diff = view(cx, &ws).read_with(cx, |v, _| v.diff().clone());
    let split = diff.read_with(cx, |d, _| d.is_split());
    run(cx, window, "palette.review_toggle_layout");
    assert_eq!(diff.read_with(cx, |d, _| d.is_split()), !split);
    let wrap = diff.read_with(cx, |d, _| d.wraps());
    run(cx, window, "palette.review_toggle_wrap");
    assert_eq!(diff.read_with(cx, |d, _| d.wraps()), !wrap);
}

#[gpui_kit::test]
fn a_review_changes_nothing_in_the_repository_and_the_undo_journal(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let before = repo.git(&["rev-parse", "HEAD"]);
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "note");
    send(cx, window, &ws);
    focus_review(cx, window, &ws);
    key(cx, window, "f");
    type_composer(cx, window, &ws, "done");
    send(cx, window, &ws);
    wait_until(cx, "the submit", |_| host.saw("submit") == 1);
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before);
    let undo = cx
        .update_window(window, |_, w, cx| {
            gitpoulpi_desktop::commands::context::window_state(w, cx)
        })
        .unwrap()
        .undo;
    assert_eq!(
        undo,
        gitpoulpi_app::palette::vocab::undo::Avail::Nothing,
        "posting to the host is not journaled"
    );
}

#[gpui_kit::test]
fn the_review_runs_hunks_only_scroll_and_minimap_rows_on_its_own_diff(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let diff = view(cx, &ws).read_with(cx, |v, _| v.diff().clone());
    let hunks = diff.read_with(cx, |d, _| d.hunks_only());
    run(cx, window, "palette.review_toggle_hunks_only");
    assert_eq!(diff.read_with(cx, |d, _| d.hunks_only()), !hunks);
    assert!(
        !notice(cx).to_lowercase().contains("not available yet"),
        "{}",
        notice(cx)
    );
    // The window's own diff is not the review's.
    assert!(ws.read_with(cx, |ws, cx| ws.diff.read(cx).hunks_only()));
    for id in ["palette.review_scroll_right", "palette.review_scroll_left"] {
        run(cx, window, id);
        assert!(
            !notice(cx).to_lowercase().contains("not available yet"),
            "{id}: {}",
            notice(cx)
        );
    }
    let before = cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::get(cx).ui().minimap);
    run(cx, window, "palette.review_toggle_minimap");
    assert_eq!(
        cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::get(cx).ui().minimap),
        !before
    );
}

#[gpui_kit::test]
fn the_footer_lists_the_keys_of_the_page_in_the_terminals_order(cx: &mut gpui_kit::TestAppContext) {
    use gitpoulpi_i18n::msg::item_view as item_msg;
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    let v = view(cx, &ws);
    let keys = |cx: &mut gpui_kit::TestAppContext| -> Vec<String> {
        view(cx, &ws).read_with(cx, |v, _| {
            v.footer_pairs().into_iter().map(|(k, _)| k).collect()
        })
    };
    // The Files page: move, line comment, reply, resolve, viewed, finish, the pages, Esc.
    assert_eq!(
        keys(cx),
        [
            "\u{2191}\u{2193}",
            "c",
            "r",
            "x",
            "v",
            "f",
            "Alt+1-3",
            msg::KEY_ESC.get()
        ]
    );
    let words: Vec<String> = v.read_with(cx, |v, _| {
        v.footer_pairs().into_iter().map(|(_, w)| w).collect()
    });
    assert_eq!(words[1], msg::HINT_COMMENT_LINE.get());
    assert_eq!(words[7], msg::HINT_CLOSE.get());
    // The Overview has an issue's keys.
    v.update(cx, |v, cx| v.set_tab(Tab::Overview, cx));
    assert_eq!(
        keys(cx),
        [
            "\u{2191}\u{2193}",
            "r",
            "c",
            "f",
            "o",
            "Alt+1-3",
            msg::KEY_ESC.get()
        ]
    );
    let words: Vec<String> = v.read_with(cx, |v, _| {
        v.footer_pairs().into_iter().map(|(_, w)| w).collect()
    });
    assert_eq!(words[0], item_msg::HINT_MOVE.get());
    // The Commits page: open the diff.
    v.update(cx, |v, cx| v.set_tab(Tab::Commits, cx));
    assert_eq!(
        keys(cx),
        ["\u{2191}\u{2193}", "Enter", "Alt+1-3", msg::KEY_ESC.get()]
    );
    // The row is drawn at the bottom of the review.
    crate::gesture_common::settle(cx, window);
    assert!(crate::gesture_common::drawn(cx, window, "review-footer"));
}

/// The Overview's ✦ block is the terminal's: in a frame titled "Description and conversation", each
/// suggestion's head in its severity's words with its own Accept / Edit / Dismiss at the right of that
/// row. Dismiss clicked drops that suggestion only. Falsified: with the per-suggestion buttons gone, the
/// click finds no `rv-sug-dismiss-1`.
#[gpui_kit::test]
fn the_overview_block_has_a_titled_frame_and_buttons_per_suggestion(
    cx: &mut gpui_kit::TestAppContext,
) {
    use crate::gesture_common as g;
    let host = Host::new();
    let repo = repo();
    let item = |line: u32, severity: &str, body: &str| AiItem {
        path: "src/lib.rs".into(),
        line,
        severity: severity.into(),
        body: body.into(),
        anchored: true,
        place: Some(AiPlace {
            side: gitpoulpi_session::DraftSide::New,
            line,
            other_line: None,
            start_line: None,
        }),
        prefix: String::new(),
    };
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    state.reviews.insert(
        ReviewDraft::key("corp", "g/p", 1),
        ReviewDraft {
            ai: Some(AiDraft {
                items: vec![item(1, "issue", "one"), item(3, "warning", "three")],
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    state.save(&path).unwrap();
    let (window, _ws) = open_review_on_overview(cx, &host, &repo);
    g::settle(cx, window);
    g::assert_title_notched(cx, window, "rv-overview-title");
    let head = g::bounds(cx, window, "rv-sug-head-0");
    let accept = g::bounds(cx, window, "rv-sug-accept-0");
    assert!(
        accept.top() <= head.center().y && head.center().y <= accept.bottom(),
        "Accept {accept:?} on the head row {head:?}"
    );
    for b in ["rv-sug-edit-0", "rv-sug-dismiss-0", "rv-sug-accept-1"] {
        assert!(g::drawn(cx, window, b), "{b}");
    }
    // The terminal UI's buttons are filled cells (`dialog_kit::button`), no frame.
    let skin = g::window_skin(cx);
    for b in ["rv-sug-accept-0", "rv-sug-edit-0", "rv-sug-dismiss-0"] {
        let at = g::bounds(cx, window, b);
        assert!(
            g::fills(cx, window).iter().any(|p| p.color == skin.button
                && g::within(&p.bounds, &at)
                && p.bounds.size.width > at.size.width * 0.8),
            "{b} is a filled cell"
        );
    }
    let at = g::centre(cx, window, "rv-sug-dismiss-1");
    g::click_at(cx, window, at, Default::default());
    g::settle(cx, window);
    let left: Vec<String> = stored(&repo)
        .ai
        .unwrap()
        .items
        .iter()
        .map(|i| i.body.clone())
        .collect();
    assert_eq!(left, ["one"]);
}

/// The comment box says what the text is about as the terminal's (`src/lib.rs:3`), and its Split does
/// nothing in a box narrower than the terminal's 100 columns: it stays on Write and its bar says why.
/// Real gestures: `c` on a line, a click on Split. Falsified: with Split not refused the box turns to
/// Split.
#[gpui_kit::test]
fn the_comment_box_names_path_and_line_and_its_split_needs_room(cx: &mut gpui_kit::TestAppContext) {
    use gitpoulpi_desktop::panels::review::SummaryMode;
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    go_to(cx, &ws, 3);
    key(cx, window, "c");
    let v = view(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, _| v.compose_words()).map(|w| w.1),
        Some("src/lib.rs:3".to_string())
    );
    crate::gesture_common::settle(cx, window);
    let at = crate::gesture_common::centre(cx, window, "rv-finish-split");
    crate::gesture_common::click_at(cx, window, at, gpui_kit::Modifiers::default());
    crate::gesture_common::settle(cx, window);
    assert_eq!(v.read_with(cx, |v, _| v.summary_mode()), SummaryMode::Write);
    assert_eq!(
        v.read_with(cx, |v, _| v.summary_note().map(str::to_string)),
        Some(
            gitpoulpi_i18n::msg::md_editor::SPLIT_NEEDS_WIDTH
                .get()
                .to_string()
        )
    );
    assert!(crate::gesture_common::drawn(cx, window, "rv-finish-note"));
}
