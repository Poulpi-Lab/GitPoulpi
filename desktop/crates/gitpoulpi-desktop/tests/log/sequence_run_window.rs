//! Running a sequence through the real main window: the palette row `Sequence: <name>` (and "Run now" of
//! the Sequences page) runs the steps through the shared sequence machine, each step the palette command
//! of its id with the step's ticket armed; a step with `pause = "always"` waits for `Sequence: Continue`,
//! `Sequence: Cancel` stops a run and keeps the earlier steps, and a run is one journal sequence.
//!
//! The run is driven by hand (`sequence_run::tick`), so the test never waits for a timer. The keymap and
//! the run slot are process-wide: this binary holds one test.

use crate::commit_ops_common;

use std::time::{Duration, Instant};

use commit_ops_common::*;
use gitpoulpi_app::palette::sequences::SeqOp;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_app::settings::sequences::SeqButton;
use gitpoulpi_app::settings::{Action, Page};
use gitpoulpi_desktop::commands::{self, Command};
use gitpoulpi_desktop::sequence_run;
use gitpoulpi_desktop::settings;
use gitpoulpi_link::sequence_machine::{PauseKind, StepState};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

const CONFIG: &str = r#"
[[sequences]]
id = "stage"
name = "Stage it"
scope = "machine"
[[sequences.steps]]
run = "stage_all"

[[sequences]]
id = "careful"
name = "Careful"
scope = "machine"
[[sequences.steps]]
run = "stage_all"
pause = "always"
"#;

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
    std::fs::write(repo.root().join("n.txt"), "new\n").unwrap();
    repo
}

/// Ticks the run until `done` says so.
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
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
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

fn staged(repo: &FixtureRepo) -> bool {
    let status = repo.git(&["status", "--porcelain"]);
    status.contains("M  a.txt") && status.contains("A  n.txt")
}

#[gpui_kit::test]
fn a_sequence_runs_its_steps_pauses_continues_and_cancels(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = dirty();
    let prefs = tempfile::tempdir().unwrap();
    std::fs::write(prefs.path().join("config.toml"), CONFIG).unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 2
    });

    // The sequences are palette rows with their own name.
    let rows = cx
        .update_window(window, |_, w, cx| {
            let ctx = commands::context::window_state(w, cx).palette_context();
            commands::palette::rows("Sequence:", ctx)
                .iter()
                .map(|r| r.label.to_string())
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert!(rows.iter().any(|l| l == "Sequence: Stage it"), "{rows:?}");

    // ---- A one-step run stages everything and ends.
    start(cx, window, "stage");
    assert!(sequence_run::active());
    drive(cx, window, "the run to end", || !sequence_run::visible());
    wait_until(cx, "the stage", |_| staged(&repo));
    // One run, one undo entry: Undo unstages it all.
    undo(cx, window, &ws);
    wait_until(cx, "the undo", |_| {
        !repo
            .git(&["diff", "--cached", "--name-only"])
            .contains("a.txt")
    });

    // ---- A step with pause = always waits for Continue; nothing runs before it.
    start(cx, window, "careful");
    drive(cx, window, "the pause", || {
        matches!(
            sequence_run::progress().map(|p| p.3),
            Some(StepState::Paused(PauseKind::BeforeStep))
        )
    });
    assert!(!staged(&repo), "nothing ran before Continue");
    assert!(sequence_run::can_continue());
    // The run strip above the panes says where the run is and offers Continue (the key and the palette
    // row do the same); drawing it must not trouble the window.
    let strip = sequence_run::strip().expect("a strip while a run waits");
    assert!(strip.can_continue && !strip.failed, "{}", strip.text);
    assert!(
        strip.text.contains("Careful") && strip.text.contains("1/1"),
        "{}",
        strip.text
    );
    cx.update_window(window, |_, w, _| w.refresh()).unwrap();
    cx.run_until_parked();
    // A second start is refused while one runs.
    start(cx, window, "stage");
    assert!(
        notice(cx, &ws).contains("is running"),
        "{}",
        notice(cx, &ws)
    );
    run(cx, window, "palette.sequence_continue");
    drive(cx, window, "the run to end", || !sequence_run::visible());
    wait_until(cx, "the stage", |_| staged(&repo));
    undo(cx, window, &ws);
    wait_until(cx, "the undo", |_| {
        !repo
            .git(&["diff", "--cached", "--name-only"])
            .contains("a.txt")
    });

    // ---- Cancel stops it at the pause and leaves the repository alone.
    start(cx, window, "careful");
    drive(cx, window, "the pause", sequence_run::can_continue);
    run(cx, window, "palette.sequence_cancel");
    drive(cx, window, "the run to end", || !sequence_run::visible());
    assert!(
        sequence_run::strip().is_none(),
        "the strip goes with the run"
    );
    assert!(!staged(&repo));
    assert!(notice(cx, &ws).contains("canceled"), "{}", notice(cx, &ws));

    // ---- "Run now" of the Sequences page closes Settings and runs the selected sequence.
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Sequences), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let view = cx.update(|cx| settings::current(cx)).expect("Settings");
    cx.update_window(window, |_, w, cx| {
        view.update(cx, |v, cx| {
            v.select_list_item(0, cx);
            v.press_action(Action::Sequence(SeqButton::RunNow), w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert!(sequence_run::active(), "Run now starts the run");
    drive(cx, window, "the run to end", || !sequence_run::visible());
    wait_until(cx, "the stage", |_| staged(&repo));
    assert!(
        !cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
            .unwrap(),
        "Settings closed so the run can act on the window"
    );
}
