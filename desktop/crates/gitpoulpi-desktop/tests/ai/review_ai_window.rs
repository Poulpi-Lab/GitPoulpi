//! Headless tests of the ✦ AI draft of the review: it runs only when asked (button, `s`, palette) and only
//! with AI on, a fake model stands in (no process, no socket), the answer is a draft the reviewer decides
//! (use it, edit its text, take the summary, discard it) and nothing reaches the host before the review is
//! submitted. The config is a temporary directory's; the AI state is process-wide, so one test at a time.
#![cfg(feature = "ai")]

use crate::review_common;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use gitpoulpi_core::domain::FileDiff;
use gitpoulpi_desktop::panels::review::Compose;
use gitpoulpi_hosting::{DiffSide, ReviewEvent};
use gitpoulpi_i18n::msg::review_ai as msg;
use gitpoulpi_link::review_ai::Done;
use gitpoulpi_link::review_ai_worker::FakeModel;
use gitpoulpi_link::review_model::{Item, Place, Sev};
use gitpoulpi_testkit::isolate_process_env;
use gpui_kit::AppContext as _;
use review_common::*;

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// AI on or off in the config the process reads (a profile only when `profile` is set).
fn ai_config(on: bool, profile: bool) {
    isolate_process_env();
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    let mut text = format!("[ai]\nenabled = {on}\n");
    if profile {
        text.push_str(
            "\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = \"/bin/true\"\nargs = []\n",
        );
    }
    std::fs::write(std::path::Path::new(&dir).join("config.toml"), text).unwrap();
}

fn item(line: u32, body: &str) -> Item {
    Item {
        id: 0,
        path: "src/lib.rs".into(),
        line,
        severity: Sev::Warning,
        body: body.into(),
        anchored: true,
        place: Some(Place {
            side: DiffSide::New,
            line,
            other_line: None,
            start_line: None,
        }),
        prefix: String::new(),
    }
}

fn answer() -> Done {
    Done {
        items: vec![item(2, "bug here"), item(3, "and here")],
        summary: "Adds a function.".into(),
        body: "Fix the two things.".into(),
        verdict: ReviewEvent::RequestChanges,
        cut: 0,
        left_out: 0,
        context_notes: Vec::new(),
    }
}

/// A fake model that counts its runs.
fn counting(runs: &Arc<AtomicUsize>) -> FakeModel {
    let runs = runs.clone();
    Arc::new(move |files: &[FileDiff]| {
        assert_eq!(files.len(), 2, "it is given the whole diff of the request");
        runs.fetch_add(1, Ordering::SeqCst);
        answer()
    })
}

fn pending(cx: &mut gpui_kit::TestAppContext, ws: &Ws) -> Vec<String> {
    view(cx, ws).read_with(cx, |v, _| {
        v.draft().comments.iter().map(|c| c.body.clone()).collect()
    })
}

type Ws = gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>;

/// Opens the review with a counting fake model; the draft is asked for with `s`.
fn start(
    cx: &mut gpui_kit::TestAppContext,
    host: &Host,
    repo: &gitpoulpi_testkit::FixtureRepo,
    runs: &Arc<AtomicUsize>,
) -> (gpui_kit::AnyWindowHandle, Ws) {
    let (window, ws) = open_review(cx, host, repo);
    view(cx, &ws).update(cx, |v, _| v.set_fake_model(Some(counting(runs))));
    focus_review(cx, window, &ws);
    (window, ws)
}

fn ask(cx: &mut gpui_kit::TestAppContext, window: gpui_kit::AnyWindowHandle, ws: &Ws) {
    key(cx, window, "s");
    // The key opens the Review options; Run starts the draft.
    hosting::submit(cx, window);
    wait_until(cx, "the draft", |cx| {
        view(cx, ws).read_with(cx, |v, _| v.ai_draft().has_draft())
    });
}

