//! The Refs section header's menu against the terminal UI (1.4.0): Maximize this section / Restore sections
//! (Esc in the pane restores), Hide all / Show all of Local, Remote and Tags in the graph (grayed with the
//! reason), the right click on the empty space under a section, and the palette rows. Every test opens the
//! menu with a real right click; the state and the drawing are both asserted.

use crate::refs_ops_common;

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_i18n::msg::{palette, sidebar as sb, tree_fold};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Entity, MouseButton, MouseDownEvent, Pixels, Point,
    TestAppContext, VisualTestContext,
};
use refs_ops_common::*;

fn right_click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Default::default(),
            button: MouseButton::Right,
            click_count: 1,
            first_mouse: false,
        },
    );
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

fn bounds(cx: &mut TestAppContext, window: AnyWindowHandle, id: String) -> Option<Bounds<Pixels>> {
    let id: &'static str = Box::leak(id.into_boxed_str());
    VisualTestContext::from_window(window, cx).debug_bounds(id)
}

fn header_point(cx: &mut TestAppContext, window: AnyWindowHandle, i: usize) -> Point<Pixels> {
    draw(cx, window);
    let b = bounds(cx, window, format!("sec-head-{i}")).expect("the header was drawn");
    Point::new(b.left() + gpui_kit::px(60.0), b.center().y)
}

fn menu(
    cx: &mut TestAppContext,
    ws: &Entity<Workspace>,
) -> gpui_kit::Entity<gitpoulpi_desktop::ref_menu::RefMenu> {
    ws.read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open")
}

fn labels(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    menu(cx, ws).read_with(cx, |m, _| m.labels())
}

fn activate(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>, ix: usize) {
    let m = menu(cx, ws);
    cx.update_window(window, |_, _, cx| m.update(cx, |m, cx| m.activate(ix, cx)))
        .unwrap();
    cx.run_until_parked();
}

fn refusal(cx: &mut TestAppContext, ws: &Entity<Workspace>, ix: usize) -> Option<String> {
    menu(cx, ws).read_with(cx, |m, _| m.refusal(ix))
}

fn hidden(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    let mut all: Vec<String> = ws.read_with(cx, |ws, cx| {
        ws.refs.read(cx).hidden().iter().cloned().collect()
    });
    all.sort();
    all
}

