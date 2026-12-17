//! The toolbar's pull request chip against the terminal UI (`chrome::toolbar`, `hosting_ui::rows::chip`): `GL !1`
//! for the checked-out branch's request, the dim `+ PR` for a pushed branch with none, pinned at the bar's end
//! (`ui.toolbar_pr_pinned`) or flowing as the group's first item, a click that opens the request or starts one,
//! the right-click menu, and the `...` menu when the bar has no room. Real clicks on the headless window.

use crate::hosting_common;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_i18n::msg;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, VisualTestContext};
use hosting_common::*;

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
    v.run_until_parked();
    crate::gesture_common::settle(cx, window);
}

fn chip_text(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .hosting()
            .read(cx)
            .ui()
            .chip(false)
            .map(|c| c.text)
    })
}

/// A host that reports the first request as the checked-out branch's.
fn with_head() -> Host {
    let mut host = Host::new();
    host.head_pr = host.prs.first().cloned();
    host
}

fn opened(
    cx: &mut TestAppContext,
    host: &Host,
    ui: &str,
) -> (
    AnyWindowHandle,
    Entity<Workspace>,
    gitpoulpi_testkit::FixtureRepo,
) {
    let repo = repo();
    let (window, ws) = open_with_ui(cx, &repo, host, true, vec![profile()], ui);
    // The branch's request arrives after the lists: the dim `+ PR` is what shows until then.
    let want = host.head_pr.as_ref().map_or_else(
        || format!("+ {}", msg::hosting_ui::PR_ABBR.get()),
        |p| format!("GL {}", p.iid_label),
    );
    wait_until(cx, "the chip", |cx| {
        chip_text(cx, &ws) == Some(want.clone())
    });
    resize(cx, window, 1600.0, 900.0);
    (window, ws, repo)
}

#[gpui_kit::test]
fn the_checked_out_branchs_request_is_a_chip_that_opens_it_in_the_browser(cx: &mut TestAppContext) {
    let (window, ws, _repo) = opened(cx, &with_head(), "");
    // The same text as the terminal UI's chip: the provider tag and the request's label.
    assert_eq!(chip_text(cx, &ws).as_deref(), Some("GL !1"));
    assert!(crate::gesture_common::drawn(cx, window, "tb-pr"));
    let at = crate::gesture_common::centre(cx, window, "tb-pr");
    crate::gesture_common::click_at(cx, window, at, Default::default());
    wait_until(cx, "the browser notice", |cx| {
        notice(cx, &ws).contains("merge_requests/1")
    });
}

#[gpui_kit::test]
fn a_pushed_branch_without_a_request_gets_the_dim_new_chip_that_starts_one(
    cx: &mut TestAppContext,
) {
    let mut host = Host::new();
    host.prs = vec![gitpoulpi_link::hosting_task::fake::pr(
        2,
        "other",
        gitpoulpi_hosting::PullRequestState::Open,
    )];
    let (window, ws, _repo) = opened(cx, &host, "");
    assert_eq!(
        chip_text(cx, &ws),
        Some(format!("+ {}", msg::hosting_ui::PR_ABBR.get()))
    );
    let at = crate::gesture_common::centre(cx, window, "tb-pr");
    crate::gesture_common::click_at(cx, window, at, Default::default());
    // The Create pull request form of the pushed branch opens.
    wait_until(cx, "the create form", |cx| dialog_open(cx, window));
}

#[gpui_kit::test]
fn the_chip_is_pinned_at_the_end_by_default_and_flows_first_when_unpinned(cx: &mut TestAppContext) {
    // `ui.toolbar_pr_pinned` defaults to true (gitpoulpi-config schema/ui.rs): the chip ends the bar.
    let (window, _ws, _repo) = opened(cx, &with_head(), "");
    let bar = crate::gesture_common::bounds(cx, window, "toolbar");
    let chip = crate::gesture_common::bounds(cx, window, "tb-pr");
    let undo = crate::gesture_common::bounds(cx, window, "tb-undo");
    assert!(
        bar.right() - chip.right() < gpui_kit::px(20.0),
        "pinned at the far end"
    );
    assert!(chip.origin.x > undo.origin.x, "after the buttons");

    let (window, _ws, _repo) = opened(cx, &with_head(), "toolbar_pr_pinned = false");
    let bar = crate::gesture_common::bounds(cx, window, "toolbar");
    let chip = crate::gesture_common::bounds(cx, window, "tb-pr");
    let undo = crate::gesture_common::bounds(cx, window, "tb-undo");
    assert!(
        chip.origin.x < undo.origin.x,
        "flowing, the chip is the first of the group"
    );
    assert!(
        chip.origin.x - bar.origin.x < gpui_kit::px(40.0),
        "packed at the start with the group"
    );
}

