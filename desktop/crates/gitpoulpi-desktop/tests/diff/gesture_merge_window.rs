//! The merge view driven by real gestures: the banner's Resolve opens it, the per-conflict buttons and the
//! line gutters pick sides, the header walks the conflicts, takes all and resets, the keys do the same,
//! Save & resolve marks the file resolved, Abort asks and restores; the splitter above the Output and the
//! dividers between the panes follow a real drag and a double press puts them back.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_app::merge_view::model::ConflictStatus;
use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::merge::MergePanel;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, px, AnyWindowHandle, AppContext as _, Entity, TestAppContext};

const BASE: &str = "fn one() {}\nfn two() {}\nfn three() {}\nfn four() {}\nfn five() {}\nfn six() {}\nfn seven() {}\n";

fn variant(tag: &str) -> String {
    BASE.replace("fn two()", &format!("fn two_{tag}()"))
        .replace("fn six()", &format!("fn six_{tag}()"))
}

pub(crate) fn conflicting_merge() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("app.rs", BASE, "add app")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(&repo, "app.rs", &variant("side"), "side edits app");
    repo.git(&["checkout", "-q", &main]);
    git_commit(&repo, "app.rs", &variant("main"), "main edits app");
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

pub(crate) fn paint(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

/// The merge view opened by a click on the banner's Resolve button.
pub(crate) fn open_by_click(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<MergePanel>) {
    let (window, ws) = open_log(cx, repo, 3);
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
    paint(cx, window);
    let p = centre(cx, window, "op-resolve");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    paint(cx, window);
    let panel = ws.read_with(cx, |ws, _| ws.merge_view().cloned()).unwrap();
    (window, ws, panel)
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    paint(cx, window);
    let p = centre(cx, window, sel);
    click_at(cx, window, p, NONE);
    paint(cx, window);
}

/// Conflict `c`'s menu (a right click on its header) and its row `row`: Take A, Take B, A then B, B then A,
/// Take nothing.
fn take(cx: &mut TestAppContext, window: AnyWindowHandle, c: usize, row: usize) {
    paint(cx, window);
    let at = centre(cx, window, &format!("mhead-{c}"));
    right_click_at(cx, window, at);
    paint(cx, window);
    click(cx, window, &format!("log-menu-row-{row}"));
}

fn status(cx: &mut TestAppContext, panel: &Entity<MergePanel>, c: usize) -> Option<ConflictStatus> {
    panel.read_with(cx, |p, _| p.model().status(c))
}

fn output(cx: &mut TestAppContext, panel: &Entity<MergePanel>) -> String {
    panel.read_with(cx, |p, _| p.output_text())
}

fn current(cx: &mut TestAppContext, panel: &Entity<MergePanel>) -> usize {
    panel.read_with(cx, |p, _| p.model().current())
}

#[gpui_kit::test]
fn the_buttons_and_gutters_pick_sides_per_conflict_and_the_header_walks_and_resets(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    assert_eq!(panel.read_with(cx, |p, _| p.model().conflict_count()), 2);

    // The terminal UI's header: on each side the top of the conflict's frame, `[ ] Conflict N`, side by
    // side; A's box is on A's side, B's on B's.
    paint(cx, window);
    let (a, b) = (
        bounds(cx, window, "mhead-0-1"),
        bounds(cx, window, "mhead-0-2"),
    );
    assert!(
        a.right() <= b.left() + px(1.0) && a.top() == b.top(),
        "{a:?} {b:?}"
    );
    let (box_a, box_b) = (
        bounds(cx, window, "chunk-a-0"),
        bounds(cx, window, "chunk-b-0"),
    );
    assert!(box_a.left() >= a.left() && box_a.right() <= a.right());
    assert!(box_b.left() >= b.left() && box_b.right() <= b.right());
    assert!(
        !drawn(cx, window, "take-a-0"),
        "no take buttons on the header"
    );

    // Conflict 1: A's side by its menu; conflict 2: both, A then B.
    take(cx, window, 0, 0);
    assert_eq!(status(cx, &panel, 0), Some(ConflictStatus::Picked));
    assert!(output(cx, &panel).contains("fn two_main()"));
    take(cx, window, 1, 2);
    let out = output(cx, &panel);
    let (a, b) = (out.find("fn six_main()"), out.find("fn six_side()"));
    assert!(a.is_some() && b.is_some() && a < b, "A then B: {out}");

    // The reversed order, then the other side alone.
    take(cx, window, 1, 3);
    let out = output(cx, &panel);
    assert!(
        out.find("fn six_side()") < out.find("fn six_main()"),
        "{out}"
    );
    take(cx, window, 1, 1);
    let out = output(cx, &panel);
    assert!(out.contains("fn six_side()") && !out.contains("fn six_main()"));

    // A line of a side by its gutter: picking it adds it, picking it again takes it out.
    take(cx, window, 1, 4);
    // "Take nothing" is a pick of its own: resolved, with no lines.
    assert_eq!(status(cx, &panel, 1), Some(ConflictStatus::Picked));
    assert!(!output(cx, &panel).contains("fn six_"));
    click(cx, window, "mgutter-1-1-0");
    assert!(output(cx, &panel).contains("fn six_main()"), "line picked");
    click(cx, window, "mgutter-1-1-0");
    assert!(
        !output(cx, &panel).contains("fn six_main()"),
        "line dropped"
    );

    // The header's arrows walk the conflicts.
    click(cx, window, "merge-prev-conflict");
    assert_eq!(current(cx, &panel), 0);
    click(cx, window, "merge-next-conflict");
    assert_eq!(current(cx, &panel), 1);

    // Take all B, then Reset puts every conflict back.
    click(cx, window, "merge-all-b");
    assert!(output(cx, &panel).contains("two_side") && output(cx, &panel).contains("six_side"));
    click(cx, window, "merge-all-a");
    assert!(output(cx, &panel).contains("two_main") && output(cx, &panel).contains("six_main"));
    click(cx, window, "merge-reset");
    assert!(
        !dialog_open(cx, window),
        "nothing was typed: Reset does not ask"
    );
    for c in 0..2 {
        assert_eq!(status(cx, &panel, c), Some(ConflictStatus::Unpicked), "{c}");
    }
}

#[gpui_kit::test]
fn the_keys_pick_walk_and_save_and_the_banner_continues_or_aborts(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let head = oid_of_head(&repo);
    let (window, ws, panel) = open_by_click(cx, &repo);
    // Keys: A on the first, next, B on the second, previous, then both.
    press(cx, window, "a");
    assert_eq!(status(cx, &panel, 0), Some(ConflictStatus::Picked));
    press(cx, window, "n");
    assert_eq!(current(cx, &panel), 1);
    press(cx, window, "b");
    assert!(output(cx, &panel).contains("six_side"));
    press(cx, window, "shift-n");
    assert_eq!(current(cx, &panel), 0);

    // The Save & mark resolved button writes the file, stages it and closes the view.
    click(cx, window, "merge-save-resolve");
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.view_open() && ws.right.read(cx).conflict_count() == 0
        })
    });
    assert!(repo
        .git(&["diff", "--name-only", "--diff-filter=U"])
        .trim()
        .is_empty());
    // The banner's Abort button asks, and the merge is taken back.
    paint(cx, window);
    let p = centre(cx, window, "op-abort");
    click_at(cx, window, p, NONE);
    assert!(dialog_open(cx, window), "Abort asks first");
    answer(cx, window, 0);
    wait_until(cx, "the merge aborted", |cx| {
        ws.read_with(cx, |ws, _| ws.operation().is_none())
    });
    assert_eq!(oid_of_head(&repo), head);
    assert_eq!(
        std::fs::read_to_string(repo.root().join("app.rs")).unwrap(),
        variant("main")
    );
}

