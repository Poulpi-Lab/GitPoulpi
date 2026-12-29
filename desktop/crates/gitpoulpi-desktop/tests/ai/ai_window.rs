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
        let script = gitpoulpi_testkit::fake_program::FakeProgram::new("agent")
            .answer(answer)
            .keep_prompts()
            .sleep_secs(if hang { 600 } else { 0 })
            .write(dir.path());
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

/// A failed request, as the terminal UI reports it: "error: AI request failed: The AI request did not
/// succeed." in the status line, an error entry of the Activity Log keeping the agent's reason, and the
/// request listed as a failed job. Falsified: with `report_failure` back to the bare "AI: <why>" line and
/// no `local_jobs` entry in `ai::run`, the test fails at the status line.
#[gpui_kit::test]
fn a_failed_request_is_reported_as_in_the_terminal_ui(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::failure_card as f;
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_message"]);
    let dir = tempfile::tempdir().unwrap();
    let script = gitpoulpi_testkit::fake_program::FakeProgram::new("agent")
        .answer("simulated failure")
        .exit_code(3)
        .write(dir.path());
    let fake = Arc::new(Fake {
        answer: String::new(),
        seen: Mutex::default(),
        agent: Some(Agent { dir, script }),
    });
    use_client(&fake);
    // The jobs are process-wide: an earlier test's failed request may be listed already.
    let failed_before = failed_ai_jobs();
    let repo = dirty();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_generate_commit_message");
    wait_idle(cx);
    let line = gitpoulpi_i18n::msg::window::error_line(format!(
        "{}: {}",
        f::TITLE_AI.get(),
        f::SUMMARY_AI.get()
    ));
    wait_until(cx, "the failure", |cx| notice(cx, &ws) == line);
    let error = ws.read_with(cx, |ws, cx| ws.notice(cx).map(|n| n.error));
    assert_eq!(error, Some(true), "said as a failure");
    let entry = ws
        .read_with(cx, |ws, _| ws.backend().host().last_error())
        .expect("an Activity Log entry");
    assert_eq!(entry.title, f::TITLE_AI.get());
    let failed: Vec<_> = failed_ai_jobs()
        .into_iter()
        .filter(|id| !failed_before.contains(id))
        .collect();
    assert_eq!(failed.len(), 1, "the request is a failed job");
    // And the status line shows it for a moment, `✕ ✦ Commit message via ... (Failed)`, as the
    // terminal UI's (`jobs_ui::flash` counts its local jobs). Falsified: with `ended_job` reading the
    // daemon's jobs only, nothing shows.
    let ended = ws
        .read_with(cx, |ws, _| ws.backend().host().ended_job())
        .expect("the failed request shows in the status line");
    assert_eq!(ended.state, gitpoulpi_ipc::JobState::Failed);
    assert!(ended.label.starts_with('\u{2726}'), "{}", ended.label);
    assert!(crate::gesture_common::drawn(cx, window, "status-job-ended"));
}

/// The ids of the failed AI requests listed as local jobs.
fn failed_ai_jobs() -> Vec<u64> {
    gitpoulpi_desktop::daemon::local_jobs::all()
        .into_iter()
        .filter(|j| j.state == gitpoulpi_ipc::JobState::Failed && j.label.starts_with('\u{2726}'))
        .map(|j| j.id)
        .collect()
}

/// A client that fails every request with a local agent's long error text.
struct Failing(String);

#[async_trait::async_trait]
impl gitpoulpi_ai::AiClient for Failing {
    async fn complete(&self, _: &str, _: &str) -> gitpoulpi_ai::Result<String> {
        Err(gitpoulpi_ai::Error::Agent(self.0.clone()))
    }
}

/// A long failure reason reaches the Activity Log entry and its Copy whole: 2000 characters, each run of
/// ten ending in its own position, so a cut anywhere shows.
#[gpui_kit::test]
fn a_long_failure_reason_is_kept_whole_in_the_activity_log(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_message"]);
    use_client(&Fake::new(""));
    let reason: String = (0..200).map(|i| format!("e{i:08}x")).collect();
    let client: Arc<dyn gitpoulpi_ai::AiClient> = Arc::new(Failing(reason.clone()));
    ai::set_test_client(Some(client));
    let repo = dirty();
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_generate_commit_message");
    wait_idle(cx);
    wait_until(cx, "the failure entry", |cx| {
        ws.read_with(cx, |ws, _| ws.backend().host().last_error())
            .is_some()
    });
    let entry = ws
        .read_with(cx, |ws, _| ws.backend().host().last_error())
        .expect("an Activity Log entry");
    let details = entry.details.join("\n");
    assert!(details.ends_with(&reason), "{details}");
    assert!(entry.to_text().contains(&reason), "the Copy text");
}

