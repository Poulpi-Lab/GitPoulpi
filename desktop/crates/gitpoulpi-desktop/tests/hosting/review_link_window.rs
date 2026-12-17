//! Headless tests of what joins the in-app review and the conversation / metadata side, on the real main
//! window against a fake host: the conversation's `Open Code` (Shift+G) opens the review on its Files page
//! on the thread's code, and the metadata pickers (palette rows and the Overview's buttons) edit the
//! request through the shared picker and read the review again.

use crate::review_common;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_desktop::meta::view::{self, Status};
use gitpoulpi_desktop::panels::review::model::NoteKind;
use gpui_kit::AppContext as _;
use review_common::*;

type Ws = gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>;

/// Opens the conversation of request 1 from its list row's target and waits for it.
fn open_conversation(
    cx: &mut gpui_kit::TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &Ws,
) {
    let target = ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .hosting()
            .read(cx)
            .ui()
            .review_target(1)
            .expect("request 1 is listed")
    });
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.open_item(target.item_target(), w, cx))
    })
    .unwrap();
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.item().is_some_and(|v| {
                let v = v.read(cx);
                !v.shown().is_empty() && v.identity().is_some()
            })
        })
    });
}

/// Puts the keyboard on the conversation and its cursor on the first entry (the code thread).
fn select_thread(cx: &mut gpui_kit::TestAppContext, window: gpui_kit::AnyWindowHandle, ws: &Ws) {
    use gpui_kit::Focusable as _;
    let item = ws.read_with(cx, |ws, _| ws.item().cloned()).unwrap();
    cx.update_window(window, |_, w, cx| {
        let h = item.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    // The cursor starts on the description; Down goes to the first entry.
    key(cx, window, "down");
}

#[gpui_kit::test]
fn open_code_of_a_thread_opens_the_review_on_its_files_page_on_that_thread(
    cx: &mut gpui_kit::TestAppContext,
) {
    let mut host = Host::new();
    // The thread sits in the second file, so landing on it is a real jump.
    host.threads = vec![thread("t1", "README.md", 2, "Why more words?")];
    let repo = repo();
    let (window, ws) = open(cx, &repo, &host);
    open_conversation(cx, window, &ws);
    select_thread(cx, window, &ws);
    key(cx, window, "shift-g");
    wait_until(cx, "the review on the thread", |cx| {
        review(cx, &ws).is_some_and(|v| {
            v.read_with(cx, |v, cx| {
                v.loaded().is_some()
                    && v.current_path(cx).as_deref() == Some("README.md")
                    && v.selected_note().is_some()
            })
        })
    });
    assert!(ws.read_with(cx, |ws, _| ws.review_is_open()));
    assert!(
        ws.read_with(cx, |ws, _| ws.item().is_none()),
        "the conversation gave way to the review"
    );
    view(cx, &ws).read_with(cx, |v, _| {
        assert_eq!(v.tab(), Tab::Files);
        assert_eq!(v.selected_note(), Some(NoteKind::Thread(0)));
    });
    // Looking at the code posts nothing.
    assert_eq!(host.saw("submit"), 0);
}

#[gpui_kit::test]
fn the_palette_row_open_code_is_offered_on_a_code_thread_and_runs_the_same_jump(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open(cx, &repo, &host);
    open_conversation(cx, window, &ws);
    let avail = ws.read_with(cx, |ws, cx| ws.item().unwrap().read(cx).avail(cx));
    assert!(avail.code.is_some(), "the description is no code thread");
    select_thread(cx, window, &ws);
    let avail = ws.read_with(cx, |ws, cx| ws.item().unwrap().read(cx).avail(cx));
    assert_eq!(avail.code, None, "a code thread of a request offers it");
    run(cx, window, "palette.item_open_code");
    wait_until(cx, "the review", |cx| {
        review(cx, &ws).is_some_and(|v| v.read_with(cx, |v, _| v.loaded().is_some()))
    });
    view(cx, &ws).read_with(cx, |v, _| {
        assert_eq!(v.tab(), Tab::Files);
        assert_eq!(v.selected_note(), Some(NoteKind::Thread(0)));
    });
    // Esc on the code a comment opened goes back to the Overview (`Review: Back to Comment in Overview`);
    // the next one leaves the review for the Log: the conversation was replaced, not parked behind it.
    focus_review(cx, window, &ws);
    key(cx, window, "escape");
    view(cx, &ws).read_with(cx, |v, _| assert_eq!(v.tab(), Tab::Overview));
    key(cx, window, "escape");
    assert!(review(cx, &ws).is_none());
    assert!(ws.read_with(cx, |ws, _| ws.item().is_none()));
}

fn picker(cx: &mut gpui_kit::TestAppContext) -> gpui_kit::Entity<view::MetaView> {
    cx.update(|cx| view::current(cx)).expect("a picker is open")
}

#[gpui_kit::test]
fn the_review_rows_open_the_shared_picker_and_the_review_is_read_again_after_a_save(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    assert_eq!(host.saw("detail 1"), 1);
    run(cx, window, "palette.review_edit_assignees");
    let p = picker(cx);
    wait_until(cx, "the candidates", |cx| {
        p.read_with(cx, |p, _| p.status() != &Status::Loading)
    });
    assert_eq!(p.read_with(cx, |p, _| p.checked().to_vec()), vec!["kai"]);
    let at = p
        .read_with(cx, |p, _| p.labels().iter().position(|l| l == "lee"))
        .unwrap();
    p.update(cx, |p, cx| p.toggle(at, cx));
    cx.update_window(window, |_, w, cx| p.update(cx, |p, cx| p.apply(w, cx)))
        .unwrap();
    cx.run_until_parked();
    wait_until(cx, "the edit", |_| host.saw("update_pr") == 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c.starts_with("update_pr g/p 1 assignees=Some([\"kai\", \"lee\"])")),
        "{:?}",
        host.calls()
    );
    // The review reads the request again and shows what the host holds now.
    wait_until(cx, "the new assignees", |cx| {
        view(cx, &ws).read_with(cx, |v, _| {
            v.loaded()
                .and_then(|l| l.host.meta.as_ref())
                .is_some_and(|m| m.assignees == ["kai", "lee"])
        })
    });
    assert_eq!(host.saw("detail 1"), 2);
    assert!(ws.read_with(cx, |ws, _| ws.review_is_open()));
    assert!(!ws.read_with(cx, |ws, _| {
        ws.backend()
            .can_undo_redo(gitpoulpi_core::domain::Direction::Undo)
    }));
}

#[gpui_kit::test]
fn a_cancelled_picker_sends_nothing_and_the_view_offers_every_field_of_the_provider(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    let v = view(cx, &ws);
    v.read_with(cx, |v, _| {
        assert!(v.can_edit_meta());
        assert_eq!(v.meta_fields().len(), 4, "a GitLab request takes all four");
    });
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            v.edit_meta(gitpoulpi_desktop::meta::MetaField::Labels, w, cx)
        })
    })
    .unwrap();
    let p = picker(cx);
    wait_until(cx, "the candidates", |cx| {
        p.read_with(cx, |p, _| p.status() != &Status::Loading)
    });
    cx.update_window(window, |_, w, cx| {
        use gpui_kit::component::WindowExt as _;
        w.close_dialog(cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(host.saw("update_pr"), 0);
    assert_eq!(host.saw("detail 1"), 1, "no reading again after a cancel");
}
