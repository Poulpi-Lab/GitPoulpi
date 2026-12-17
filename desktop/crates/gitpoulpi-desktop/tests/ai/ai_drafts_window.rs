//! Headless tests of the AI drafts that land in the history tools: the AI split of the selected commit (the
//! plan is loaded into the split editor, nothing is split until the user applies it) and the rewrite workbench's
//! "Create Rules with AI" and "Write a script with AI" (one dialog each, "What is sent" first; the answer fills
//! the recipe or the script and is never previewed or applied). A fake agent program stands in for the model
//! (the real subprocess path, no socket); the config is a temporary directory's.
#![cfg(all(feature = "ai", feature = "history-rewrite"))]

use crate::commit_ops_common;

use std::sync::{Arc, Mutex, MutexGuard};

use commit_ops_common::*;
use gitpoulpi_core::domain::rewrite::RuleKind;
use gitpoulpi_desktop::ai;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::history::rewrite;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

/// The AI state is process-wide (the config, the running request): one test at a time.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// A fake local agent: prints `answer`, keeps each prompt it was given (`prompt.1`, ...).
struct Agent {
    dir: tempfile::TempDir,
    script: std::path::PathBuf,
}

impl Agent {
    fn new(answer: &str) -> Arc<Self> {
        let dir = tempfile::tempdir().unwrap();
        let script = gitpoulpi_testkit::fake_program::FakeProgram::new("agent")
            .answer(answer)
            .keep_prompts()
            .write(dir.path());
        Arc::new(Self { dir, script })
    }

    fn prompts(&self) -> Vec<String> {
        gitpoulpi_testkit::fake_program::kept_prompts(self.dir.path())
    }
}

/// AI on with the fake agent as its profile; "What is sent" is asked for every action.
fn config_with(agent: &Agent) {
    isolate_process_env();
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    let text = format!(
        "[ai]\nenabled = true\n\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '{}'\nargs = []\n",
        agent.script.display()
    );
    std::fs::write(std::path::Path::new(&dir).join("config.toml"), text).unwrap();
}

/// initial, "both files" (adds a.txt and b.txt), "other" (HEAD).
fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "b\n").unwrap();
    repo.git(&["add", "--", "a.txt", "b.txt"]);
    repo.git(&["commit", "-q", "-m", "both files"]);
    git_commit(&repo, "c.txt", "c\n", "other");
    repo
}

fn wait_dialog(cx: &mut TestAppContext) {
    wait_until(cx, "a dialog", |cx| cx.update(|cx| dialogs::any_open(cx)));
}

fn split_messages(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    let view = ws.read_with(cx, |ws, _| ws.split_view().cloned()).unwrap();
    cx.update(|cx| view.read(cx).messages(cx))
}

#[gpui_kit::test]
fn the_ai_split_loads_its_plan_into_the_editor_and_changes_nothing_by_itself(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let agent =
        Agent::new(r#"[{"message":"add a","pieces":["F1"]},{"message":"add b","pieces":["F2"]}]"#);
    config_with(&agent);
    let repo = repo();
    let head = oid_of_head(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    // No commit selected: refused, no request.
    run(cx, window, "palette.ai_split_selected_commit");
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
    assert!(agent.prompts().is_empty());

    select(cx, &ws, oid(&repo, "HEAD~1"));
    run(cx, window, "palette.ai_split_selected_commit");
    // "What is sent" comes first: Cancel sends nothing; the plain editor opens, as in the terminal UI, with
    // the reason in its note instead of a plan.
    wait_dialog(cx);
    answer(cx, window, 2);
    wait_until(cx, "the request to end", |_| !ai::running());
    assert!(agent.prompts().is_empty(), "Cancel sends nothing");
    wait_until(cx, "the plain editor", |cx| {
        ws.read_with(cx, |ws, _| ws.split_view().cloned())
            .is_some_and(|v| v.read_with(cx, |v, _| !v.is_loading()))
    });
    assert_eq!(split_messages(cx, &ws).len(), 2);
    assert!(!split_messages(cx, &ws).contains(&"add a".to_string()));
    press(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));

    run(cx, window, "palette.ai_split_selected_commit");
    wait_dialog(cx);
    answer(cx, window, 0);
    wait_until(cx, "the split editor", |cx| {
        ws.read_with(cx, |ws, _| ws.split_view().cloned())
            .is_some_and(|v| v.read_with(cx, |v, _| !v.is_loading()))
    });
    assert_eq!(split_messages(cx, &ws), ["add a", "add b"]);
    assert_eq!(agent.prompts().len(), 1);
    // The plan is a proposal: the history is as it was.
    assert_eq!(oid_of_head(&repo), head);
    // The user applies it (Ctrl+S), one undo entry takes it back.
    press(cx, window, "ctrl-s");
    wait_until(cx, "the split history", |_| subjects(&repo).len() == 4);
    assert_eq!(subjects(&repo), ["other", "add b", "add a", "initial"]);
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| oid_of_head(&repo) == head);
}