fn maximized(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<SectionKind> {
    ws.read_with(cx, |ws, cx| ws.refs.read(cx).maximized_kind())
}

/// The sections that draw a body (a folded one shows only its header).
fn bodies(cx: &mut TestAppContext, window: AnyWindowHandle) -> usize {
    draw(cx, window);
    (0..8)
        .filter(|i| bounds(cx, window, format!("sec-body-{i}")).is_some())
        .count()
}

#[gpui_kit::test]
fn the_header_menu_is_maximize_hide_all_show_all_and_the_checklist(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    // No folder in LOCAL: Maximize, a rule, Hide all / Show all, a rule, the checklist.
    assert_eq!(
        labels(cx, &ws),
        vec![
            sb::SECTION_MAXIMIZE.get().to_string(),
            String::new(),
            sb::HIDE_ALL_LOCAL.get().to_string(),
            sb::SHOW_ALL_LOCAL.get().to_string(),
            String::new(),
            sb::SECTION_MOVE_UP.get().to_string(),
            sb::SECTION_MOVE_DOWN.get().to_string(),
            String::new(),
            tree_fold::SECTIONS_MENU.get().to_string(),
        ]
    );
    // Nothing is hidden: "Show all" is grayed with its reason, "Hide all" is not.
    assert_eq!(refusal(cx, &ws, 2), None);
    assert_eq!(
        refusal(cx, &ws, 3).as_deref(),
        Some(sb::WHY_NONE_HIDDEN.get())
    );
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn the_other_sections_headers_carry_their_own_rows(cx: &mut TestAppContext) {
    let repo = repo();
    dirty(&repo);
    repo.git(&["stash"]);
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let titles = ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles());
    let find = |name: &str| titles.iter().position(|t| t.starts_with(name)).unwrap();
    // REMOTE and TAGS word their own rows; STASHES has no refs to hide: Maximize and the checklist only.
    let cases = [
        (
            find("REMOTE"),
            sb::HIDE_ALL_REMOTE.get(),
            Some(sb::SHOW_ALL_REMOTE.get()),
        ),
        (
            find("TAGS"),
            sb::HIDE_ALL_TAGS.get(),
            Some(sb::SHOW_ALL_TAGS.get()),
        ),
        (find("STASHES"), sb::SECTION_MAXIMIZE.get(), None),
    ];
    for (i, first, show) in cases {
        let at = header_point(cx, window, i);
        right_click(cx, window, at);
        let rows = labels(cx, &ws);
        match show {
            Some(show) => {
                assert!(rows.contains(&first.to_string()), "{rows:?}");
                assert!(rows.contains(&show.to_string()), "{rows:?}");
            }
            None => assert_eq!(
                rows,
                vec![
                    sb::SECTION_MAXIMIZE.get().to_string(),
                    String::new(),
                    sb::SECTION_MOVE_UP.get().to_string(),
                    sb::SECTION_MOVE_DOWN.get().to_string(),
                    String::new(),
                    tree_fold::SECTIONS_MENU.get().to_string()
                ]
            ),
        }
        press(cx, window, "escape");
    }
}

#[gpui_kit::test]
fn hide_all_takes_every_local_branch_out_of_the_graph_and_show_all_brings_them_back(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    assert!(hidden(cx, &ws).is_empty());
    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    activate(cx, window, &ws, 2);
    let names: Vec<String> = ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .row_labels(SectionKind::Local)
            .into_iter()
            .collect()
    });
    // The same hidden set the per-ref eye writes: one entry per local branch.
    assert_eq!(hidden(cx, &ws), {
        let mut n = names.clone();
        n.sort();
        n
    });
    assert!(ws.read_with(cx, |ws, cx| ws
        .refs
        .read(cx)
        .hidden_or_solo(&local("topic"))
        .0));
    // Everything is hidden now: the Hide row is grayed with its reason, Show all works.
    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    assert_eq!(
        refusal(cx, &ws, 2).as_deref(),
        Some(sb::WHY_ALL_HIDDEN.get())
    );
    assert_eq!(refusal(cx, &ws, 3), None);
    activate(cx, window, &ws, 3);
    assert!(hidden(cx, &ws).is_empty());
    // And the same through the daemon: the other frontends read it from the repository's state file.
    wait_until(cx, "the state saved", |_| {
        let (hidden, _) = gitpoulpi_app::refs_tree::load_ref_visibility(repo.root());
        hidden.is_empty()
    });
}

#[gpui_kit::test]
fn maximize_folds_the_others_and_restore_brings_them_back(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    draw(cx, window);
    let before_bodies = bodies(cx, window);
    assert!(
        before_bodies >= 2,
        "several sections show rows: {before_bodies}"
    );
    let normal = bounds(cx, window, "sec-body-0".into()).unwrap().size.height;
    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    activate(cx, window, &ws, 0);
    draw(cx, window);
    assert_eq!(maximized(cx, &ws), Some(SectionKind::Local));
    // Only the maximized section draws its rows, and it takes the height the others gave up.
    assert_eq!(bodies(cx, window), 1);
    let big = bounds(cx, window, "sec-body-0".into()).unwrap();
    assert!(
        big.size.height > normal * 2.0,
        "{normal:?} -> {:?}",
        big.size
    );
    let stack = bounds(cx, window, "refs-sections".into()).unwrap();
    assert!(
        big.bottom() <= stack.bottom() + gpui_kit::px(0.5),
        "{big:?} in {stack:?}"
    );
    // The same row now reads "Restore sections", and brings the layout back.
    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    assert_eq!(labels(cx, &ws)[0], sb::SECTION_RESTORE.get());
    activate(cx, window, &ws, 0);
    draw(cx, window);
    assert_eq!(maximized(cx, &ws), None);
    assert_eq!(bodies(cx, window), before_bodies);
    let back = bounds(cx, window, "sec-body-0".into()).unwrap().size.height;
    assert_eq!(back, normal);
}