#[gpui_kit::test]
fn a_draft_is_made_only_when_asked_and_only_with_ai_on(cx: &mut gpui_kit::TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    ai_config(false, false);
    let host = Host::new();
    let repo = repo();
    let runs = Arc::new(AtomicUsize::new(0));
    let (window, ws) = start(cx, &host, &repo, &runs);
    // Off: the key and the palette row say why and ask nothing; nothing on the bar mentions AI.
    key(cx, window, "s");
    assert_eq!(notice(cx), msg::WHY_OFF.get());
    run(cx, window, "palette.review_suggest_review");
    assert_eq!(notice(cx), msg::WHY_OFF.get());
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    // On, and loaded: still nothing by itself.
    ai_config(true, false);
    cx.run_until_parked();
    assert_eq!(runs.load(Ordering::SeqCst), 0, "never by itself");
    ask(cx, window, &ws);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(notice(cx), msg::ready(2));
    let kept = stored(&repo)
        .ai
        .expect("the draft is kept for the next visit");
    assert_eq!(kept.items.len(), 2);
    assert_eq!(kept.body, "Fix the two things.");
    assert_eq!(kept.verdict, "request-changes");
    // Nothing was sent anywhere.
    assert_eq!(host.saw("submit") + host.saw("reply") + host.saw("post"), 0);
    // The palette row asks again.
    run(cx, window, "palette.review_suggest_review");
    hosting::submit(cx, window);
    wait_until(cx, "the second run", |_| runs.load(Ordering::SeqCst) == 2);
}

#[gpui_kit::test]
fn using_the_draft_adds_the_comments_and_fills_the_finish_form_and_submitting_spends_it(
    cx: &mut gpui_kit::TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    ai_config(true, false);
    let host = Host::new();
    let repo = repo();
    let runs = Arc::new(AtomicUsize::new(0));
    let (window, ws) = start(cx, &host, &repo, &runs);
    let v = view(cx, &ws);
    // Nothing to use yet.
    key(cx, window, "u");
    assert_eq!(notice(cx), msg::WHY_NO_DRAFT.get());
    ask(cx, window, &ws);
    key(cx, window, "u");
    assert_eq!(pending(cx, &ws), ["bug here", "and here"]);
    assert_eq!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::Finish)
    );
    assert_eq!(
        v.read_with(cx, |v, cx| v.composer_text(cx)),
        "Fix the two things."
    );
    assert_eq!(
        v.read_with(cx, |v, _| v.verdict()),
        ReviewEvent::RequestChanges
    );
    assert_eq!(host.saw("submit"), 0, "using the draft sends nothing");
    // Cancelling keeps the draft (its text and verdict), the suggestions are pending comments now.
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| v.cancel_compose(w, cx))
    })
    .unwrap();
    assert!(v.read_with(cx, |v, _| v.ai_draft().has_draft()));
    assert!(stored(&repo).ai.is_some());
    key(cx, window, "u");
    assert_eq!(pending(cx, &ws).len(), 2, "no suggestion is taken twice");
    send(cx, window, &ws);
    wait_until(cx, "the submission", |_| host.saw("submit") == 1);
    assert!(host
        .calls()
        .iter()
        .any(|c| c.contains("Fix the two things.")));
    wait_until(cx, "the spent draft", |cx| {
        v.read_with(cx, |v, _| !v.ai_draft().has_draft())
    });
    assert!(stored(&repo).ai.is_none(), "a submitted draft is gone");
}

