//! The order of the Refs pane's sections, chosen by the user, with real gestures: Move up / Move down in a
//! section header's menu (grayed at the ends), a drag of a header onto the line between two sections (the
//! faded copy and the drop line while it is carried), Alt+Up / Alt+Down in the pane and the palette's rows,
//! "Reset section order", and the order kept across a restart. Also the check mark of the checked-out branch,
//! which keeps one column whatever the depth of its row.

use crate::refs_ops_common as common;

use common::*;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_i18n::msg::sidebar as sb;
use gpui_kit::{
    point, px, size, AnyWindowHandle, AppContext as _, Bounds, Entity, Focusable as _, Modifiers,
    MouseButton, MouseDownEvent, Pixels, Point, TestAppContext, VisualTestContext,
};

fn settings() -> std::path::PathBuf {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("config.toml"),
        "[general]\nfetch_on_tab_open = false\n",
    )
    .unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    path
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn bounds(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Option<Bounds<Pixels>> {
    let id: &'static str = Box::leak(id.to_string().into_boxed_str());
    VisualTestContext::from_window(window, cx).debug_bounds(id)
}

fn shown(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<SectionKind> {
    ws.read_with(cx, |ws, cx| ws.refs.read(cx).shown_sections())
}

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

/// A point on the title of the `i`th shown section's header.
fn header_point(cx: &mut TestAppContext, window: AnyWindowHandle, i: usize) -> Point<Pixels> {
    draw(cx, window);
    bounds(cx, window, &format!("sec-title-{i}"))
        .expect("the header was drawn")
        .center()
}

fn menu(
    cx: &mut TestAppContext,
    ws: &Entity<Workspace>,
) -> Entity<gitpoulpi_desktop::ref_menu::RefMenu> {
    ws.read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open")
}

fn row_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, label: &str) -> Option<usize> {
    menu(cx, ws).read_with(cx, |m, _| m.labels().iter().position(|l| l == label))
}

/// Opens the `i`th header's menu with a right click and runs its row `label`.
fn menu_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    i: usize,
    label: &str,
) {
    let at = header_point(cx, window, i);
    right_click(cx, window, at);
    let ix = row_of(cx, ws, label).unwrap_or_else(|| panic!("no row {label:?}"));
    let m = menu(cx, ws);
    cx.update_window(window, |_, _, cx| m.update(cx, |m, cx| m.activate(ix, cx)))
        .unwrap();
    cx.run_until_parked();
}

fn saved_order(repo: &gitpoulpi_testkit::FixtureRepo) -> Vec<String> {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    gitpoulpi_session::RepoState::load(&path)
        .unwrap_or_default()
        .sidebar_sections_order
}

use SectionKind::{Local, Remote, Tags};

/// LOCAL's menu grays Move up (it is first) with its reason; Move down puts it under REMOTE; on the last
/// section Move down is grayed; Move up on LOCAL (now second) brings it back. "Reset section order" is only
/// offered once the order was changed, and puts the built-in order back.
///
/// Falsified: `order::moved` answering `None` leaves LOCAL first after Move down (red).
#[gpui_kit::test]
fn the_header_menu_moves_a_section_up_and_down_and_grays_the_ends(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);

    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    let up = row_of(cx, &ws, sb::SECTION_MOVE_UP.get()).expect("Move up");
    let down = row_of(cx, &ws, sb::SECTION_MOVE_DOWN.get()).expect("Move down");
    assert_eq!(
        menu(cx, &ws).read_with(cx, |m, _| m.refusal(up)).as_deref(),
        Some(sb::WHY_FIRST_SECTION.get())
    );
    assert_eq!(menu(cx, &ws).read_with(cx, |m, _| m.refusal(down)), None);
    assert!(
        row_of(cx, &ws, sb::SECTION_ORDER_RESET.get()).is_none(),
        "nothing to reset yet"
    );
    press(cx, window, "escape");

    menu_row(cx, window, &ws, 0, sb::SECTION_MOVE_DOWN.get());
    assert_eq!(shown(cx, &ws), vec![Remote, Local, Tags]);
    // The headers are drawn in the new order.
    draw(cx, window);
    let titles = ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles());
    assert!(titles[0].starts_with("REMOTE"), "{titles:?}");

    // The last section cannot go further down.
    let at = header_point(cx, window, 2);
    right_click(cx, window, at);
    let down = row_of(cx, &ws, sb::SECTION_MOVE_DOWN.get()).unwrap();
    assert_eq!(
        menu(cx, &ws)
            .read_with(cx, |m, _| m.refusal(down))
            .as_deref(),
        Some(sb::WHY_LAST_SECTION.get())
    );
    press(cx, window, "escape");

    menu_row(cx, window, &ws, 1, sb::SECTION_MOVE_UP.get());
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);

    menu_row(cx, window, &ws, 2, sb::SECTION_MOVE_UP.get());
    assert_eq!(shown(cx, &ws), vec![Local, Tags, Remote]);
    menu_row(cx, window, &ws, 0, sb::SECTION_ORDER_RESET.get());
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);
}