/// The strips are the Log's (the terminal UI paints them over the Log only): with the merge view open there
/// is none, and the palette's Abort still asks and takes the merge back.
#[gpui_kit::test]
fn the_banner_belongs_to_the_log_so_the_open_view_aborts_through_the_palette(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, ws, _panel) = open_by_click(cx, &repo);
    assert!(!drawn(cx, window, "op-abort"), "no banner over the editor");
    run(cx, window, "palette.abort_operation");
    assert!(dialog_open(cx, window), "Abort asks first");
    answer(cx, window, 0);
    wait_until(cx, "the merge aborted", |cx| {
        ws.read_with(cx, |ws, _| ws.operation().is_none())
    });
}

/// Dragging the rule above the Output resizes it within the limits; pressing it twice puts the default
/// back. Dragging a divider between the panes moves the width between its two neighbours, never below a
/// least width; pressing twice restores the equal share.
#[gpui_kit::test]
fn the_splitter_and_the_pane_dividers_follow_a_real_drag_and_reset_on_a_double_press(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    let start = panel.read_with(cx, |p, _| p.out_pct());
    assert_eq!(start, 40, "the terminal UI's default");

    // The splitter up: the Output grows; far past the window: capped.
    let at = centre(cx, window, "merge-splitter");
    drag(cx, window, at, point(at.x, at.y - px(120.0)));
    paint(cx, window);
    let taller = panel.read_with(cx, |p, _| p.out_pct());
    assert!(taller > start, "{start} -> {taller}");
    let at = centre(cx, window, "merge-splitter");
    drag(cx, window, at, point(at.x, px(-4000.0)));
    paint(cx, window);
    assert_eq!(panel.read_with(cx, |p, _| p.out_pct()), 85);
    let at = centre(cx, window, "merge-splitter");
    drag(cx, window, at, point(at.x, px(9000.0)));
    paint(cx, window);
    assert_eq!(panel.read_with(cx, |p, _| p.out_pct()), 10);
    // Two presses on the rule: back to the default, no drag.
    let at = centre(cx, window, "merge-splitter");
    double_click_at(cx, window, at);
    paint(cx, window);
    assert_eq!(panel.read_with(cx, |p, _| p.out_pct()), 40);

    // The divider between A and B (side by side: the Refs and the right pane make room first).
    _ws.update(cx, |ws, cx| {
        ws.toggle_left(cx);
        ws.toggle_right(cx);
    });
    paint(cx, window);
    let before = panel.read_with(cx, |p, _| p.weights());
    assert_eq!(before, [1.0; 3]);
    let at = centre(cx, window, "merge-divider-0");
    drag(cx, window, at, point(at.x + px(150.0), at.y));
    paint(cx, window);
    let moved = panel.read_with(cx, |p, _| p.weights());
    assert!(moved[1] > moved[2], "A grew: {moved:?}");
    assert!(moved.iter().all(|w| w.is_finite() && *w > 0.0), "{moved:?}");
    // Past either edge: the neighbour keeps a least width.
    let at = centre(cx, window, "merge-divider-0");
    drag(cx, window, at, point(px(-3000.0), at.y));
    paint(cx, window);
    let far = panel.read_with(cx, |p, _| p.weights());
    assert!(far[1] > 0.0 && far[2] > far[1], "{far:?}");
    let at = centre(cx, window, "merge-divider-0");
    drag(cx, window, at, point(px(30000.0), at.y));
    paint(cx, window);
    let far = panel.read_with(cx, |p, _| p.weights());
    assert!(far[2] > 0.0 && far[1] > far[2], "{far:?}");
    let at = centre(cx, window, "merge-divider-0");
    double_click_at(cx, window, at);
    paint(cx, window);
    assert_eq!(panel.read_with(cx, |p, _| p.weights()), [1.0; 3]);
}

