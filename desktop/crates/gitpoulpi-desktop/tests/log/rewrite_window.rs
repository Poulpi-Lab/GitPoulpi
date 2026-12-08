//! Headless tests of the history-rewrite workbench on the real main window: opening it from the palette and
//! the chord, the rules list (add, toggle, move, delete and restore, duplicate), a rule's fields, Preview first,
//! Apply as one undo entry, the question for refs that are already pushed, the refusals (nothing previewed,
//! an invalid recipe), and Save and Load. Fixture repositories (a local bare repository as the remote) and a
//! temporary config directory; no network, no visible window.

#![cfg(feature = "history-rewrite")]

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::history::rewrite::{PlanState, RewriteView, Run};
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn linear() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two")
        .unwrap()
        .commit_file("three.txt", "3\n", "three")
        .unwrap()
        .build()
}

fn view(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
) -> Entity<RewriteView> {
    ws.read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .expect("the workbench is open")
}

fn plan_state(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
) -> PlanState {
    view(cx, ws).read_with(cx, |v, _| v.plan_state())
}

fn rule_count(cx: &mut TestAppContext, ws: &Entity<gitpoulpi_desktop::app::Workspace>) -> usize {
    view(cx, ws).read_with(cx, |v, _| v.recipe().rules.len())
}

fn type_into(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
    label: &str,
    text: &str,
) {
    let (label, text) = (label.to_string(), text.to_string());
    let v = view(cx, ws);
    cx.update_window(window, |_, w, cx| {
        let done = v.update(cx, |v, cx| v.type_into(&label, &text, w, cx));
        assert!(done, "a field labelled {label}");
    })
    .unwrap();
    cx.run_until_parked();
}

/// The workbench with a "search and replace in messages" rule: `one` becomes `uno`.
fn replace_one_with_uno(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<gitpoulpi_desktop::app::Workspace>) {
    let (window, ws) = open_log(cx, repo, 4);
    run(cx, window, "palette.rewrite_rule_message_replace");
    assert!(
        ws.read_with(cx, |ws, _| ws.history_open()),
        "the workbench is open"
    );
    type_into(cx, window, &ws, t::F_FIND.get(), "one");
    type_into(cx, window, &ws, t::F_WITH.get(), "uno");
    (window, ws)
}

#[gpui_kit::test]
fn the_chord_and_the_palette_open_the_workbench_and_a_rule_row_adds_its_rule(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
    run(cx, window, "git_prefix.rewrite_workbench");
    assert!(ws.read_with(cx, |ws, _| ws.history_open()));
    assert_eq!(rule_count(cx, &ws), 0);
    // A `Rewrite: ...` row opens it with that rule added and its fields listed.
    run(cx, window, "palette.rewrite_rule_message_replace");
    assert_eq!(rule_count(cx, &ws), 1);
    let labels = view(cx, &ws).read_with(cx, |v, _| v.field_labels());
    assert!(labels.iter().any(|l| l == t::F_FIND.get()), "{labels:?}");
}

#[gpui_kit::test]
fn preview_first_then_apply_rewrites_the_messages_as_one_undo_entry(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    let before = oid_of_head(&repo);
    // Apply before any preview is refused with the reason.
    press(cx, window, "ctrl-s");
    let notice = view(cx, &ws).read_with(cx, |v, _| v.notice().map(|n| n.text.clone()));
    assert_eq!(notice.as_deref(), Some(t::B_PREVIEW_FIRST.get()));
    assert_eq!(oid_of_head(&repo), before);
    // F5 previews: the plan counts the one commit it changes, nothing moved yet.
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    let changed = view(cx, &ws).read_with(cx, |v, _| v.plan().map(|p| p.counts.commits_changed));
    // The commit and the two above it, which are replayed on its new id.
    assert_eq!(changed, Some(3));
    assert_eq!(oid_of_head(&repo), before, "a preview changes nothing");
    // Editing the recipe makes the plan out of date: Apply is refused until the next preview.
    type_into(cx, window, &ws, t::F_WITH.get(), "uno!");
    assert_eq!(plan_state(cx, &ws), PlanState::OutOfDate);
    press(cx, window, "ctrl-s");
    assert_eq!(oid_of_head(&repo), before);
    press(cx, window, "f5");
    wait_until(cx, "the second preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    press(cx, window, "ctrl-s");
    wait_until(cx, "the rewrite", |_| {
        subjects(&repo).contains(&"uno!".to_string())
    });
    assert_eq!(subjects(&repo), ["three", "two", "uno!", "initial"]);
    wait_until(cx, "the result", |cx| {
        view(cx, &ws).read_with(cx, |v, _| matches!(v.run_state(), Run::Done(_)))
    });
    // One undo entry takes the whole rewrite back.
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
    assert_eq!(subjects(&repo), ["three", "two", "one", "initial"]);
}

#[gpui_kit::test]
fn an_invalid_recipe_is_refused_in_the_workbench_and_sends_nothing(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "palette.rewrite_rule_message_replace");
    // The find field is empty: Preview says what is missing and no run starts.
    press(cx, window, "f5");
    let notice = view(cx, &ws).read_with(cx, |v, _| v.notice().cloned());
    assert!(notice.as_ref().is_some_and(|n| n.error), "{notice:?}");
    assert_eq!(plan_state(cx, &ws), PlanState::None);
    assert!(view(cx, &ws).read_with(cx, |v, _| !v.busy()));
}

