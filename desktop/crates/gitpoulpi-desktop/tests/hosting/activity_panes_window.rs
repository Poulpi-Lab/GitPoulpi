//! Headless tests of the Reflog and Lost work views' right-hand panes (the terminal UI's
//! `safety_panel::panes`): the commit header, its changed files with the Path / Tree toggle, the keys that
//! walk the panes and the cursor that picks the file whose changes the third box shows. Real clicks and
//! key chords on a fixture repository.

use crate::activity_common::*;
use crate::gesture_common as g;
use crate::refs_ops_common::*;

use gitpoulpi_app::file_tree::FileListMode;
use gitpoulpi_desktop::panels::activity::safety_model::Tab;
use gitpoulpi_desktop::panels::activity::safety_panes::Pane;
use gpui_kit::{Modifiers, TestAppContext, VisualTestContext};

fn key(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, keys: &str) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes(keys);
    v.run_until_parked();
}

#[gpui_kit::test]
fn the_reflog_shows_the_commit_header_its_files_and_the_selected_files_changes(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    std::fs::create_dir_all(repo.root().join("src/deeper/nested")).unwrap();
    std::fs::write(
        repo.root().join("src/deeper/nested/module.rs"),
        "fn a() {}\n",
    )
    .unwrap();
    std::fs::write(repo.root().join("z.txt"), "z\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "two files\n\nthe body"]);
    let (window, _ws) = open(cx, &repo);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    wait_until(cx, "the commit's files", |cx| {
        view.read_with(cx, |v, _| v.pane_paths().len() == 2)
    });
    g::settle(cx, window);
    // The header, the files box and the changes box are all drawn, the list on the left.
    for sel in [
        "safety-commit-header",
        "safety-files",
        "safety-diff",
        "safety-list-box",
    ] {
        assert!(g::drawn(cx, window, sel), "{sel}");
    }
    let (list, files) = (
        g::bounds(cx, window, "safety-list-box"),
        g::bounds(cx, window, "safety-files"),
    );
    assert!(
        list.right() <= files.left() + gpui_kit::px(1.0),
        "list | right pane"
    );
    // The first file is under the cursor (Path mode is the default): its changes are the third box.
    let first = view.read_with(cx, |v, _| v.pane_file().map(|f| f.path.clone()));
    assert_eq!(first, Some("src/deeper/nested/module.rs".into()));
    assert_eq!(view.read_with(cx, |v, _| v.panes.mode), FileListMode::Path);
    // The row paints the path (cut in the middle only when it does not fit), the file name last.
    let painted = gitpoulpi_desktop::util::path_label::painted("safety-file-name-0").unwrap();
    assert!(painted.ends_with("module.rs"), "{painted}");
    // The changes box is as tall as its share of the column: at least a few rows.
    assert!(g::size_of(cx, window, "safety-diff").height > gpui_kit::px(60.0));
    // Tree through a real click on its toggle: folders appear.
    let at = g::centre(cx, window, "safety-mode-tree");
    g::click_at(cx, window, at, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.panes.mode), FileListMode::Tree);
    assert!(view.read_with(cx, |v, _| v.pane_rows().len()) > 2);
    // `v` flips back; Tab walks to the files, then the changes, then the list.
    key(cx, window, "v");
    assert_eq!(view.read_with(cx, |v, _| v.panes.mode), FileListMode::Path);
    // The click on the toggle gave the files box the keyboard.
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Files);
    key(cx, window, "down");
    let second = view.read_with(cx, |v, _| v.pane_file().map(|f| f.path.clone()));
    assert_eq!(second, Some("z.txt".into()));
    key(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Diff);
    key(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::List);
    key(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Files);
    // A click on a file row selects it and gives the pane the keyboard.
    let at = g::centre(cx, window, "safety-file-row-0");
    g::click_at(cx, window, at, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Files);
    assert_eq!(
        view.read_with(cx, |v, _| v.pane_file().map(|f| f.path.clone())),
        first
    );
    // Ctrl+Tab switches the view, plain Tab does not.
    key(cx, window, "ctrl-tab");
    assert_eq!(view.read_with(cx, |v, _| v.tab), Tab::Lost);
}

/// A real double click on `sel` whose two presses arrive more than half a second apart, as they can on a
/// loaded machine: the system still counts the second press as a double click (`click_count` 2), and that is
/// what resets a divider, not the wall clock between the two presses.
fn slow_double_click(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &str) {
    use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, VisualTestContext};
    std::thread::sleep(std::time::Duration::from_millis(560));
    let at = g::centre(cx, window, sel);
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    for count in [1, 2] {
        v.simulate_event(MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        v.simulate_event(MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: count,
        });
        v.run_until_parked();
        if count == 1 {
            std::thread::sleep(std::time::Duration::from_millis(600));
        }
    }
}