fn sent_view(cx: &mut TestAppContext) -> Entity<ai::sent_view::SentView> {
    cx.update(|cx| ai::sent_view::current(cx))
        .expect("What is sent is open")
}

fn shown_in_pane(cx: &mut TestAppContext) -> String {
    sent_view(cx).read_with(cx, |v, _| {
        v.lines()
            .into_iter()
            .map(|(t, _)| t)
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// The pane of "What is sent" follows the dialog's frame once the user sizes it (the terminal's pane grows
/// with the window rect): a real drag on the bottom right grip makes it taller, then smaller.
#[gpui_kit::test]
fn what_is_sent_pane_follows_a_grip_drag(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, centre, drag};
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&[]);
    let fake = Fake::agent("fix: shown first");
    use_client(&fake);
    let repo = dirty();
    let (window, _ws) = open_log(cx, &repo, 3);
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1200.0)));
        v.run_until_parked();
    }
    run(cx, window, "palette.ai_generate_commit_message");
    wait_sent(cx);
    let px = gpui_kit::px;
    for (dx, dy) in [(60.0, 240.0), (-20.0, -80.0)] {
        let s0 = bounds(cx, window, "dialog-0");
        let b0 = bounds(cx, window, "sent-body");
        let corner = centre(cx, window, "dialog-grip-bottom-right-ai_sent");
        drag(
            cx,
            window,
            corner,
            gpui_kit::Point::new(corner.x + px(dx), corner.y + px(dy)),
        );
        let s1 = bounds(cx, window, "dialog-0");
        let b1 = bounds(cx, window, "sent-body");
        let dh = s1.size.height - s0.size.height;
        assert!((dh - px(dy)).abs() <= px(2.0), "{s0:?} {s1:?}");
        assert!(
            ((b1.size.height - b0.size.height) - dh).abs() <= px(3.0),
            "the pane's height follows: {b0:?} {b1:?}"
        );
    }
    press(cx, window, "escape");
    wait_idle(cx);
    assert!(fake.calls().is_empty(), "nothing was sent");
}

/// The question's buttons are the terminal UI's `dialog_kit::button`s: Cancel a filled grey cell with no frame,
/// Send lit with its sparkle in the AI colour.
///
/// Falsified: with Cancel framed on the dialog (the old style), the frame check fails.
#[gpui_kit::test]
fn what_is_sent_buttons_are_filled_cells_and_send_has_a_purple_sparkle(cx: &mut TestAppContext) {
    use crate::gesture_common::bounds;
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&[]);
    let fake = Fake::agent("fix: shown first");
    use_client(&fake);
    let repo = dirty();
    let (window, _ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_generate_commit_message");
    wait_sent(cx);
    // The terminal UI's buttons: filled cells (Cancel on the button colour, not an outline on the dialog),
    // Send's sparkle in the AI colour.
    let skin = crate::gesture_common::window_skin(cx);
    // Past the dialog's fade-in, so its own fills are painted.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    let b = bounds(cx, window, "sent-cancel");
    let cancel_fills: Vec<_> = crate::gesture_common::fills(cx, window)
        .into_iter()
        .filter(|p| {
            crate::gesture_common::within(&p.bounds, &b)
                && p.bounds.size.width >= b.size.width * 0.9
        })
        .collect();
    let grey = cancel_fills.iter().find(|p| p.color == skin.button);
    assert!(
        grey.is_some(),
        "Cancel is a filled grey cell: {cancel_fills:?}"
    );
    // A frame of its own is painted with the cell (the panes behind the dialog come earlier).
    let from = grey.map_or(0, |p| p.index);
    let frames = crate::gesture_common::border_lines(cx, window)
        .into_iter()
        .filter(|p| p.index >= from && crate::gesture_common::within(&p.bounds, &b))
        .collect::<Vec<_>>();
    assert!(frames.is_empty(), "no frame on Cancel: {b:?} {frames:?}");
    assert_eq!(
        crate::gesture_common::text_color_of(cx, window, "sent-send-spark"),
        skin.ai,
        "Send's sparkle in the AI colour"
    );
    let at = crate::gesture_common::centre(cx, window, "sent-cancel");
    crate::gesture_common::click_at(cx, window, at, gpui_kit::Modifiers::default());
    wait_until(cx, "the request to end", |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        !ai::running()
    });
    assert!(fake.calls().is_empty(), "Cancel sends nothing");
}

