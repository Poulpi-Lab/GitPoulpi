//! Headless tests of the Script rule's editor overlay, the terminal UI's "Lua script" panel
//! (`crates/gitpoulpi-tui/src/rewrite_view/script.rs`): it opens over the workbench when a Script rule is added,
//! typing goes into the rule, Tab walks its parts, F5 tests and the table lists what would change, Esc, the
//! cross and a press outside close it, a press on the script's line in the detail pane opens it again, Load
//! and Save stay inside the repository, a missing parameter says so in its field and blocks the test, Esc in
//! a parameter puts its value back, a failing script names the commit, an edit marks the table out of date.
//! Every step is a real key or press through the window. Fixture repository, temporary config; no network.

#![cfg(all(feature = "history-rewrite", feature = "rewrite-scripts"))]

use crate::commit_ops_common::*;
use crate::gesture_common::{centre, click_at, drawn};
use gitpoulpi_desktop::history::rewrite::script_editor::ScriptFocus;
use gitpoulpi_desktop::history::rewrite::{CheckView, RewriteView};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, TestAppContext};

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
        .build()
}

fn view(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
) -> Entity<RewriteView> {
    ws.read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .expect("the workbench is open")
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = centre(cx, window, sel);
    click_at(cx, window, at, Modifiers::default());
}

fn script_text(cx: &mut TestAppContext, v: &Entity<RewriteView>) -> String {
    v.read_with(cx, |v, _| match v.current_rule().map(|r| &r.kind) {
        Some(gitpoulpi_core::domain::rewrite::RuleKind::Script(s)) => match &s.source {
            gitpoulpi_core::domain::rewrite::ScriptSource::Inline { text } => text.clone(),
            _ => String::new(),
        },
        _ => String::new(),
    })
}

fn focus(cx: &mut TestAppContext, v: &Entity<RewriteView>) -> Option<ScriptFocus> {
    v.read_with(cx, |v, _| v.script_editor_focus())
}

/// Selects all of the editor's text with the keyboard and types `text` in its place.
fn replace_text(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) {
    press(cx, window, "ctrl-a");
    press(cx, window, "backspace");
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            press(cx, window, "enter");
        }
        if !line.is_empty() {
            cx.simulate_input(window, line);
        }
    }
    cx.run_until_parked();
}

fn wait_check_ok(cx: &mut TestAppContext, v: &Entity<RewriteView>) {
    wait_until(cx, "the check", |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        v.read_with(cx, |v, _| matches!(v.check_view(), CheckView::Ok(_)))
    });
}

const UPPER: &str =
    "function rewrite_commit(c, ctx)\nreturn { message = string.upper(c.message) }\nend";

/// A button of the overlay that cannot act (Test on a blank script) is the terminal UI's disabled button: flat
/// on the disabled fill, not the normal button faded.
///
/// Falsified: with the faded look back (`opacity(0.5)` over the normal fill), the disabled fill is missing.
#[gpui_kit::test]
fn a_button_that_cannot_act_is_flat_on_the_disabled_fill(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    replace_text(cx, window, "");
    assert!(
        v.read_with(cx, |v, _| v.test_blocker().is_some()),
        "a blank script cannot be tested"
    );
    let skin = crate::gesture_common::window_skin(cx);
    let b = crate::gesture_common::bounds(cx, window, "rewrite-script-test");
    let colors: Vec<_> = crate::gesture_common::fills(cx, window)
        .into_iter()
        .filter(|p| {
            crate::gesture_common::within(&p.bounds, &b)
                && p.bounds.size.width >= b.size.width * 0.9
        })
        .map(|p| p.color)
        .collect();
    assert!(
        colors.contains(&skin.tb_disabled_bg),
        "Test sits on the disabled fill: {colors:?}"
    );
}