/// The TAGS header carried with the mouse over the upper half of LOCAL: the faded copy follows the pointer
/// and the drop line sits on LOCAL's top edge; let go, TAGS is first. Carried over its own place, no line.
///
/// Falsified: `end_section_drop` not moving the section leaves the order as it was (red); the line never
/// drawn on a section's top edge fails the line check (red).
#[gpui_kit::test]
fn a_header_dragged_onto_the_line_between_sections_lands_there(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(900.0)));
    draw(cx, window);
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);
    let from = header_point(cx, window, 2);
    let local_box = bounds(cx, window, "sec-box-0").expect("LOCAL's box");
    let to = point(from.x, local_box.top() + px(6.0));

    let m = Modifiers::default();
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(from, None, m);
        v.simulate_mouse_down(from, MouseButton::Left, m);
        // A little move over its own header first: the section would stay where it is, no line.
        v.simulate_mouse_move(point(from.x + px(6.0), from.y), MouseButton::Left, m);
        v.run_until_parked();
    }
    draw(cx, window);
    assert!(
        bounds(cx, window, gitpoulpi_desktop::util::drag_copy::SELECTOR).is_some(),
        "the faded copy follows the pointer"
    );
    assert!(
        bounds(cx, window, "sec-drop-line").is_none(),
        "no line over its own place"
    );
    {
        let mut v = VisualTestContext::from_window(window, cx);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let p = point(from.x, from.y + (to.y - from.y) * t);
            v.simulate_mouse_move(p, MouseButton::Left, m);
        }
        v.run_until_parked();
    }
    draw(cx, window);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_drop_gap()),
        Some(0)
    );
    let line = bounds(cx, window, "sec-drop-line").expect("the drop line is drawn");
    assert!(
        (line.top() - local_box.top()).abs() < px(1.0),
        "on LOCAL's top edge: {line:?} / {local_box:?}"
    );
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_up(to, MouseButton::Left, m);
        v.run_until_parked();
    }
    draw(cx, window);
    assert_eq!(shown(cx, &ws), vec![Tags, Local, Remote]);
    assert!(
        bounds(cx, window, "sec-drop-line").is_none(),
        "the line is gone"
    );
    // A click on a header still folds it (the drag did not take the click away).
    let head = header_point(cx, window, 1);
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_click(head, m);
    v.run_until_parked();
    assert!(ws.read_with(cx, |ws, cx| ws.refs.read(cx).is_section_folded(Local)));
}

/// The order is the repository's, like the folds: moved, it is written to the state file and a second
/// window on the same repository and settings (a restart) opens with it.
///
/// Falsified: `order::load` returning the built-in order opens the second window as LOCAL, REMOTE, TAGS
/// (red).
#[gpui_kit::test]
fn the_order_stays_after_a_restart(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = settings();
    let (window, ws) = open_in(cx, &repo, &prefs);
    menu_row(cx, window, &ws, 2, sb::SECTION_MOVE_UP.get());
    menu_row(cx, window, &ws, 1, sb::SECTION_MOVE_UP.get());
    assert_eq!(shown(cx, &ws), vec![Tags, Local, Remote]);
    wait_until(cx, "the order saved", |_| {
        saved_order(&repo).first().map(String::as_str) == Some("TAGS")
    });

    let (again, ws2) = open_in(cx, &repo, &prefs);
    draw(cx, again);
    assert_eq!(shown(cx, &ws2), vec![Tags, Local, Remote]);
    let titles = ws2.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles());
    assert!(titles[0].starts_with("TAGS"), "{titles:?}");
}