#[gpui_kit::test]
fn what_is_sent_shows_the_real_prompt_and_cancel_sends_nothing(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, centre, click_at, drawn};
    use gpui_kit::Modifiers;
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&[]);
    let fake = Fake::agent("fix: shown first");
    use_client(&fake);
    let repo = dirty();
    let (window, ws) = open_log(cx, &repo, 3);
    // A small window: the prompt is taller than the pane, which scrolls.
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(900.0), gpui_kit::px(640.0)));
        v.run_until_parked();
    }

    // The terminal UI's layout: title with the spark, intro, summary, the pane head with the pane OPEN under
    // it (the terminal's `pane.open = true`), the box, the buttons (Send with the spark, lit), the hint. The
    // focus starts on Send.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_sent(cx);
    let (title, focus, open) =
        sent_view(cx).read_with(cx, |v, _| (v.title(), v.focus(), v.pane_open()));
    assert!(title.starts_with("\u{2726} "), "{title}");
    assert_eq!(focus, ai::sent_view::Focus::Send);
    assert!(open, "the pane is open from the start, as the terminal's");
    for sel in [
        "sent-title",
        "sent-intro",
        "sent-summary",
        "sent-pane-head",
        "sent-dont",
        "sent-send",
        "sent-cancel",
        "sent-hint",
    ] {
        assert!(drawn(cx, window, sel), "{sel} drawn");
    }
    assert!(drawn(cx, window, "sent-body"), "open: the body shows");
    // A wrapped line keeps its height in the capped, scrolling pane.
    let mut rows = Vec::new();
    for i in 0..6 {
        let sel = format!("sent-line-{i}");
        if drawn(cx, window, &sel) {
            rows.push(bounds(cx, window, &sel));
        }
    }
    assert!(rows.len() >= 3, "{rows:?}");
    // The instructions paragraph wraps on several rows; squeezed, it would keep one row and its text would
    // run over the lines under it.
    let row = rows[0].size.height;
    assert!(
        rows.iter().any(|b| b.size.height >= row * 2.5),
        "a wrapped line keeps its rows: {rows:?}"
    );
    assert!(
        rows.windows(2)
            .all(|w| w[0].bottom() <= w[1].top() + gpui_kit::px(0.5)),
        "lines stacked, not overlapping: {rows:?}"
    );
    let order = [
        "sent-title",
        "sent-intro",
        "sent-summary",
        "sent-pane-head",
        "sent-body",
        "sent-dont",
        "sent-send",
        "sent-hint",
    ];
    let ys: Vec<f32> = order
        .iter()
        .map(|s| f32::from(bounds(cx, window, s).origin.y))
        .collect();
    assert!(
        ys.windows(2).all(|w| w[0] < w[1]),
        "top to bottom in the terminal order: {ys:?}"
    );
    let (send_x, cancel_x) = (
        f32::from(centre(cx, window, "sent-send").x),
        f32::from(centre(cx, window, "sent-cancel").x),
    );
    assert!(send_x < cancel_x, "Send, then Cancel");

    // Alt+W folds the pane (a real chord); a click on the head opens it again.
    press(cx, window, "alt-w");
    assert!(!sent_view(cx).read_with(cx, |v, _| v.pane_open()));
    assert!(!drawn(cx, window, "sent-body"), "folded: no body");
    let at = centre(cx, window, "sent-pane-head");
    click_at(cx, window, at, Modifiers::default());
    assert!(sent_view(cx).read_with(cx, |v, _| v.pane_open()));
    let shown = shown_in_pane(cx);
    assert!(shown.contains("b changed"), "the diff is on screen");

    // Escape cancels: nothing leaves.
    press(cx, window, "escape");
    wait_idle(cx);
    assert!(fake.calls().is_empty(), "Escape sends nothing");

    // Cancel by a click on the button.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_sent(cx);
    let at = centre(cx, window, "sent-cancel");
    click_at(cx, window, at, Modifiers::default());
    wait_idle(cx);
    assert!(fake.calls().is_empty(), "Cancel sends nothing");
    assert_eq!(summary(cx, &ws), "");
    assert!(notice(cx, &ws).contains("canceled"), "{}", notice(cx, &ws));

    // Send by Enter on the focused Send: the dialog showed the very text the client then received.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_sent(cx);
    press(cx, window, "alt-w");
    let shown = shown_in_pane(cx);
    press(cx, window, "enter");
    wait_until(cx, "the drafted message", |cx| {
        summary(cx, &ws) == "fix: shown first"
    });
    let (system, user) = fake.calls().remove(0);
    for line in system
        .lines()
        .chain(user.lines())
        // The agent's single input joins system and request with `---`; the pane shows them under headings.
        .filter(|l| !l.trim().is_empty() && l.trim() != "---")
    {
        assert!(shown.contains(line.trim_end()), "not shown: {line}");
    }

    // "Don't show again": Left moves from Send to the box (Tab is taken by the dialog framework's own focus
    // walk before it reaches the view); Space ticks it; the box only counts on a Send.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_sent(cx);
    press(cx, window, "left");
    assert_eq!(
        sent_view(cx).read_with(cx, |v, _| v.focus()),
        ai::sent_view::Focus::Dont
    );
    press(cx, window, "space");
    assert!(sent_view(cx).read_with(cx, |v, _| v.dont_show()));
    let at = centre(cx, window, "sent-send");
    click_at(cx, window, at, Modifiers::default());
    wait_idle(cx);
    assert_eq!(fake.calls().len(), 2);
    let file = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    let text = std::fs::read_to_string(std::path::Path::new(&file).join("config.toml")).unwrap();
    assert!(text.contains("commit_message = false"), "{text}");
}