#[gpui_kit::test]
fn the_ai_split_off_does_nothing(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let agent = Agent::new("[]");
    isolate_process_env();
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    std::fs::write(
        std::path::Path::new(&dir).join("config.toml"),
        "[ai]\nenabled = false\n",
    )
    .unwrap();
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid(&repo, "HEAD~1"));
    run(cx, window, "palette.ai_split_selected_commit");
    assert!(
        notice(cx, &ws).contains("turned off"),
        "{}",
        notice(cx, &ws)
    );
    assert!(!ai::running());
    assert!(!ws.read_with(cx, |ws, _| ws.history_open()));
    assert!(agent.prompts().is_empty());
}

fn rules_dialog(cx: &mut TestAppContext) -> Entity<rewrite::rules_ai_dialog::RulesAiDialog> {
    wait_until(cx, "the rules dialog", |cx| {
        cx.update(|cx| rewrite::rules_ai_dialog::current(cx).is_some())
    });
    cx.update(|cx| rewrite::rules_ai_dialog::current(cx))
        .unwrap()
}

fn type_rules(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) {
    let dialog = rules_dialog(cx);
    let text = text.to_string();
    cx.update_window(window, |_, w, cx| {
        dialog.update(cx, |d, cx| d.set_text(&text, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    use crate::gesture_common::{centre, click_at};
    let at = centre(cx, window, sel);
    click_at(cx, window, at, gpui_kit::Modifiers::default());
}

/// One dialog, as the terminal UI's: the description, the boxes, the folded "What is sent" pane and Send /
/// Cancel; Send is its own privacy step (nothing leaves before it, no second dialog), and the answer is shown
/// in the same dialog.
#[gpui_kit::test]
fn the_rules_ai_dialog_shows_what_is_sent_then_fills_the_recipe_without_previewing(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let agent = Agent::new(
        r#"{"rules":[{"label":"Drop it","kind":{"type":"remove_paths","globs":["a.txt"]}}],"notes":["Tags move with them."]}"#,
    );
    config_with(&agent);
    let repo = repo();
    let head = oid_of_head(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_rules_ai");
    assert!(ws.read_with(cx, |ws, _| ws.history_open()));
    let view = ws
        .read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .expect("the workbench is open");

    // Nothing typed: Send says why and sends nothing.
    let dialog = rules_dialog(cx);
    assert!(crate::gesture_common::drawn(
        cx,
        window,
        "rules-ai-context-off"
    ));
    click(cx, window, "rules-ai-send");
    assert!(agent.prompts().is_empty());
    assert!(dialog.read_with(cx, |d, _| d.note().is_some_and(|n| n.1)));

    // The folded pane opens on a click and shows the request, without any author while the box is off.
    type_rules(cx, window, "remove a.txt from the history");
    click(cx, window, "rules-ai-sent-head");
    assert!(dialog.read_with(cx, |d, _| d.sent_open()));
    let pane = crate::gesture_common::size_of(cx, window, "rules-ai-sent");
    assert!(
        pane.height > gpui_kit::px(100.0),
        "the pane shows its lines: {pane:?}"
    );
    let shown = cx.update(|cx| {
        dialog
            .read(cx)
            .sent_lines(cx)
            .into_iter()
            .map(|l| l.0)
            .collect::<Vec<_>>()
            .join("\n")
    });
    assert!(shown.contains("remove a.txt from the history"), "{shown}");
    assert!(!shown.contains("poulpi"), "no author without the box");
    // Cancel: nothing leaves, nothing is added.
    click(cx, window, "rules-ai-cancel");
    assert!(cx.update(|cx| rewrite::rules_ai_dialog::current(cx).is_none()));
    assert!(agent.prompts().is_empty());
    assert_eq!(view.read_with(cx, |v, _| v.recipe().rules.len()), 0);

    // The workbench's button is the terminal UI's "✦ Create Rules with AI..." (falsified: the desktop's
    // own label had no sparkle); a click on it opens the dialog, and Send sends at once.
    assert!(
        crate::gesture_common::drawn(cx, window, "rewrite-ai-rules-spark"),
        "the button's sparkle"
    );
    click(cx, window, "rewrite-ai-rules");
    type_rules(cx, window, "remove a.txt from the history");
    click(cx, window, "rules-ai-send");
    wait_until(cx, "the proposed rule", |cx| {
        view.read_with(cx, |v, _| !v.recipe().rules.is_empty())
    });
    assert!(
        cx.update(|cx| dialogs::current(cx).is_none()),
        "no second dialog"
    );
    let kind = view.read_with(cx, |v, _| v.current_rule().map(|r| r.kind.clone()));
    assert!(
        matches!(kind, Some(RuleKind::RemovePaths { .. })),
        "{kind:?}"
    );
    assert_eq!(agent.prompts().len(), 1);
    // The same dialog says what went in and what the AI says; Close closes it.
    let dialog = rules_dialog(cx);
    wait_until(cx, "the result", |cx| {
        dialog.read_with(cx, |d, _| d.result().is_some())
    });
    let result = dialog.read_with(cx, |d, _| {
        d.result()
            .unwrap()
            .iter()
            .map(|l| l.0.clone())
            .collect::<Vec<_>>()
    });
    assert!(
        result.iter().any(|l| l == "Tags move with them."),
        "{result:?}"
    );
    click(cx, window, "rules-ai-close");
    assert!(cx.update(|cx| rewrite::rules_ai_dialog::current(cx).is_none()));
    // The AI only prepares: no preview ran, and the history is untouched.
    assert!(view.read_with(cx, |v, _| v.plan().is_none()));
    assert_eq!(oid_of_head(&repo), head);
}

#[gpui_kit::test]
fn the_rules_ai_is_refused_while_ai_is_off(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    isolate_process_env();
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    std::fs::write(
        std::path::Path::new(&dir).join("config.toml"),
        "[ai]\nenabled = false\n",
    )
    .unwrap();
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "git_prefix.rewrite_workbench");
    run(cx, window, "rewrite.ai_rules");
    assert!(cx.update(|cx| rewrite::rules_ai_dialog::current(cx).is_none()));
    let view = ws
        .read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .unwrap();
    assert!(view.read_with(cx, |v, _| v.notice().is_some_and(|n| n.error)));
}

fn script_dialog(cx: &mut TestAppContext) -> Entity<rewrite::script_ai_dialog::ScriptAiDialog> {
    wait_until(cx, "the script dialog", |cx| {
        cx.update(|cx| rewrite::script_ai_dialog::current(cx).is_some())
    });
    cx.update(|cx| rewrite::script_ai_dialog::current(cx))
        .unwrap()
}

fn type_keys(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input(text);
    v.run_until_parked();
}

/// One dialog, as the terminal UI's (`rewrite_view/script_ai.rs`): the request field, the sample box with what
/// "off" means, the folded "What is sent" pane and Send / Cancel; Send is its own privacy step (nothing leaves
/// before it, no second dialog), Enter in the field moves to Send, and the answer closes the dialog and fills
/// the script, never tested or previewed.
///
/// Falsified: with the old flow (a form, then a separate "What is sent" dialog) no script dialog opens.
#[gpui_kit::test]
fn the_script_ai_dialog_shows_what_is_sent_then_writes_the_script_without_testing_or_previewing(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let agent = Agent::new(
        "```lua\nfunction rewrite_commit(c, ctx)\n  return { message = c.message .. \"!\" }\nend\n```",
    );
    config_with(&agent);
    let repo = repo();
    let head = oid_of_head(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.rewrite_script_ai");
    assert!(ws.read_with(cx, |ws, _| ws.history_open()));
    let view = ws
        .read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .expect("the workbench is open");
    // A new Script rule is there, with the AI button on offer, and the dialog over it.
    assert!(view.read_with(cx, |v, _| v.script_ref().is_some() && v.script_ai_offered()));
    let dialog = script_dialog(cx);
    assert!(crate::gesture_common::drawn(
        cx,
        window,
        "script-ai-sample-off"
    ));

    // Nothing typed: Send says why and sends nothing.
    click(cx, window, "script-ai-send");
    assert!(agent.prompts().is_empty());
    assert!(dialog.read_with(cx, |d, _| d.note().is_some_and(|n| n.1)));

    // Typed into the field; the folded pane opens on a click and shows the request, without any author
    // while the sample box is off.
    click(cx, window, "script-ai-text");
    type_keys(cx, window, "add an exclamation mark");
    assert_eq!(
        dialog.read_with(cx, |d, cx| d.text(cx)),
        "add an exclamation mark"
    );
    click(cx, window, "script-ai-sent-head");
    assert!(dialog.read_with(cx, |d, _| d.sent_open()));
    let shown = cx.update(|cx| {
        dialog
            .read(cx)
            .sent_lines(cx)
            .into_iter()
            .map(|l| l.0)
            .collect::<Vec<_>>()
            .join("\n")
    });
    assert!(shown.contains("add an exclamation mark"), "{shown}");
    assert!(!shown.contains("poulpi"), "no author without the box");
    // Cancel: nothing leaves, the script is the starter.
    click(cx, window, "script-ai-cancel");
    assert!(cx.update(|cx| rewrite::script_ai_dialog::current(cx).is_none()));
    assert!(agent.prompts().is_empty());
    assert!(!view.read_with(cx, |v, _| v.ai_mark_visible()));

    // The editor's "Write with AI..." button opens it again; Enter in the field moves to Send, Enter sends.
    click(cx, window, "rewrite-script-ai");
    let dialog = script_dialog(cx);
    type_keys(cx, window, "add an exclamation mark");
    press(cx, window, "enter");
    assert!(dialog.read_with(cx, |d, _| d.send_focused()));
    assert!(
        cx.update_window(window, |_, w, cx| dialog.read(cx).field_focused(w, cx))
            .unwrap(),
        "the dialog is still open, its field still has the keyboard"
    );
    assert!(
        agent.prompts().is_empty(),
        "Enter in the field does not send"
    );
    press(cx, window, "enter");
    wait_until(cx, "the written script", |cx| {
        view.read_with(cx, |v, _| v.ai_mark_visible())
    });
    assert!(cx.update(|cx| rewrite::script_ai_dialog::current(cx).is_none()));
    assert!(
        cx.update(|cx| dialogs::current(cx).is_none()),
        "no second dialog"
    );
    assert_eq!(agent.prompts().len(), 1);
    let text = view.read_with(cx, |v, _| match &v.script_ref().unwrap().source {
        gitpoulpi_core::domain::rewrite::ScriptSource::Inline { text } => text.clone(),
        _ => String::new(),
    });
    assert!(text.contains("c.message .. \"!\""), "{text}");
    // The AI only writes: no preview ran, no test, and the history is untouched.
    assert!(view.read_with(cx, |v, _| v.plan().is_none() && v.test_lines().is_empty()));
    assert_eq!(oid_of_head(&repo), head);
}

/// The rules dialog is resizable (the shared dialog frame, as the terminal UI's `Win::resizable`): a real
/// drag on its bottom right corner grows the "What is sent" pane by what the dialog was given.
#[gpui_kit::test]
fn the_rules_ai_dialog_resizes_by_its_corner_and_the_sent_pane_follows(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, drag};
    use gpui_kit::{px, Point};
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let agent = Agent::new(r#"{"rules":[],"notes":[]}"#);
    config_with(&agent);
    let repo = repo();
    let (window, _ws) = open_log(cx, &repo, 3);
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
        v.run_until_parked();
    }
    run(cx, window, "palette.rewrite_rules_ai");
    let _dialog = rules_dialog(cx);
    click(cx, window, "rules-ai-sent-head");
    let (s0, p0) = (
        bounds(cx, window, "dialog-0"),
        bounds(cx, window, "rules-ai-sent"),
    );
    let corner = bounds(cx, window, "dialog-grip-bottom-right-rewrite_rules_ai").center();
    drag(
        cx,
        window,
        corner,
        Point::new(corner.x + px(80.0), corner.y + px(120.0)),
    );
    let (s1, p1) = (
        bounds(cx, window, "dialog-0"),
        bounds(cx, window, "rules-ai-sent"),
    );
    assert!(
        (s1.size.height - s0.size.height - px(120.0)).abs() <= px(3.0),
        "the dialog grew: {s0:?} -> {s1:?}"
    );
    assert!(
        p1.size.height - p0.size.height >= px(117.0) && p1.bottom() <= s1.bottom(),
        "the pane took it, inside the dialog: {p0:?} -> {p1:?} in {s1:?}"
    );
}