/// Alt+Up / Alt+Down in the pane move the section with the selection; the palette's rows do the same and
/// reset the order.
///
/// Falsified: unbinding `alt-up` leaves REMOTE second (red).
#[gpui_kit::test]
fn alt_arrows_and_the_palette_move_the_selected_section(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(
        cx,
        &ws,
        gitpoulpi_desktop::ref_target::RefTarget::Remote("origin/topic".into()),
    );
    cx.update_window(window, |_, w, cx| {
        let focus = ws.read(cx).refs.read(cx).focus_handle(cx);
        focus.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    press(cx, window, "alt-up");
    assert_eq!(shown(cx, &ws), vec![Remote, Local, Tags]);
    press(cx, window, "alt-down alt-down");
    assert_eq!(shown(cx, &ws), vec![Local, Tags, Remote]);

    let palette = |cx: &mut TestAppContext, label: &str| {
        let label = label.to_string();
        cx.update_window(window, |_, w, cx| {
            let ctx = gitpoulpi_desktop::commands::context::window_state(w, cx).palette_context();
            let row = gitpoulpi_desktop::commands::palette::rows(&label, ctx)
                .into_iter()
                .find(|r| r.label.as_ref() == label)
                .unwrap_or_else(|| panic!("no palette row {label:?}"));
            (row.run)(w, cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    palette(cx, gitpoulpi_i18n::msg::palette::REFS_MOVE_SECTION_UP.get());
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);
    palette(cx, gitpoulpi_i18n::msg::palette::REFS_MOVE_SECTION_UP.get());
    assert_eq!(shown(cx, &ws), vec![Remote, Local, Tags]);
    palette(
        cx,
        gitpoulpi_i18n::msg::palette::REFS_MOVE_SECTION_DOWN.get(),
    );
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);
    palette(
        cx,
        gitpoulpi_i18n::msg::palette::REFS_MOVE_SECTION_DOWN.get(),
    );
    assert_eq!(shown(cx, &ws), vec![Local, Tags, Remote]);
    palette(
        cx,
        gitpoulpi_i18n::msg::palette::REFS_RESET_SECTION_ORDER.get(),
    );
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);
}

/// The x of the check-mark column of the LOCAL row labelled `label`, and of its label.
fn check_and_label_x(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    label: &str,
) -> (Pixels, Pixels) {
    draw(cx, window);
    let labels = ws.read_with(cx, |ws, cx| ws.refs.read(cx).row_labels(Local));
    let ix = labels
        .iter()
        .position(|l| l == label)
        .unwrap_or_else(|| panic!("no row {label:?} in {labels:?}"));
    let id = 1_000_000 + ix;
    let check = bounds(cx, window, &format!("ref-check-{id}")).expect("the check column");
    let name = bounds(cx, window, &format!("ref-label-{id}")).expect("the label");
    (check.left(), name.left())
}

/// The check mark of the checked-out branch sits in one column at the row's left: a branch two folders deep
/// (`feature/deep/x`) has it at the same x as a top-level one (`main`), checked out or not, while its name
/// is still indented.
///
/// Falsified: the depth back in the row's left padding puts the nested row's check mark to the right (red).
#[gpui_kit::test]
fn the_check_mark_keeps_its_column_at_any_depth(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["checkout", "-b", "feature/deep/x"]);
    let (window, ws) = open_waiting(cx, &repo, "x");
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(900.0)));
    wait_until(cx, "the nested branch checked out", |cx| {
        shown_head(cx, &ws).as_deref() == Some("feature/deep/x")
    });
    let (nested_check, nested_name) = check_and_label_x(cx, window, &ws, "x");
    let (top_check, top_name) = check_and_label_x(cx, window, &ws, "main");
    assert_eq!(nested_check, top_check, "one column for the check mark");
    assert!(
        nested_name > top_name + px(20.0),
        "the name is still indented"
    );

    // The other way round: the top-level branch checked out.
    repo.git(&["checkout", "main"]);
    cx.update_window(window, |_, _, cx| {
        ws.update(cx, |ws, cx| ws.refs.update(cx, |r, cx| r.reload(cx)))
    })
    .unwrap();
    wait_until(cx, "main checked out", |cx| {
        shown_head(cx, &ws).as_deref() == Some("main")
    });
    let (main_check, _) = check_and_label_x(cx, window, &ws, "main");
    let (x_check, _) = check_and_label_x(cx, window, &ws, "x");
    assert_eq!(main_check, top_check);
    assert_eq!(x_check, top_check);
}

