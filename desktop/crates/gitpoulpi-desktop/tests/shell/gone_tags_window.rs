//! Tags deleted on the remote and still here, as the terminal UI's (`gone_tags`, `pty_tags_deleted_on_remote`):
//! after the fetch that learns it, a notice over the Log ("2 tags were deleted on origin and are still here");
//! its Review... button (or the palette row) opens the list, every tag ticked; Delete locally deletes the
//! ticked ones as one undo entry and keeps the others; Keep all keeps every one, and no later fetch asks
//! again; Esc decides nothing; the two palette rows are grayed with their reason while nothing waits.
//!
//! Real window, real daemon, real `git`; the remote is a local bare repository whose tags are deleted there.

use crate::gesture_common;
use crate::refs_ops_common;

use gitpoulpi_desktop::commands::{self, picker};
use gitpoulpi_desktop::gone_tags;
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};
use refs_ops_common::*;

const NOTICE: &str = "gone-tags-notice";

fn tag_exists(repo: &FixtureRepo, name: &str) -> bool {
    !repo.git(&["tag", "--list", name]).trim().is_empty()
}

/// `old-a`, `old-b` and `kept` on `origin`, known to the window's first fetch; then `old-a` and `old-b`
/// deleted on the remote and a second fetch: the notice is up.
fn launched(
    cx: &mut TestAppContext,
) -> (
    FixtureRepo,
    AnyWindowHandle,
    Entity<gitpoulpi_desktop::app::Workspace>,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("base commit")
        .unwrap()
        .with_origin()
        .unwrap()
        .tag("old-a")
        .unwrap()
        .tag("old-b")
        .unwrap()
        .tag("kept")
        .unwrap()
        .push("main")
        .unwrap()
        .push("refs/tags/old-a")
        .unwrap()
        .push("refs/tags/old-b")
        .unwrap()
        .push("refs/tags/kept")
        .unwrap()
        .build();
    let (window, ws) = open_waiting(cx, &repo, "main");
    run(cx, window, "git_prefix.fetch_all");
    wait_until(cx, "the first fetch learned the remote's tags", |_| {
        repo.git(&["for-each-ref", "refs/gitpoulpi/remote-tags/origin/"])
            .contains("old-b")
    });
    assert!(
        !gesture_common::drawn(cx, window, NOTICE),
        "nothing deleted yet"
    );
    repo.git_in_remote(&["tag", "-d", "old-a", "old-b"]);
    run(cx, window, "git_prefix.fetch_all");
    wait_until(cx, "the notice", |cx| {
        cx.run_until_parked();
        gesture_common::drawn(cx, window, NOTICE)
    });
    (repo, window, ws)
}

fn dialog(cx: &mut TestAppContext) -> Option<Entity<gone_tags::GoneTags>> {
    cx.update(|cx| gone_tags::current(cx))
}

/// The rows of the open list: `(name, ticked)`.
fn rows(cx: &mut TestAppContext) -> Vec<(String, bool)> {
    dialog(cx).expect("the list is open").read_with(cx, |d, _| {
        d.rows.iter().map(|(g, t)| (g.name.clone(), *t)).collect()
    })
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = gesture_common::centre(cx, window, sel);
    gesture_common::click_at(cx, window, at, Modifiers::default());
    gesture_common::settle(cx, window);
}

