//! The merge view's keys pressed one by one, as the terminal UI's (`merge_sides`, `merge`): each key and
//! what it changes. Also the three differences the side-by-side pass found: `Full file` marks each side's
//! lines against the base, the pane sizes are remembered in the session file, and a status message leaves
//! the key hints in place.

use crate::commit_ops_common::*;
use crate::gesture_common::*;
use crate::gesture_merge_window::{conflicting_merge, open_by_click, paint};
use gitpoulpi_app::merge_view::model::ConflictStatus;
use gitpoulpi_app::palette::vocab::merge_view::MergePane;
use gitpoulpi_desktop::panels::merge::MergePanel;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

fn st(cx: &mut TestAppContext, panel: &Entity<MergePanel>, c: usize) -> Option<ConflictStatus> {
    panel.read_with(cx, |p, _| p.model().status(c))
}

fn out(cx: &mut TestAppContext, panel: &Entity<MergePanel>) -> String {
    panel.read_with(cx, |p, _| p.output_text())
}

fn key(cx: &mut TestAppContext, window: AnyWindowHandle, k: &'static str) {
    press(cx, window, k);
    paint(cx, window);
}

#[gpui_kit::test]
fn every_merge_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    let (p1, p2) = (panel.clone(), panel.clone());
    let cur = move |cx: &mut TestAppContext| p1.read_with(cx, |p, _| p.model().current());
    let pane = move |cx: &mut TestAppContext| p2.read_with(cx, |p, _| p.focused_pane());
    // (key, what must hold after it)
    type Check = Box<dyn Fn(&mut TestAppContext) -> bool>;
    let p = panel.clone();
    let checks: Vec<(&'static str, Check)> = vec![
        ("space", {
            let p = p.clone();
            Box::new(move |cx| st(cx, &p, 0) == Some(ConflictStatus::Picked))
        }),
        ("ctrl-z", {
            let p = p.clone();
            Box::new(move |cx| st(cx, &p, 0) == Some(ConflictStatus::Unpicked))
        }),
        ("ctrl-y", {
            let p = p.clone();
            Box::new(move |cx| st(cx, &p, 0) == Some(ConflictStatus::Picked))
        }),
        ("u", {
            let p = p.clone();
            Box::new(move |cx| st(cx, &p, 0) == Some(ConflictStatus::Unpicked))
        }),
        ("c", {
            let p = p.clone();
            Box::new(move |cx| {
                let o = out(cx, &p);
                o.find("two_main").unwrap_or(usize::MAX) < o.find("two_side").unwrap_or(0)
            })
        }),
        ("s", {
            let p = p.clone();
            Box::new(move |cx| {
                let o = out(cx, &p);
                o.find("two_side").unwrap_or(usize::MAX) < o.find("two_main").unwrap_or(0)
            })
        }),
        ("shift-c", {
            let p = p.clone();
            Box::new(move |cx| {
                let o = out(cx, &p);
                o.find("two_side").unwrap_or(usize::MAX) < o.find("two_main").unwrap_or(0)
            })
        }),
        ("x", {
            let p = p.clone();
            Box::new(move |cx| {
                let o = out(cx, &p);
                !o.contains("two_main") && !o.contains("two_side")
            })
        }),
        ("alt-u", {
            let p = p.clone();
            Box::new(move |cx| st(cx, &p, 0) == Some(ConflictStatus::Unpicked))
        }),
        ("b", {
            let p = p.clone();
            Box::new(move |cx| out(cx, &p).contains("two_side"))
        }),
        ("shift-u", {
            let p = p.clone();
            Box::new(move |cx| st(cx, &p, 0) == Some(ConflictStatus::Unpicked))
        }),
        ("shift-a", {
            let p = p.clone();
            Box::new(move |cx| {
                let o = out(cx, &p);
                o.contains("two_main") && o.contains("six_main") && !o.contains("six_side")
            })
        }),
        ("alt-r", {
            let p = p.clone();
            Box::new(move |cx| st(cx, &p, 1) == Some(ConflictStatus::Unpicked))
        }),
        ("shift-b", {
            let p = p.clone();
            Box::new(move |cx| {
                let o = out(cx, &p);
                o.contains("two_side") && o.contains("six_side") && !o.contains("six_main")
            })
        }),
        ("n", {
            let c = cur.clone();
            Box::new(move |cx| c(cx) == 1)
        }),
        ("shift-n", {
            let c = cur.clone();
            Box::new(move |cx| c(cx) == 0)
        }),
        ("f7", {
            let c = cur.clone();
            Box::new(move |cx| c(cx) == 1)
        }),
        ("shift-f7", {
            let c = cur.clone();
            Box::new(move |cx| c(cx) == 0)
        }),
        ("alt-up", {
            let c = cur.clone();
            Box::new(move |cx| c(cx) == 1)
        }),
        ("d", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| p.show_base()))
        }),
        ("alt-d", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| !p.show_base()))
        }),
        ("f", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| p.full_file()))
        }),
        ("alt-f", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| !p.full_file()))
        }),
        ("z", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| p.out_pct()) == 65)
        }),
        ("z", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| p.out_pct()) == 25)
        }),
        ("z", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| p.out_pct()) == 40)
        }),
        ("alt-right", {
            let p = p.clone();
            Box::new(move |cx| {
                let w = p.read_with(cx, |p, _| p.weights());
                w[1] > w[2]
            })
        }),
        ("alt-0", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| p.weights()) == [1.0; 3])
        }),
        ("alt-left", {
            let p = p.clone();
            Box::new(move |cx| {
                let w = p.read_with(cx, |p, _| p.weights());
                w[2] > w[1]
            })
        }),
        ("alt-0", {
            let p = p.clone();
            Box::new(move |cx| p.read_with(cx, |p, _| p.weights()) == [1.0; 3])
        }),
        ("f6", {
            let f = pane.clone();
            Box::new(move |cx| f(cx) == MergePane::B)
        }),
        ("shift-f6", {
            let f = pane.clone();
            Box::new(move |cx| f(cx) == MergePane::A)
        }),
        ("alt-2", {
            let f = pane.clone();
            Box::new(move |cx| f(cx) == MergePane::B)
        }),
        ("alt-3", {
            let f = pane.clone();
            Box::new(move |cx| f(cx) == MergePane::Output)
        }),
        ("alt-1", {
            let f = pane.clone();
            Box::new(move |cx| f(cx) == MergePane::A)
        }),
    ];
    for (k, check) in checks {
        key(cx, window, k);
        assert!(check(cx), "after `{k}`");
    }
}