/// An order written by the terminal UI, read the shared way: a stored list that misses sections puts each
/// back right after its built-in predecessor (`gitpoulpi_app::sections_order`), and a move writes the whole
/// order back, the hosting lists the desktop draws apart included.
///
/// Falsified: `order::load` appending the missing sections at the end (the desktop's former rule) shows
/// LOCAL, TAGS, REMOTE (red).
#[gpui_kit::test]
fn an_order_stored_by_the_terminal_ui_reads_with_the_shared_rule(cx: &mut TestAppContext) {
    let repo = repo();
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    state.sidebar_sections_order = vec!["LOCAL".into(), "TAGS".into()];
    state.save(&path).unwrap();
    let (window, ws) = open(cx, &repo);
    // REMOTE comes back after LOCAL, its built-in predecessor: before TAGS.
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);
    menu_row(cx, window, &ws, 2, sb::SECTION_MOVE_UP.get());
    assert_eq!(shown(cx, &ws), vec![Local, Tags, Remote]);
    let whole = gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection::ORDER.len();
    wait_until(cx, "the whole order saved", |_| {
        saved_order(&repo).len() == whole
    });
    let saved = saved_order(&repo);
    let at = |t: &str| saved.iter().position(|s| s == t).unwrap();
    assert!(
        at("LOCAL") < at("TAGS") && at("TAGS") < at("REMOTE"),
        "{saved:?}"
    );
    assert!(saved.iter().any(|s| s == "PULL REQUESTS"), "{saved:?}");
}

/// `Ctrl+N Shift+Up` / `Shift+Down` (the registry's `nav_prefix.move_section_up` / `_down`, the terminal
/// UI's keys) move the section with the keyboard; the palette's rows show those keys and gray at the ends.
///
/// Falsified: dropping `NavMoveSectionUp` from `refs_pane_ops::for_action` leaves REMOTE second (red).
#[gpui_kit::test]
fn the_nav_prefix_keys_move_the_selected_section(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(
        cx,
        &ws,
        gitpoulpi_desktop::ref_target::RefTarget::Remote("origin/topic".into()),
    );
    cx.update_window(window, |_, w, cx| {
        let focus = ws.read(cx).refs.read(cx).focus_handle(cx);
        focus.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    press(cx, window, "ctrl-n shift-up");
    assert_eq!(shown(cx, &ws), vec![Remote, Local, Tags]);
    let row = |cx: &mut TestAppContext, label: &'static str| {
        cx.update_window(window, |_, w, cx| {
            let ctx = gitpoulpi_desktop::commands::context::window_state(w, cx).palette_context();
            gitpoulpi_desktop::commands::palette::rows(label, ctx)
                .into_iter()
                .find(|r| r.label.as_ref() == label)
                .map(|r| (r.shortcut.to_string(), r.reason.clone()))
                .unwrap_or_else(|| panic!("no palette row {label:?}"))
        })
        .unwrap()
    };
    let (keys, why) = row(cx, gitpoulpi_i18n::msg::palette::REFS_MOVE_SECTION_UP.get());
    assert_eq!(keys, "Ctrl+N Shift+Up");
    assert!(why.is_some(), "REMOTE is first: Move Section Up is grayed");
    let (_, why) = row(
        cx,
        gitpoulpi_i18n::msg::palette::REFS_RESET_SECTION_ORDER.get(),
    );
    assert!(why.is_none(), "the order is not the built-in one");
    press(cx, window, "ctrl-n shift-down");
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);
}