/// The workbench keys the other tests do not press, one by one as the terminal UI's (`rewrite.*`): Insert
/// opens the Add menu, Alt+Down moves the rule down, Delete deletes it, Alt+Right / Alt+Left step the
/// preview tabs, F7 analyses (the Size tab), Alt+S asks for a name first, F2 puts the keys in the name.
#[gpui_kit::test]
fn the_other_workbench_keys_do_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::history::rewrite::Tab;
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    let v = view(cx, &ws);
    press(cx, window, "insert");
    assert!(v.read_with(cx, |v, _| v.add_menu_open()), "Insert");
    press(cx, window, "enter");
    press(cx, window, "insert");
    press(cx, window, "down");
    press(cx, window, "enter");
    assert_eq!(rule_count(cx, &ws), 2);
    let kinds = |cx: &mut TestAppContext| {
        v.read_with(cx, |v, _| {
            v.recipe()
                .rules
                .iter()
                .map(|r| format!("{:?}", r.kind).chars().take(8).collect::<String>())
                .collect::<Vec<_>>()
        })
    };
    let first = kinds(cx);
    // The new rule's settings have the keys (the terminal UI's `Focus::Detail`): Shift+Tab goes back to the
    // rules.
    press(cx, window, "shift-tab");
    press(cx, window, "up");
    press(cx, window, "alt-down");
    assert_eq!(kinds(cx), [first[1].clone(), first[0].clone()], "Alt+Down");
    press(cx, window, "delete");
    assert_eq!(rule_count(cx, &ws), 1, "Delete");
    let tab = |cx: &mut TestAppContext| v.read_with(cx, |v, _| v.tab());
    let start = tab(cx);
    press(cx, window, "alt-right");
    assert_ne!(tab(cx), start, "Alt+Right");
    press(cx, window, "alt-left");
    assert_eq!(tab(cx), start, "Alt+Left");
    press(cx, window, "alt-s");
    let notice = v.read_with(cx, |v, _| v.notice().map(|n| n.text.clone()));
    assert!(notice.is_some(), "Alt+S says the recipe needs a name");
    press(cx, window, "f2");
    cx.simulate_input(window, "named");
    assert!(
        v.read_with(cx, |v, _| v.recipe().name.contains("named")),
        "F2 put the keys in the name"
    );
    cx.update_window(window, |_, w, cx| v.update(cx, |_, cx| cx.focus_self(w)))
        .unwrap();
    cx.run_until_parked();
    press(cx, window, "f7");
    assert_eq!(tab(cx), Tab::Size, "F7");
}

#[gpui_kit::test]
fn the_rules_list_keys_add_toggle_move_delete_restore_and_duplicate(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    // `a` opens the Add menu; Enter on its first row adds a rule.
    press(cx, window, "a");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.add_menu_open()));
    press(cx, window, "enter");
    assert_eq!(rule_count(cx, &ws), 1);
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.add_menu_open()));
    press(cx, window, "a");
    press(cx, window, "down");
    press(cx, window, "enter");
    assert_eq!(rule_count(cx, &ws), 2);
    let kinds = |cx: &mut TestAppContext| {
        view(cx, &ws).read_with(cx, |v, _| {
            v.recipe()
                .rules
                .iter()
                .map(|r| format!("{:?}", r.kind).chars().take(8).collect::<String>())
                .collect::<Vec<_>>()
        })
    };
    let first = kinds(cx);
    assert_ne!(first[0], first[1], "two different kinds");
    // Space switches the rule under the cursor off (from the rules: the new rule's settings had the keys).
    assert!(view(cx, &ws).read_with(cx, |v, _| v.recipe().rules[1].enabled));
    press(cx, window, "shift-tab");
    press(cx, window, "space");
    assert!(view(cx, &ws).read_with(cx, |v, _| !v.recipe().rules[1].enabled));
    // Alt+Up moves it above the first one.
    press(cx, window, "alt-up");
    assert_eq!(kinds(cx), [first[1].clone(), first[0].clone()]);
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.cursor()), 0);
    // Ctrl+D duplicates, `d` deletes, Ctrl+Z restores.
    press(cx, window, "ctrl-d");
    assert_eq!(rule_count(cx, &ws), 3);
    press(cx, window, "d");
    assert_eq!(rule_count(cx, &ws), 2);
    assert!(view(cx, &ws).read_with(cx, |v, _| v.can_restore()));
    press(cx, window, "ctrl-z");
    assert_eq!(rule_count(cx, &ws), 3);
}

/// A repository whose checked-out `feature` branch is pushed to a local bare remote.
fn pushed() -> (FixtureRepo, tempfile::TempDir) {
    let repo = linear();
    let remote = tempfile::tempdir().unwrap();
    let path = remote.path().to_str().unwrap().to_string();
    repo.git(&["init", "-q", "--bare", &path]);
    repo.git(&["remote", "add", "origin", &path]);
    // Not `main`: the default branches are protected, and a pushed protected branch is refused outright.
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.git(&["push", "-q", "-u", "origin", "feature"]);
    (repo, remote)
}

fn question_open(cx: &mut TestAppContext, ws: &Entity<gitpoulpi_desktop::app::Workspace>) -> bool {
    view(cx, ws).read_with(cx, |v, _| v.question_open())
}

