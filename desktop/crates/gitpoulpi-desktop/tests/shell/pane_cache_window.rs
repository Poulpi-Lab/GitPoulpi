//! The side panes drawn from their cache (`util::pane_cache`) never show a stale state: after each change
//! below (and after putting it back), the Log's wheel draws frames in which the Refs pane and the right
//! pane may come from their last frame, and that frame must equal one drawn with every cache bypassed
//! (`Window::refresh`, as with the cache off), primitive for primitive. Each check also says whether the
//! panes really came from their cache in it, so a check that compares two fresh frames is not taken for
//! a proof.
//!
//! Falsified: the workspace not counting its own notifies (`Workspace::changes`) leaves the right pane on
//! the commit selected before; the pointer rule of `pane_cache::Gate` left out leaves a hover behind when
//! the ref menu opens; the language epoch left out of `Outside` leaves the English words. The other rules of the gate (the keyboard in a pane, a carry, a command run, the
//! look globals observed) are a second net: each one left out alone, these checks stay green (a refresh
//! or a notify of the pane covers them today).

use crate::gesture_common::{click_at, drag, hover_at, right_click_at};
use crate::pane_cache_common::{fresh, fresh_cached, log_list, quiet};
use crate::refs_ops_common;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_desktop::util::pane_cache;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    px, AnyWindowHandle, AppContext as _, Entity, Modifiers, MouseButton, Pixels, Point,
    TestAppContext, VisualTestContext,
};
use refs_ops_common::{local, open, press, run, select, wait_until};

/// main with enough commits for the Log to scroll, an origin, a pushed `topic`, a tag.
fn repo() -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for i in 0..60 {
        b = b
            .commit_file("f.txt", &format!("{i}\n"), &format!("change {i}"))
            .unwrap();
    }
    b.with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .commit_file("t.txt", "t\n", "topic work")
        .unwrap()
        .push("topic")
        .unwrap()
        .checkout("main")
        .unwrap()
        .tag("v1")
        .unwrap()
        .build()
}

fn opened(cx: &mut TestAppContext) -> (FixtureRepo, AnyWindowHandle, Entity<Workspace>) {
    pane_cache::set_enabled(true);
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the Log's rows", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) > 50
    });
    run(cx, window, "palette.focus_log");
    (repo, window, ws)
}

fn row_at(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    kind: SectionKind,
    label: &str,
) -> Point<Pixels> {
    crate::gesture_common::refs_row_centre(cx, window, ws, kind, label)
}

fn menu_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.ref_menu().is_some())
}

/// A Log wheel with nothing else changing: both side panes come from their cache, and that frame is the
/// fresh one. With the cache off they render in every frame (what the cache saves).
#[gpui_kit::test]
fn a_log_wheel_draws_the_side_panes_from_their_cache_and_the_frame_is_the_fresh_one(
    cx: &mut TestAppContext,
) {
    let (_repo, window, ws) = opened(cx);
    fresh_cached(cx, window, &ws, "a plain wheel");
    // A key in the Log moves the selection: the right pane follows (drawn afresh), the Refs pane does not
    // have to.
    press(cx, window, "down");
    let (_, right) = fresh(cx, window, &ws, "after a key in the Log");
    assert!(
        right,
        "the right pane is cached again once the selection is shown"
    );
    pane_cache::set_enabled(false);
    let (refs, right) = fresh(cx, window, &ws, "with the cache off");
    assert!(
        !refs && !right,
        "with the cache off the panes render in every frame"
    );
    pane_cache::set_enabled(true);
}