#[gpui_kit::test]
fn a_right_click_opens_the_chip_menu_like_the_terminal_uis(cx: &mut TestAppContext) {
    let (window, ws, _repo) = opened(cx, &with_head(), "");
    let at = crate::gesture_common::centre(cx, window, "tb-pr");
    crate::gesture_common::right_click_at(cx, window, at);
    let labels = menu_labels(cx, &ws);
    assert_eq!(labels[0], msg::hosting_ui::OPEN_BROWSER.get(), "{labels:?}");
    assert_eq!(labels[1], msg::hosting_ui::COPY_URL.get(), "{labels:?}");
    assert_eq!(labels[2], msg::hosting_ui::REFRESH.get(), "{labels:?}");
    assert!(labels[3].is_empty(), "a rule: {labels:?}");
    assert!(
        labels[4].starts_with("Switch profile"),
        "the profile switch: {labels:?}"
    );
    assert_eq!(labels.len(), 5, "{labels:?}");
    // A row of it runs: Copy URL.
    menu_run(cx, &ws, msg::hosting_ui::COPY_URL.get());
    // The noun follows the process-wide term ("pull request" or "merge request"), which the tests running
    // beside this one may flip: the copied text is what is compared, in what the status line said.
    let url = "https://gitlab.example.com/g/p/-/merge_requests/1";
    let head: String = url.chars().take(24).collect();
    let terms = [false, true].map(|merge| {
        msg::input::copied(
            gitpoulpi_app::terminology::rewrite("pull request URL", merge),
            &head,
        )
    });
    wait_until(cx, "the copy notice", |cx| {
        said(cx, |t| terms.iter().any(|w| w == t))
    });
}

#[gpui_kit::test]
fn the_chip_menus_profile_submenu_lists_the_profiles_and_automatic_and_runs_a_row(
    cx: &mut TestAppContext,
) {
    let (window, ws, _repo) = opened(cx, &with_head(), "");
    let at = crate::gesture_common::centre(cx, window, "tb-pr");
    crate::gesture_common::right_click_at(cx, window, at);
    menu_run(cx, &ws, "Switch profile");
    let labels = menu_labels(cx, &ws);
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert!(labels[0].contains("(current)"), "{labels:?}");
    assert_eq!(labels[1], msg::hosting_ui::AUTOMATIC_PROFILE.get());
    // The row of the second level runs its own act, not the first level's.
    menu_run(cx, &ws, msg::hosting_ui::AUTOMATIC_PROFILE.get());
    // Said in the words of the host it was linked to: once unlinked, the window's terms may already be
    // back to "pull request", so only what follows the term is compared.
    let tail = |t: &str| t.split_once(':').map(|(_, r)| r.trim().to_string());
    let want = tail(msg::hosting_ui::PULLS_UNLINKED.get());
    wait_until(cx, "the unlink notice", |cx| {
        want.is_some() && said(cx, |t| tail(t) == want)
    });
}

#[gpui_kit::test]
fn a_bar_without_room_folds_the_chip_into_the_more_menu_first(cx: &mut TestAppContext) {
    let (window, ws, _repo) = opened(cx, &with_head(), "toolbar_pr_pinned = false");
    resize(cx, window, 170.0, 700.0);
    assert!(
        !crate::gesture_common::drawn(cx, window, "tb-pr"),
        "no room: the chip is not drawn"
    );
    let at = crate::gesture_common::centre(cx, window, "tb-more");
    crate::gesture_common::click_at(cx, window, at, Default::default());
    let labels = menu_labels(cx, &ws);
    // "PR" or "MR": the process-wide term the tests running beside this one may flip.
    assert!(
        labels
            .first()
            .is_some_and(|l| ["PR", "MR"].contains(&l.as_str())),
        "the chip's row comes first: {labels:?}"
    );
}

/// In the Refs pane's list the checked-out branch's request is bold (in the accent) and the others plain,
/// as the terminal UI's `hosting_ui/rows.rs` draws them.
///
/// Falsified: with every request row plain, the first is not bold.
#[gpui_kit::test]
fn the_checked_out_branchs_request_row_is_bold_and_the_others_plain(cx: &mut TestAppContext) {
    let host = with_head();
    use gitpoulpi_link::hosting_rows::{HostingList, HostingRow, PrGroup};
    use gpui_kit::AppContext as _;
    let (window, ws, _repo) = opened(cx, &host, "");
    // The "All" group starts folded: unfold it.
    let h = hosting(cx, &ws);
    h.update(cx, |h, cx| {
        h.select(HostingList::Pulls, HostingRow::Group(PrGroup::All), cx)
    });
    cx.update_window(window, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    cx.run_until_parked();
    // Tall enough for every row of the section to be drawn.
    resize(cx, window, 1600.0, 2400.0);
    let labels = item_labels(cx, &ws, HostingList::Pulls);
    let head = host.head_pr.as_ref().unwrap();
    let head_row = format!("{} {}", head.iid_label, head.title);
    assert!(labels.contains(&head_row), "{labels:?}");
    let other = labels
        .iter()
        .find(|l| **l != head_row)
        .expect("another request")
        .clone();
    let sel = |t: &str| format!("hosting-row-text-{t}");
    assert!(crate::gesture_common::is_bold(cx, window, &sel(&head_row)));
    assert!(!crate::gesture_common::is_bold(cx, window, &sel(&other)));
}
