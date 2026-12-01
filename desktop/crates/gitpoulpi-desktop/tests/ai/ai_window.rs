//! Headless tests of the AI commands on the real main window: AI off hides everything, a commit message
//! and an explanation are drafted off the UI thread and applied by the window that asked, "What is sent"
//! shows the real prompt and Cancel sends nothing, the limit question, Escape / cancel leaves nothing, the
//! composer creates ONE undo entry, a conflict suggestion lands in the merge Output, and the stash form
//! takes a drafted name. A fake client (the `ai::set_test_client` seam) stands in for the model, a fake agent
//! program where the real subprocess path or "What is sent" is the point; the config is a temporary
//! directory's. Nothing here opens a socket.
#![cfg(feature = "ai")]

use crate::commit_ops_common;

use std::sync::{Arc, Mutex, MutexGuard};

use commit_ops_common::*;
use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::ai;
use gitpoulpi_desktop::app::{BannerButton, Workspace};
use gitpoulpi_desktop::commands;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

/// The AI state is process-wide (the config, the running request, the client): one test at a time.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// What stands in for the model. Most tests use the client seam (`ai::set_test_client`): the request runs
/// over a fake `AiClient` with no process and no socket (the seam skips the privacy pipeline, so it cannot
/// show "What is sent"). The tests of that question, and the cancel of a hanging agent, use a fake local
/// agent program (a script) instead: the real subprocess path, with the prompts it was given on stdin kept
/// (`prompt.1`, `prompt.2`, ...). [`use_client`] adds the profile that runs it to `config.toml`.
struct Fake {
    answer: String,
    /// `(system, user)` of each request the client was asked.
    seen: Mutex<Vec<(String, String)>>,
    agent: Option<Agent>,
}

struct Agent {
    dir: tempfile::TempDir,
    script: std::path::PathBuf,
}

#[async_trait::async_trait]
impl gitpoulpi_ai::AiClient for Fake {
    async fn complete(&self, system: &str, user: &str) -> gitpoulpi_ai::Result<String> {
        self.seen
            .lock()
            .unwrap()
            .push((system.to_string(), user.to_string()));
        Ok(self.answer.clone())
    }
}

impl Fake {
    /// Answers every request with `answer` over the client seam.
    fn new(answer: &str) -> Arc<Self> {
        Arc::new(Self {
            answer: answer.to_string(),
            seen: Mutex::default(),
            agent: None,
        })
    }

    /// The same answer from a fake agent program (or never, with `hang`).
    fn make_agent(answer: &str, hang: bool) -> Arc<Self> {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("agent.sh");
        let mut body = String::from(
            "#!/bin/sh\nd=$(dirname \"$0\")\nn=$(( $(ls \"$d\" | grep -c '^prompt\\.') + 1 ))\ncat > \"$d/prompt.$n\"\n",
        );
        if hang {
            body.push_str("sleep 600\n");
        }
        for line in answer.lines() {
            body.push_str(&format!(
                "printf '%s\\n' '{}'\n",
                line.replace('\'', "'\\''")
            ));
        }
        std::fs::write(&script, body).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        Arc::new(Self {
            answer: String::new(),
            seen: Mutex::default(),
            agent: Some(Agent { dir, script }),
        })
    }

    fn agent(answer: &str) -> Arc<Self> {
        Self::make_agent(answer, false)
    }

    fn hanging() -> Arc<Self> {
        Self::make_agent("", true)
    }

    /// The requests it was asked, oldest first: (system text, request). A fake agent gets both as one input,
    /// so its system part is empty.
    fn calls(&self) -> Vec<(String, String)> {
        let Some(agent) = &self.agent else {
            return self.seen.lock().unwrap().clone();
        };
        let mut n = 1;
        let mut out = Vec::new();
        while let Ok(text) = std::fs::read_to_string(agent.dir.path().join(format!("prompt.{n}"))) {
            out.push((String::new(), text));
            n += 1;
        }
        out
    }
}

/// Writes `config.toml` of the isolated config directory.
fn config(toml: &str) {
    ai::set_test_client(None);
    isolate_process_env();
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    std::fs::write(std::path::Path::new(&dir).join("config.toml"), toml).unwrap();
}