/// The question is the terminal UI's: a box inside the workbench with numbered answers (no window dialog);
/// a click on an answer answers it. Then the result panel's Undo takes the rewrite back and closes the
/// workbench, as the terminal UI's `RewriteKeyOutcome::Undo`.
#[gpui_kit::test]
fn rewriting_pushed_history_asks_first_and_a_no_changes_nothing(cx: &mut TestAppContext) {
    let (repo, _remote) = pushed();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    let before = oid_of_head(&repo);
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    press(cx, window, "ctrl-s");
    wait_until(cx, "the question", |cx| question_open(cx, &ws));
    assert!(
        cx.update(|cx| dialogs::current(cx).is_none()),
        "no window dialog"
    );
    assert!(bounds_of(cx, window, "rewrite-question").is_some());
    // "2  Leave it as it is": nothing changes.
    click_on(cx, window, "rewrite-answer-1");
    assert!(!question_open(cx, &ws));
    assert_eq!(oid_of_head(&repo), before);
    // Apply again and "1  Rewrite anyway": the rewrite runs.
    press(cx, window, "ctrl-s");
    wait_until(cx, "the question again", |cx| question_open(cx, &ws));
    click_on(cx, window, "rewrite-answer-0");
    wait_until(cx, "the rewrite", |_| {
        subjects(&repo).contains(&"uno".to_string())
    });
    wait_until(cx, "the result panel", |cx| {
        view(cx, &ws).read_with(cx, |v, _| matches!(v.run_state(), Run::Done(_)))
    });
    wait_until(cx, "an entry to undo", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend()
                .can_undo_redo(gitpoulpi_core::domain::Direction::Undo)
        })
    });
    click_on(cx, window, "rewrite-undo");
    wait_until(cx, "undo", |_| oid_of_head(&repo) == before);
    assert!(
        !ws.read_with(cx, |ws, _| ws.history_open()),
        "the workbench closed"
    );
}

/// Esc leaves the question unanswered, and its digits answer it from the keyboard.
#[gpui_kit::test]
fn the_question_takes_esc_and_its_digits(cx: &mut TestAppContext) {
    let (repo, _remote) = pushed();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    let before = oid_of_head(&repo);
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    press(cx, window, "ctrl-s");
    wait_until(cx, "the question", |cx| question_open(cx, &ws));
    press(cx, window, "escape");
    assert!(!question_open(cx, &ws));
    assert!(
        ws.read_with(cx, |ws, _| ws.history_open()),
        "Esc closes only the question"
    );
    assert_eq!(oid_of_head(&repo), before);
    press(cx, window, "ctrl-s");
    wait_until(cx, "the question again", |cx| question_open(cx, &ws));
    press(cx, window, "2");
    assert!(!question_open(cx, &ws));
    assert_eq!(oid_of_head(&repo), before);
}

#[gpui_kit::test]
fn a_recipe_saved_for_me_is_listed_by_load_and_loads_back(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    // Saving needs a name.
    press(cx, window, "alt-m");
    let notice = view(cx, &ws).read_with(cx, |v, _| v.notice().map(|n| n.text.clone()));
    assert_eq!(notice.as_deref(), Some(t::E_NAME_NEEDED.get()));
    cx.update_window(window, |_, w, cx| {
        let v = ws.read(cx).rewrite_view().cloned().unwrap();
        v.update(cx, |v, cx| v.set_name("one to uno", w, cx));
    })
    .unwrap();
    press(cx, window, "alt-m");
    let saved = view(cx, &ws).read_with(cx, |v, _| v.saved_recipes());
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].name, "one to uno");
    // A fresh workbench has no rules; Load brings the saved recipe back.
    run(cx, window, "git_prefix.rewrite_workbench");
    assert_eq!(rule_count(cx, &ws), 0);
    press(cx, window, "alt-l");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.load_menu_open()));
    press(cx, window, "enter");
    assert_eq!(rule_count(cx, &ws), 1);
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.recipe().name.clone()),
        "one to uno"
    );
}

fn frames(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn bounds_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &'static str,
) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
    frames(cx, window);
    gpui_kit::VisualTestContext::from_window(window, cx).debug_bounds(sel)
}

fn click_on(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &'static str) {
    press_on(cx, window, sel, 1);
}

/// The `count`th press of a run on `sel` (2 = the second press of a double click).
fn press_on(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &'static str, count: usize) {
    let at = bounds_of(cx, window, sel)
        .unwrap_or_else(|| panic!("{sel} is drawn"))
        .center();
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let m = gpui_kit::Modifiers::default();
    v.simulate_mouse_move(at, None, m);
    v.simulate_event(gpui_kit::MouseDownEvent {
        position: at,
        modifiers: m,
        button: gpui_kit::MouseButton::Left,
        click_count: count,
        first_mouse: false,
    });
    v.simulate_event(gpui_kit::MouseUpEvent {
        position: at,
        modifiers: m,
        button: gpui_kit::MouseButton::Left,
        click_count: count,
    });
    cx.run_until_parked();
}