#[gpui_kit::test]
fn the_text_is_edited_the_summary_taken_and_the_whole_draft_thrown_away(
    cx: &mut gpui_kit::TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    ai_config(true, false);
    let host = Host::new();
    let repo = repo();
    let runs = Arc::new(AtomicUsize::new(0));
    let (window, ws) = start(cx, &host, &repo, &runs);
    let v = view(cx, &ws);
    ask(cx, window, &ws);
    // t: the comment box on the review text; saving keeps it in the draft file.
    key(cx, window, "t");
    assert_eq!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::DraftText)
    );
    type_composer(cx, window, &ws, "My own words");
    send(cx, window, &ws);
    assert_eq!(
        v.read_with(cx, |v, _| v.ai_draft().body.clone()),
        "My own words"
    );
    assert_eq!(stored(&repo).ai.unwrap().body, "My own words");
    assert_eq!(notice(cx), msg::DRAFT_TEXT_SAVED.get());
    // i: the summary goes after what the Finish review text holds.
    key(cx, window, "i");
    assert_eq!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::Finish)
    );
    assert_eq!(
        v.read_with(cx, |v, cx| v.composer_text(cx)),
        "Adds a function."
    );
    assert_eq!(notice(cx), msg::SUMMARY_INSERTED.get());
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| v.cancel_compose(w, cx))
    })
    .unwrap();
    // The box holds typed text: the terminal's "Discard changes?" comes first, Discard closes the box.
    assert!(cx.update(|cx| gitpoulpi_desktop::dialogs::any_open(cx)));
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::dialogs::answer_open(1, w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    // N throws the draft away (the key is dismiss-all when there is none).
    key(cx, window, "shift-n");
    assert_eq!(notice(cx), msg::DRAFT_DISCARDED.get());
    assert!(!v.read_with(cx, |v, _| v.ai_draft().has_draft()));
    assert!(stored(&repo).ai.is_none());
    key(cx, window, "shift-n");
    assert_eq!(notice(cx), msg::WHY_NO_SUGGESTION.get());
    run(cx, window, "palette.review_discard_draft");
    assert_eq!(notice(cx), msg::WHY_NO_DRAFT.get());
}

#[gpui_kit::test]
fn escape_stops_a_run_and_its_answer_is_dropped(cx: &mut gpui_kit::TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    ai_config(true, false);
    let host = Host::new();
    let repo = repo();
    let release = Arc::new(AtomicBool::new(false));
    let (window, ws) = open_review(cx, &host, &repo);
    let v = view(cx, &ws);
    let gate = release.clone();
    v.update(cx, |v, _| {
        v.set_fake_model(Some(Arc::new(move |_: &[FileDiff]| {
            while !gate.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            answer()
        })))
    });
    focus_review(cx, window, &ws);
    key(cx, window, "s");
    hosting::submit(cx, window);
    assert!(v.read_with(cx, |v, _| v.ai_running()));
    // A second ask while one runs says so.
    key(cx, window, "s");
    assert_eq!(notice(cx), msg::WHY_BUSY.get());
    key(cx, window, "escape");
    assert_eq!(notice(cx), msg::CANCELED.get());
    assert!(!v.read_with(cx, |v, _| v.ai_running()));
    assert!(
        ws.read_with(cx, |ws, _| ws.review_is_open()),
        "Esc stopped the run, it did not close the review"
    );
    release.store(true, Ordering::SeqCst);
    std::thread::sleep(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    assert!(!v.read_with(cx, |v, _| v.ai_draft().has_draft()));
    // Esc with nothing running closes.
    key(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.review_is_open()));
}

/// A fake local agent program: keeps each prompt it is given (`prompt.1`, ...) and answers a draft. The
/// client seam (`ai::set_test_client`) skips the privacy pipeline, so the "What is sent" test needs the real
/// subprocess path.
struct Agent {
    dir: tempfile::TempDir,
    script: std::path::PathBuf,
}

impl Agent {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let script = gitpoulpi_testkit::fake_program::FakeProgram::new("agent")
            .answer(r#"{"verdict": "comment", "body": "Looks fine.", "suggestions": [{"path": "src/lib.rs", "line": 2, "body": "check this"}]}"#)
            .keep_prompts()
            .write(dir.path());
        Self { dir, script }
    }

    fn prompts(&self) -> Vec<String> {
        gitpoulpi_testkit::fake_program::kept_prompts(self.dir.path())
    }
}