/// The ref's context menu, the hover, the inline rename and a carried ref leave nothing behind.
#[gpui_kit::test]
fn the_ref_menu_the_hover_the_rename_and_a_drag_leave_nothing_behind(cx: &mut TestAppContext) {
    let (_repo, window, ws) = opened(cx);
    fresh_cached(cx, window, &ws, "at start");
    let topic = row_at(cx, window, &ws, SectionKind::Local, "topic");
    let topic = Point::new(topic.x, topic.y);

    // Right click, then Escape.
    right_click_at(cx, window, topic);
    assert!(menu_open(cx, &ws), "a right click opens the menu");
    fresh(cx, window, &ws, "with the ref menu open");
    press(cx, window, "escape");
    assert!(!menu_open(cx, &ws));
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after the menu closed with Escape");

    // Right click, then a click elsewhere (on the Log).
    right_click_at(cx, window, topic);
    assert!(menu_open(cx, &ws), "a right click opens the menu");
    let log = log_list(cx, &ws);
    click_at(cx, window, log.center(), Modifiers::default());
    assert!(!menu_open(cx, &ws), "a click elsewhere closes the menu");
    run(cx, window, "palette.focus_log");
    fresh_cached(
        cx,
        window,
        &ws,
        "after the menu closed with a click elsewhere",
    );

    // Hover a row, then move away.
    hover_at(cx, window, topic);
    fresh(cx, window, &ws, "with the pointer on a ref row");
    hover_at(cx, window, log.center());
    fresh_cached(cx, window, &ws, "after the pointer left the ref row");

    // Rename in place, then cancel.
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.rename_selected_branch");
    assert!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).rename_open()),
        "the rename box"
    );
    fresh(cx, window, &ws, "with the rename box open");
    press(cx, window, "escape");
    assert!(
        !ws.read_with(cx, |ws, cx| ws.refs.read(cx).rename_open()),
        "Escape cancels it"
    );
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after the rename was cancelled");

    // Carry `topic` onto `main` (the drop menu), then Escape.
    let main = row_at(cx, window, &ws, SectionKind::Local, "main");
    drag(cx, window, topic, main);
    assert!(menu_open(cx, &ws), "a drop on main opens the drop menu");
    press(cx, window, "escape");
    run(cx, window, "palette.focus_log");
    fresh_cached(
        cx,
        window,
        &ws,
        "after a ref dropped on main and the menu closed",
    );

    // Carry it and let go over the pane's title (no drop target): nothing happens.
    let header = crate::gesture_common::bounds(cx, window, "refs-header").center();
    drag(cx, window, topic, header);
    assert!(!menu_open(cx, &ws), "no drop target, no menu");
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after a ref carried and let go nowhere");

    // Carry it over the Log and hold it there: the frames of the Log (the wheel) while it is carried show
    // the Refs pane as it is during the carry; then let go over the pane's title.
    let over_log = log_list(cx, &ws).center();
    {
        let mut v = VisualTestContext::from_window(window, cx);
        let m = Modifiers::default();
        v.simulate_mouse_move(topic, None, m);
        v.simulate_mouse_down(topic, MouseButton::Left, m);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let p = Point::new(
                topic.x + (over_log.x - topic.x) * t,
                topic.y + (over_log.y - topic.y) * t,
            );
            v.simulate_mouse_move(p, MouseButton::Left, m);
        }
        v.run_until_parked();
    }
    assert!(
        cx.update(|cx| cx.has_active_drag()),
        "the ref is carried over the Log"
    );
    fresh(cx, window, &ws, "while a ref is carried over the Log");
    {
        let mut v = VisualTestContext::from_window(window, cx);
        let m = Modifiers::default();
        v.simulate_mouse_move(header, MouseButton::Left, m);
        v.simulate_mouse_up(header, MouseButton::Left, m);
        v.run_until_parked();
    }
    assert!(!menu_open(cx, &ws), "no drop target, no menu");
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after the carry over the Log was let go");
}