/// A double press on a Commits tab row opens the drill-in as in the terminal UI: the files the content rule
/// changed in that commit and the diff of the first; Esc closes it, Enter on a row opens it again.
#[gpui_kit::test]
fn a_double_press_on_a_commit_opens_its_file_diffs(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "palette.rewrite_rule_content_replace");
    type_into(cx, window, &ws, t::F_FIND.get(), "2");
    type_into(cx, window, &ws, t::F_WITH.get(), "deux");
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    click_on(cx, window, "rewrite-tab-1");
    wait_until(cx, "the rows", |cx| {
        view(cx, &ws).read_with(cx, |v, _| !v.rows().loaded.is_empty())
    });
    let at = view(cx, &ws)
        .read_with(cx, |v, _| {
            v.rows().loaded.iter().position(|r| !r.paths.is_empty())
        })
        .expect("a commit whose content changed");
    let row: &'static str = Box::leak(format!("rewrite-commit-row-{at}").into_boxed_str());
    press_on(cx, window, row, 1);
    press_on(cx, window, row, 2);
    assert!(
        bounds_of(cx, window, "rewrite-drill").is_some(),
        "the drill-in is drawn"
    );
    wait_until(cx, "the diff", |cx| {
        view(cx, &ws).read_with(cx, |v, _| {
            matches!(
                v.drill().map(|d| &d.diff),
                Some(gitpoulpi_desktop::history::rewrite::drill::DrillDiff::Ready(_))
            )
        })
    });
    let lines = view(cx, &ws).read_with(cx, |v, _| match v.drill().map(|d| &d.diff) {
        Some(gitpoulpi_desktop::history::rewrite::drill::DrillDiff::Ready(c)) => {
            gitpoulpi_desktop::history::rewrite::drill::diff_lines(c)
        }
        _ => vec![],
    });
    use gitpoulpi_desktop::history::rewrite::drill::DiffLine;
    assert!(lines.contains(&DiffLine::Removed("2".into())), "{lines:?}");
    assert!(lines.contains(&DiffLine::Added("deux".into())), "{lines:?}");
    assert!(bounds_of(cx, window, "rewrite-drill-path-0").is_some());
    press(cx, window, "escape");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.drill().is_none()));
    assert!(bounds_of(cx, window, "rewrite-drill").is_none());
    assert!(
        ws.read_with(cx, |ws, _| ws.history_open()),
        "Esc closed only the drill-in"
    );
    press(cx, window, "enter");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.drill().is_some()));
    click_on(cx, window, "rewrite-drill-close");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.drill().is_none()));
}

#[gpui_kit::test]
fn add_rule_and_apply_to_are_dropdowns_as_in_the_terminal_ui(cx: &mut TestAppContext) {
    use gitpoulpi_core::domain::rewrite::{RuleKind, Who};
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    // "+ Add rule": a list grouped under headings that floats over the panes (the rules pane stays put).
    let rules_before = bounds_of(cx, window, "rewrite-rules").map(|b| b.origin.y);
    click_on(cx, window, "rewrite-add");
    assert!(bounds_of(cx, window, "rewrite-add-menu").is_some());
    assert_eq!(
        bounds_of(cx, window, "rewrite-rules").map(|b| b.origin.y),
        rules_before,
        "the menu does not push the page down"
    );
    // Its first row: Replace an author (the first template of the Authors group).
    click_on(cx, window, "rewrite-template-0");
    assert_eq!(rule_count(cx, &ws), 1);
    assert!(bounds_of(cx, window, "rewrite-add-menu").is_none());
    // Apply to (three values): a dropdown band; a click lists the values, a click on one picks it.
    let who = |cx: &mut TestAppContext| {
        view(cx, &ws).read_with(cx, |v, _| match &v.recipe().rules[0].kind {
            RuleKind::Identity(r) => r.apply_to,
            other => panic!("{other:?}"),
        })
    };
    assert_eq!(who(cx), Who::Both);
    click_on(cx, window, "rewrite-dropdown-5");
    assert!(bounds_of(cx, window, "rewrite-dropdown-5-1").is_some());
    click_on(cx, window, "rewrite-dropdown-5-1");
    assert_ne!(who(cx), Who::Both);
    assert!(bounds_of(cx, window, "rewrite-dropdown-5-1").is_none());
}

/// The mouse wheel over the "+ Add rule" list scrolls it (a wheel notch arrives as `ScrollDelta::Lines`),
/// and the list stays open; a click on a row reached that way still adds its rule.
#[gpui_kit::test]
fn the_wheel_scrolls_the_add_rule_list(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    click_on(cx, window, "rewrite-add");
    let menu = bounds_of(cx, window, "rewrite-add-menu").expect("the list");
    let first = bounds_of(cx, window, "rewrite-template-0").expect("its first row");
    let at = bounds_of(cx, window, "rewrite-template-3")
        .expect("a row")
        .center();
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
    v.simulate_event(gpui_kit::ScrollEvent {
        position: at,
        delta: gpui_kit::ScrollDelta::Lines(gpui_kit::point(0.0, -6.0)),
        ..Default::default()
    });
    v.run_until_parked();
    let moved = bounds_of(cx, window, "rewrite-template-0").expect("still laid out");
    assert!(
        moved.top() < first.top(),
        "two notches down scroll the list: {first:?} -> {moved:?} in {menu:?}"
    );
    assert!(
        bounds_of(cx, window, "rewrite-add-menu").is_some(),
        "still open"
    );
    click_on(cx, window, "rewrite-template-5");
    assert_eq!(rule_count(cx, &ws), 1);
}