#[gpui_kit::test]
fn the_what_is_sent_question_comes_first_and_cancel_sends_nothing(
    cx: &mut gpui_kit::TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    // The client seam is process-wide and a test of another file may have left its fake in: that fake
    // skips the privacy pipeline, so the request would run with no question at all.
    gitpoulpi_desktop::ai::set_test_client(None);
    let agent = Agent::new();
    isolate_process_env();
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    std::fs::write(
        std::path::Path::new(&dir).join("config.toml"),
        format!(
            "[ai]\nenabled = true\n\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '{}'\nargs = []\n",
            agent.script.display()
        ),
    )
    .unwrap();
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let v = view(cx, &ws);
    key(cx, window, "s");
    hosting::submit(cx, window);
    wait_until(cx, "the question", |cx| {
        cx.update(|cx| gitpoulpi_desktop::dialogs::any_open(cx))
    });
    // Cancel (the third answer): nothing is sent, nothing is drafted.
    answer_question(cx, window, 2);
    wait_until(cx, "the run to end", |cx| {
        !v.read_with(cx, |v, _| v.ai_running())
    });
    assert!(agent.prompts().is_empty(), "Cancel sends nothing");
    assert!(!v.read_with(cx, |v, _| v.ai_draft().has_draft()));
    // Send: the agent is asked once, with the diff, and its answer is the draft.
    key(cx, window, "s");
    hosting::submit(cx, window);
    wait_until(cx, "the question", |cx| {
        cx.update(|cx| gitpoulpi_desktop::dialogs::any_open(cx))
    });
    answer_question(cx, window, 0);
    wait_until(cx, "the draft", |cx| {
        v.read_with(cx, |v, _| v.ai_draft().has_draft())
    });
    let prompts = agent.prompts();
    assert_eq!(prompts.len(), 1);
    assert!(
        prompts[0].contains("fn b() { 1 }"),
        "the diff is in the request"
    );
    assert_eq!(v.read_with(cx, |v, _| v.ai_draft().items.len()), 1);
    assert_eq!(
        v.read_with(cx, |v, _| v.ai_draft().body.clone()),
        "Looks fine."
    );
}

#[gpui_kit::test]
fn the_review_options_open_first_run_with_the_choices_and_keep_them_when_asked(
    cx: &mut gpui_kit::TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    ai_config(true, false);
    let host = Host::new();
    let repo = repo();
    let runs = Arc::new(AtomicUsize::new(0));
    let (window, ws) = start(cx, &host, &repo, &runs);
    // The key only opens the dialog: nothing runs before Run.
    key(cx, window, "s");
    assert!(hosting::dialog_open(cx, window));
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    let form = hosting::form(cx);
    let title = form.read_with(cx, |f, _| f.spec().title.clone());
    assert!(title.contains("Review options"), "{title}");
    // Cancelling runs nothing and keeps nothing.
    key(cx, window, "escape");
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    // Untick CLAUDE.md, ask to keep the choices, run.
    key(cx, window, "s");
    let form = hosting::form(cx);
    let fields = form.read_with(cx, |f, _| f.spec().fields.len());
    // [run choice,] CLAUDE.md, AGENTS.md, extra file, no extra file, save.
    let (claude, save) = (fields - 5, fields - 1);
    form.update(cx, |f, cx| {
        f.set_check(claude, false, cx);
        f.set_check(save, true, cx);
    });
    hosting::submit(cx, window);
    wait_until(cx, "the draft", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.ai_draft().has_draft())
    });
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    let state = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(repo.root()),
    )
    .unwrap_or_default();
    assert_eq!(state.preferences.ai_review.include_claude_md, Some(false));
    assert_eq!(
        state.preferences.ai_review.include_agents_md, None,
        "what agrees with the global defaults is not pinned"
    );
    // The next dialog starts from the kept choice.
    key(cx, window, "s");
    let form = hosting::form(cx);
    let values = form.read_with(cx, |f, cx| f.values(cx));
    assert!(
        !values.check(claude),
        "CLAUDE.md stays unticked for this repository"
    );
}