/// The palette's rows for `query`: `(label, dimmed, reason)`.
fn palette_rows(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    query: &str,
) -> Vec<(String, bool, Option<String>)> {
    cx.update_window(window, |_, w, cx| commands::run_id("global.palette", w, cx))
        .unwrap();
    cx.run_until_parked();
    let palette = cx.update(|cx| picker::current(cx)).expect("the palette");
    cx.update_window(window, |_, w, cx| {
        palette.update(cx, |p, cx| p.set_query(query, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    palette.read_with(cx, |p, _| {
        p.rows()
            .iter()
            .map(|r| {
                (
                    r.label.to_string(),
                    r.dim,
                    r.reason.as_ref().map(|s| s.to_string()),
                )
            })
            .collect()
    })
}

fn dialog_up(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    dialog_open(cx, window) && dialog(cx).is_some()
}

#[gpui_kit::test]
fn review_by_mouse_deletes_the_ticked_tags_as_one_undo_entry(cx: &mut TestAppContext) {
    let (repo, window, ws) = launched(cx);
    assert_eq!(
        notice_words(cx, window, &ws),
        msg::tag_where::gone_notice(2, "origin"),
        "the terminal UI's words"
    );

    click(cx, window, "gone-tags-review");
    assert!(dialog_up(cx, window), "Review... opens the list");
    assert!(
        !gesture_common::drawn(cx, window, NOTICE),
        "the notice steps aside while the list decides"
    );
    assert_eq!(
        rows(cx),
        vec![("old-a".to_string(), true), ("old-b".to_string(), true)],
        "every deleted tag, ticked; kept is still on the remote: not listed"
    );

    // Untick old-b with a click on its box, then Delete locally.
    click(cx, window, "check-gone-tags-1");
    assert_eq!(
        rows(cx),
        vec![("old-a".to_string(), true), ("old-b".to_string(), false)]
    );
    click(cx, window, "gone-tags-delete");
    assert!(!dialog_up(cx, window), "Delete locally closes the list");
    wait_until(cx, "old-a deleted here", |_| !tag_exists(&repo, "old-a"));
    assert!(tag_exists(&repo, "old-b"), "the unticked tag stays");
    assert!(tag_exists(&repo, "kept"));
    wait_until(cx, "the list follows the refs", |cx| {
        let root = ws.read_with(cx, |ws, _| ws.backend().repo_root());
        gone_tags::pending(&root).is_empty()
    });
    assert!(!gesture_common::drawn(cx, window, NOTICE));

    // One undo brings old-a back, and the question for it alone (old-b was kept).
    undo_latest(cx, window, &ws);
    wait_until(cx, "old-a restored", |_| tag_exists(&repo, "old-a"));
    wait_until(cx, "the notice for old-a alone", |cx| {
        gesture_common::drawn(cx, window, NOTICE)
            && notice_words(cx, window, &ws) == msg::tag_where::gone_notice(1, "origin")
    });
}

#[gpui_kit::test]
fn the_palette_and_keys_keep_every_tag_and_no_fetch_asks_again(cx: &mut TestAppContext) {
    let (repo, window, ws) = launched(cx);
    let root = ws.read_with(cx, |ws, _| ws.backend().repo_root());
    let review = msg::palette::GIT_REVIEW_TAGS_DELETED_ON_REMOTE.get();
    let hide = msg::palette::GIT_HIDE_DELETED_TAGS_NOTICE.get();
    let row = |rows: &[(String, bool, Option<String>)], label: &str| {
        rows.iter()
            .find(|r| r.0 == label)
            .cloned()
            .unwrap_or_else(|| panic!("no `{label}` row in {rows:?}"))
    };

    // Both rows run while tags wait.
    for label in [review, hide] {
        let listed = palette_rows(cx, window, label);
        assert!(!row(&listed, label).1, "{listed:?}");
        press(cx, window, "escape");
    }

    // The palette's Hide row is the notice's Later.
    commands_run(
        cx,
        window,
        gitpoulpi_app::palette::PaletteCommand::HideDeletedTagsNotice,
    );
    assert!(!gesture_common::drawn(cx, window, NOTICE), "Later hides it");

    // Review from the palette, by its row and Enter.
    palette_rows(cx, window, "review tags deleted");
    press(cx, window, "enter");
    gesture_common::settle(cx, window);
    assert!(dialog_up(cx, window), "the palette row opens the list");
    // Esc decides nothing.
    press(cx, window, "escape");
    assert!(!dialog_up(cx, window), "Esc closes the list");
    assert_eq!(gone_tags::pending(&root).len(), 2, "and decides nothing");
    assert!(tag_exists(&repo, "old-a") && tag_exists(&repo, "old-b"));

    commands_run(
        cx,
        window,
        gitpoulpi_app::palette::PaletteCommand::ReviewTagsDeletedOnRemote,
    );
    gesture_common::settle(cx, window);
    assert!(dialog_up(cx, window));
    // Space unticks the selected row, A ticks all again, D with nothing ticked says so and stays, K keeps all.
    press(cx, window, "space");
    assert_eq!(
        rows(cx),
        vec![("old-a".to_string(), false), ("old-b".to_string(), true)]
    );
    press(cx, window, "a");
    assert_eq!(
        rows(cx),
        vec![("old-a".to_string(), true), ("old-b".to_string(), true)]
    );
    press(cx, window, "a");
    press(cx, window, "d");
    assert!(dialog_up(cx, window), "nothing ticked: the list stays");
    assert!(said(cx, |t| t == msg::tag_where::MSG_GONE_NOTHING_TICKED.get()));
    press(cx, window, "k");
    assert!(!dialog_up(cx, window), "Keep all closes the list");
    assert!(said(cx, |t| t == msg::tag_where::msg_gone_kept(2)));
    wait_until(cx, "both kept", |_| gone_tags::pending(&root).is_empty());
    assert!(tag_exists(&repo, "old-a") && tag_exists(&repo, "old-b"));
    assert!(!gesture_common::drawn(cx, window, NOTICE));

    // Another fetch does not ask again.
    repo.git_in_remote(&["branch", "other", "main"]);
    run(cx, window, "git_prefix.fetch_all");
    wait_until(cx, "the second fetch landed", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .row_labels(gitpoulpi_desktop::panels::refs::SectionKind::Remote)
                .iter()
                .any(|l| l.contains("other"))
        })
    });
    gesture_common::settle(cx, window);
    assert!(
        gone_tags::pending(&root).is_empty(),
        "kept tags are not offered again"
    );
    assert!(!gesture_common::drawn(cx, window, NOTICE));

    // Nothing waits: both palette rows are grayed with the terminal UI's reason.
    let why = Some(msg::palette::WHY_NO_TAG_DELETED_ON_REMOTE.get().to_string());
    for label in [review, hide] {
        let listed = palette_rows(cx, window, label);
        press(cx, window, "escape");
        let r = row(&listed, label);
        assert!(r.1, "`{label}` is grayed: {listed:?}");
        assert_eq!(r.2, why, "`{label}` says why");
    }
}

fn commands_run(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    command: gitpoulpi_app::palette::PaletteCommand,
) {
    run_palette(cx, window, command);
}

/// The words the notice strip draws (its whole text fits the test window: the first length is drawn).
fn notice_words(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
) -> String {
    assert!(gesture_common::drawn(cx, window, "gone-tags-notice-text-0"));
    let root = ws.read_with(cx, |ws, _| ws.backend().repo_root());
    let (count, remotes) = gone_tags::notice(&root).expect("the notice is up");
    gone_tags::notice_text(count, &remotes)
}