/// A right click on a conflict's header or on one of its lines opens the terminal UI's menu for that
/// conflict (take A, B, A then B, B then A, nothing, unpick, edit in the Output); a click on a row acts on
/// the conflict that was clicked, not the one the view was on.
#[gpui_kit::test]
fn a_right_click_on_a_conflict_opens_its_menu_and_a_row_acts_on_that_conflict(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    assert_eq!(current(cx, &panel), 0);
    // The header of the second conflict.
    let at = centre(cx, window, "mhead-1");
    right_click_at(cx, window, at);
    paint(cx, window);
    let labels = panel
        .read_with(cx, |p, cx| p.menu_labels(cx))
        .expect("a menu");
    use gitpoulpi_i18n::msg::merge as tr;
    assert_eq!(
        labels,
        vec![
            tr::MENU_TAKE_A.get().to_string(),
            tr::MENU_TAKE_B.get().to_string(),
            tr::MENU_A_THEN_B.get().to_string(),
            tr::MENU_B_THEN_A.get().to_string(),
            tr::MENU_NONE.get().to_string(),
            tr::MENU_UNPICK.get().to_string(),
            tr::MENU_EDIT.get().to_string(),
        ]
    );
    assert_eq!(
        current(cx, &panel),
        1,
        "the view went to the clicked conflict"
    );
    // "A then B" is the third row.
    let row = centre(cx, window, "log-menu-row-2");
    click_at(cx, window, row, NONE);
    paint(cx, window);
    assert!(
        panel.read_with(cx, |p, cx| p.menu_labels(cx)).is_none(),
        "the menu closed"
    );
    let out = output(cx, &panel);
    assert!(
        out.find("fn six_main()") < out.find("fn six_side()") && out.contains("fn six_side()"),
        "{out}"
    );
    assert_eq!(
        status(cx, &panel, 0),
        Some(ConflictStatus::Unpicked),
        "the first is untouched"
    );
}

#[gpui_kit::test]
fn the_pane_dividers_run_the_whole_height_of_the_panes(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, _ws, _panel) = open_by_click(cx, &repo);
    let divider = size_of(cx, window, "merge-divider-0");
    assert!(
        divider.height.as_f32() > 150.0,
        "the divider spans the rows, not only the titles: {divider:?}"
    );
    // A drag from the middle of its height (over the rows) moves it.
    let before = centre(cx, window, "merge-divider-0");
    drag(cx, window, before, point(before.x + px(60.0), before.y));
    paint(cx, window);
    let after = centre(cx, window, "merge-divider-0");
    assert!(
        after.x.as_f32() > before.x.as_f32() + 30.0,
        "{before:?} -> {after:?}"
    );
}