/// Carries the header of shown section `from_i` with the mouse, in a few steps, to `to`, and draws. The
/// button stays down.
fn carry(cx: &mut TestAppContext, window: AnyWindowHandle, from_i: usize, to: Point<Pixels>) {
    let from = header_point(cx, window, from_i);
    let m = Modifiers::default();
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(from, None, m);
        v.simulate_mouse_down(from, MouseButton::Left, m);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let p = point(from.x, from.y + (to.y - from.y) * t);
            v.simulate_mouse_move(p, MouseButton::Left, m);
        }
        v.run_until_parked();
    }
    draw(cx, window);
}

/// The line between sections `i` and `i + 1` (its band, and the y of its hairline): a splitter, or the
/// plain rule when it cannot move space.
fn line_under(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    i: usize,
) -> (Bounds<Pixels>, Pixels) {
    if let Some(band) = bounds(cx, window, &format!("sec-split-{i}")) {
        let hair = bounds(cx, window, &format!("sec-split-{i}-line")).expect("its hairline");
        return (band, hair.center().y);
    }
    let rule = bounds(cx, window, &format!("sec-rule-{i}")).expect("a line under the section");
    (rule, rule.center().y)
}

/// The drop line of a gap between two sections lies on the line between them, where a resize lights it:
/// centred on the hairline under the section above (within a pixel), inside that line's band, over neither
/// the next header nor the section above. Checked for both inner gaps: TAGS carried over the lower half of
/// LOCAL (the gap under LOCAL), then LOCAL over the lower half of TAGS (the gap under TAGS); let go, the
/// section lands in that gap.
///
/// Falsified: the drop line drawn on the top edge of the section under the gap (its former place,
/// `section_box`) sits half a band under the hairline, over the next header's top (red).
#[gpui_kit::test]
fn the_drop_line_lies_on_the_line_between_the_two_sections(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(900.0)));
    draw(cx, window);
    assert_eq!(shown(cx, &ws), vec![Local, Remote, Tags]);
    // (carried header, the section whose lower half it is carried over, the order once let go)
    for (from_i, over, after) in [
        (2, 0, vec![Local, Tags, Remote]),
        (0, 1, vec![Tags, Local, Remote]),
    ] {
        let gap = over + 1;
        let target = bounds(cx, window, &format!("sec-box-{over}")).expect("the section");
        let to = point(target.center().x, target.bottom() - px(6.0));
        carry(cx, window, from_i, to);
        assert_eq!(
            ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_drop_gap()),
            Some(gap),
            "carried over the lower half of section {over}: the gap under it"
        );
        let line = bounds(cx, window, "sec-drop-line").expect("the drop line is drawn");
        let (band, hair_y) = line_under(cx, window, over);
        let head = bounds(cx, window, &format!("sec-head-{gap}")).expect("the next header");
        let above = bounds(cx, window, &format!("sec-box-{over}")).expect("the section above");
        assert!(
            (line.center().y - hair_y).abs() <= px(1.0),
            "gap {gap}: the drop line is on the hairline: {line:?} / {hair_y:?}"
        );
        assert!(
            line.top() >= band.top() - px(0.5) && line.bottom() <= band.bottom() + px(0.5),
            "gap {gap}: inside the line's band: {line:?} / {band:?}"
        );
        assert!(
            line.bottom() <= head.top() + px(0.5),
            "gap {gap}: not over the next header: {line:?} / {head:?}"
        );
        assert!(
            line.top() >= above.bottom() - px(0.5),
            "gap {gap}: not over the section above: {line:?} / {above:?}"
        );
        {
            let mut v = VisualTestContext::from_window(window, cx);
            v.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
            v.run_until_parked();
        }
        draw(cx, window);
        assert_eq!(shown(cx, &ws), after);
        assert!(
            bounds(cx, window, "sec-drop-line").is_none(),
            "the line is gone"
        );
    }
}
