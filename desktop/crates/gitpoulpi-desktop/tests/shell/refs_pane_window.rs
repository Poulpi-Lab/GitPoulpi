//! Headless tests of the Refs pane's own commands on the real main window: the name filter, the branch
//! hierarchy, fold below, mark and drop, moving between sections and showing or hiding them (kept per
//! repository, or as the default on request).

use crate::refs_ops_common;

use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{AppContext as _, TestAppContext};
use refs_ops_common::*;

/// The fixture with nested branch names, so there are folders to fold.
fn nested_repo() -> FixtureRepo {
    let repo = repo();
    for name in ["feat/one", "feat/sub/two", "feat/sub/three"] {
        repo.git(&["branch", name]);
    }
    repo
}

fn locals(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Vec<String> {
    ws.read_with(cx, |ws, cx| ws.refs.read(cx).row_labels(SectionKind::Local))
}

fn select_label(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    kind: SectionKind,
    label: &str,
) {
    ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| {
            assert!(r.focus_section(kind, cx));
            for _ in 0..40 {
                if r.selected_label().as_deref() == Some(label) {
                    return;
                }
                r.move_selection(1, cx);
            }
            panic!("no row {label}");
        })
    });
    cx.run_until_parked();
}

fn titles(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Vec<String> {
    ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles())
}

/// The selected ref's background shows only while the Refs pane has the focus, as the terminal UI paints
/// a highlight only in the focused pane (`sidebar.rs`): a click in the Log takes it away, a click on the
/// ref brings it back.
///
/// Falsified: with the background on whatever the focus, it stays after the click in the Log.
#[gpui_kit::test]
fn the_selected_ref_is_highlighted_only_while_the_pane_has_the_focus(cx: &mut TestAppContext) {
    use crate::commit_ops_common::NONE;
    use crate::gesture_common::{centre, click_at, drawn};
    let repo = nested_repo();
    let (window, _ws) = open(cx, &repo);
    let row = "ref-row-1000001";
    let at = centre(cx, window, row);
    click_at(cx, window, at, NONE);
    assert!(
        drawn(cx, window, "refs-selection-bg"),
        "focused: highlighted"
    );
    let at = centre(cx, window, "log-row-1");
    click_at(cx, window, at, NONE);
    assert!(
        !drawn(cx, window, "refs-selection-bg"),
        "the Log has the focus"
    );
    let at = centre(cx, window, row);
    click_at(cx, window, at, NONE);
    assert!(drawn(cx, window, "refs-selection-bg"), "back in Refs");
}

/// A name longer than the pane is drawn whole, never cut with "...", and the section scrolls sideways to
/// it, as the terminal UI's (`hscroll.rs`).
///
/// Falsified: with the label truncated again, it is no wider than the section; with the list
/// constrained to the pane, a sideways wheel moves nothing.
#[gpui_kit::test]
fn a_long_name_is_drawn_whole_and_the_section_scrolls_sideways_to_it(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, drawn, settle};
    let repo = nested_repo();
    repo.git(&[
        "branch",
        "a-very-long-branch-name-that-cannot-fit-in-the-refs-pane-at-all",
    ]);
    let (window, _ws) = open(cx, &repo);
    let body = bounds(cx, window, "sec-body-0");
    let mut widest: Option<(String, gpui_kit::Pixels)> = None;
    for ix in 0..8 {
        let sel = format!("ref-label-{}", 1_000_000 + ix);
        if !drawn(cx, window, &sel) {
            continue;
        }
        let w = bounds(cx, window, &sel).size.width;
        if widest.as_ref().is_none_or(|(_, best)| w > *best) {
            widest = Some((sel, w));
        }
    }
    let label = widest.expect("a LOCAL row").0;
    let before = bounds(cx, window, &label);
    assert!(
        before.size.width > body.size.width,
        "{before:?} in {body:?}"
    );
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_event(gpui_kit::ScrollEvent {
        position: body.center(),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
            gpui_kit::px(-120.0),
            gpui_kit::px(0.0),
        )),
        ..Default::default()
    });
    v.run_until_parked();
    settle(cx, window);
    let after = bounds(cx, window, &label);
    assert!(after.left() < before.left(), "{before:?} -> {after:?}");
}

#[gpui_kit::test]
fn the_hierarchy_view_flips_and_is_saved(cx: &mut TestAppContext) {
    let repo = nested_repo();
    let (window, ws) = open(cx, &repo);
    let flat = locals(cx, &ws);
    assert!(flat.iter().any(|l| l == "feat"), "{flat:?}");
    run(cx, window, "refs.toggle_hierarchy");
    let plain = locals(cx, &ws);
    assert!(plain.iter().any(|l| l == "feat/one"), "{plain:?}");
    assert!(!cx.update(|cx| PrefsStore::get(cx).ui().ref_tree), "saved");
    run(cx, window, "refs.toggle_hierarchy");
    assert_eq!(locals(cx, &ws), flat);
    assert!(cx.update(|cx| PrefsStore::get(cx).ui().ref_tree));
}