/// A rule row is the terminal UI's: "<n> <name>" and the rule's detail after it on the same line.
#[gpui_kit::test]
fn a_rule_row_reads_number_name_and_detail_on_one_line(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    let title = bounds_of(cx, window, "rewrite-rule-title-0").expect("the rule's name");
    let detail = bounds_of(cx, window, "rewrite-rule-detail-0").expect("the rule's detail");
    assert_eq!(
        title.top(),
        detail.top(),
        "one line: {title:?} / {detail:?}"
    );
    assert!(detail.left() > title.right(), "the detail follows the name");
    assert_eq!(rule_count(cx, &ws), 1);
}

/// A press outside an open dropdown closes it, as the terminal UI's popup shield: the Add rule list and the
/// Scope list.
#[gpui_kit::test]
fn a_press_outside_closes_the_open_dropdown(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    click_on(cx, window, "rewrite-add");
    assert!(bounds_of(cx, window, "rewrite-add-menu").is_some());
    click_on(cx, window, "rewrite-detail-pane");
    assert!(
        bounds_of(cx, window, "rewrite-add-menu").is_none(),
        "the Add rule list closed"
    );
    assert_eq!(rule_count(cx, &ws), 0, "the press picked nothing");
    click_on(cx, window, "rewrite-scope");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.scope_menu_open()));
    click_on(cx, window, "rewrite-detail-pane");
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.scope_menu_open()));
}

/// A rule picked from the Add rule list makes its settings the pane in focus (the Rule pane gets the
/// accent frame, the terminal UI's `Focus::Detail` after a pick); a click on a rule row gives it back to
/// the rules list.
#[gpui_kit::test]
fn a_picked_rule_puts_its_settings_in_focus(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    click_on(cx, window, "rewrite-add");
    click_on(cx, window, "rewrite-template-0");
    assert_eq!(rule_count(cx, &ws), 1);
    let v = view(cx, &ws);
    let focused = cx
        .update_window(window, |_, w, cx| v.read(cx).detail_has_focus(w, cx))
        .unwrap();
    assert!(focused, "the rule's settings are the pane in focus");
    click_on(cx, window, "rewrite-rule-title-0");
    let focused = cx
        .update_window(window, |_, w, cx| v.read(cx).detail_has_focus(w, cx))
        .unwrap();
    assert!(!focused, "the rules list has it again");
}

/// The Commits tab lists the plan's commits through the terminal UI's Filter dropdown: Changed, Removed,
/// Pushed, All. Removed lists none here; Changed lists the three changed commits again.
#[gpui_kit::test]
fn the_commits_tab_filter_picks_which_commits_it_lists(cx: &mut TestAppContext) {
    use gitpoulpi_ipc::rewrite::RowFilter;
    let repo = linear();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    click_on(cx, window, "rewrite-tab-1");
    wait_until(cx, "the rows", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.rows().loaded.len() == 3)
    });
    assert!(bounds_of(cx, window, "rewrite-commit-row-2").is_some());
    click_on(cx, window, "rewrite-filter");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.filter_menu_open()));
    click_on(cx, window, "rewrite-filter-row-1");
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.filter_menu_open()));
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.rows().filter),
        RowFilter::Dropped
    );
    wait_until(cx, "the dropped rows (none)", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.rows().loaded.is_empty() && v.rows().total == 0)
    });
    assert!(bounds_of(cx, window, "rewrite-commit-row-0").is_none());
    click_on(cx, window, "rewrite-filter");
    click_on(cx, window, "rewrite-filter-row-0");
    wait_until(cx, "the changed rows again", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.rows().loaded.len() == 3)
    });
}

/// The Commits tab has a cursor as in the terminal UI: a press on a row puts it there, Up / Down move it,
/// and the row under it has the selection colour (the rules list keeps its own cursor).
#[gpui_kit::test]
fn the_commits_tab_has_a_cursor_the_arrows_move(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    click_on(cx, window, "rewrite-tab-1");
    wait_until(cx, "the rows", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.rows().loaded.len() == 3)
    });
    let sel = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().selection);
    let lit = |cx: &mut TestAppContext, row: &'static str| {
        let b = bounds_of(cx, window, row).expect("the row is drawn");
        crate::gesture_common::fills(cx, window)
            .iter()
            .any(|f| f.color == sel && f.bounds.contains(&b.center()))
    };
    assert!(
        lit(cx, "rewrite-commit-row-0"),
        "the cursor starts on the first row"
    );
    click_on(cx, window, "rewrite-commit-row-1");
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.rows().cursor), 1);
    press(cx, window, "down");
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.rows().cursor), 2);
    assert!(lit(cx, "rewrite-commit-row-2"));
    assert!(!lit(cx, "rewrite-commit-row-0"));
    press(cx, window, "up");
    press(cx, window, "up");
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.rows().cursor), 0);
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.cursor()), 0);
}