fn wait_sent(cx: &mut TestAppContext) {
    wait_until(cx, "What is sent", |cx| {
        cx.update(|cx| ai::sent_view::current(cx).is_some())
    });
}

/// A question other than `old` (a closing dialog stays reachable until its exit transition ends).
/// Waits for a question other than `old`: an open one (no question at all, the moment after `old` was
/// answered, is not the new question yet).
fn wait_new_question(cx: &mut TestAppContext, old: Option<gpui_kit::EntityId>) {
    wait_until(cx, "a new question", |cx| {
        let now = cx.update(|cx| dialogs::current(cx)).map(|v| v.entity_id());
        now.is_some() && now != old
    });
    cx.run_until_parked();
}

fn wait_question(cx: &mut TestAppContext) {
    wait_until(cx, "a question", |cx| cx.update(|cx| dialogs::any_open(cx)));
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
    let (window, ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_explain_wip");
    wait_question(cx);
    assert!(lines_of_open_dialog(cx)
        .join("\n")
        .contains("It edits two files and adds one."));
    assert!(fake.calls()[0].1.contains("b changed"));
    // `c` copies and the popup stays open, as the terminal UI's (falsified: without the side key that
    // `ai::apply::show_text` sets, `c` does nothing).
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(String::new()));
    let popup = cx.update(|cx| dialogs::current(cx)).map(|v| v.entity_id());
    press(cx, window, "c");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("It edits two files and adds one."));
    assert_eq!(
        cx.update(|cx| dialogs::current(cx)).map(|v| v.entity_id()),
        popup,
        "the popup stays open"
    );
    assert!(notice(cx, &ws).starts_with("copied"), "{}", notice(cx, &ws));
    // As the terminal UI's popup (`ai_ui.rs` `AiPopup::render`): no buttons, the title marked with the
    // AI sign, the copy hint at the bottom (falsified: with the Copy / Close answers back, the choices are
    // not empty).
    let view = cx.update(|cx| dialogs::current(cx)).unwrap();
    let (choices, title, hint) = view.read_with(cx, |v, _| {
        let s = v.spec();
        (s.choices.len(), s.title.clone(), s.hint.clone())
    });
    assert_eq!(choices, 0, "no Copy / Close buttons");
    assert_eq!(title, "\u{2726} Explain working changes");
    assert_eq!(hint, "\u{2191}/\u{2193} scroll \u{2502} c: copy");
    // Enter closes it, as `q` and Escape do in the terminal UI.
    assert!(dialog_open(cx, window));
    press(cx, window, "enter");
    cx.run_until_parked();
    assert!(!dialog_open(cx, window), "Enter closes");
}