/// "Run the agent in the repository" is the terminal UI's dropdown (its ▾ lists the three values, a
/// click picks one) and Browse sits beside the Extra file it fills, not at the bottom.
///
/// Falsified: with the run choice back to a `Field::choice` there is no ▾ to click; without
/// `tool_beside` Browse is drawn on the buttons' row.
#[gpui_kit::test]
fn the_run_choice_is_a_dropdown_and_browse_is_beside_the_extra_file(
    cx: &mut gpui_kit::TestAppContext,
) {
    use crate::gesture_common::{bounds, centre, click_at};
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    ai_config(true, true);
    let host = Host::new();
    let repo = repo();
    let runs = Arc::new(AtomicUsize::new(0));
    let (window, _ws) = start(cx, &host, &repo, &runs);
    key(cx, window, "s");
    let form = hosting::form(cx);
    let label = form.read_with(cx, |f, _| match &f.spec().fields[0] {
        gitpoulpi_desktop::form_dialog::Field::Combo { label, .. } => label.clone(),
        other => panic!("not a dropdown: {other:?}"),
    });
    assert_eq!(label, gitpoulpi_i18n::msg::review_options::RUN_LABEL.get());
    // Its label is left of it (the terminal UI's `label_w`); Extra file keeps its label above.
    crate::gesture_common::assert_label_beside(cx, window, 0, true);
    crate::gesture_common::assert_label_beside(cx, window, 3, false);
    let at = centre(cx, window, "form-combo-arrow-0");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    let rows = form.read_with(cx, |f, cx| f.combo_rows(0, cx));
    assert_eq!(rows.len(), 3, "{rows:?}");
    let at = centre(cx, window, "form-combo-0-1");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    assert_eq!(form.read_with(cx, |f, cx| f.values(cx)).text(0), "1");
    let browse = bounds(cx, window, "form-tool-browse");
    let submit = bounds(cx, window, "form-submit");
    assert!(
        browse.bottom() < submit.top(),
        "Browse is on a field's row: {browse:?} vs {submit:?}"
    );
}

/// The Review options carry the terminal UI's key line (`Tab next · Enter run · Ctrl+B browse`, no "clear
/// field") and its lit Run: the fill under the Run button is the accent, the line is drawn on the form.
///
/// Falsified: without `set_hints` the line is the generic `... Esc cancel` one; without `set_submit_lit`
/// the fill under Run is not the accent.
#[gpui_kit::test]
fn the_review_options_show_the_terminals_key_line_and_a_lit_run(cx: &mut gpui_kit::TestAppContext) {
    use crate::gesture_common::{bounds, drawn, fills, within};
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    ai_config(true, false);
    let host = Host::new();
    let repo = repo();
    let runs = Arc::new(AtomicUsize::new(0));
    let (window, _ws) = start(cx, &host, &repo, &runs);
    key(cx, window, "s");
    let form = hosting::form(cx);
    let line = form.read_with(cx, |f, _| f.hint_line());
    let want = format!(
        "Tab next \u{00b7} Enter {} \u{00b7} Ctrl+B browse",
        gitpoulpi_i18n::msg::review_options::HINT_RUN.get()
    );
    assert_eq!(line, want);
    assert!(drawn(cx, window, "form-hints"), "the key line is drawn");
    // Past the dialog's fade-in, so its own fills are painted.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    let run = bounds(cx, window, "form-submit");
    let accent = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().accent);
    let last = fills(cx, window)
        .into_iter()
        // The button's own fill (the dialog's scrim covers the whole window).
        .filter(|p| within(&p.bounds, &run))
        .filter(|p| p.bounds.contains(&run.center()))
        .max_by_key(|p| p.index)
        .unwrap_or_else(|| {
            let all: Vec<_> = fills(cx, window)
                .into_iter()
                .filter(|p| p.bounds.contains(&run.center()))
                .collect();
            panic!("no fill under Run {run:?}: {all:?}")
        });
    assert_eq!(last.color, accent, "Run is lit: {last:?}");
}