/// The selection, the theme, the zoom, the language, the panes' widths and their collapse.
#[gpui_kit::test]
fn the_selection_the_look_and_the_layout_are_followed(cx: &mut TestAppContext) {
    let (_repo, window, ws) = opened(cx);
    fresh_cached(cx, window, &ws, "at start");

    // The Log's selection: the right pane shows the new commit.
    let on_selected = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.log
                .read(cx)
                .selected_commit()
                .is_some_and(|oid| ws.right.read(cx).shows_commit_at(oid))
        })
    };
    let first = ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit());
    press(cx, window, "down");
    wait_until(cx, "the right pane on the next commit", |cx| {
        on_selected(cx) && ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()) != first
    });
    fresh(cx, window, &ws, "after the selection moved down");
    press(cx, window, "up");
    wait_until(cx, "the right pane on the first commit", |cx| {
        on_selected(cx) && ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()) == first
    });
    fresh_cached(cx, window, &ws, "after the selection moved back");

    // The theme.
    let theme = cx.update(|cx| PrefsStore::get(cx).theme_slug());
    let other = if theme == "light" { "dark" } else { "light" };
    cx.update(|cx| gitpoulpi_desktop::app::set_theme(other, cx));
    fresh(cx, window, &ws, "after the theme switch");
    cx.update(|cx| gitpoulpi_desktop::app::set_theme(&theme, cx));
    fresh_cached(cx, window, &ws, "after the theme switched back");

    // The zoom.
    cx.update(|cx| gitpoulpi_desktop::zoom::run(gitpoulpi_desktop::zoom::ZoomStep::In, cx));
    quiet(cx);
    fresh(cx, window, &ws, "after zooming in");
    cx.update(|cx| gitpoulpi_desktop::zoom::run(gitpoulpi_desktop::zoom::ZoomStep::Reset, cx));
    quiet(cx);
    fresh_cached(cx, window, &ws, "after the zoom reset");

    // The language, on this test's thread only (the language is process-wide, and the other tests of the
    // binary read English): nothing refreshes the window or notifies a pane, only the words change.
    let french = gitpoulpi_i18n::override_lang(gitpoulpi_i18n::Lang::Fr);
    fresh(cx, window, &ws, "in French");
    drop(french);
    fresh_cached(cx, window, &ws, "back in English");

    // The Refs pane's width, by its divider.
    let refs = crate::gesture_common::bounds(cx, window, "pane-refs");
    let edge = Point::new(refs.right(), refs.center().y);
    drag(cx, window, edge, Point::new(edge.x + px(60.0), edge.y));
    fresh(cx, window, &ws, "after the Refs pane widened");
    let refs = crate::gesture_common::bounds(cx, window, "pane-refs");
    let edge = Point::new(refs.right(), refs.center().y);
    drag(cx, window, edge, Point::new(edge.x - px(60.0), edge.y));
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after the Refs pane narrowed back");

    // Collapse and expand both side panes.
    run(cx, window, "palette.toggle_refs_pane_collapsed");
    run(cx, window, "palette.toggle_status_pane_collapsed");
    fresh(cx, window, &ws, "with both side panes collapsed");
    run(cx, window, "palette.toggle_refs_pane_collapsed");
    run(cx, window, "palette.toggle_status_pane_collapsed");
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after both side panes came back");
}