#[gpui_kit::test]
fn a_new_script_opens_the_overlay_typing_goes_in_and_tab_f5_and_esc_work(cx: &mut TestAppContext) {
    let repo = linear();
    let head = oid_of_head(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    // The overlay is over the workbench, the editor has the keys.
    assert!(drawn(cx, window, "rewrite-script-editor"));
    assert!(drawn(cx, window, "rewrite-script-test"));
    assert!(drawn(cx, window, "rewrite-script-load"));
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Editor));
    // The starter's parameter row.
    assert!(drawn(cx, window, "rewrite-script-param-0"));

    // Typing goes into the rule at every key.
    replace_text(cx, window, UPPER);
    assert_eq!(script_text(cx, &v), UPPER);
    wait_check_ok(cx, &v);
    // No parameter any more: Tab walks the editor, the file, the buttons, the test.
    press(cx, window, "tab");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Path));
    press(cx, window, "tab");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Load));
    press(cx, window, "right");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Save));
    press(cx, window, "shift-tab");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Load));

    // F5 tests: the table shows what would change, nothing is written.
    press(cx, window, "f5");
    wait_until(cx, "the result table", |cx| {
        v.read_with(cx, |v, _| !v.test_lines().is_empty())
    });
    assert!(drawn(cx, window, "rewrite-script-row-0"));
    assert_eq!(oid_of_head(&repo), head, "a test writes nothing");
    // A press on a row puts the keys in the table; Down moves its cursor.
    click(cx, window, "rewrite-script-row-0");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Results));

    // An edit keeps the table, out of date.
    click(cx, window, "rewrite-script-text");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Editor));
    cx.simulate_input(window, "-- x");
    let (status, _, _) = v.read_with(cx, |v, _| v.test_status());
    assert!(
        status
            .iter()
            .any(|l| l.contains(gitpoulpi_i18n::msg::rewrite_view::SCRIPT_TEST_STALE.get())),
        "{status:?}"
    );
    assert!(v.read_with(cx, |v, _| !v.test_lines().is_empty()));

    // Esc closes it; the rule stays, the detail pane shows its line and the check.
    press(cx, window, "escape");
    assert!(!v.read_with(cx, |v, _| v.script_editor_open()));
    assert!(!drawn(cx, window, "rewrite-script-editor"));
    assert_eq!(v.read_with(cx, |v, _| v.recipe().rules.len()), 1);
    assert!(drawn(cx, window, "rewrite-script-field"));
    assert!(drawn(cx, window, "rewrite-note-0"));

    // A press on the script's line opens it again; the cross and a press outside close it.
    click(cx, window, "rewrite-script-field");
    assert!(drawn(cx, window, "rewrite-script-editor"));
    click(cx, window, "rewrite-script-close");
    assert!(!v.read_with(cx, |v, _| v.script_editor_open()));
    click(cx, window, "rewrite-script-field");
    assert!(v.read_with(cx, |v, _| v.script_editor_open()));
    let panel = crate::gesture_common::bounds(cx, window, "rewrite-script-editor");
    let outside = gpui_kit::point(
        panel.origin.x + gpui_kit::px(4.0),
        panel.bottom() + gpui_kit::px(8.0),
    );
    click_at(cx, window, outside, Modifiers::default());
    assert!(!v.read_with(cx, |v, _| v.script_editor_open()));
}

#[gpui_kit::test]
fn load_and_save_stay_inside_the_repository(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    replace_text(cx, window, UPPER);
    // Save to the proposed file.
    click(cx, window, "rewrite-script-save");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Save));
    let saved = repo.root().join(".gitpoulpi/rewrite/script.lua");
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), UPPER);
    assert!(v
        .read_with(cx, |v, _| v.script_editor_note())
        .unwrap()
        .contains("script.lua"));
    // Another text, then Load (Enter on the button) brings the file back.
    click(cx, window, "rewrite-script-text");
    replace_text(cx, window, "-- other");
    press(cx, window, "tab");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Path));
    press(cx, window, "tab");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Load));
    press(cx, window, "enter");
    assert_eq!(script_text(cx, &v), UPPER);
    assert_eq!(
        v.read_with(cx, |v, cx| v.script_editor_text(cx)).unwrap(),
        UPPER,
        "the editor shows the loaded text"
    );
    // A path that leaves the repository is refused.
    click(cx, window, "rewrite-script-path");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Path));
    press(cx, window, "ctrl-a");
    cx.simulate_input(window, "../outside.lua");
    click(cx, window, "rewrite-script-save");
    assert_eq!(
        v.read_with(cx, |v, _| v.script_editor_note()).unwrap(),
        gitpoulpi_i18n::msg::rewrite_view::SCRIPT_PATH_BAD.get()
    );
    assert!(!repo.root().parent().unwrap().join("outside.lua").exists());
}

