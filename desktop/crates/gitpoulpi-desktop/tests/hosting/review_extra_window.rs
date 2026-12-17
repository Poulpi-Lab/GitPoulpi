//! Headless tests of the review's remaining rows on the real main window against a fake host: the Commits
//! page (newest first, the selected commit's diff, `[` and `]`), `Review: Back to Comment in Overview` (and
//! Esc), the Gerrit Submit and Abandon (asked first, only when the server allows it) and the encoding row,
//! which a review read through the host's API answers with the reason. No socket, no token.

use crate::review_common;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::TestAppContext;
use review_common::*;

fn dialog_up(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx).is_some())
}

#[gpui_kit::test]
fn the_commits_page_lists_newest_first_and_shows_what_the_selected_commit_changed(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    run(cx, window, "palette.review_tab_commits");
    view(cx, &ws).read_with(cx, |v, _| assert_eq!(v.tab(), Tab::Commits));
    wait_until(cx, "the commits", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.commit_shown().is_some())
    });
    // The host lists them oldest first; the page, newest first, with the newest selected.
    let list = view(cx, &ws).read_with(cx, |v, _| {
        v.commit_list()
            .unwrap()
            .iter()
            .map(|c| c.summary.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(list, ["second step", "first step"]);
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.commit_selected()), 0);
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.commit_shown().map(str::to_string)),
        Some("2222222bbbb".to_string())
    );
    let rows = view(cx, &ws).read_with(cx, |v, cx| v.commit_pane().read(cx).row_count());
    assert!(rows > 0, "the commit's diff is built");
    // `]` is the next commit (the key of the next file on the Files page).
    key(cx, window, "]");
    wait_until(cx, "the older commit", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.commit_shown() == Some("1111111aaaa"))
    });
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.commit_selected()), 1);
    assert_eq!(host.saw("commit_diff"), 2);
    // Back and forth reads nothing again.
    key(cx, window, "[");
    wait_until(cx, "the newer commit", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.commit_shown() == Some("2222222bbbb"))
    });
    assert_eq!(host.saw("commit_diff"), 2, "a commit's diff is kept");
    // Alt+3 and Alt+2 move between the pages.
    key(cx, window, "alt-2");
    view(cx, &ws).read_with(cx, |v, _| assert_eq!(v.tab(), Tab::Files));
    key(cx, window, "alt-3");
    view(cx, &ws).read_with(cx, |v, _| assert_eq!(v.tab(), Tab::Commits));
    assert_eq!(host.saw("commits"), 1, "the list is read once");
}

#[gpui_kit::test]
fn back_to_comment_needs_a_jump_from_a_comment_and_esc_goes_back_before_it_closes(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    // Opened the plain way: nothing to go back to, the row says so.
    run(cx, window, "palette.review_back_to_comment");
    assert_eq!(
        notice(cx),
        gitpoulpi_i18n::msg::review_view::WHY_NO_RETURN.get()
    );
    view(cx, &ws).read_with(cx, |v, _| assert_eq!(v.tab(), Tab::Files));

    // From the code of a comment: the row and Esc go back to the Overview, and the way back is spent.
    let code = gitpoulpi_app::palette::vocab::item::CodeRef {
        thread_id: "t1".into(),
        path: "src/lib.rs".into(),
        line: Some(2),
        original_line: Some(2),
        old_side: false,
        outdated: false,
    };
    view(cx, &ws).update(cx, |v, cx| v.open_code(code.clone(), cx));
    view(cx, &ws).read_with(cx, |v, _| assert!(v.can_return()));
    run(cx, window, "palette.review_back_to_comment");
    view(cx, &ws).read_with(cx, |v, _| {
        assert_eq!(v.tab(), Tab::Overview);
        assert!(!v.can_return());
    });
    view(cx, &ws).update(cx, |v, cx| v.open_code(code, cx));
    focus_review(cx, window, &ws);
    key(cx, window, "escape");
    view(cx, &ws).read_with(cx, |v, _| assert_eq!(v.tab(), Tab::Overview));
    assert!(
        review(cx, &ws).is_some(),
        "the first Esc did not close the review"
    );
    key(cx, window, "escape");
    assert!(review(cx, &ws).is_none(), "the next one does");
}

#[gpui_kit::test]
fn a_gerrit_change_is_submitted_or_abandoned_only_after_the_question(cx: &mut TestAppContext) {
    let host = Host::gerrit();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    // Submit: nothing is highlighted, a stray Enter answers nothing, "Cancel" sends nothing.
    run(cx, window, "palette.review_submit_change");
    assert!(dialog_up(cx));
    key(cx, window, "enter");
    assert!(dialog_up(cx), "a stray Enter answers nothing");
    answer_question(cx, window, 1);
    assert_eq!(host.saw("change-submit"), 0);
    // The key asks again; yes sends it, says so and reads the request again.
    focus_review(cx, window, &ws);
    key(cx, window, "shift-u");
    assert!(dialog_up(cx));
    answer_question(cx, window, 0);
    wait_until(cx, "the submit", |_| host.saw("change-submit") == 1);
    wait_until(cx, "the notice", |cx| {
        notice(cx)
            == msg::change_submitted(
                view(cx, &ws).read_with(cx, |v, _| v.target().iid_label.clone()),
            )
    });
    // Abandon the same way.
    run(cx, window, "palette.review_abandon_change");
    assert!(dialog_up(cx));
    answer_question(cx, window, 0);
    wait_until(cx, "the abandon", |_| host.saw("change-abandon") == 1);
}

#[gpui_kit::test]
fn submit_and_abandon_say_why_when_the_server_does_not_allow_them(cx: &mut TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    run(cx, window, "palette.review_submit_change");
    assert!(!dialog_up(cx));
    assert_eq!(notice(cx), msg::WHY_CANNOT_SUBMIT.get());
    key(cx, window, "shift-q");
    assert!(!dialog_up(cx));
    assert_eq!(notice(cx), msg::WHY_CANNOT_ABANDON.get());
    assert_eq!(host.saw("change-"), 0);
    let _ = ws;
}

/// The palette's encoding row and `Shift+E` open the encoding list on the Files page, as the terminal UI's
/// review of a cloned repository; Esc closes it with nothing changed.
#[gpui_kit::test]
fn the_encoding_row_and_its_key_open_the_encoding_list(cx: &mut TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let v = view(cx, &ws);
    run(cx, window, "palette.review_choose_encoding");
    assert!(v.read_with(cx, |v, cx| v.encoding_labels(cx)).is_some());
    key(cx, window, "escape");
    assert!(v.read_with(cx, |v, cx| v.encoding_labels(cx)).is_none());
    assert!(
        ws.read_with(cx, |ws, _| ws.review_is_open()),
        "Esc closed the list only"
    );
    key(cx, window, "shift-e");
    assert!(v.read_with(cx, |v, cx| v.encoding_labels(cx)).is_some());
    assert_eq!(v.read_with(cx, |v, cx| v.diff().read(cx).encoding()), None);
}