#[gpui_kit::test]
fn the_scrollbar_carries_a_mark_per_conflict_and_a_click_on_one_goes_there(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    assert!(
        drawn(cx, window, "merge-mark-0"),
        "a mark for the first conflict"
    );
    assert!(
        drawn(cx, window, "merge-mark-1"),
        "a mark for the second conflict"
    );
    assert_eq!(current(cx, &panel), 0);
    let y0 = centre(cx, window, "merge-mark-0").y.as_f32();
    let y1 = centre(cx, window, "merge-mark-1").y.as_f32();
    assert!(y1 > y0, "the marks follow the file: {y0} {y1}");
    click(cx, window, "merge-mark-1");
    assert_eq!(current(cx, &panel), 1, "the click went to that conflict");
}

#[gpui_kit::test]
fn at_a_narrow_width_the_header_keeps_an_overflow_menu_with_the_rest(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    assert!(
        !drawn(cx, window, "merge-more"),
        "nothing is hidden when wide"
    );
    assert!(drawn(cx, window, "merge-all-a"));
    // A narrow window: the centre is under the width the whole header needs.
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        // (The merge view has the whole width: the side panes give way.)
        v.simulate_resize(gpui_kit::size(px(560.0), px(700.0)));
    }
    paint(cx, window);
    assert!(drawn(cx, window, "merge-more"), "the overflow button");
    assert!(
        !drawn(cx, window, "merge-all-a"),
        "Take all moved behind it"
    );
    assert!(!drawn(cx, window, "merge-full"));
    click(cx, window, "merge-more");
    let labels = panel
        .read_with(cx, |p, cx| p.menu_labels(cx))
        .expect("the menu");
    use gitpoulpi_i18n::msg::merge as tr;
    assert_eq!(
        labels,
        vec![
            tr::MENU_TAKE_ALL_A.get().to_string(),
            tr::MENU_TAKE_ALL_B.get().to_string(),
            tr::MENU_BASE.get().to_string(),
            tr::MENU_FULL_FILE.get().to_string(),
            tr::MENU_RESET.get().to_string(),
            tr::MENU_USE_A_FILE.get().to_string(),
            tr::MENU_USE_B_FILE.get().to_string(),
        ]
    );
    // "Take all of A" is the first row.
    click(cx, window, "log-menu-row-0");
    assert_eq!(status(cx, &panel, 0), Some(ConflictStatus::Picked));
    assert_eq!(status(cx, &panel, 1), Some(ConflictStatus::Picked));
}

#[gpui_kit::test]
fn the_arrow_keys_cross_into_the_next_conflict_at_the_end_of_a_block_like_the_terminal_ui(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    assert_eq!(current(cx, &panel), 0);
    // Each conflict here is one line: Down at the end of the first block goes on to the second ...
    press(cx, window, "down");
    assert_eq!(
        current(cx, &panel),
        1,
        "Down crossed into the next conflict"
    );
    // ... at the end of the last there is nowhere to go ...
    press(cx, window, "j");
    assert_eq!(current(cx, &panel), 1);
    // ... and Up at the start of a block goes back to the end of the previous one.
    press(cx, window, "up");
    assert_eq!(current(cx, &panel), 0, "Up crossed back");
    press(cx, window, "k");
    assert_eq!(current(cx, &panel), 0, "nothing before the first");
}

/// A vim count types ahead of a motion like the terminal's (`2n` goes two conflicts on), is spent by the
/// key that uses it, and a bare `0` is no count.
#[gpui_kit::test]
fn a_vim_count_repeats_the_conflict_motions_and_is_spent_by_the_key(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    assert_eq!(current(cx, &panel), 0);
    // `n` alone goes one on; `2n` over two conflicts wraps back.
    press(cx, window, "n");
    assert_eq!(current(cx, &panel), 1);
    press(cx, window, "2");
    press(cx, window, "n");
    assert_eq!(
        current(cx, &panel),
        1,
        "two steps over two conflicts wrap round"
    );
    press(cx, window, "3");
    press(cx, window, "N");
    assert_eq!(
        current(cx, &panel),
        0,
        "three back from the second ends on the first"
    );
    // The count is spent: the next `n` is one step.
    press(cx, window, "n");
    assert_eq!(current(cx, &panel), 1);
    // A bare `0` starts nothing: the next `n` is one step again.
    press(cx, window, "0");
    press(cx, window, "n");
    assert_eq!(current(cx, &panel), 0);
}