/// AI on, with the "What is sent" question off for the named actions.
fn config_on(no_preview: &[&str]) {
    let mut text = String::from("[ai]\nenabled = true\n[ai.sent_preview]\n");
    for key in no_preview {
        text.push_str(&format!("{key} = false\n"));
    }
    config(&text);
}

/// Adds the fake as the AI profile to the config the test wrote: its agent program, or (client seam) a
/// profile that is never started because the client answers instead.
fn use_client(fake: &Arc<Fake>) {
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    let path = std::path::Path::new(&dir).join("config.toml");
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    let command = match &fake.agent {
        Some(agent) => agent.script.display().to_string(),
        None => "/bin/true".to_string(),
    };
    text.push_str(&format!(
        "\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '{command}'\nargs = []\n",
    ));
    std::fs::write(path, text).unwrap();
    let client: Option<Arc<dyn gitpoulpi_ai::AiClient>> =
        fake.agent.is_none().then(|| fake.clone() as _);
    ai::set_test_client(client);
}

/// a.txt and b.txt edited, n.txt new and untracked.
fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\ntwo\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "one\nTWO\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "b changed\n").unwrap();
    std::fs::write(repo.root().join("n.txt"), "new\n").unwrap();
    repo
}

fn summary(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx))
}

fn lines_of_open_dialog(cx: &mut TestAppContext) -> Vec<String> {
    let view = cx.update(|cx| dialogs::current(cx)).expect("a dialog");
    view.read_with(cx, |v, _| v.spec().lines.clone())
}

fn wait_idle(cx: &mut TestAppContext) {
    wait_until(cx, "the request to end", |_| !ai::running());
}

fn palette_has_ai(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| {
        let ctx = commands::context::window_state(w, cx).palette_context();
        commands::palette::rows("AI:", ctx)
            .iter()
            .any(|r| r.label.contains("AI:"))
    })
    .unwrap()
}

#[gpui_kit::test]
fn with_ai_off_nothing_shows_and_nothing_runs(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config("[ai]\nenabled = false\n");
    let fake = Fake::new("feat: x");
    use_client(&fake);
    let repo = dirty();
    let (window, ws) = open_log(cx, &repo, 3);
    assert!(
        !palette_has_ai(cx, window),
        "the palette hides every AI row"
    );
    run(cx, window, "palette.ai_generate_commit_message");
    assert!(
        notice(cx, &ws).contains("turned off"),
        "{}",
        notice(cx, &ws)
    );
    assert!(!ai::running());
    assert!(fake.calls().is_empty());
    assert_eq!(summary(cx, &ws), "");
    // Turned on, the same rows appear.
    config_on(&[]);
    assert!(palette_has_ai(cx, window));
}

#[gpui_kit::test]
fn a_commit_message_is_drafted_off_the_ui_thread_and_the_window_takes_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_message"]);
    let fake = Fake::new("feat: add things\n\nA longer body.");
    use_client(&fake);
    let repo = dirty();
    let head = subjects(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_generate_commit_message");
    wait_until(cx, "the drafted message", |cx| {
        summary(cx, &ws) == "feat: add things"
    });
    let description = ws.read_with(cx, |ws, cx| ws.right.read(cx).description_text(cx));
    assert_eq!(description, "A longer body.");
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].1.contains("b changed"), "the diff is sent");
    // Drafting never touches the repository.
    assert_eq!(subjects(&repo), head);
    assert!(!ai::running());
}