/// Extracting a folder asks how first, as the terminal UI does: Preview opens the question (nothing is
/// sent), the arrows move the highlight and its note, a press on "in place" previews with that answer; a
/// clone into a picked folder goes to a free folder named after the directory, and the Summary says so.
#[gpui_kit::test]
fn an_extract_rule_asks_how_before_the_preview(cx: &mut TestAppContext) {
    use gitpoulpi_core::domain::rewrite::ExtractMode;
    use gitpoulpi_desktop::history::rewrite::question::Question;
    gitpoulpi_testkit::isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("docs/a.txt", "a\n", "docs")
        .unwrap()
        .commit_file("src/b.txt", "b\n", "src")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_move_paths");
    let v = view(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            v.edit_field(
                0,
                gitpoulpi_app::rewrite_rules::form::FieldInput::Choice(2),
                w,
                cx,
            )
        })
    })
    .unwrap();
    type_into(cx, window, &ws, t::F_MOVE_DIR.get(), "docs");
    press(cx, window, "f5");
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.question().cloned()),
        Some(Question::ExtractMode { cursor: 0 })
    );
    assert_eq!(plan_state(cx, &ws), PlanState::None, "nothing was sent");
    assert!(bounds_of(cx, window, "rewrite-question").is_some());
    press(cx, window, "down");
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.question().cloned()),
        Some(Question::ExtractMode { cursor: 1 })
    );
    click_on(cx, window, "rewrite-answer-1");
    assert!(!question_open(cx, &ws));
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.extraction_choice().0),
        Some(ExtractMode::InPlace)
    );
    // A clone into a picked folder: a free folder of it named after the directory.
    let parent = tempfile::tempdir().unwrap();
    std::fs::create_dir(parent.path().join("docs")).unwrap();
    std::fs::write(parent.path().join("docs/taken"), "").unwrap();
    let dir = parent.path().to_path_buf();
    view(cx, &ws).update(cx, |v, cx| {
        v.extract_into(ExtractMode::Clone, &dir, "docs", cx)
    });
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    let (mode, target) = view(cx, &ws).read_with(cx, |v, _| {
        let (m, t) = v.extraction_choice();
        (m, t.map(|p| p.to_path_buf()))
    });
    assert_eq!(mode, Some(ExtractMode::Clone));
    assert_eq!(target, Some(dir.join("docs-2")));
    let summary = view(cx, &ws).read_with(cx, |v, _| v.extract_summary());
    assert_eq!(
        summary.first().map(String::as_str),
        Some(gitpoulpi_i18n::msg::rewrite_paths::SUM_EXTRACT_CLONE.get())
    );
}

/// A rule that needs a tool the machine lacks says so as the terminal UI does: the rule's line names the
/// tool, the Rule pane starts with "<tool> is needed and was not found. <hint>" and "Check again", the
/// preview is refused with that line; "Check again" asks the daemon to look again.
#[gpui_kit::test]
fn a_missing_tool_greys_its_rule_and_check_again_looks_again(cx: &mut TestAppContext) {
    use gitpoulpi_core::domain::rewrite::{OsFamily, RewriteTools, Tool, ToolCheck, ToolStatus};
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "palette.rewrite_rule_lfs_import");
    let v = view(cx, &ws);
    wait_until(cx, "the tool check", |cx| {
        v.read_with(cx, |v, _| v.tools().is_some())
    });
    let lacking = RewriteTools {
        external_scripts: None,
        signing_format: Default::default(),
        tools: vec![ToolCheck::new(
            Tool::GitLfs,
            ToolStatus::Missing,
            OsFamily::current(),
        )],
    };
    v.update(cx, |v, cx| v.set_tools(lacking.clone(), cx));
    assert!(bounds_of(cx, window, "rewrite-tool-missing").is_some());
    let line = v.read_with(cx, |v, _| v.missing_tools(0)[0].line());
    assert!(line.starts_with("git-lfs"), "{line}");
    let patterns = v.read_with(cx, |v, _| v.field_labels()[0].clone());
    type_into(cx, window, &ws, &patterns, "*.bin");
    press(cx, window, "f5");
    let notice = v.read_with(cx, |v, _| v.notice().map(|n| n.text.clone()));
    assert_eq!(notice.as_deref(), Some(line.as_str()));
    // Check again: the daemon's own answer replaces the one put in place above.
    click_on(cx, window, "rewrite-check-tools");
    wait_until(cx, "the second tool check", |cx| {
        v.read_with(cx, |v, _| v.tools() != Some(&lacking))
    });
    let lacks = v.read_with(cx, |v, _| !v.missing_tools(0).is_empty());
    assert_eq!(
        bounds_of(cx, window, "rewrite-tool-missing").is_some(),
        lacks
    );
}

/// A click on a text field of the rule puts the keyboard in it: what is typed then lands in the field,
/// whole (not the workbench's own keys, which would open the Add rule list on `a`).
#[gpui_kit::test]
fn a_click_on_a_rule_field_types_into_it(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "palette.rewrite_rule_message_replace");
    let at = view(cx, &ws)
        .read_with(cx, |v, _| v.field_labels())
        .iter()
        .position(|l| l == t::F_WITH.get())
        .expect("the With field");
    let sel: &'static str = Box::leak(format!("rewrite-field-value-{at}").into_boxed_str());
    click_on(cx, window, sel);
    cx.simulate_input(window, "a la");
    cx.run_until_parked();
    let text = view(cx, &ws).read_with(cx, |v, _| v.field_text(t::F_WITH.get()));
    assert_eq!(text.as_deref(), Some("a la"));
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.add_menu_open()));
}

