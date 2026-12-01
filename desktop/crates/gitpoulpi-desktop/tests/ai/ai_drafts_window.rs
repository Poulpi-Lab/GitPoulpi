//! Headless tests of the AI drafts that land in the history tools: the AI split of the selected commit (the
//! plan is loaded into the split editor, nothing is split until the user applies it) and the rewrite workbench's
//! "Create Rules with AI" (a form, "What is sent" first, the proposal fills the recipe and is never previewed
//! or applied). A fake agent program stands in for the model (the real subprocess path, no socket); the config
//! is a temporary directory's.
#![cfg(all(feature = "ai", feature = "history-rewrite"))]

use crate::commit_ops_common;

use std::sync::{Arc, Mutex, MutexGuard};

use commit_ops_common::*;
use gitpoulpi_core::domain::rewrite::RuleKind;
use gitpoulpi_desktop::ai;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::form_dialog;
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
        let script = dir.path().join("agent.sh");
        let mut body = String::from(
            "#!/bin/sh\nd=$(dirname \"$0\")\nn=$(( $(ls \"$d\" | grep -c '^prompt\\.') + 1 ))\ncat > \"$d/prompt.$n\"\n",
        );
        for line in answer.lines() {
            body.push_str(&format!(
                "printf '%s\\n' '{}'\n",
                line.replace('\'', "'\\''")
            ));
        }
        std::fs::write(&script, body).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        Arc::new(Self { dir, script })
    }

    fn prompts(&self) -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(t) =
            std::fs::read_to_string(self.dir.path().join(format!("prompt.{}", out.len() + 1)))
        {
            out.push(t);
        }
        out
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
    wait_until(cx, "a dialog", |cx| {
        cx.update(|cx| dialogs::current(cx).is_some())
    });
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

fn open_form_text(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str, context: bool) {
    wait_until(cx, "the form", |cx| {
        cx.update(|cx| form_dialog::current(cx).is_some())
    });
    let form = cx.update(|cx| form_dialog::current(cx)).unwrap();
    let text = text.to_string();
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| {
            f.set_text(0, &text, w, cx);
            f.set_check(1, context, cx);
            f.submit(w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_rules_ai_asks_what_is_sent_then_fills_the_recipe_without_previewing(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let agent = Agent::new(
        r#"{"rules":[{"label":"Drop it","kind":{"type":"remove_paths","globs":["a.txt"]}}]}"#,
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

    // An empty description is refused by the form and sends nothing.
    open_form_text(cx, window, "", false);
    assert!(agent.prompts().is_empty());
    assert!(cx.update(|cx| form_dialog::current(cx).is_some()));

    // The description goes, the context box off: "What is sent" shows the request without any author or ref.
    open_form_text(cx, window, "remove a.txt from the history", false);
    wait_dialog(cx);
    let shown = cx
        .update(|cx| dialogs::current(cx))
        .unwrap()
        .read_with(cx, |v, _| v.spec().lines.join("\n"));
    assert!(shown.contains("remove a.txt from the history"), "{shown}");
    assert!(!shown.contains("poulpi"), "no author without the box");
    // Cancel: nothing leaves, nothing is added.
    answer(cx, window, 1);
    assert!(agent.prompts().is_empty());
    assert_eq!(view.read_with(cx, |v, _| v.recipe().rules.len()), 0);

    run(cx, window, "rewrite.ai_rules");
    open_form_text(cx, window, "remove a.txt from the history", false);
    wait_dialog(cx);
    answer(cx, window, 0);
    wait_until(cx, "the proposed rule", |cx| {
        view.read_with(cx, |v, _| !v.recipe().rules.is_empty())
    });
    let kind = view.read_with(cx, |v, _| v.current_rule().map(|r| r.kind.clone()));
    assert!(
        matches!(kind, Some(RuleKind::RemovePaths { .. })),
        "{kind:?}"
    );
    assert_eq!(agent.prompts().len(), 1);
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
    assert!(cx.update(|cx| form_dialog::current(cx).is_none()));
    let view = ws
        .read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .unwrap();
    assert!(view.read_with(cx, |v, _| v.notice().is_some_and(|n| n.error)));
}

fn open_script_form(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str, sample: bool) {
    wait_until(cx, "the form", |cx| {
        cx.update(|cx| form_dialog::current(cx).is_some())
    });
    let form = cx.update(|cx| form_dialog::current(cx)).unwrap();
    let text = text.to_string();
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| {
            f.set_text(0, &text, w, cx);
            f.set_check(1, sample, cx);
            f.submit(w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_script_ai_asks_what_is_sent_then_writes_the_script_without_testing_or_previewing(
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
    // A new Script rule is there, with the AI button on offer.
    assert!(view.read_with(cx, |v, _| v.script_ref().is_some() && v.script_ai_offered()));

    // The description goes, the sample box off: "What is sent" shows the request and no author.
    open_script_form(cx, window, "add an exclamation mark", false);
    wait_dialog(cx);
    let shown = cx
        .update(|cx| dialogs::current(cx))
        .unwrap()
        .read_with(cx, |v, _| v.spec().lines.join("\n"));
    assert!(shown.contains("add an exclamation mark"), "{shown}");
    assert!(!shown.contains("poulpi"), "no author without the box");
    // Cancel: nothing leaves, the script is the starter.
    answer(cx, window, 1);
    assert!(agent.prompts().is_empty());
    assert!(!view.read_with(cx, |v, _| v.ai_mark_visible()));

    cx.update_window(window, |_, w, cx| {
        view.update(cx, |v, cx| v.open_ai_script(w, cx))
    })
    .unwrap();
    open_script_form(cx, window, "add an exclamation mark", false);
    wait_dialog(cx);
    answer(cx, window, 0);
    wait_until(cx, "the written script", |cx| {
        view.read_with(cx, |v, _| v.ai_mark_visible())
    });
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
