//! The steps a run executes through the shared sequence code (`gitpoulpi_link::sequence_exec`): a
//! commit step's `message` template, a push with the step's `remote`, a silent worktree from a `name`
//! template, and the terminal, the Open in entry and the AI agent on the run's folder, which honour the
//! user's `ui.terminal_launch` template. Every launcher is a fake program of a temp dir that records its
//! arguments; nothing real opens, no socket is used, the AI is a fake agent that never runs.
//!
//! The keymap and the run slot are process-wide: this binary holds one test.

use crate::commit_ops_common;

use std::path::Path;
use std::time::{Duration, Instant};

use commit_ops_common::*;
use gitpoulpi_app::palette::sequences::SeqOp;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_desktop::commands::{self, Command};
use gitpoulpi_desktop::sequence_run;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

fn script(dir: &Path, name: &str, log: &Path) -> String {
    gitpoulpi_testkit::fake_program::FakeProgram::new(name)
        .log_args(log, name)
        .write(dir)
        .display()
        .to_string()
}

fn config(dir: &Path, log: &Path) -> String {
    let term = script(dir, "term", log);
    let editor = script(dir, "editor", log);
    let agent = script(dir, "agent", log);
    format!(
        r#"
[ui]
terminal_launch = "custom"
terminal_launch_command = '{term} here {{repo}}'

[[ui.open_in]]
label = "Marker"
command = '{editor} ${{cwd}}'

[ai]
enabled = true
default_profile = "fake"

[[ai.profiles]]
id = "fake"
name = "Fake agent"
kind = "local_agent"
command = '{agent}'
args = []

[[sequences]]
id = "msg"
name = "Message"
scope = "machine"
[[sequences.steps]]
run = "stage_all"
[[sequences.steps]]
run = "commit"
[sequences.steps.options]
message = "wip on ${{branch}}"

[[sequences]]
id = "pushit"
name = "Push it"
scope = "machine"
[[sequences.steps]]
run = "push"
pause = "never"
[sequences.steps.options]
remote = "origin"

[[sequences]]
id = "fetchit"
name = "Fetch it"
scope = "machine"
[[sequences.steps]]
run = "fetch"
[[sequences.steps]]
run = "stage_all"

[[sequences]]
id = "wt"
name = "Worktree"
scope = "machine"
[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "side-${{n}}"

[[sequences]]
id = "launch"
name = "Launch"
scope = "machine"
[[sequences.steps]]
run = "tab_dir_terminal"
[[sequences.steps]]
run = "tab_open_in"
[sequences.steps.options]
label = "Marker"
[[sequences.steps]]
run = "tab_open_agent_here"

[[sequences]]
id = "nolabel"
name = "No label"
scope = "machine"
[[sequences.steps]]
run = "tab_open_in"
[sequences.steps.options]
label = "Nope"
"#
    )
}

fn drive(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    what: &str,
    mut done: impl FnMut() -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            sequence_run::tick(w, cx);
        })
        .unwrap();
        if done() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {what}: {:?}",
            sequence_run::progress()
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn start(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) {
    let slot = gitpoulpi_app::sequences::slot_of(id).expect("the sequence has a slot");
    cx.update_window(window, |_, w, cx| {
        commands::run(
            Command::Palette(PaletteCommand::Sequence(SeqOp::Run(slot))),
            w,
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
}

fn run_to_end(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) {
    start(cx, window, id);
    assert!(sequence_run::active(), "{id} starts");
    drive(cx, window, "the run to end", || !sequence_run::visible());
}

fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\n", "add a")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "two\n").unwrap();
    repo
}

#[gpui_kit::test]
fn the_steps_use_the_shared_executor_and_the_users_terminal(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = dirty();
    // The isolated config dir of the process: the AI settings are read from the ambient one.
    let prefs = std::path::PathBuf::from(std::env::var("GITPOULPI_CONFIG_DIR").unwrap());
    let tools = tempfile::tempdir().unwrap();
    let log = tools.path().join("launches.log");
    std::fs::write(prefs.join("config.toml"), config(tools.path(), &log)).unwrap();
    let bare = tempfile::tempdir().unwrap();
    let bare_path = bare.path().display().to_string();
    repo.git(&["init", "--bare", "-q", &bare_path]);
    repo.git(&["remote", "add", "origin", &bare_path]);
    let (window, ws) = open(cx, repo.root(), &prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 2
    });
    let branch = repo
        .git(&["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();

    // ---- A commit step with a `message` template commits with the expanded message.
    run_to_end(cx, window, "msg");
    wait_until(cx, "the commit", |_| {
        subjects(&repo)[0] == format!("wip on {branch}")
    });

    // One run, one undo entry: the commit step carries the run's mark, so "Undo the run" takes back the
    // commit and the staging both. Then the run is made again for the steps below.
    wait_until(cx, "the run to be one journal sequence", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend()
                .with_link(|l| l.journal_state().sequence.is_some())
        })
    });
    run(cx, window, "palette.undo_sequence");
    wait_until(cx, "the undo of the run", |_| {
        subjects(&repo)[0] != format!("wip on {branch}")
            && repo
                .git(&["diff", "--cached", "--name-only"])
                .trim()
                .is_empty()
    });
    run_to_end(cx, window, "msg");
    wait_until(cx, "the commit again", |_| {
        subjects(&repo)[0] == format!("wip on {branch}")
    });

    // ---- A push step with a `remote` pushes without a chooser, under the run's ticket.
    run_to_end(cx, window, "pushit");
    wait_until(cx, "the push", |_| {
        let out = std::process::Command::new("git")
            .args(["-C", &bare_path, "log", "--format=%s", &branch])
            .output();
        out.is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout).starts_with(&format!("wip on {branch}"))
        })
    });

    // ---- A fetch step counts as started (the fetch is submitted before the step checks its ticket) and
    // the run goes on to the next step.
    std::fs::write(repo.root().join("b.txt"), "new\n").unwrap();
    start(cx, window, "fetchit");
    assert!(
        sequence_run::active(),
        "fetchit starts: {:?}",
        notice(cx, &ws)
    );
    drive(cx, window, "the fetch run to end", || {
        !sequence_run::visible() || sequence_run::strip().is_some_and(|s| s.failed)
    });
    assert!(
        !sequence_run::strip().is_some_and(|s| s.failed),
        "{:?}",
        sequence_run::strip().map(|s| s.text)
    );
    wait_until(cx, "the stage after the fetch", |_| {
        repo.git(&["diff", "--cached", "--name-only"])
            .contains("b.txt")
    });
    repo.git(&["commit", "-q", "-m", "add b"]);

    // ---- A worktree step that never pauses adds the worktree its `name` template names.
    run_to_end(cx, window, "wt");
    wait_until(cx, "the worktree", |_| {
        repo.git(&["worktree", "list"]).contains("side-1")
    });

    // ---- The terminal, the Open in entry and the agent: the user's template and entries.
    run_to_end(cx, window, "launch");
    let root = repo.root().display().to_string();
    wait_until(cx, "the launchers", |_| {
        std::fs::read_to_string(&log).is_ok_and(|t| t.lines().count() >= 3)
    });
    let lines: Vec<String> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert!(
        lines.iter().any(|l| l == &format!("term here {root}")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l == &format!("editor {root}")),
        "{lines:?}"
    );
    // The agent opens through the user's own terminal template.
    assert_eq!(
        lines.iter().filter(|l| l.starts_with("term here")).count(),
        2,
        "{lines:?}"
    );

    // ---- An Open in label nobody has fails the run with a sentence naming it.
    start(cx, window, "nolabel");
    drive(cx, window, "the failure", || {
        sequence_run::strip().is_some_and(|s| s.failed)
    });
    let strip = sequence_run::strip().unwrap();
    assert!(strip.text.contains("Nope"), "{}", strip.text);
    assert!(strip.details.is_some(), "a failed run offers its details");
    // The terminal UI's "Sequence stopped" error entry of the Activity Log, with its reason and next step.
    let title = gitpoulpi_i18n::msg::failure_card::TITLE_SEQUENCE.get();
    let entry = ws
        .read_with(cx, |ws, _| ws.backend().host().feed())
        .into_iter()
        .rev()
        .find(|e| e.title == title)
        .expect("the failed step is an Activity Log entry");
    assert_eq!(entry.level, gitpoulpi_log::Level::Error);
    assert!(
        entry.details.iter().any(|d| d.contains("Nope")),
        "{:?}",
        entry.details
    );
    assert!(
        entry
            .failure
            .as_ref()
            .is_some_and(|f| f.summary.is_some() && f.hint.is_some()),
        "its reason and next step"
    );
    assert!(entry.context.is_some(), "what failed, for the report");
    sequence_run::request_cancel();
    drive(cx, window, "the dismissal", || !sequence_run::visible());
}