/// After an Apply that moved a pushed branch, the result lists it ticked as the terminal UI does; a press on
/// its row unticks it (Push then says nothing is ticked), a press again ticks it, and "Push rewritten
/// branches" sends it with its lease: the row says it was pushed and the remote has the new commit.
#[gpui_kit::test]
fn the_result_pushes_the_ticked_branches_back(cx: &mut TestAppContext) {
    use gitpoulpi_core::domain::rewrite::PushRefStatus;
    let (repo, remote) = pushed();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    press(cx, window, "ctrl-s");
    wait_until(cx, "the question", |cx| question_open(cx, &ws));
    click_on(cx, window, "rewrite-answer-0");
    wait_until(cx, "the result panel", |cx| {
        view(cx, &ws).read_with(cx, |v, _| matches!(v.run_state(), Run::Done(_)))
    });
    let picks = view(cx, &ws).read_with(cx, |v, _| v.push_panel().picks.clone());
    assert_eq!(picks.len(), 1, "{picks:?}");
    assert!(picks[0].ticked && picks[0].name == "refs/heads/feature");
    assert!(bounds_of(cx, window, "rewrite-push-row-0").is_some());
    click_on(cx, window, "rewrite-push-row-0");
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.push_panel().picks[0].ticked));
    click_on(cx, window, "rewrite-push-send");
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.notice().map(|n| n.text.clone())),
        Some(
            gitpoulpi_i18n::msg::rewrite_push::NONE_TICKED
                .get()
                .to_string()
        )
    );
    click_on(cx, window, "rewrite-push-row-0");
    click_on(cx, window, "rewrite-push-send");
    wait_until(cx, "the push's answer", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.push_panel().sent.is_some())
    });
    let sent = view(cx, &ws).read_with(cx, |v, _| v.push_panel().sent.clone().unwrap());
    assert_eq!(sent.results.len(), 1);
    assert_eq!(sent.results[0].status, PushRefStatus::Pushed);
    assert!(bounds_of(cx, window, "rewrite-push-result-0").is_some());
    let on_remote = repo.git_at(remote.path(), &["rev-parse", "feature"]);
    assert_eq!(on_remote.trim(), oid_of_head(&repo).to_hex());
}

/// The Scope bar is a keyboard zone, as the terminal UI's `Focus::Scope`: Shift+Tab from the rules (or a
/// press on the bar) gives it the keys, Left / Right step the kind, Space includes the tags, Enter opens the
/// list, Tab hands the keys back to the rules.
#[gpui_kit::test]
fn the_scope_bar_takes_the_keys_and_steps_its_kind(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    let v = view(cx, &ws);
    let kind = |cx: &mut TestAppContext| v.read_with(cx, |v, _| v.scope_kind());
    let recipe = |cx: &mut TestAppContext| v.read_with(cx, |v, _| v.recipe().clone());
    assert!(bounds_of(cx, window, "rewrite-scope-label").is_some());
    press(cx, window, "shift-tab");
    assert!(
        bounds_of(cx, window, "rewrite-scope-label-focused").is_some(),
        "the Scope bar has the keys"
    );
    let kinds = v.read_with(cx, |v, _| v.scope_kinds());
    assert!(kinds.len() > 1, "more than one kind offered: {kinds:?}");
    let before = kind(cx);
    press(cx, window, "right");
    assert_ne!(kind(cx), before, "Right steps the kind");
    press(cx, window, "left");
    assert_eq!(kind(cx), before, "Left steps it back");
    let r = recipe(cx);
    press(cx, window, "space");
    assert_ne!(recipe(cx), r, "Space includes or leaves out the tags");
    assert_eq!(rule_count(cx, &ws), 0, "and switches no rule");
    press(cx, window, "space");
    assert_eq!(recipe(cx), r);
    press(cx, window, "enter");
    assert!(
        v.read_with(cx, |v, _| v.scope_menu_open()),
        "Enter opens the list"
    );
    press(cx, window, "escape");
    press(cx, window, "tab");
    assert!(
        bounds_of(cx, window, "rewrite-scope-label").is_some(),
        "Tab gives the keys back to the rules"
    );
    press(cx, window, "right");
    assert_eq!(kind(cx), before, "Right no longer steps the kind");
    // A press on the bar gives it the keys too.
    click_on(cx, window, "rewrite-scope-label");
    assert!(bounds_of(cx, window, "rewrite-scope-label-focused").is_some());
}

/// Bold where the terminal UI is bold: the workbench's title and the preview's lit tab (`preview.rs`:
/// bold on the selection), the other tabs plain; a click moves the bold to the tab clicked.
///
/// Falsified: with the old semibold title, or the lit tab drawn plain, it fails.
#[gpui_kit::test]
fn the_title_and_the_lit_preview_tab_are_bold(cx: &mut TestAppContext) {
    use crate::gesture_common::is_bold;
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "palette.rewrite_rule_content_replace");
    let _ = view(cx, &ws);
    assert!(is_bold(cx, window, "rewrite-title"));
    assert!(is_bold(cx, window, "rewrite-tab-0"));
    assert!(!is_bold(cx, window, "rewrite-tab-1"));
    click_on(cx, window, "rewrite-tab-1");
    assert!(is_bold(cx, window, "rewrite-tab-1"));
    assert!(!is_bold(cx, window, "rewrite-tab-0"));
}