/// The panes' two dividers as the terminal's: a drag moves one (with a floor on each side), a double click
/// puts it back, `Alt+arrows` step it and `Alt+0` resets both.
#[gpui_kit::test]
fn the_safety_panes_have_draggable_dividers_with_a_floor_and_a_double_click_reset(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    std::fs::write(repo.root().join("z.txt"), "z\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "one file"]);
    let (window, _ws) = open(cx, &repo);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    wait_until(cx, "the commit's files", |cx| {
        view.read_with(cx, |v, _| v.pane_paths().len() == 1)
    });
    g::settle(cx, window);
    let list_w = |cx: &mut TestAppContext| g::size_of(cx, window, "safety-list-box").width;
    let files_h = |cx: &mut TestAppContext| g::size_of(cx, window, "safety-files").height;
    let diff_h = |cx: &mut TestAppContext| g::size_of(cx, window, "safety-diff").height;
    // Two presses on a divider less than half a second apart are a double click (as the terminal's), so the
    // gestures of this test wait for each other.
    let apart = || std::thread::sleep(std::time::Duration::from_millis(560));
    let (w0, f0, d0) = (list_w(cx), files_h(cx), diff_h(cx));
    // The terminal's default: a half and a half for the columns, 35 : 65 for the files and the changes.
    let right = g::size_of(cx, window, "safety-right").width;
    assert!(
        (w0.as_f32() - right.as_f32()).abs() < 12.0,
        "{w0:?} {right:?}"
    );
    assert!(d0 > f0 * 1.5, "files {f0:?} changes {d0:?}");
    // A real drag of the vertical divider to the right widens the list.
    apart();
    let from = g::centre(cx, window, "safety-divider-v");
    g::drag(
        cx,
        window,
        from,
        from + gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(0.0)),
    );
    let w1 = list_w(cx);
    assert!(w1 > w0 + gpui_kit::px(80.0), "{w0:?} -> {w1:?}");
    // Far to the left: the list keeps its floor (14 cells), not nothing.
    apart();
    let from = g::centre(cx, window, "safety-divider-v");
    g::drag(
        cx,
        window,
        from,
        from + gpui_kit::point(-(w1 + gpui_kit::px(30.0)), gpui_kit::px(0.0)),
    );
    let w2 = list_w(cx);
    assert!(w2 >= gpui_kit::px(90.0) && w2 < w0, "{w2:?}");
    // The right side keeps its floor too.
    apart();
    let from = g::centre(cx, window, "safety-divider-v");
    g::drag(
        cx,
        window,
        from,
        from + gpui_kit::point(gpui_kit::px(900.0), gpui_kit::px(0.0)),
    );
    let right = g::size_of(cx, window, "safety-right").width;
    assert!(right >= gpui_kit::px(90.0), "{right:?}");
    // A double click on the divider puts it back.
    slow_double_click(cx, window, "safety-divider-v");
    assert!(
        (list_w(cx).as_f32() - w0.as_f32()).abs() < 2.0,
        "{:?} vs {w0:?}",
        list_w(cx)
    );
    // The horizontal divider moves the files and the changes against each other, each keeping a floor.
    apart();
    let from = g::centre(cx, window, "safety-divider-h");
    g::drag(
        cx,
        window,
        from,
        from + gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(400.0)),
    );
    assert!(files_h(cx) > f0 + gpui_kit::px(40.0));
    assert!(diff_h(cx) >= gpui_kit::px(60.0), "{:?}", diff_h(cx));
    slow_double_click(cx, window, "safety-divider-h");
    assert!((files_h(cx).as_f32() - f0.as_f32()).abs() < 2.0);
    // The keyboard twins: `Alt+Right` steps the vertical divider, `Alt+0` resets both.
    key(cx, window, "alt-right");
    assert!(list_w(cx) > w0 + gpui_kit::px(5.0));
    key(cx, window, "alt-down");
    assert!(files_h(cx) > f0 + gpui_kit::px(5.0));
    key(cx, window, "alt-0");
    assert!((list_w(cx).as_f32() - w0.as_f32()).abs() < 2.0);
    assert!((files_h(cx).as_f32() - f0.as_f32()).abs() < 2.0);
}