#[gpui_kit::test]
fn what_is_sent_shows_the_real_prompt_and_cancel_sends_nothing(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&[]);
    let fake = Fake::agent("fix: shown first");
    use_client(&fake);
    let repo = dirty();
    let (window, ws) = open_log(cx, &repo, 3);

    // Cancel (the third answer): nothing leaves, nothing is applied.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_question(cx);
    answer(cx, window, 2);
    wait_idle(cx);
    assert!(fake.calls().is_empty(), "Cancel sends nothing");
    assert_eq!(summary(cx, &ws), "");
    assert!(notice(cx, &ws).contains("canceled"), "{}", notice(cx, &ws));

    // Send: the dialog showed the very text the client then received, and the diff is in it.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_question(cx);
    let shown = lines_of_open_dialog(cx).join("\n");
    assert!(shown.contains("b changed"), "the diff is on screen");
    answer(cx, window, 0);
    wait_until(cx, "the drafted message", |cx| {
        summary(cx, &ws) == "fix: shown first"
    });
    let (system, user) = fake.calls().remove(0);
    for line in system
        .lines()
        .chain(user.lines())
        .filter(|l| !l.trim().is_empty())
    {
        assert!(shown.contains(line.trim_end()), "not shown: {line}");
    }

    // "Don't show again" writes the setting and still sends.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_question(cx);
    answer(cx, window, 1);
    wait_idle(cx);
    assert_eq!(fake.calls().len(), 2);
    let file = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    let text = std::fs::read_to_string(std::path::Path::new(&file).join("config.toml")).unwrap();
    assert!(text.contains("commit_message = false"), "{text}");
}

fn wait_question(cx: &mut TestAppContext) {
    wait_until(cx, "a question", |cx| {
        cx.update(|cx| dialogs::current(cx).is_some())
    });
}

#[gpui_kit::test]
fn cancel_leaves_nothing_and_the_request_ends(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_message"]);
    let fake = Fake::hanging();
    use_client(&fake);
    let repo = dirty();
    let head = subjects(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_generate_commit_message");
    wait_until(cx, "the request to run", |_| ai::running());
    // A second request is refused while one runs.
    run(cx, window, "palette.ai_generate_commit_message");
    assert!(
        notice(cx, &ws).contains("already running"),
        "{}",
        notice(cx, &ws)
    );
    assert!(ai::cancel());
    wait_idle(cx);
    cx.run_until_parked();
    assert_eq!(summary(cx, &ws), "", "no half answer");
    assert_eq!(subjects(&repo), head);
    assert!(notice(cx, &ws).contains("canceled"), "{}", notice(cx, &ws));
    assert!(!ai::cancel(), "nothing left to cancel");
}

#[gpui_kit::test]
fn an_explanation_opens_in_a_popup_that_copies(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["explain_changes"]);
    let fake = Fake::new("It edits two files and adds one.");
    use_client(&fake);
    let repo = dirty();
    let (window, _ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_explain_wip");
    wait_question(cx);
    assert!(lines_of_open_dialog(cx)
        .join("\n")
        .contains("It edits two files and adds one."));
    assert!(fake.calls()[0].1.contains("b changed"));
    // The first answer copies the result.
    answer(cx, window, 0);
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("It edits two files and adds one."));
}

#[gpui_kit::test]
fn a_diff_over_the_limit_asks_and_send_truncated_cuts_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config(
        "[ai]\nenabled = true\n[ai.sent_preview]\ncommit_message = false\n[ai.limits]\ndiff_bytes = 1000\n",
    );
    let fake = Fake::new("chore: big");
    use_client(&fake);
    let repo = dirty();
    let big: String = (0..400).map(|i| format!("line {i}\n")).collect::<String>() + "LASTLINE\n";
    std::fs::write(repo.root().join("b.txt"), big).unwrap();
    let (window, ws) = open_log(cx, &repo, 3);

    // Cancel (the last answer): nothing is sent.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_question(cx);
    let shown = lines_of_open_dialog(cx).join("\n");
    assert!(shown.contains("ai.limits.diff_bytes"), "{shown}");
    answer(cx, window, 3);
    wait_idle(cx);
    assert!(fake.calls().is_empty());

    // Send truncated: the end of the diff is left out.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_question(cx);
    answer(cx, window, 1);
    wait_until(cx, "the answer", |cx| summary(cx, &ws) == "chore: big");
    assert!(!fake.calls()[0].1.contains("LASTLINE"));

    // Send all: everything goes.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_question(cx);
    answer(cx, window, 0);
    wait_idle(cx);
    assert!(fake.calls()[1].1.contains("LASTLINE"));
}