/// An explanation that cannot be made (only a new file, nothing tracked changed) says why in the popup, as
/// the terminal UI's (`tick.rs`, `fill_popup(Err)`): `AI: there is nothing to explain` in the danger
/// colour, no hint, and the status line stays empty. The request is started by its chord (`Ctrl+G w`).
///
/// Falsified: without the Explain arm in the failed outcome, no popup opens and the status line says "AI
/// request failed: The AI request did not succeed." (red).
#[gpui_kit::test]
fn an_explanation_that_fails_says_why_in_the_popup(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg;
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["explain_changes"]);
    let fake = Fake::new("never asked");
    use_client(&fake);
    let repo = dirty();
    std::fs::write(repo.root().join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "b\n").unwrap();
    let (window, ws) = open_log(cx, &repo, 3);
    press(cx, window, "ctrl-g w");
    wait_question(cx);
    let view = cx.update(|cx| dialogs::current(cx)).expect("the popup");
    let (title, lines, hint, error, choices) = view.read_with(cx, |v, _| {
        let s = v.spec();
        (
            s.title.clone(),
            s.lines.clone(),
            s.hint.clone(),
            v.reader_error(),
            s.choices.len(),
        )
    });
    assert_eq!(title, "\u{2726} Explain working changes");
    assert_eq!(
        lines,
        vec![msg::ai_ui::error_prefix(
            msg::ai_ui::NOTHING_TO_EXPLAIN.get()
        )]
    );
    assert!(hint.is_empty(), "no hint over a failure: {hint}");
    assert!(error, "the reason in the danger colour");
    assert_eq!(choices, 0);
    assert!(fake.calls().is_empty(), "nothing was sent");
    assert_eq!(notice(cx, &ws), "", "the status line stays empty");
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
    // The terminal UI's box: lettered buttons, the focus on "Open setting", no hint row.
    let view = cx.update(|cx| dialogs::current(cx)).unwrap();
    let (labels, focused, hint, lines) = view.read_with(cx, |v, _| {
        let s = v.spec();
        (
            s.choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>(),
            v.highlighted(),
            s.hint.clone(),
            s.lines.clone(),
        )
    });
    assert_eq!(
        labels,
        [
            "Send all (A)",
            "Send truncated (T)",
            "Open setting (O)",
            "Cancel (C)"
        ]
    );
    assert_eq!(focused, Some(2));
    assert!(hint.is_empty());
    assert_eq!(
        lines.len(),
        5,
        "intro, blank, one cut, blank, outro: {lines:?}"
    );
    assert!(lines[1].is_empty() && lines[3].is_empty() && lines[2].starts_with("- "));
    crate::gesture_common::settle(cx, window);
    let old = cx.update(|cx| dialogs::current(cx)).map(|v| v.entity_id());
    crate::gesture_common::settle(cx, window);
    press(cx, window, "c");
    wait_idle(cx);

    assert!(fake.calls().is_empty());

    // Send truncated: the end of the diff is left out.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_new_question(cx, old);
    let old = cx.update(|cx| dialogs::current(cx)).map(|v| v.entity_id());
    crate::gesture_common::settle(cx, window);
    press(cx, window, "t");
    wait_until(cx, "the answer", |cx| summary(cx, &ws) == "chore: big");

    assert!(!fake.calls()[0].1.contains("LASTLINE"));

    // Send all: everything goes.
    run(cx, window, "palette.ai_generate_commit_message");
    wait_new_question(cx, old);
    crate::gesture_common::settle(cx, window);
    press(cx, window, "a");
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

/// Each key of `compose.apply` (Ctrl+S, Ctrl+Enter, Alt+Enter) creates the planned commits, as the
/// terminal UI's review.
fn compose_applies_with(cx: &mut TestAppContext, chord: &'static str) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_composer"]);
    let plan = r#"[{"message":"feat: all","files":["a.txt","b.txt","n.txt"]}]"#;
    let fake = Fake::new(plan);
    use_client(&fake);
    let repo = dirty();
    let before = subjects(&repo);
    let (window, _ws) = open_log(cx, &repo, 3);
    run(cx, window, "palette.ai_compose_commits");
    wait_until(cx, "the plan review", |cx| {
        cx.update(|cx| ai::compose::current(cx).is_some())
    });
    press(cx, window, chord);
    wait_until(cx, chord, |_| subjects(&repo).len() == before.len() + 1);
}

#[gpui_kit::test]
fn ctrl_s_creates_the_planned_commits(cx: &mut TestAppContext) {
    compose_applies_with(cx, "ctrl-s");
}

#[gpui_kit::test]
fn ctrl_enter_creates_the_planned_commits(cx: &mut TestAppContext) {
    compose_applies_with(cx, "ctrl-enter");
}

