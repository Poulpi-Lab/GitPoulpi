//! Real-gesture tests of a drop on a Log row carrying several refs (the terminal UI's 1.4.3 fix): the
//! first step asks which ref is meant, the drop menu then names it and leads with the rows that move the
//! dragged branch when it is behind the target; a Refs row is exact and skips the
//! question.

use crate::commit_ops_common;
use crate::log_audit_common;

use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_i18n::msg::menu_drop;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, MouseButton, TestAppContext};
use log_audit_common::*;

/// `initial`, `add a` (`side`), `add b` (`main` checked out, `other` and the tag `v2`): the Log's first row
/// shows one pill and a `+N` chip for three refs.
fn multi_ref_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    repo.git(&["branch", "side", "HEAD~1"]);
    repo.git(&["branch", "other"]);
    repo.git(&["tag", "v2"]);
    repo
}

/// A real drag: press, move in steps, release.
fn drag(
    cx: &mut TestAppContext,
    win: &mut Win,
    from: gpui_kit::Point<gpui_kit::Pixels>,
    to: gpui_kit::Point<gpui_kit::Pixels>,
) {
    win.v.simulate_mouse_down(from, MouseButton::Left, NO_MODS);
    redraw(cx, win);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, Some(MouseButton::Left), NO_MODS);
        redraw(cx, win);
    }
    win.v.simulate_mouse_up(to, MouseButton::Left, NO_MODS);
    redraw(cx, win);
}

/// The open ref menu: its title, its labels and each row's reason when grayed.
type Menu = (Option<String>, Vec<String>, Vec<Option<String>>);

fn ref_menu(cx: &mut TestAppContext, win: &Win) -> Option<Menu> {
    let menu = win.ws.read_with(cx, |ws, _| ws.ref_menu().cloned())?;
    Some(menu.read_with(cx, |m, _| {
        let labels = m.labels();
        let why = (0..labels.len()).map(|i| m.refusal(i)).collect();
        (m.title().map(str::to_string), labels, why)
    }))
}

fn click_ref_menu_row(cx: &mut TestAppContext, win: &mut Win, ix: usize) {
    let at = bounds(win, &format!("ref-menu-row-{ix}")).center();
    click_at(cx, win, at, NO_MODS);
    redraw(cx, win);
}

fn rev(repo: &FixtureRepo, name: &str) -> String {
    repo.git(&["rev-parse", name]).trim().to_string()
}

#[gpui_kit::test]
fn a_drop_on_a_multi_ref_row_asks_which_ref_then_fast_forwards_the_dragged_branch(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    let (side_was, tip) = (rev(&win.repo, "side"), rev(&win.repo, "other"));
    // `side` (row 1) dropped on the first row's pill (`main`, with `other` and `v2` behind its `+N`).
    let from = bounds(&mut win, "log-pill-1").center();
    let to = bounds(&mut win, "log-pill-0").center();
    drag(cx, &mut win, from, to);
    let (title, labels, _) = ref_menu(cx, &win).expect("the first step opened");
    assert_eq!(
        title.as_deref(),
        Some(menu_drop::pick_target("side").as_str())
    );
    // The pill dropped on first (and selected), then the other branch; a branch is never dropped on a tag.
    assert_eq!(labels, ["\u{2713} main \u{1F4BB}", "other \u{1F4BB}"]);
    let selected = win
        .ws
        .read_with(cx, |ws, cx| ws.ref_menu().map(|m| m.read(cx).selected()));
    assert_eq!(selected, Some(0));

    // Pick `other`: the drop menu names it, and `side` (behind it) moving comes first.
    click_ref_menu_row(cx, &mut win, 1);
    let (title, labels, why) = ref_menu(cx, &win).expect("the drop menu opened");
    assert_eq!(title.as_deref(), Some("side \u{25B8} other"));
    let fast_forward = gitpoulpi_i18n::msg::menu_ref::fast_forward;
    assert_eq!(
        labels[0],
        format!("\u{21A0}  {}", fast_forward("side", "other"))
    );
    assert!(labels[1].contains("Merge other into side"), "{labels:?}");
    assert!(
        labels[2].contains(&menu_drop::rebase_onto("side", "other")),
        "{labels:?}"
    );
    assert!(labels[3].contains("Interactive rebase"), "{labels:?}");
    assert_eq!(labels[4], "", "a rule between the two groups: {labels:?}");
    assert!(labels[5].contains("Merge side into other"), "{labels:?}");
    assert!(
        labels[6].contains(&fast_forward("other", "side")),
        "{labels:?}"
    );
    assert_eq!(labels.len(), 7, "{labels:?}");
    assert_eq!(why[..3], [None, None, None], "{why:?}");
    assert_eq!(
        why[3].as_deref(),
        Some(menu_drop::nothing_to_replay("side").as_str())
    );
    assert_eq!(
        why[5].as_deref(),
        Some(menu_drop::already_merged("other", "side").as_str())
    );
    assert!(
        why[6].as_deref().is_some_and(|w| w.contains("ahead")),
        "{why:?}"
    );

    // Run the fast-forward: `side` moves to `other`'s commit, nothing else does.
    click_ref_menu_row(cx, &mut win, 0);
    commit_ops_common::wait_until(cx, "side fast-forwarded", |_| rev(&win.repo, "side") == tip);
    assert_eq!(win.repo.git(&["branch", "--show-current"]).trim(), "main");
    assert_eq!(rev(&win.repo, "other"), tip);
    // One undo puts it back.
    commit_ops_common::undo(cx, win.window, &win.ws);
    commit_ops_common::wait_until(cx, "the fast-forward undone", |_| {
        rev(&win.repo, "side") == side_was
    });
}