/// A preview refused because a pushed branch the host protects is in scope offers "How to get through" next
/// to the refusal, as the terminal UI's (`HostState::refused`); a click on it opens the how-to.
#[gpui_kit::test]
fn a_preview_refused_for_a_protected_branch_offers_the_howto(cx: &mut TestAppContext) {
    let repo = linear();
    let remote = tempfile::tempdir().unwrap();
    let path = remote.path().to_str().unwrap().to_string();
    repo.git(&["init", "-q", "--bare", &path]);
    repo.git(&["remote", "add", "origin", &path]);
    repo.git(&["checkout", "-q", "-B", "main"]);
    repo.git(&["push", "-q", "-u", "origin", "main"]);
    let (window, ws) = replace_one_with_uno(cx, &repo);
    let host = gitpoulpi_core::domain::rewrite::HostProtection {
        kind: gitpoulpi_core::domain::rewrite::HostKind::GitLab,
        project: "northwind/billing".into(),
        web_base: "https://gitlab.example.test".into(),
        patterns: vec!["main".into(), "release-*".into()],
        asked: true,
        unknown: None,
    };
    view(cx, &ws).update(cx, |v, cx| {
        v.set_host(
            Some(gitpoulpi_desktop::hosting::state::HostWish {
                base: host,
                ask: None,
            }),
            cx,
        )
    });
    press(cx, window, "f5");
    wait_until(cx, "the refusal", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.notice().is_some_and(|n| n.error))
    });
    assert!(
        bounds_of(cx, window, "rewrite-howto-btn").is_some(),
        "the how-to button is drawn"
    );
    click_on(cx, window, "rewrite-howto-btn");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.howto_open()));
}

/// The how-to covers the whole workbench, its notice row and its buttons too, as the terminal UI paints it
/// over the whole view (`paint_howto` on the view's area): only its own buttons are left at the bottom.
/// Falsified: with the bottom rows kept under the how-to, Preview and the notice row stay drawn (red).
#[gpui_kit::test]
fn the_howto_covers_the_workbench_down_to_its_bottom_rows(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    let host = gitpoulpi_core::domain::rewrite::HostProtection {
        kind: gitpoulpi_core::domain::rewrite::HostKind::GitLab,
        project: "northwind/billing".into(),
        web_base: "https://gitlab.example.test".into(),
        patterns: vec!["main".into()],
        asked: true,
        unknown: None,
    };
    view(cx, &ws).update(cx, |v, cx| {
        v.set_host(
            Some(gitpoulpi_desktop::hosting::state::HostWish {
                base: host,
                ask: None,
            }),
            cx,
        )
    });
    cx.run_until_parked();
    assert!(
        bounds_of(cx, window, "rewrite-preview-btn").is_some(),
        "the workbench's buttons are drawn before"
    );
    press(cx, window, "alt-h");
    assert!(view(cx, &ws).read_with(cx, |v, _| v.howto_open()));
    let panel = bounds_of(cx, window, "rewrite-howto").expect("the how-to");
    let done = bounds_of(cx, window, "rewrite-howto-done").expect("the how-to's Close");
    assert!(done.origin.y < panel.origin.y + panel.size.height);
    assert!(
        bounds_of(cx, window, "rewrite-preview-btn").is_none(),
        "Preview is under the how-to"
    );
    assert!(
        bounds_of(cx, window, "rewrite-notice").is_none(),
        "the notice row is under the how-to"
    );
    click_on(cx, window, "rewrite-howto-done");
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.howto_open()));
    assert!(bounds_of(cx, window, "rewrite-preview-btn").is_some());
}

/// The Branches and tags page pins the protected branches to the bottom of the preview, as the terminal
/// UI's `paint_refs` (the refs that move fill the pane above, the protected block takes at most half of
/// it): a click on the page's tab shows the block's last row on the preview's last row, under the list of
/// the refs that move. Falsified: with the block right under the moving refs, it sits at the top (red).
#[gpui_kit::test]
fn the_protected_branches_are_pinned_to_the_bottom_of_the_refs_page(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = replace_one_with_uno(cx, &repo);
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        plan_state(cx, &ws) == PlanState::Current
    });
    assert!(
        !view(cx, &ws).read_with(cx, |v, _| v.protected().is_empty()),
        "the default branch is protected"
    );
    click_on(cx, window, "rewrite-tab-2");
    let body = bounds_of(cx, window, "rewrite-preview-body").expect("the preview's body");
    let block = bounds_of(cx, window, "rewrite-refs-protected").expect("the protected block");
    let moving = bounds_of(cx, window, "rewrite-refs-moving").expect("the moving refs");
    let px = f32::from;
    assert!(
        (px(body.bottom()) - px(block.bottom())).abs() < 2.0,
        "the block ends on the preview's last row: {block:?} in {body:?}"
    );
    assert!(
        px(block.top()) > px(body.top()) + px(body.size.height) / 3.0,
        "the block is pinned low, not under the moving refs: {block:?} in {body:?}"
    );
    assert!(
        px(moving.bottom()) <= px(block.top()) + 1.0,
        "{moving:?} {block:?}"
    );
    assert!(
        px(block.size.height) <= px(body.size.height) / 2.0 + 1.0,
        "at most half the pane"
    );
}