#[gpui_kit::test]
fn alt_enter_creates_the_planned_commits(cx: &mut TestAppContext) {
    compose_applies_with(cx, "alt-enter");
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

/// The plan review takes the Log's place in the centre (the terminal UI's `compose_ui`), the right pane
/// lists the selected proposal's files, and the review answers the pointer and the terminal UI's keys:
/// a click selects a file, Alt+Up moves it to the previous commit, a drag moves a file onto another
/// proposal, `d` drops a commit, `r` resets, Esc goes back to the Log; Ctrl+S creates, one Undo.
#[gpui_kit::test]
fn the_plan_review_takes_the_log_column_and_answers_the_terminal_ui_gestures(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common::{centre, click_at, drag, drawn, settle};
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_composer"]);
    let plan = r#"[{"message":"feat: a","files":["a.txt"]},{"message":"feat: rest","files":["b.txt","n.txt"]}]"#;
    let fake = Fake::new(plan);
    use_client(&fake);
    let repo = dirty();
    let before = subjects(&repo);
    let (window, ws) = open_log(cx, &repo, 3);
    let open_review = |cx: &mut TestAppContext| {
        run(cx, window, "palette.ai_compose_commits");
        // The window's own review: `ai::compose::current` still names the one just left while this test
        // holds it, so the second opening would be taken for done before the answer came.
        wait_until(cx, "the plan review", |cx| {
            ws.read_with(cx, |ws, _| ws.compose_view().is_some())
        });
        settle(cx, window);
        ws.read_with(cx, |ws, _| ws.compose_view().cloned())
            .unwrap()
    };
    let view = open_review(cx);
    // In the centre, with the files of the selected proposal on the right; no dialog.
    assert!(drawn(cx, window, "compose-rows") && drawn(cx, window, "compose-pane"));
    assert!(cx.update(|cx| dialogs::current(cx).is_none()));
    assert!(drawn(cx, window, "compose-pane-file-0"));
    let files = |cx: &mut TestAppContext, i: usize| {
        view.read_with(cx, |v, _| v.plan().commits[i].files.clone())
    };
    // A click on n.txt selects it; the pane follows its proposal (two files).
    let at = centre(cx, window, "compose-file-1-1");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert_eq!(view.read_with(cx, |v, _| v.selected()), Some((1, 1)));
    assert!(drawn(cx, window, "compose-pane-file-1"));
    // Alt+Up: to the previous commit.
    press(cx, window, "alt-up");
    assert_eq!(files(cx, 0), ["a.txt", "n.txt"]);
    assert_eq!(files(cx, 1), ["b.txt"]);
    // A drag of a.txt onto the second proposal.
    let from = centre(cx, window, "compose-file-0-0");
    let to = centre(cx, window, "compose-commit-1");
    drag(cx, window, from, to);
    settle(cx, window);
    assert_eq!(files(cx, 0), ["n.txt"]);
    assert_eq!(files(cx, 1), ["b.txt", "a.txt"]);
    // `d` on the first commit's row drops it; `r` puts the plan back as proposed.
    let at = centre(cx, window, "compose-commit-0");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    press(cx, window, "d");
    assert!(view.read_with(cx, |v, _| v.plan().commits[0].dropped));
    press(cx, window, "r");
    assert_eq!(files(cx, 0), ["a.txt"]);
    assert_eq!(files(cx, 1), ["b.txt", "n.txt"]);
    assert!(view.read_with(cx, |v, _| !v.plan().commits[0].dropped));
    // Esc: back to the Log, nothing made.
    press(cx, window, "escape");
    settle(cx, window);
    assert!(!drawn(cx, window, "compose-rows"));
    assert!(ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3);
    assert_eq!(subjects(&repo), before);
    // Again, and Ctrl+S creates both as one undo entry.
    let _view = open_review(cx);
    press(cx, window, "ctrl-s");
    wait_until(cx, "the commits", |_| {
        subjects(&repo).len() == before.len() + 2
    });
    settle(cx, window);
    assert!(!drawn(cx, window, "compose-rows"), "the Log is back");
    undo(cx, window, &ws);
    wait_until(cx, "the undo", |_| subjects(&repo) == before);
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

/// Ctrl+G in the stash form drafts its name (`prompt.ai_stash_message`), as in the terminal UI's prompt.
#[gpui_kit::test]
fn ctrl_g_in_the_stash_form_drafts_the_name(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["stash_message"]);
    let _fake = Fake::new("wip: by key");
    use_client(&_fake);
    let repo = dirty();
    let (window, _ws) = open_log(cx, &repo, 3);
    run(cx, window, "git_prefix.stash_message");
    wait_until(cx, "the stash form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx).is_some())
    });
    press(cx, window, "ctrl-g");
    wait_until(cx, "the drafted name", |cx| {
        cx.update(|cx| {
            gitpoulpi_desktop::form_dialog::current(cx).is_some_and(|f| {
                f.read(cx)
                    .values(cx)
                    .texts
                    .first()
                    .is_some_and(|t| t == "wip: by key")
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

/// A conflict well over the smallest limit the setting allows (1000 bytes).
fn big_conflicting_merge() -> FixtureRepo {
    isolate_process_env();
    // Every line differs between the branches, so the conflict is the whole file.
    let lines = |tag: &str| -> String {
        (0..60)
            .map(|i| {
                format!("let value_{i} = compute_{tag}({i}, \"a long enough text to count\");\n")
            })
            .collect()
    };
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("app.rs", &lines("base"), "add app")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(&repo, "app.rs", &lines("side"), "side");
    repo.git(&["checkout", "-q", &main]);
    git_commit(&repo, "app.rs", &lines("main"), "main");
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

fn open_stopped_merge(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 3);
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
    (window, ws)
}

#[gpui_kit::test]
fn the_composer_with_conflicts_opens_the_resolve_first_box_and_sends_nothing(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::conflict_guard as m;
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_composer"]);
    let fake = Fake::new("[]");
    use_client(&fake);
    let repo = conflicting_merge();
    let (window, ws) = open_stopped_merge(cx, &repo);
    run(cx, window, "palette.ai_compose_commits");
    let view = cx
        .update(|cx| dialogs::current(cx))
        .expect("the box about the conflicts");
    let spec = view.read_with(cx, |v, _| v.spec().clone());
    assert_eq!(spec.title, m::TITLE.get());
    // The terminal UI's body: the count, a blank line, the files indented, a blank line, the hint.
    assert_eq!(spec.lines[0], m::count(1));
    assert_eq!(spec.lines[2], "  app.rs");
    assert_eq!(spec.lines.last().unwrap(), m::COMPOSE_HINT.get());
    let labels: Vec<&str> = spec.choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Resolve conflicts (R)", "Cancel (C)"]);
    assert_eq!(view.read_with(cx, |v, _| v.highlighted()), Some(0));
    assert!(fake.calls().is_empty(), "nothing is sent");
    // Tab and Shift+Tab move the focus between the buttons (Left and Right do the same).
    crate::gesture_common::settle(cx, window);
    press(cx, window, "tab");
    assert_eq!(view.read_with(cx, |v, _| v.highlighted()), Some(1));
    press(cx, window, "shift-tab");
    assert_eq!(view.read_with(cx, |v, _| v.highlighted()), Some(0));
    // Its letter opens the merge editor on the conflicted file.
    crate::gesture_common::settle(cx, window);
    press(cx, window, "r");
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    assert!(fake.calls().is_empty());
    // Cancel (C) answers with the status line's word and leaves the window as it was.
    run(cx, window, "palette.ai_compose_commits");
    assert!(cx.update(|cx| dialogs::current(cx)).is_some());
    crate::gesture_common::settle(cx, window);
    press(cx, window, "c");
    assert!(cx.update(|cx| dialogs::current(cx)).is_none());
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.notice(cx).map(|n| n.text)),
        Some(gitpoulpi_i18n::msg::input::CANCELED.get().to_string())
    );
}

#[gpui_kit::test]
fn a_conflict_over_the_limit_asks_with_a_letter_per_button_and_focuses_open_setting(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::ai_limits as m;
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config(
        "[ai]\nenabled = true\n[ai.limits]\nconflict_bytes = 1000\n[ai.sent_preview]\nconflict_resolve = false\n",
    );
    let fake = Fake::new("```\nlet value_30 = both();\n```");
    use_client(&fake);
    let repo = big_conflicting_merge();
    let (window, ws) = open_stopped_merge(cx, &repo);
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.banner_click(BannerButton::Resolve, w, cx))
    })
    .unwrap();
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    let panel = ws.read_with(cx, |ws, _| ws.merge_view().cloned()).unwrap();
    run(cx, window, "merge.ai_suggest");
    let view = cx
        .update(|cx| dialogs::current(cx))
        .expect("the conflict is over the limit");
    let spec = view.read_with(cx, |v, _| v.spec().clone());
    assert_eq!(spec.title, m::TOO_LARGE_TITLE.get());
    let labels: Vec<&str> = spec.choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Send anyway (S)", "Open setting (O)", "Cancel (C)"],
        "a letter on each button"
    );
    assert_eq!(
        view.read_with(cx, |v, _| v.highlighted()),
        Some(1),
        "the focus is on Open setting: sending is never one Enter away"
    );
    assert!(fake.calls().is_empty(), "nothing is sent yet");
    // Send anyway (S): this request only.
    crate::gesture_common::settle(cx, window);
    press(cx, window, "s");
    wait_until(cx, "the suggestion", |cx| {
        panel.read_with(cx, |p, _| p.output_text().contains("both()"))
    });
    assert_eq!(fake.calls().len(), 1);
}

/// Esc on the "Resolve the conflicts first" box says "Canceled" on the status line, as its Cancel button does
/// (the terminal answers Cancel to Esc).
#[gpui_kit::test]
fn escape_on_the_resolve_first_box_says_canceled(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["commit_composer"]);
    let fake = Fake::new("[]");
    use_client(&fake);
    let repo = conflicting_merge();
    let (window, ws) = open_stopped_merge(cx, &repo);
    run(cx, window, "palette.ai_compose_commits");
    assert!(cx.update(|cx| dialogs::current(cx)).is_some());
    assert_ne!(
        ws.read_with(cx, |ws, cx| ws.notice(cx).map(|n| n.text)),
        Some(gitpoulpi_i18n::msg::input::CANCELED.get().to_string())
    );
    crate::gesture_common::settle(cx, window);
    press(cx, window, "escape");
    wait_until(cx, "the status line", |cx| {
        ws.read_with(cx, |ws, cx| ws.notice(cx).map(|n| n.text))
            == Some(gitpoulpi_i18n::msg::input::CANCELED.get().to_string())
    });
    assert!(cx.update(|cx| dialogs::current(cx)).is_none());
}

