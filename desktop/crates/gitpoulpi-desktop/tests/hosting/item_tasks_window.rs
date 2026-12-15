//! The task boxes of a request's conversation (backlog 115, the terminal UI's `conversation_ui/tasks.rs`)
//! on the real main window, against the fake host carrying the mock host's request #9 / !58 description
//! (a two-item task list): a click on a box ticks it, `Space` ticks the box the keyboard is on and `T` moves
//! to the next, the palette's two rows gray with their reasons, a host that cannot edit the text keeps the
//! boxes and says why, the review's Overview ticks too, and a change another window announces reads the
//! conversation again. Every tick goes through the shared flow (`gitpoulpi_link::conversation_tasks`):
//! the text read again, then written back with one box changed.

use crate::hosting_common;
use crate::review_common;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::item::{ItemView, Phase};
use gitpoulpi_hosting::conversation::ConversationCaps;
use gitpoulpi_i18n::msg::item_view as m;
use gitpoulpi_link::hosting_rows::{HostingList, HostingRow, PrGroup};
use gpui_kit::{
    point, px, AnyWindowHandle, AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext,
    VisualTestContext,
};
use hosting_common::*;

fn item(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<ItemView> {
    ws.read_with(cx, |ws, _| ws.item().cloned())
        .expect("a conversation is open")
}

fn ready(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, cx| {
        ws.item().is_some_and(|v| {
            let v = v.read(cx);
            *v.phase() == Phase::Ready && v.caps().is_some() && !v.is_sending()
        })
    })
}