#[gpui_kit::test]
fn fold_below_folds_every_folder_inside_and_expand_below_opens_them_all(cx: &mut TestAppContext) {
    let repo = nested_repo();
    let (window, ws) = open(cx, &repo);
    select_label(cx, &ws, SectionKind::Local, "feat");
    let open_rows = locals(cx, &ws);
    run(cx, window, "refs.collapse_below");
    let folded = locals(cx, &ws);
    assert!(folded.len() < open_rows.len(), "{folded:?}");
    // One plain unfold shows the children, the inner folder is still folded.
    ws.update(cx, |ws, cx| {
        ws.refs.update(cx, |r, cx| r.expand_selected(cx))
    });
    let one_level = locals(cx, &ws);
    assert!(one_level.len() > folded.len() && one_level.len() < open_rows.len());
    run(cx, window, "refs.expand_below");
    assert_eq!(locals(cx, &ws), open_rows);
}

#[gpui_kit::test]
fn a_marked_ref_is_dropped_on_the_selected_one_and_the_mark_is_spent(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "refs.mark_drop");
    assert!(notice(cx, &ws).contains("topic"));
    // Marking it again clears the mark.
    run(cx, window, "refs.mark_drop");
    run(cx, window, "refs.drop_marked");
    assert_eq!(notice(cx, &ws), msg::input::NO_REF_MARKED.get());
    // Mark, go to the checked-out branch, drop: the drop menu opens.
    run(cx, window, "refs.mark_drop");
    select(cx, &ws, local("main"));
    run(cx, window, "refs.drop_marked");
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_some()),
        "the drop menu"
    );
    // The mark is spent.
    press(cx, window, "escape");
    run(cx, window, "refs.drop_marked");
    assert_eq!(notice(cx, &ws), msg::input::NO_REF_MARKED.get());
}

#[gpui_kit::test]
fn a_mark_cannot_be_dropped_on_itself(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "refs.mark_drop");
    run(cx, window, "refs.drop_marked");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    assert!(notice(cx, &ws).contains("topic"));
}

#[gpui_kit::test]
fn the_focus_and_step_commands_move_between_sections(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.focus_refs_section_tags");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).selected_label()),
        Some("v1".to_string())
    );
    run(cx, window, "palette.focus_refs_section_local");
    let first = ws.read_with(cx, |ws, cx| ws.refs.read(cx).selected_section());
    assert_eq!(first, Some(SectionKind::Local));
    run(cx, window, "palette.next_ref_section");
    let next = ws.read_with(cx, |ws, cx| ws.refs.read(cx).selected_section());
    assert_eq!(next, Some(SectionKind::Remote));
    run(cx, window, "palette.prev_ref_section");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).selected_section()),
        Some(SectionKind::Local)
    );
}

#[gpui_kit::test]
fn a_section_is_hidden_per_repository_and_reset_brings_it_back(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    assert!(titles(cx, &ws)
        .iter()
        .any(|t| t.starts_with("TAGS") || t.contains("TAG")));
    let before = titles(cx, &ws).len();
    run(cx, window, "palette.toggle_sidebar_section_tags");
    assert_eq!(titles(cx, &ws).len(), before - 1);
    // The choice is kept for this repository, not as the default.
    assert!(cx.update(|cx| PrefsStore::get(cx).ui().sidebar_sections_hidden.is_empty()));
    run(cx, window, "palette.toggle_sidebar_section_tags");
    assert_eq!(titles(cx, &ws).len(), before);
    run(cx, window, "palette.toggle_sidebar_section_tags");
    run(cx, window, "palette.reset_sidebar_sections");
    assert_eq!(titles(cx, &ws).len(), before);
    assert_eq!(notice(cx, &ws), msg::sidebar::SECTIONS_RESET_DONE.get());
}

#[gpui_kit::test]
fn use_for_all_writes_the_default_and_the_last_section_stays(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.toggle_sidebar_section_tags");
    run(cx, window, "palette.use_sidebar_sections_for_all");
    assert_eq!(
        cx.update(|cx| PrefsStore::get(cx).ui().sidebar_sections_hidden.clone()),
        vec!["tags".to_string()]
    );
    run(cx, window, "palette.toggle_sidebar_section_remote");
    run(cx, window, "palette.toggle_sidebar_section_local");
    assert_eq!(notice(cx, &ws), msg::sidebar::SECTIONS_LAST_ONE.get());
    let left = titles(cx, &ws);
    assert_eq!(left.len(), 1, "{left:?}");
}

