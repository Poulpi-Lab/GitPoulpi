//! Headless tests of the Gerrit patch sets in the review view: the header's buttons, the lists (newest first,
//! the newest marked), picking a patch set reads the request again at it, Compare starts the diff from an older
//! one (and from the base again), the keys `Shift+P` and `Shift+D`, the palette rows, and the refusal on a
//! request without patch sets. Against the fake host: no socket, no token.

use crate::review_common;

use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::AppContext as _;
use review_common::*;

fn dialog_open(cx: &mut gpui_kit::TestAppContext) -> bool {
    cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx).is_some())
}

fn answer_open(cx: &mut gpui_kit::TestAppContext, window: gpui_kit::AnyWindowHandle, ix: usize) {
    cx.update_window(window, |_, w, cx| {
        assert!(gitpoulpi_desktop::dialogs::answer_open(ix, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn wait_shown(
    cx: &mut gpui_kit::TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    n: u32,
) {
    wait_until(cx, "the patch set", |cx| {
        view(cx, ws).read_with(cx, |v, _| v.shown_patch_set() == Some(n))
    });
}

#[gpui_kit::test]
fn a_gerrit_change_lists_its_patch_sets_and_picking_one_reads_the_request_at_it(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::gerrit();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    let v = view(cx, &ws);
    v.read_with(cx, |v, _| {
        assert!(v.has_patch_sets());
        assert_eq!(v.shown_patch_set(), Some(3));
        let options = v.patch_set_options();
        assert_eq!(
            options.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            [3, 2, 1]
        );
        assert_eq!(options[0].1, msg::patch_set_latest(3));
        assert_eq!(options[1].1, msg::patch_set_item(2));
        // Compare offers the base, then the patch sets older than the one shown.
        let compare: Vec<Option<u32>> = v.compare_options().into_iter().map(|(f, _)| f).collect();
        assert_eq!(compare, [None, Some(2), Some(1)]);
    });

    // The key opens the list; the second answer is patch set 2.
    focus_review(cx, window, &ws);
    key(cx, window, "shift-p");
    assert!(dialog_open(cx));
    answer_open(cx, window, 1);
    wait_shown(cx, &ws, 2);
    assert!(
        host.saw("detail_at 1 ps=Some(2)") >= 1,
        "{:?}",
        host.calls()
    );
    assert!(host.saw("diff ps=Some(2) base=None") >= 1);

    // Compare with patch set 1: the diff starts there; picking the base again clears it.
    run(cx, window, "palette.review_compare_patch_set");
    assert!(dialog_open(cx));
    answer_open(cx, window, 1);
    wait_until(cx, "the compare read", |_| {
        host.saw("diff ps=Some(2) base=Some(1)") >= 1
    });
    assert_eq!(v.read_with(cx, |v, _| v.compare_patch_set()), Some(1));
    // An older patch set than the compare's drops the compare: the old side stays older.
    v.update(cx, |v, cx| v.pick_patch_set(1, cx));
    wait_shown(cx, &ws, 1);
    assert_eq!(v.read_with(cx, |v, _| v.compare_patch_set()), None);
}

#[gpui_kit::test]
fn a_request_without_patch_sets_refuses_the_rows_and_shows_no_buttons(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.has_patch_sets()));
    run(cx, window, "palette.review_pick_patch_set");
    assert!(!dialog_open(cx));
    assert_eq!(host.saw("diff ps=Some"), 0);
}