/// What the repository holds: a fetch that adds and removes refs, a new commit, a stash pushed and popped,
/// solo and hide, and the Refs filter.
#[gpui_kit::test]
fn the_repository_s_changes_are_followed(cx: &mut TestAppContext) {
    let (repo, window, ws) = opened(cx);
    fresh_cached(cx, window, &ws, "at start");
    let remote_rows = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).row_labels(SectionKind::Remote)
        })
    };

    // A fetch brings a new remote branch, then a pruning fetch takes it away.
    repo.git_in_remote(&["branch", "fetched", "main"]);
    run(cx, window, "palette.fetch");
    wait_until(cx, "origin/fetched listed", |cx| {
        remote_rows(cx).iter().any(|l| l.contains("fetched"))
    });
    fresh(cx, window, &ws, "after a fetch added origin/fetched");
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "settled after the fetch");
    repo.git_in_remote(&["branch", "-D", "fetched"]);
    repo.git(&["fetch", "-q", "--prune", "origin"]);
    run(cx, window, "palette.refresh");
    wait_until(cx, "origin/fetched gone", |cx| {
        !remote_rows(cx).iter().any(|l| l.contains("fetched"))
    });
    run(cx, window, "palette.focus_log");
    fresh_cached(
        cx,
        window,
        &ws,
        "after a pruning fetch removed origin/fetched",
    );

    // A new commit (made outside, seen by the poll).
    let rows = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count());
    let before = rows(cx);
    std::fs::write(repo.root().join("new.txt"), "new\n").unwrap();
    repo.git(&["add", "new.txt"]);
    repo.git(&["commit", "-q", "-m", "a new commit"]);
    run(cx, window, "palette.refresh");
    wait_until(cx, "the new commit in the Log", |cx| rows(cx) > before);
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after a new commit");

    // A stash pushed, then popped.
    let stash_rows = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).row_labels(SectionKind::Stashes)
        })
    };
    std::fs::write(repo.root().join("f.txt"), "dirty\n").unwrap();
    run(cx, window, "palette.refresh");
    quiet(cx);
    let no_stash = stash_rows(cx);
    repo.git(&["stash", "push", "-q", "-m", "kept aside"]);
    run(cx, window, "palette.refresh");
    wait_until(cx, "the stash listed", |cx| stash_rows(cx) != no_stash);
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after a stash push");
    repo.git(&["stash", "pop", "-q"]);
    run(cx, window, "palette.refresh");
    wait_until(cx, "the stash gone", |cx| stash_rows(cx) == no_stash);
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after a stash pop");

    // Solo, then stop; hide, then show.
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.toggle_solo");
    run(cx, window, "palette.focus_log");
    fresh(cx, window, &ws, "with topic soloed");
    run(cx, window, "palette.stop_soloing");
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after soloing stopped");
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.toggle_hide_in_graph");
    run(cx, window, "palette.focus_log");
    fresh(cx, window, &ws, "with topic hidden");
    run(cx, window, "palette.show_all_hidden_refs");
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after the hidden refs were shown");

    // The filter: typed and applied, then cleared.
    run(cx, window, "palette.focus_refs_filter");
    cx.simulate_input(window, "top");
    press(cx, window, "enter");
    run(cx, window, "palette.focus_log");
    fresh(cx, window, &ws, "with the Refs filter on");
    run(cx, window, "palette.clear_refs_filter");
    run(cx, window, "palette.focus_log");
    fresh_cached(cx, window, &ws, "after the Refs filter was cleared");
}

/// Another tab and back: the panes are the first tab's, as they are now.
#[gpui_kit::test]
fn a_tab_switch_and_back_shows_the_tab_s_panes(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::app::tabs::model::Which;
    use gitpoulpi_desktop::app::tabs::shell_of;
    let (_repo, window, ws) = opened(cx);
    let other = repo();
    fresh_cached(cx, window, &ws, "at start");
    let shell = cx.update(|cx| shell_of(cx).expect("the shell"));
    let path = other.root().to_path_buf();
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |s, cx| s.open_path(&path, w, cx))
    })
    .unwrap();
    let second = cx.update(|cx| shell.read(cx).active_workspace().expect("the new tab"));
    assert_ne!(second.entity_id(), ws.entity_id());
    wait_until(cx, "the second tab's Log", |cx| {
        second.read_with(cx, |w, cx| w.log.read(cx).row_count()) > 50
    });
    fresh(cx, window, &second, "on the second tab");
    // Something changes in the first tab while it is away.
    ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| r.toggle_hierarchy(cx))
    });
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |s, cx| s.activate(Which::Repo(0), w, cx))
    })
    .unwrap();
    run(cx, window, "palette.focus_log");
    fresh(cx, window, &ws, "back on the first tab");
    fresh_cached(cx, window, &ws, "settled on the first tab");
}