const WITH_PARAM: &str = "--! name: Rename\n--! param who: text \"Name to replace\"\nfunction rewrite_commit(c, ctx) end";

#[gpui_kit::test]
fn a_missing_parameter_says_so_blocks_the_test_and_esc_puts_a_value_back(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    replace_text(cx, window, WITH_PARAM);
    wait_check_ok(cx, &v);
    // The empty parameter says what is missing in its field; the test is flat and says why.
    assert!(drawn(cx, window, "rewrite-script-param-0"));
    let why = v.read_with(cx, |v, _| v.test_blocker()).unwrap();
    assert!(why.contains("who"), "{why}");
    click(cx, window, "rewrite-script-test");
    assert!(!v.read_with(cx, |v, _| v.test_running()), "nothing is sent");
    // Tab reaches the parameter, which takes the keys at once.
    click(cx, window, "rewrite-script-text");
    press(cx, window, "tab");
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Param(0)));
    cx.simulate_input(window, "alex");
    cx.run_until_parked();
    assert!(v.read_with(cx, |v, _| v.test_blocker().is_none()));
    // Esc puts the value it had back and keeps the keys on the row; a second Esc closes.
    press(cx, window, "escape");
    assert!(v.read_with(cx, |v, _| v.script_editor_open()));
    assert_eq!(focus(cx, &v), Some(ScriptFocus::Param(0)));
    assert!(v.read_with(cx, |v, _| v.test_blocker().is_some()));
    press(cx, window, "escape");
    assert!(!v.read_with(cx, |v, _| v.script_editor_open()));
}

#[gpui_kit::test]
fn a_script_that_fails_names_the_commit_and_the_reason(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    replace_text(
        cx,
        window,
        "function rewrite_commit(c, ctx)\nlocal x = nil\nreturn { message = x.y }\nend",
    );
    wait_check_ok(cx, &v);
    click(cx, window, "rewrite-script-test");
    wait_until(cx, "the failure", |cx| {
        v.read_with(cx, |v, _| !v.test_running())
    });
    let (lines, bad, _) = v.read_with(cx, |v, _| v.test_status());
    assert!(bad, "{lines:?}");
    assert!(
        lines[0].starts_with("Failed on commit "),
        "the commit on its own line: {lines:?}"
    );
    assert!(lines.len() >= 2, "then why: {lines:?}");
}

#[gpui_kit::test]
fn the_detail_cursor_walks_the_fields_and_enter_on_the_script_opens_its_editor(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rule_script");
    let v = view(cx, &ws);
    press(cx, window, "escape");
    assert!(!v.read_with(cx, |v, _| v.script_editor_open()));
    // The new rule's settings have the keys: the first field is drawn under the cursor.
    assert_eq!(v.read_with(cx, |v, _| v.detail_cursor()), 0);
    assert!(drawn(cx, window, "rewrite-field-row-0"));
    // Down walks to the script's line (Language, Script from, Script); Up comes back; Enter opens it.
    press(cx, window, "down");
    press(cx, window, "down");
    assert_eq!(v.read_with(cx, |v, _| v.detail_cursor()), 2);
    press(cx, window, "up");
    assert_eq!(v.read_with(cx, |v, _| v.detail_cursor()), 1);
    // "Script from" (two values) is a dropdown, as the terminal UI's: Enter opens its list, Esc closes it.
    assert!(drawn(cx, window, "rewrite-dropdown-1"));
    press(cx, window, "enter");
    assert!(drawn(cx, window, "rewrite-dropdown-1-1"));
    press(cx, window, "escape");
    assert!(!drawn(cx, window, "rewrite-dropdown-1-1"));
    press(cx, window, "j");
    press(cx, window, "enter");
    assert!(v.read_with(cx, |v, _| v.script_editor_open()));
    press(cx, window, "escape");
    assert!(!v.read_with(cx, |v, _| v.script_editor_open()));
    // A press on a row's label puts the cursor there.
    let at = crate::gesture_common::left_of(cx, window, "rewrite-field-row-0", 12.0);
    click_at(cx, window, at, Modifiers::default());
    assert_eq!(v.read_with(cx, |v, _| v.detail_cursor()), 0);
}