/// A row says what the terminal's does: the words on the left, the age right-aligned in one column for the
/// whole list and the tag (the committer, on the Reflog) after it, a column every row has.
#[gpui_kit::test]
fn the_reflog_rows_line_their_ages_up_and_name_the_committer_like_the_terminal(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    std::fs::write(repo.root().join("z.txt"), "z\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "one file"]);
    let (window, _ws) = open(cx, &repo);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    wait_until(cx, "the entries", |cx| {
        view.read_with(cx, |v, _| v.line_count() >= 2)
    });
    g::settle(cx, window);
    let (a0, a1) = (
        g::bounds(cx, window, "safety-age-0"),
        g::bounds(cx, window, "safety-age-1"),
    );
    assert!(
        (a0.right().as_f32() - a1.right().as_f32()).abs() < 1.0,
        "one age column"
    );
    let (t0, t1) = (
        g::bounds(cx, window, "safety-tag-0"),
        g::bounds(cx, window, "safety-tag-1"),
    );
    assert!(
        a0.right() <= t0.left() + gpui_kit::px(1.0),
        "the tag follows the age"
    );
    assert!(
        (t0.left().as_f32() - t1.left().as_f32()).abs() < 1.0,
        "one tag column"
    );
    assert!(t0.size.width > gpui_kit::px(20.0), "the committer has room");
}

/// The palette rows of the panes (next pane, path or tree, reset pane sizes) run on the open panel; on the
/// history, which has no panes, they say why (the terminal's `run_command`).
#[gpui_kit::test]
fn the_palette_rows_of_the_panes_next_pane_path_tree_and_reset_run_on_the_open_panel(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    std::fs::write(repo.root().join("z.txt"), "z\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "one file"]);
    let (window, ws) = open(cx, &repo);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    wait_until(cx, "the commit's files", |cx| {
        view.read_with(cx, |v, _| v.pane_paths().len() == 1)
    });
    g::settle(cx, window);
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::List);
    run(cx, window, "palette.safety_next_pane");
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Files);
    assert_eq!(view.read_with(cx, |v, _| v.panes.mode), FileListMode::Path);
    run(cx, window, "palette.safety_path_tree");
    assert_eq!(view.read_with(cx, |v, _| v.panes.mode), FileListMode::Tree);
    // A real drag of the divider, then the palette row puts both back.
    let from = g::centre(cx, window, "safety-divider-v");
    g::drag(
        cx,
        window,
        from,
        from + gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(0.0)),
    );
    assert!(view.read_with(cx, |v, _| v.panes.cols.is_some()));
    run(cx, window, "palette.safety_reset_panes");
    assert!(view.read_with(cx, |v, _| v.panes.cols.is_none() && v.panes.rows.is_none()));
    // The history has no panes: the row says why and changes nothing.
    key(cx, window, "ctrl-tab");
    key(cx, window, "ctrl-tab");
    assert_eq!(view.read_with(cx, |v, _| v.tab), Tab::History);
    run(cx, window, "palette.safety_next_pane");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::undo_safety::WHY_OPEN_PANES.get()
    );
}

/// The changes box is the Diff view's own pane, as the terminal draws it with `render_diff_with`: the
/// hunk header, the gutter and the syntax colours of the file's language. A press inside it keeps the
/// keyboard with the panel (`Tab` still walks the panes).
#[gpui_kit::test]
fn the_changes_box_draws_the_diff_with_its_syntax_colours_and_keeps_the_panels_keys(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    std::fs::write(
        repo.root().join("lib.rs"),
        "fn answer() -> u32 {\n    let x = \"text\";\n    42\n}\n",
    )
    .unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "a rust file"]);
    let (window, _ws) = open(cx, &repo);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    wait_until(cx, "the commit's file", |cx| {
        view.read_with(cx, |v, _| {
            v.pane_file().is_some_and(|f| f.path.ends_with("lib.rs"))
        })
    });
    let diff = view.read_with(cx, |v, _| v.diff.clone());
    wait_until(cx, "the diff's rows", |cx| {
        diff.read_with(cx, |d, _| d.row_count() > 3)
    });
    g::settle(cx, window);
    assert!(g::drawn(cx, window, "drow-1"), "the Diff view's rows");
    // Row 1 is the first added line: its words are coloured by the grammar (more than one foreground).
    let pieces = diff.read_with(cx, |d, cx| d.row_pieces(1, 0, cx));
    let mut colours: Vec<_> = pieces
        .iter()
        .filter(|(t, _, _)| !t.trim().is_empty())
        .map(|(_, fg, _)| format!("{fg:?}"))
        .collect();
    colours.sort();
    colours.dedup();
    assert!(colours.len() >= 2, "syntax colours: {pieces:?}");
    // A press on a diff row leaves the keyboard with the panel.
    let at = g::centre(cx, window, "drow-1");
    g::click_at(cx, window, at, Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::Diff);
    key(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.panes.focus), Pane::List);
}

/// A commit of `n` files, so the Reflog's files box has a list that scrolls.
fn many_files(repo: &gitpoulpi_testkit::FixtureRepo, n: usize) {
    for i in 0..n {
        std::fs::write(repo.root().join(format!("f{i:03}.txt")), "x\n").unwrap();
    }
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "many files"]);
}