#[gpui_kit::test]
fn clear_filter_empties_the_filter_box(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.refs.update(cx, |r, cx| r.set_filter("topic", w, cx))
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(locals(cx, &ws), vec!["topic".to_string()]);
    run(cx, window, "palette.clear_refs_filter");
    assert!(locals(cx, &ws).len() > 1);
}

fn filter_state(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> (String, String, bool, bool) {
    cx.update_window(window, |_, w, cx| {
        let r = ws.read(cx).refs.read(cx);
        (
            r.query().to_string(),
            r.filter_text(cx),
            r.filter_focused(w, cx),
            r.rows_focused(w),
        )
    })
    .unwrap()
}

/// The terminal UI's `FilteringRefs`: typing in the Filter box does not filter the rows yet; Enter applies
/// the typed text and hands the keyboard back to the rows; Esc in the box drops what was typed (the filter
/// applied before stays) and also goes back to the rows; Esc in the pane then clears the filter.
#[gpui_kit::test]
fn the_filter_applies_on_enter_and_esc_drops_the_typed_text(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let all = locals(cx, &ws);
    run(cx, window, "refs.filter");
    cx.simulate_input(window, "topic");
    cx.run_until_parked();
    let (query, typed, in_box, _) = filter_state(cx, window, &ws);
    assert_eq!(
        (query.as_str(), typed.as_str(), in_box),
        ("", "topic", true)
    );
    assert_eq!(locals(cx, &ws), all, "typing does not filter yet");

    press(cx, window, "enter");
    let (query, _, in_box, on_rows) = filter_state(cx, window, &ws);
    assert_eq!(query, "topic");
    assert!(!in_box && on_rows, "Enter leaves the box for the rows");
    assert_eq!(locals(cx, &ws), vec!["topic".to_string()]);

    // Back in the box: what is typed then dropped by Esc leaves the applied filter alone.
    run(cx, window, "refs.filter");
    cx.simulate_input(window, "zzz");
    cx.run_until_parked();
    press(cx, window, "escape");
    let (query, typed, in_box, on_rows) = filter_state(cx, window, &ws);
    assert_eq!((query.as_str(), typed.as_str()), ("topic", "topic"));
    assert!(!in_box && on_rows, "Esc leaves the box for the rows");
    assert_eq!(locals(cx, &ws), vec!["topic".to_string()]);

    // Esc in the pane clears the filter.
    press(cx, window, "escape");
    let (query, typed, _, _) = filter_state(cx, window, &ws);
    assert_eq!((query.as_str(), typed.as_str()), ("", ""));
    assert_eq!(locals(cx, &ws), all);
}

/// Down in the Filter box applies the typed text and puts the keyboard on the first row it leaves, across
/// the sections; Up on that first row goes back to the box with its text selected, so typing replaces it. A
/// filter that leaves nothing keeps the keyboard in the box and the filter applied before.
///
/// Falsified: without the box's Down binding the rows never get the keyboard; without `up_to_filter` Up
/// stays on the rows; without its `select_all` the typed `zzz` is added to `topic`.
#[gpui_kit::test]
fn down_and_up_cross_between_the_filter_box_and_the_rows(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "refs.filter");
    cx.simulate_input(window, "topic");
    cx.run_until_parked();
    press(cx, window, "down");
    let (query, _, in_box, on_rows) = filter_state(cx, window, &ws);
    assert_eq!(query, "topic");
    assert!(!in_box && on_rows, "Down leaves the box for the rows");
    let selected = ws.read_with(cx, |ws, cx| ws.refs.read(cx).selected_label());
    assert_eq!(
        selected.as_deref(),
        Some("topic"),
        "the first row is selected"
    );

    press(cx, window, "up");
    let (_, _, in_box, on_rows) = filter_state(cx, window, &ws);
    assert!(
        in_box && !on_rows,
        "Up on the first row goes back to the box"
    );
    cx.simulate_input(window, "zzz");
    cx.run_until_parked();
    let (query, typed, _, _) = filter_state(cx, window, &ws);
    assert_eq!(
        (query.as_str(), typed.as_str()),
        ("topic", "zzz"),
        "the text was replaced"
    );

    // Nothing left by `zzz`: Down does nothing.
    press(cx, window, "down");
    let (query, typed, in_box, _) = filter_state(cx, window, &ws);
    assert_eq!((query.as_str(), typed.as_str()), ("topic", "zzz"));
    assert!(in_box, "the box keeps the keyboard");
    assert_eq!(locals(cx, &ws), vec!["topic".to_string()]);
}