#[gpui_kit::test]
fn a_drop_on_a_refs_row_skips_the_question(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, multi_ref_repo(), 3);
    // A Refs sidebar row names one ref exactly.
    let found = win.ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| {
            r.select_target(&RefTarget::Local("other".into()), cx)
        })
    });
    assert!(found);
    redraw(cx, &mut win);
    let origin = win
        .ws
        .read_with(cx, |ws, cx| ws.refs.read(cx).selected_row_origin())
        .expect("the row was drawn");
    let other_row = point(origin.x + px(60.0), origin.y - px(10.0));
    let from = bounds(&mut win, "log-pill-1").center();
    drag(cx, &mut win, from, other_row);
    let (title, ..) = ref_menu(cx, &win).expect("the drop menu opened");
    assert_eq!(title.as_deref(), Some("side \u{25B8} other"));
    press_key(cx, &mut win, "escape");
    assert!(ref_menu(cx, &win).is_none());
}

/// The drop menu is as wide as its longest row, as the terminal UI's (`context_menu.rs` sizes the popup
/// to its labels): two long branch names give rows far past the old 460 px cap, and none is cut.
///
/// Falsified: with the menu capped at 460 px again, it is narrower than its longest row.
#[gpui_kit::test]
fn the_drop_menu_widens_to_its_longest_row(cx: &mut TestAppContext) {
    isolate_process_env();
    let long_side = "feature/a-very-long-branch-name-that-keeps-going-for-a-while";
    let long_other = "release/another-rather-long-branch-name-for-the-target";
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    repo.git(&["branch", long_side, "HEAD~1"]);
    repo.git(&["branch", long_other]);
    let mut win = open_drawn(cx, repo, 3);
    win.v.simulate_resize(gpui_kit::size(px(1600.0), px(900.0)));
    redraw(cx, &mut win);
    let found = win.ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| {
            r.select_target(&RefTarget::Local(long_other.into()), cx)
        })
    });
    assert!(found);
    redraw(cx, &mut win);
    let origin = win
        .ws
        .read_with(cx, |ws, cx| ws.refs.read(cx).selected_row_origin())
        .expect("the row was drawn");
    let target_row = point(origin.x + px(60.0), origin.y - px(10.0));
    let from = bounds(&mut win, "log-pill-1").center();
    drag(cx, &mut win, from, target_row);
    let (_, labels, _) = ref_menu(cx, &win).expect("the drop menu opened");
    let longest = labels.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let menu = bounds(&mut win, "ref-menu");
    // Every glyph of the test text system has the same advance: the longest label alone is wider than
    // the old cap, and the menu holds all of it.
    let row = bounds(&mut win, "ref-menu-row-0");
    assert!(longest > 70, "{labels:?}");
    assert!(menu.size.width > px(600.0), "{menu:?} for {labels:?}");
    assert!(row.size.width <= menu.size.width, "{row:?} {menu:?}");
}
