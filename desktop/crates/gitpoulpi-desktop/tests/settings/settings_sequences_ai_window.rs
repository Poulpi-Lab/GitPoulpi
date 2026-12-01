//! "Edit with AI" and `Sequence: Create with AI...` of the Sequences page through the real window: a form
//! asks for the description (the context box off by default), "What is sent" comes before anything leaves
//! (Cancel sends nothing), the answer is shown as a proposal (a diff against the sequence in Edit mode)
//! and nothing is written before Accept; Reject writes nothing. A fake agent program stands in for the
//! model (the real subprocess path, no socket); the config is a temporary directory's.
//!
//! The AI state is process-wide: this binary holds one test.
#![cfg(feature = "ai")]

use crate::commit_ops_common;

use std::sync::Arc;

use commit_ops_common::*;
use gitpoulpi_app::settings::sequences::SeqButton;
use gitpoulpi_app::settings::{Action, Page};
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_desktop::ai;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::form_dialog;
use gitpoulpi_desktop::settings;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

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

fn wait_dialog(cx: &mut TestAppContext) {
    wait_until(cx, "a dialog", |cx| cx.update(|cx| dialogs::any_open(cx)));
}

fn dialog_text(cx: &mut TestAppContext) -> String {
    if let Some(sent) = cx.update(|cx| gitpoulpi_desktop::ai::sent_view::current(cx)) {
        return sent.read_with(cx, |v, _| {
            let lines: Vec<String> = v.lines().into_iter().map(|(t, _)| t).collect();
            format!("{}\n{}", v.title(), lines.join("\n"))
        });
    }
    cx.update(|cx| dialogs::current(cx))
        .unwrap()
        .read_with(cx, |v, _| {
            format!("{}\n{}", v.spec().title, v.spec().lines.join("\n"))
        })
}

fn fill_form(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str, context: bool) {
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

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

#[gpui_kit::test]
fn the_ai_proposes_a_sequence_and_nothing_is_written_before_accept(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    // First answer: a change to "ship"; the next ones are set by rewriting the agent below.
    let agent = Agent::new(
        r#"{"name":"Ship","id":"ship","steps":[{"run":"stage_all"},{"run":"push","pause":"always"}]}"#,
    );
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    let text = format!(
        "[ai]\nenabled = true\n\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '{}'\nargs = []\n\n[[sequences]]\nid = \"ship\"\nname = \"Ship\"\nscope = \"machine\"\n[[sequences.steps]]\nrun = \"stage_all\"\n",
        agent.script.display()
    );
    std::fs::write(std::path::Path::new(&dir).join("config.toml"), text).unwrap();
    let paths = ConfigPaths::for_dir(std::path::Path::new(&dir));
    let (window, _ws) = open(cx, repo.root(), std::path::Path::new(&dir));
    cx.run_until_parked();

    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Sequences), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let view = cx.update(|cx| settings::current(cx)).expect("Settings");
    let press = |cx: &mut TestAppContext, button| {
        cx.update_window(window, |_, w, cx| {
            view.update(cx, |v, cx| {
                v.select_list_item(0, cx);
                v.press_action(Action::Sequence(button), w, cx)
            })
        })
        .unwrap();
        cx.run_until_parked();
    };

    // ---- Edit with AI: an empty description is refused by the form and sends nothing.
    press(cx, SeqButton::EditWithAi);
    fill_form(cx, window, "", false);
    assert!(agent.prompts().is_empty());
    assert!(cx.update(|cx| form_dialog::current(cx).is_some()));

    // "What is sent" first: Cancel sends nothing and writes nothing.
    fill_form(cx, window, "ask before pushing", false);
    wait_dialog(cx);
    let shown = dialog_text(cx);
    assert!(shown.contains("ask before pushing"), "{shown}");
    assert!(!shown.contains("fake"), "no AI profile id without the box");
    answer(cx, window, 2);
    wait_until(cx, "the request to end", |_| !ai::running());
    assert!(agent.prompts().is_empty(), "Cancel sends nothing");

    // Send: the proposal is a diff against the sequence; nothing is written yet.
    press(cx, SeqButton::EditWithAi);
    fill_form(cx, window, "ask before pushing", false);
    wait_dialog(cx);
    answer(cx, window, 0);
    wait_until(cx, "the proposal", |cx| {
        !ai::running()
            && cx.update(|cx| dialogs::current(cx)).is_some_and(|d| {
                d.read_with(cx, |v, _| {
                    v.spec().lines.iter().any(|l| l.starts_with("+ "))
                })
            })
    });
    let shown = dialog_text(cx);
    assert!(shown.contains("+ 2."), "the added step is marked: {shown}");
    assert_eq!(agent.prompts().len(), 1);
    assert_eq!(
        config(&paths).sequences[0].steps.len(),
        1,
        "not written yet"
    );
    // Reject (the last answer) writes nothing.
    answer(cx, window, 2);
    assert_eq!(config(&paths).sequences[0].steps.len(), 1);

    // Accept writes it, as one edit of the page.
    press(cx, SeqButton::EditWithAi);
    fill_form(cx, window, "ask before pushing", false);
    wait_dialog(cx);
    answer(cx, window, 0);
    wait_until(cx, "the proposal", |cx| {
        !ai::running()
            && cx
                .update(|cx| dialogs::current(cx))
                .is_some_and(|d| d.read_with(cx, |v, _| v.spec().choices.len() == 3))
    });
    answer(cx, window, 0);
    let sequences = config(&paths).sequences;
    assert_eq!(sequences.len(), 1);
    assert_eq!(sequences[0].steps.len(), 2);
    assert_eq!(sequences[0].steps[1].run, "push");

    // ---- The palette row opens the page with the form; the context box adds the profile ids.
    run(cx, window, "palette.sequence_create_ai");
    fill_form(cx, window, "a second sequence", true);
    wait_dialog(cx);
    let shown = dialog_text(cx);
    assert!(
        shown.contains("fake"),
        "the box sends the AI profile ids: {shown}"
    );
    answer(cx, window, 2);
    wait_until(cx, "the request to end", |_| !ai::running());
    assert_eq!(agent.prompts().len(), 2, "the Cancel sent nothing more");
}