/// Esc on the "Conflict too large" box answers Cancel too, and nothing is sent.
#[gpui_kit::test]
fn escape_on_the_conflict_too_large_box_says_canceled(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config(
        "[ai]\nenabled = true\n[ai.limits]\nconflict_bytes = 1000\n[ai.sent_preview]\nconflict_resolve = false\n",
    );
    let fake = Fake::new("```\nlet value_30 = both();\n```");
    use_client(&fake);
    let repo = big_conflicting_merge();
    let (window, ws) = open_stopped_merge(cx, &repo);
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.banner_click(BannerButton::Resolve, w, cx))
    })
    .unwrap();
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    run(cx, window, "merge.ai_suggest");
    assert!(cx.update(|cx| dialogs::current(cx)).is_some());
    crate::gesture_common::settle(cx, window);
    press(cx, window, "escape");
    wait_until(cx, "the status line", |cx| {
        ws.read_with(cx, |ws, cx| ws.notice(cx).map(|n| n.text))
            == Some(gitpoulpi_i18n::msg::input::CANCELED.get().to_string())
    });
    assert!(fake.calls().is_empty(), "nothing is sent");
}

/// The pending auto-stash strip's "Resolve with AI" (the terminal UI's `AutoStashAiResolve`): the merge view
/// on the conflicted file, then the AI's suggestion for its first conflict once the file is open, as the
/// view's own Suggest does.
#[gpui_kit::test]
fn resolve_with_ai_on_the_auto_stash_strip_opens_the_merge_view_and_suggests(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common::{centre, click_at, drawn, settle};
    use gitpoulpi_core::domain::{Oid, OperationKind, StashId};
    use gitpoulpi_session::{PendingAutoStash, PendingAutoStashState, RepoState};
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    config_on(&["conflict_resolve"]);
    let fake = Fake::new("```\nfn two_both() {}\n```");
    use_client(&fake);
    let repo = conflicting_merge();
    // A stash of another file and the record of a conflicted put-back of `app.rs`.
    repo.git(&["merge", "--abort"]);
    std::fs::write(repo.root().join("note.txt"), "note\n").unwrap();
    repo.git(&["stash", "push", "-q", "-u"]);
    assert!(repo.try_git(&["merge", "side"]).is_none());
    let commit = Oid::from_hex(repo.git(&["rev-parse", "stash@{0}"]).trim()).unwrap();
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut file = RepoState::load(&path).unwrap_or_default();
    file.pending_auto_stash = Some(PendingAutoStash {
        paths: vec!["app.rs".into()],
        stash_id: StashId(0),
        stash_commit: Some(commit),
        reason: OperationKind::Merge,
        created_at: 0,
        state: PendingAutoStashState::Conflicted,
        error: None,
        after_operation: false,
    });
    file.save(&path).unwrap();
    let (window, ws) = open_log(cx, &repo, 3);
    wait_until(cx, "the record and the conflict", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.pending_auto_stash().is_some() && ws.right.read(cx).conflict_count() == 1
        })
    });
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(1920.0), gpui_kit::px(1200.0)));
    }
    settle(cx, window);
    assert!(drawn(cx, window, "stash-ai-resolve"), "AI on: offered");
    let p = centre(cx, window, "stash-ai-resolve");
    click_at(cx, window, p, gpui_kit::Modifiers::default());
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    let panel = ws.read_with(cx, |ws, _| ws.merge_view().cloned()).unwrap();
    wait_until(cx, "the suggestion", |cx| {
        panel.read_with(cx, |p, _| p.output_text().contains("fn two_both() {}"))
    });
    assert_eq!(fake.calls().len(), 1, "one request");
    assert!(
        fake.calls()[0].1.contains("two_main"),
        "the conflict is sent"
    );
}