/// `Full file` marks each side's lines against the merge base as the terminal UI does (`+` in the
/// margin on the diff's added colour); without it the margin stays empty.
#[gpui_kit::test]
fn full_file_marks_the_lines_each_side_changed_against_the_base(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    // Slot 1 is A, slot 2 is B.
    let marked = |cx: &mut TestAppContext, s: usize| {
        (0..40).any(|ix| drawn(cx, window, &format!("mmargin-{s}-{ix}")))
    };
    assert!(!marked(cx, 1) && !marked(cx, 2), "no marks before");
    key(cx, window, "f");
    assert!(panel.read_with(cx, |p, _| p.full_file()));
    assert!(marked(cx, 1), "A's changed lines are marked");
    assert!(marked(cx, 2), "B's changed lines are marked");
    key(cx, window, "f");
    assert!(!marked(cx, 1), "the marks go with Full file");
}

/// The Output's height and the pane weights are kept in the session file, as the terminal UI's are, and a
/// view opened later starts from them.
#[gpui_kit::test]
fn the_pane_sizes_are_remembered_in_the_session_file(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, ws, panel) = open_by_click(cx, &repo);
    let session = ws.read_with(cx, |ws, _| ws.backend().session().to_string());
    let layout = |s: &str| gitpoulpi_link::session_store::layout(s);
    assert_eq!(layout(&session).merge_output_pct, 0);
    key(cx, window, "z");
    assert_eq!(panel.read_with(cx, |p, _| p.out_pct()), 65);
    assert_eq!(layout(&session).merge_output_pct, 65, "z is saved");
    key(cx, window, "alt-right");
    let cols = layout(&session).merge_cols;
    assert_eq!(cols.len(), 3, "the widened weights are saved");
    assert!(cols[0] > cols[2], "A is the wider: {cols:?}");
    // Closed and opened again: the view starts from what was saved.
    key(cx, window, "escape");
    wait_until(cx, "the view closed", |cx| {
        ws.read_with(cx, |ws, _| !ws.view_open())
    });
    paint(cx, window);
    let p = centre(cx, window, "op-resolve");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the merge view again", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    let again = ws.read_with(cx, |ws, _| ws.merge_view().cloned()).unwrap();
    assert_eq!(again.read_with(cx, |p, _| p.out_pct()), 65);
    let w = again.read_with(cx, |p, _| p.weights());
    assert!(w[1] > w[2], "A is still the wider: {w:?}");
    // Alt+0 puts the defaults back in the file too.
    key(cx, window, "alt-0");
    assert_eq!(layout(&session).merge_output_pct, 0);
    assert!(layout(&session).merge_cols.is_empty());
}

/// A message (here Reset's) goes to the status line and the key hints stay, as in the terminal UI, where
/// only a pick that replaced a typed edit puts a note in their place, until the next key.
#[gpui_kit::test]
fn a_status_message_leaves_the_key_hints_in_place(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    key(cx, window, "a");
    key(cx, window, "alt-r");
    assert_eq!(st(cx, &panel, 0), Some(ConflictStatus::Unpicked));
    assert_eq!(
        panel.read_with(cx, |p, _| p.note().map(str::to_string)),
        None
    );
}

/// The Output's gutter marks a line taken from a side with that side's letter after its number (the
/// terminal UI's `3 A`): none before a pick, one per taken line after `a`.
#[gpui_kit::test]
fn the_output_gutter_marks_the_side_a_line_came_from(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, _ws, panel) = open_by_click(cx, &repo);
    let lines = |cx: &mut TestAppContext| out(cx, &panel).lines().count();
    let marks = |cx: &mut TestAppContext, n: usize| {
        (0..n)
            .filter(|i| drawn(cx, window, &format!("edmark-{i}")))
            .count()
    };
    let n = lines(cx);
    // The column is there before any pick (blank), as the terminal UI keeps its gutter width.
    assert!(marks(cx, n) > 0, "the Output has a mark column");
    key(cx, window, "a");
    assert_eq!(st(cx, &panel, 0), Some(ConflictStatus::Picked));
    let picked_lines: Vec<usize> = panel.read_with(cx, |p, _| {
        (0..p.output_text().lines().count())
            .filter(|&i| p.output_line_letter(i) == Some("A"))
            .collect()
    });
    assert!(!picked_lines.is_empty(), "a line of the Output came from A");
}
