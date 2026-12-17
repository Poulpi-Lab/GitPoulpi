//! A conversation the host cannot serve shows the terminal UI's "Offline" banner over the timeline: after
//! a refresh that cannot reach the host (no age known), and when it opens from the saved copy (its age),
//! and nothing can be sent meanwhile. A fresh read takes the banner away.

use crate::hosting_common::{focus_sections, key, open, repo, select_item, wait_until, Host};

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::item::{ItemView, Phase};
use gitpoulpi_i18n::msg::item_view as m;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext,
};
use std::sync::atomic::Ordering;

fn item(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<ItemView> {
    ws.read_with(cx, |ws, _| ws.item().cloned())
        .expect("a conversation is open")
}

fn open_issue(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    focus_sections(cx, window, ws);
    select_item(cx, ws, "#10");
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.item()
                .is_some_and(|v| *v.read(cx).phase() == Phase::Ready)
        })
    });
    let v = item(cx, ws);
    cx.update_window(window, |_, w, cx| {
        let h = v.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The reason the banner quotes: the fake's transport error as the window words a hosting error.
fn why() -> String {
    gitpoulpi_link::hosting_task::error_text(&gitpoulpi_hosting::Error::Http(
        "connection refused".into(),
    ))
}

/// The banner as drawn, if it is.
fn banner(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
) -> Option<String> {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
    VisualTestContext::from_window(window, cx).debug_bounds("item-offline")?;
    let v = item(cx, ws);
    v.read_with(cx, |v, _| v.offline_banner())
}

#[gpui_kit::test]
fn an_unreachable_host_shows_the_offline_banner_over_the_saved_copy(cx: &mut TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open(cx, &repo, &host, true);
    open_issue(cx, window, &ws);
    assert_eq!(banner(cx, window, &ws), None, "a fresh read: no banner");

    // ---- A refresh that cannot reach the host: the page stays, the banner says why (no age known).
    host.offline.store(true, Ordering::SeqCst);
    key(cx, window, "f5");
    wait_until(cx, "the offline banner", |cx| {
        let v = item(cx, &ws);
        v.read_with(cx, |v, _| v.offline_banner().is_some())
    });
    let text = banner(cx, window, &ws).expect("the banner is drawn");
    assert_eq!(text, m::offline_banner_unknown(why()));
    let v = item(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, cx| v.avail(cx).send),
        Some(m::WHY_OFFLINE.get()),
        "nothing can be sent while offline"
    );

    // ---- Opened again while the host is still away: the saved copy, with its age.
    key(cx, window, "escape");
    wait_until(cx, "the conversation closed", |cx| {
        !ws.read_with(cx, |ws, _| ws.item_is_open())
    });
    open_issue(cx, window, &ws);
    wait_until(cx, "the offline banner", |cx| {
        let v = item(cx, &ws);
        v.read_with(cx, |v, _| v.offline_banner().is_some())
    });
    let text = banner(cx, window, &ws).expect("the banner is drawn");
    assert_eq!(text, m::offline_banner(m::AGE_NOW.get(), why()));

    // ---- The host is back: a refresh takes the banner away.
    host.offline.store(false, Ordering::SeqCst);
    key(cx, window, "f5");
    wait_until(cx, "the banner gone", |cx| {
        let v = item(cx, &ws);
        v.read_with(cx, |v, _| v.offline_banner().is_none())
    });
    assert_eq!(banner(cx, window, &ws), None);
}