fn roomy(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1200.0)));
    v.run_until_parked();
}

/// The panel fills the window and its panes follow it (the terminal's body follows the window rect): a
/// smaller window makes the panel, the list and the files box smaller, a larger one taller. No grip: the
/// terminal UI's panel is the whole window.
#[gpui_kit::test]
fn the_safety_panes_follow_a_grip_drag(cx: &mut TestAppContext) {
    let repo = repo();
    many_files(&repo, 3);
    let (window, _ws) = open(cx, &repo);
    roomy(cx, window);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    wait_until(cx, "the commit's files", |cx| {
        view.read_with(cx, |v, _| v.pane_paths().len() == 3)
    });
    g::settle(cx, window);
    let px = gpui_kit::px;
    for (dx, dy) in [(-40.0, -100.0), (80.0, 160.0)] {
        let (s0, l0, f0) = (
            g::bounds(cx, window, "dialog-0"),
            g::bounds(cx, window, "safety-list-box"),
            g::bounds(cx, window, "safety-files"),
        );
        assert!(!g::drawn(
            cx,
            window,
            "dialog-grip-bottom-right-safety_panel"
        ));
        let now =
            gpui_kit::AppContext::update_window(&mut *cx, window, |_, w, _| w.viewport_size())
                .unwrap();
        {
            let v = VisualTestContext::from_window(window, cx);
            v.simulate_resize(gpui_kit::size(now.width + px(dx), now.height + px(dy)));
            v.run_until_parked();
        }
        g::settle(cx, window);
        let (s1, l1, f1) = (
            g::bounds(cx, window, "dialog-0"),
            g::bounds(cx, window, "safety-list-box"),
            g::bounds(cx, window, "safety-files"),
        );
        let ds = s1.size.height - s0.size.height;
        assert!((ds - px(dy)).abs() <= px(2.0), "{s0:?} {s1:?}");
        let dl = l1.size.height - l0.size.height;
        assert!(
            (dl - ds).abs() <= px(3.0),
            "the list follows: {l0:?} {l1:?}"
        );
        let df = f1.size.height - f0.size.height;
        assert!(
            (dy > 0.0 && df > px(10.0)) || (dy < 0.0 && df < px(-10.0)),
            "the files box takes its share: {f0:?} {f1:?}"
        );
    }
}

/// The scrollbar of the files box, at the panel's right edge, keeps its press: a drag of its thumb scrolls
/// the files and leaves the panel's size alone (the edge grips lie outside the content).
#[gpui_kit::test]
fn the_scrollbar_at_the_panels_edge_scrolls_and_does_not_resize(cx: &mut TestAppContext) {
    let repo = repo();
    many_files(&repo, 80);
    let (window, _ws) = open(cx, &repo);
    roomy(cx, window);
    let view = open_safety(cx, window, "palette.reflog_head", Tab::Reflog);
    wait_until(cx, "the commit's files", |cx| {
        view.read_with(cx, |v, _| v.pane_paths().len() == 80)
    });
    g::settle(cx, window);
    let px = gpui_kit::px;
    let surface = g::bounds(cx, window, "dialog-0");
    let files = g::bounds(cx, window, "safety-files");
    // The files box reaches the content's right edge: one border inside the surface.
    assert!(
        (files.right() - (surface.right() - px(1.0))).abs() <= px(1.0),
        "{surface:?} {files:?}"
    );
    let row0 = g::bounds(cx, window, "safety-file-row-0");
    // The thumb: 4 px in from the box's inner edge, 6 px wide, at the top of the list. Pressed by its outer
    // part, within what a 6 px grip inside the content's edge would cover.
    let at = gpui_kit::Point::new(files.right() - px(1.0 + 4.5), row0.top() + px(8.0));
    let m = Modifiers::default();
    {
        let mut v = VisualTestContext::from_window(window, cx);
        // Hovered first: the bar shows (and takes presses) once the pointer is over it.
        v.simulate_mouse_move(at, None, m);
        v.run_until_parked();
    }
    g::settle(cx, window);
    // A little to the right too: a grip under the press would widen the panel.
    g::drag(
        cx,
        window,
        at,
        gpui_kit::Point::new(at.x + px(30.0), at.y + px(120.0)),
    );
    let after = g::bounds(cx, window, "dialog-0");
    assert_eq!(after.size, surface.size, "the panel kept its size");
    assert_eq!(after.origin, surface.origin, "the panel kept its place");
    let scrolled = !g::drawn(cx, window, "safety-file-row-0")
        || g::bounds(cx, window, "safety-file-row-0").top() < row0.top() - px(40.0);
    assert!(scrolled, "the files scrolled");
}