/// Opens the conversation of request #1 (the hosting panel's act) and puts the keyboard on it.
fn open_request(cx: &mut TestAppContext, host: &Host) -> (AnyWindowHandle, Entity<Workspace>) {
    let repo = repo();
    let (window, ws) = open(cx, &repo, host, true);
    std::mem::forget(repo);
    let h = hosting(cx, &ws);
    h.update(cx, |h, cx| {
        h.select(HostingList::Pulls, HostingRow::Group(PrGroup::All), cx)
    });
    cx.update_window(window, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    cx.run_until_parked();
    h.update(cx, |h, cx| {
        h.run(
            gitpoulpi_desktop::hosting::HostingAct::Conversation {
                number: 1,
                pr: true,
            },
            cx,
        )
    });
    wait_until(cx, "the conversation", |cx| ready(cx, &ws));
    focus(cx, window, &ws);
    (window, ws)
}

fn focus(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    let v = item(cx, ws);
    cx.update_window(window, |_, w, cx| {
        let h = v.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

/// The description the view shows now.
fn shown_description(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    item(cx, ws).read_with(cx, |v, _| {
        v.page()
            .map(|p| p.header.body.text.clone())
            .unwrap_or_default()
    })
}

/// The palette row `label` as the window offers it now: its keys and its reason.
fn palette_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    label: &'static str,
) -> (String, Option<String>) {
    cx.update_window(window, |_, w, cx| {
        let ctx = gitpoulpi_desktop::commands::context::window_state(w, cx).palette_context();
        gitpoulpi_desktop::commands::palette::rows(label, ctx)
            .into_iter()
            .find(|r| r.label.as_ref() == label)
            .map(|r| {
                (
                    r.shortcut.to_string(),
                    r.reason.as_ref().map(|s| s.to_string()),
                )
            })
            .unwrap_or_else(|| panic!("no palette row {label:?}"))
    })
    .unwrap()
}

/// `Space` on the opening ticks its first box: shown at once, then the host has the description with that
/// one box changed (read again first, then written back). `T` moves to the second box and says it; `Space`
/// unticks it.
///
/// Falsified: the worker answering a tick without the shared flow (`Ok(())`, nothing sent) leaves the host's
/// description as it was (red); `next_task` not moving leaves "tested" ticked (red).
#[gpui_kit::test]
fn space_ticks_the_box_the_keyboard_is_on_and_t_moves_to_the_next(cx: &mut TestAppContext) {
    let host = Host::with_tasks();
    let (window, ws) = open_request(cx, &host);
    assert!(item(cx, &ws).read_with(cx, |v, _| v.opening_selected()));
    key(cx, window, "space");
    assert!(
        shown_description(cx, &ws).contains("- [x] sorted by planet"),
        "shown at once"
    );
    wait_until(cx, "the host has the tick", |_| {
        host.description().contains("- [x] sorted by planet")
    });
    assert_eq!(host.saw("edit_body 1"), 1);
    assert!(
        host.description().contains("- [x] tested"),
        "the other box stays"
    );
    wait_until(cx, "read again", |cx| ready(cx, &ws));

    key(cx, window, "shift-t");
    assert!(item(cx, &ws).read_with(cx, |v, _| v
        .focused_task()
        .is_some_and(|t| t.index == 1 && t.words == "tested")));
    key(cx, window, "space");
    wait_until(cx, "the second box unticked", |_| {
        host.description().contains("- [ ] tested")
    });
    assert!(host.description().contains("- [x] sorted by planet"));
}

/// A real click on a box ticks it. The box is found by clicking down the description from its top: the
/// first click that ticks anything must have hit the first box.
///
/// Falsified: no `on_task_toggle` on the description's text leaves every click a plain selection (red).
#[gpui_kit::test]
fn a_click_on_a_box_ticks_it(cx: &mut TestAppContext) {
    let host = Host::with_tasks();
    let (window, ws) = open_request(cx, &host);
    draw(cx, window);
    let area = VisualTestContext::from_window(window, cx)
        .debug_bounds("item-opening")
        .expect("the opening is drawn");
    let mut hit = false;
    let mut y = area.top() + px(4.0);
    'scan: while y < area.bottom() {
        let mut x = area.left() + px(4.0);
        while x < area.left() + px(80.0) {
            VisualTestContext::from_window(window, cx)
                .simulate_click(point(x, y), Modifiers::default());
            cx.run_until_parked();
            if item(cx, &ws).read_with(cx, |v, _| v.is_sending()) || host.saw("edit_body") > 0 {
                hit = true;
                break 'scan;
            }
            x += px(3.0);
        }
        y += px(3.0);
    }
    assert!(hit, "a click on a box ticks it");
    wait_until(cx, "the host has the tick", |_| {
        host.description().contains("- [x] sorted by planet")
    });
    assert!(host.description().contains("- [x] tested"));
}

/// The palette's rows: live on an item with boxes (with the terminal UI's keys), grayed "no task items" on
/// an entry without; run, they do what the keys do.
///
/// Falsified: `has_tasks` always false grays Next Task Item on the opening (red).
#[gpui_kit::test]
fn the_palette_rows_follow_the_selected_item(cx: &mut TestAppContext) {
    let host = Host::with_tasks();
    let (window, ws) = open_request(cx, &host);
    let (keys, why) = palette_row(cx, window, m::PALETTE_TOGGLE_TASK.get());
    assert_eq!((keys.as_str(), why), ("Space", None));
    let (keys, why) = palette_row(cx, window, m::PALETTE_NEXT_TASK.get());
    assert_eq!((keys.as_str(), why), ("T", None));

    // A comment without boxes: both rows say why.
    item(cx, &ws).update(cx, |v, cx| v.select(0, cx));
    cx.run_until_parked();
    let (_, why) = palette_row(cx, window, m::PALETTE_TOGGLE_TASK.get());
    assert_eq!(why.as_deref(), Some(m::WHY_NO_TASK.get()));
    let (_, why) = palette_row(cx, window, m::PALETTE_NEXT_TASK.get());
    assert_eq!(why.as_deref(), Some(m::WHY_NO_TASK.get()));
    // `Space` there is not a tick.
    key(cx, window, "space");
    assert_eq!(host.saw("edit_body"), 0);

    item(cx, &ws).update(cx, |v, cx| v.select_opening(cx));
    run_palette(cx, window, m::PALETTE_TOGGLE_TASK.get());
    wait_until(cx, "the palette's tick", |_| {
        host.description().contains("- [x] sorted by planet")
    });
}

/// A host that cannot edit the description keeps the boxes but says why under the text, and `Space` and a
/// click answer that reason instead of writing.
///
/// Falsified: no reason line under a read-only text (red); `task_reason` ignoring the host's capabilities
/// lets the tick through to the host (red).
#[gpui_kit::test]
fn a_read_only_text_keeps_its_boxes_and_says_why(cx: &mut TestAppContext) {
    let mut host = Host::with_tasks();
    host.caps = ConversationCaps::gerrit;
    let (window, ws) = open_request(cx, &host);
    draw(cx, window);
    assert!(
        VisualTestContext::from_window(window, cx)
            .debug_bounds("item-task-reason-9999999")
            .is_some(),
        "the reason is drawn under the description"
    );
    let (_, why) = palette_row(cx, window, m::PALETTE_TOGGLE_TASK.get());
    assert_eq!(why.as_deref(), Some(m::WHY_TASK_DESCRIPTION.get()));
    key(cx, window, "space");
    assert_eq!(
        item(cx, &ws).read_with(cx, |v, _| v.last_message()),
        Some(m::WHY_TASK_DESCRIPTION.get().to_string())
    );
    assert_eq!(host.saw("edit_body"), 0, "nothing was written");
    assert_eq!(host.saw("timeline 1"), 1, "nothing was even read again");
}

/// Another window ticks a box (the daemon's "hosting changed" event, from another process): the
/// conversation on screen reads the request again and shows the new text. This window's own tick is not
/// read a second time for its echo.
///
/// Falsified: the workspace not taking the link's hosting changes leaves the old description (red).
#[gpui_kit::test]
fn a_change_from_another_window_reads_the_conversation_again(cx: &mut TestAppContext) {
    let host = Host::with_tasks();
    let (_window, ws) = open_request(cx, &host);
    let reads = host.saw("timeline 1");
    *host.description.lock().unwrap() = TASK_DESCRIPTION.replace("- [ ] sorted", "- [x] sorted");
    let target = item(cx, &ws).read_with(cx, |v, _| v.target().clone());
    let args = gitpoulpi_ipc::HostingChangeArgs {
        integration_id: target.integration.id.clone(),
        project: target.project.clone(),
        kind: gitpoulpi_ipc::HostingItemKind::PullRequest,
        number: 1,
        id: String::new(),
        change: gitpoulpi_ipc::HostingChange::Updated,
        origin: "tui-elsewhere".into(),
    };
    let requester = ws.read_with(cx, |ws, _| ws.backend().requester());
    drop(requester.call::<serde_json::Value>(
        gitpoulpi_core::domain::OperationKind::NotifyHostingChange,
        serde_json::to_value(args).unwrap(),
    ));
    wait_until(cx, "read again", |cx| {
        host.saw("timeline 1") > reads && ready(cx, &ws)
    });
    assert!(shown_description(cx, &ws).contains("- [x] sorted by planet"));
}

/// The review's Overview embeds the same conversation: `Space` there ticks the description's box through
/// the same flow.
///
/// Falsified: the embedded view not binding `Space` to the tick leaves the description as it was (red).
#[gpui_kit::test]
fn the_reviews_overview_ticks_the_description_too(cx: &mut TestAppContext) {
    let host = review_common::Host::new();
    *host.description.lock().unwrap() = TASK_DESCRIPTION.into();
    let repo = review_common::repo();
    let (window, ws) = review_common::open_review_on_overview(cx, &host, &repo);
    let conv = review_common::view(cx, &ws).read_with(cx, |v, _| v.conversation().clone());
    wait_until(cx, "the conversation", |cx| {
        conv.read_with(cx, |v, _| *v.phase() == Phase::Ready && v.caps().is_some())
    });
    cx.update_window(window, |_, w, cx| {
        let h = conv.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    key(cx, window, "space");
    wait_until(cx, "the host has the tick", |_| {
        host.description
            .lock()
            .unwrap()
            .contains("- [x] sorted by planet")
    });
    assert_eq!(host.saw("edit_body 1"), 1);
}

fn run_palette(cx: &mut TestAppContext, window: AnyWindowHandle, label: &'static str) {
    cx.update_window(window, |_, w, cx| {
        let ctx = gitpoulpi_desktop::commands::context::window_state(w, cx).palette_context();
        let row = gitpoulpi_desktop::commands::palette::rows(label, ctx)
            .into_iter()
            .find(|r| r.label.as_ref() == label)
            .unwrap_or_else(|| panic!("no palette row {label:?}"));
        (row.run)(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}