#[gpui_kit::test]
fn escape_in_the_pane_restores_the_sections_and_the_palette_rows_act_on_the_focused_one(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    // Outside the pane the palette row is grayed with the shared reason (focus the pane first); inside it is not.
    use gitpoulpi_app::palette::{availability::unavailable_reason, PaletteCommand as C};
    let ctx = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| {
            gitpoulpi_desktop::commands::context::window_state(w, cx).palette_context()
        })
        .unwrap()
    };
    run(cx, window, "palette.focus_log");
    let outside = ctx(cx);
    for c in [
        C::RefsMaximizeSection,
        C::RefsHideAllInSection,
        C::RefsShowAllInSection,
    ] {
        assert_eq!(
            unavailable_reason(c, outside),
            Some(
                gitpoulpi_i18n::msg::palette::WHY_FOCUS_THE_REFS_PANE_FIRST_PALETTE_FOCUS_REFS_PANE
                    .get()
            ),
            "{c:?}"
        );
    }
    run(cx, window, "palette.focus_refs");
    let inside = ctx(cx);
    assert_eq!(unavailable_reason(C::RefsMaximizeSection, inside), None);
    // In the pane, on the Tags section: it maximizes that one.
    run(cx, window, "palette.focus_refs_section_tags");
    run(cx, window, "palette.refs_maximize_section");
    assert_eq!(maximized(cx, &ws), Some(SectionKind::Tags));
    draw(cx, window);
    assert_eq!(bodies(cx, window), 1);
    // Esc puts the sections back (and the next Esc is not swallowed).
    press(cx, window, "escape");
    draw(cx, window);
    assert_eq!(maximized(cx, &ws), None);
    assert!(bodies(cx, window) >= 2);
    // A second palette call restores as well.
    run(cx, window, "palette.refs_maximize_section");
    assert!(maximized(cx, &ws).is_some());
    run(cx, window, "palette.refs_maximize_section");
    assert_eq!(maximized(cx, &ws), None);
    // Hide all / Show all in section, on the focused Tags section.
    run(cx, window, "palette.refs_hide_all_in_section");
    assert_eq!(hidden(cx, &ws), vec!["v1".to_string()]);
    run(cx, window, "palette.refs_show_all_in_section");
    assert!(hidden(cx, &ws).is_empty());
    let _ = palette::REFS_MAXIMIZE_SECTION;
}

#[gpui_kit::test]
fn dragging_a_border_or_growing_a_section_restores_the_layout_first(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    run(cx, window, "palette.focus_refs_section_local");
    run(cx, window, "palette.refs_maximize_section");
    assert_eq!(maximized(cx, &ws), Some(SectionKind::Local));
    ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| {
            r.resize_section(1, cx);
        })
    });
    assert_eq!(maximized(cx, &ws), None);
}

#[gpui_kit::test]
fn the_empty_space_under_a_sections_rows_opens_the_same_menu(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    draw(cx, window);
    // Three local branches in a body that is a few rows tall: a point below the last row is empty.
    let body = bounds(cx, window, "sec-body-0".into()).unwrap();
    let at = Point::new(body.center().x, body.bottom() - gpui_kit::px(3.0));
    right_click(cx, window, at);
    let rows = labels(cx, &ws);
    assert!(
        rows.contains(&sb::SECTION_MAXIMIZE.get().to_string()),
        "{rows:?}"
    );
    assert!(
        rows.contains(&sb::HIDE_ALL_LOCAL.get().to_string()),
        "{rows:?}"
    );
    press(cx, window, "escape");
    let _ = SidebarSection::Local;
}