#[gpui_kit::test]
fn the_composer_creates_the_planned_commits_as_one_undo_entry(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_composer"]);
    let plan = r#"[{"message":"feat: edit a","files":["a.txt"]},{"message":"feat: b and n","files":["b.txt","n.txt"]}]"#;
    let fake = Fake::new(plan);
    use_client(&fake);
    let repo = dirty();
    let before = subjects(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_compose_commits");
    wait_until(cx, "the plan review", |cx| {
        cx.update(|cx| ai::compose::current(cx).is_some())
    });
    // Nothing changed yet; the key of the review creates.
    assert_eq!(subjects(&repo), before);
    run(cx, window, "compose.apply");
    wait_until(cx, "the commits", |_| {
        subjects(&repo).len() == before.len() + 2
    });
    let after = subjects(&repo);
    assert_eq!(&after[..2], ["feat: b and n", "feat: edit a"]);
    assert!(repo.git(&["status", "--porcelain"]).trim().is_empty());
    // One Undo takes both back.
    undo(cx, window, &ws);
    wait_until(cx, "the undo", |_| subjects(&repo) == before);
    assert!(repo.git(&["status", "--porcelain"]).contains("n.txt"));
}

#[gpui_kit::test]
fn a_dropped_commit_of_the_plan_stays_uncommitted(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_composer"]);
    let plan = r#"[{"message":"feat: a","files":["a.txt"]},{"message":"feat: rest","files":["b.txt","n.txt"]}]"#;
    let _fake = Fake::new(plan);
    use_client(&_fake);
    let repo = dirty();
    let before = subjects(&repo);
    let (window, _ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_compose_commits");
    wait_until(cx, "the plan review", |cx| {
        cx.update(|cx| ai::compose::current(cx).is_some())
    });
    let view = cx.update(|cx| ai::compose::current(cx)).unwrap();
    view.update(cx, |v, cx| v.toggle_drop(1, cx));
    run(cx, window, "compose.apply");
    wait_until(cx, "the commit", |_| {
        subjects(&repo).len() == before.len() + 1
    });
    assert_eq!(subjects(&repo)[0], "feat: a");
    let status = repo.git(&["status", "--porcelain"]);
    assert!(
        status.contains("b.txt") && status.contains("n.txt"),
        "{status}"
    );
}

#[gpui_kit::test]
fn the_stash_form_takes_a_drafted_name_and_stashes_with_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["stash_message"]);
    let _fake = Fake::new("wip: half done");
    use_client(&_fake);
    let repo = dirty();
    let (window, _ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_generate_stash_message");
    wait_until(cx, "the drafted name", |cx| {
        cx.update(|cx| {
            gitpoulpi_desktop::form_dialog::current(cx).is_some_and(|f| {
                f.read(cx)
                    .values(cx)
                    .texts
                    .first()
                    .is_some_and(|t| t == "wip: half done")
            })
        })
    });
}

fn conflicting_merge() -> FixtureRepo {
    isolate_process_env();
    let base = "fn one() {}\nfn two() {}\nfn three() {}\n";
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("app.rs", base, "add app")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(
        &repo,
        "app.rs",
        &base.replace("two()", "two_side()"),
        "side",
    );
    repo.git(&["checkout", "-q", &main]);
    git_commit(
        &repo,
        "app.rs",
        &base.replace("two()", "two_main()"),
        "main",
    );
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

#[gpui_kit::test]
fn a_conflict_suggestion_lands_in_the_merge_output_as_one_undo_step(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["conflict_resolve"]);
    let fake = Fake::new("```\nfn two_both() {}\n```");
    use_client(&fake);
    let repo = conflicting_merge();
    let (window, ws) = open_log(cx, &repo, 3);
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.banner_click(BannerButton::Resolve, w, cx))
    })
    .unwrap();
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    let panel = ws.read_with(cx, |ws, _| ws.merge_view().cloned()).unwrap();
    run(cx, window, "merge.ai_suggest");
    wait_until(cx, "the suggestion", |cx| {
        panel.read_with(cx, |p, _| p.output_text().contains("fn two_both() {}"))
    });
    assert!(
        fake.calls()[0].1.contains("two_main"),
        "the conflict is sent"
    );
    assert!(panel.read_with(cx, |p, _| p.note().is_some()));
    // The view's own undo takes the suggestion back in one step.
    run(cx, window, "merge.undo");
    assert!(!panel.read_with(cx, |p, _| p.output_text().contains("fn two_both() {}")));
}
