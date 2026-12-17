//! Headless tests of "Write with AI" in the conversation's comment box and of `AI: Insert Prompt Variable`,
//! on the real main window against the fake host. The help is the review Overview's only, as the terminal
//! UI's (it binds it there and nowhere else): a conversation on its own has no button and `Alt+E` does
//! nothing there; inside a review's Overview AI off shows nothing and runs nothing, `Alt+E` opens the panel,
//! a draft is asked off the UI thread and fills the box in one undo step with the preview showing, Escape
//! stops a run (its answer never lands), the Recent list, the repository box and Refresh context, the "What
//! is sent" question before anything leaves, and the variables list that fills the instructions editor. A
//! fake client (the `ai::set_test_client` seam) stands in for the model, a fake agent program where "What
//! is sent" is the point; the config is a temporary directory's. Nothing opens a socket, and nothing is
//! posted: the draft is only text in the box until Send.
#![cfg(feature = "ai")]

use crate::gesture_common as g;
use crate::hosting_common;
use crate::review_common;

use std::sync::{Arc, Mutex, MutexGuard};

use gitpoulpi_desktop::ai;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::commands;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::panels::item::{ComposerMode, ItemView};
use gitpoulpi_i18n::msg;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use hosting_common::{choose, chooser_labels, wait_until};
use review_common::{key, open_review_on_overview, run, view, Host};

fn notice(cx: &mut TestAppContext, _ws: &Entity<Workspace>) -> String {
    review_common::notice(cx)
}

/// The AI state is process-wide (the config, the running request, the client): one test at a time.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// What stands in for the model: the client seam answers with `answer` after `hang` (never when it is
/// `None` and `hangs`), a fake agent program shows "What is sent".
struct Fake {
    answer: String,
    hangs: bool,
    seen: Mutex<Vec<(String, String)>>,
    agent: Option<(tempfile::TempDir, std::path::PathBuf)>,
}

#[async_trait::async_trait]
impl gitpoulpi_ai::AiClient for Fake {
    async fn complete(&self, system: &str, user: &str) -> gitpoulpi_ai::Result<String> {
        self.seen
            .lock()
            .unwrap()
            .push((system.to_string(), user.to_string()));
        if self.hangs {
            tokio::time::sleep(std::time::Duration::from_secs(600)).await;
        }
        Ok(self.answer.clone())
    }
}

impl Fake {
    fn new(answer: &str) -> Arc<Self> {
        Arc::new(Self {
            answer: answer.to_string(),
            hangs: false,
            seen: Mutex::default(),
            agent: None,
        })
    }

    fn hanging() -> Arc<Self> {
        Arc::new(Self {
            answer: "never".into(),
            hangs: true,
            seen: Mutex::default(),
            agent: None,
        })
    }

    /// The same answer from a fake agent program that keeps the prompts it was given on stdin.
    fn agent(answer: &str) -> Arc<Self> {
        let dir = tempfile::tempdir().unwrap();
        let script = gitpoulpi_testkit::fake_program::FakeProgram::new("agent")
            .answer(answer)
            .keep_prompts()
            .write(dir.path());
        Arc::new(Self {
            answer: String::new(),
            hangs: false,
            seen: Mutex::default(),
            agent: Some((dir, script)),
        })
    }

    /// The requests it was asked, oldest first (system text, user text).
    fn calls(&self) -> Vec<(String, String)> {
        let Some((dir, _)) = &self.agent else {
            return self.seen.lock().unwrap().clone();
        };
        let mut out = Vec::new();
        let mut n = 1;
        while let Ok(text) = std::fs::read_to_string(dir.path().join(format!("prompt.{n}"))) {
            out.push((String::new(), text));
            n += 1;
        }
        out
    }
}

/// Writes `config.toml` of the isolated config directory: AI `enabled`, and the fake as the profile.
fn configure(enabled: bool, fake: &Arc<Fake>, extra: &str) {
    ai::set_test_client(None);
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    // The Recent list is kept in the config directory, which the tests of a process share.
    let _ = std::fs::remove_file(std::path::Path::new(&dir).join("ai-hints.toml"));
    let command = match &fake.agent {
        Some((_, script)) => script.display().to_string(),
        None => "/bin/true".to_string(),
    };
    let text = format!(
        "[ai]\nenabled = {enabled}\n{extra}\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '{command}'\nargs = []\n"
    );
    std::fs::write(std::path::Path::new(&dir).join("config.toml"), text).unwrap();
    let client: Option<Arc<dyn gitpoulpi_ai::AiClient>> =
        fake.agent.is_none().then(|| fake.clone() as _);
    ai::set_test_client(client);
}

type Fixture = (
    AnyWindowHandle,
    Entity<Workspace>,
    gitpoulpi_testkit::FixtureRepo,
    Host,
);

/// Opens the review of request 1 on its Overview (the request's conversation, embedded) and waits for the
/// conversation to load; the AI config is written first.
fn open_issue(cx: &mut TestAppContext, enabled: bool, fake: &Arc<Fake>, extra: &str) -> Fixture {
    let host = Host::new();
    let repo = review_common::repo();
    configure(enabled, fake, extra);
    let (window, ws) = open_review_on_overview(cx, &host, &repo);
    let v = view(cx, &ws).read_with(cx, |v, _| v.conversation().clone());
    wait_until(cx, "the conversation", |cx| {
        v.read_with(cx, |v, _| {
            *v.phase() == gitpoulpi_desktop::panels::item::Phase::Ready && v.identity().is_some()
        })
    });
    (window, ws, repo, host)
}

/// The conversation the comment box is in: the review Overview's.
fn item(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<ItemView> {
    view(cx, ws).read_with(cx, |v, _| v.conversation().clone())
}

fn composer(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    let v = item(cx, ws);
    v.read_with(cx, |v, cx| v.composer_text(cx))
}

/// Opens the comment box with `text` typed in.
fn start_comment(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    text: &str,
) {
    let v = item(cx, ws);
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            v.start_new(w, cx);
            v.set_composer_text(text, w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn panel(
    cx: &mut TestAppContext,
    ws: &Entity<Workspace>,
) -> Entity<gitpoulpi_desktop::ai::write::WriteAi> {
    let v = item(cx, ws);
    v.read_with(cx, |v, _| v.ai_panel().cloned())
        .expect("the panel was made")
}

fn row_state(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    query: &'static str,
) -> (bool, Option<String>) {
    cx.update_window(window, |_, w, cx| {
        let ctx = commands::context::window_state(w, cx).palette_context();
        commands::palette::rows(query, ctx)
            .first()
            .map(|r| (r.dim, r.reason.as_ref().map(|s| s.to_string())))
            .expect("the row")
    })
    .unwrap()
}

#[gpui_kit::test]
fn with_ai_off_there_is_no_button_no_panel_and_nothing_runs(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("never asked");
    let (window, ws, _repo, host) = open_issue(cx, false, &fake, "");
    start_comment(cx, window, &ws, "a draft");
    // The palette says there is no text box with the help; Alt+E says AI is off.
    let (dim, _) = row_state(cx, window, "markdown editor: write with ai");
    assert!(dim, "the row is dimmed while AI is off");
    key(cx, window, "alt-e");
    assert!(
        notice(cx, &ws).contains("turned off"),
        "{}",
        notice(cx, &ws)
    );
    assert!(item(cx, &ws).read_with(cx, |v, _| v.ai_panel().is_none()));
    assert!(fake.calls().is_empty());
    assert_eq!(host.saw("post"), 0);
}

#[gpui_kit::test]
fn alt_e_opens_the_panel_and_a_draft_fills_the_box_in_one_undo_step_and_previews(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("Agreed. Could you add a failing test?");
    let (window, ws, _repo, host) = open_issue(
        cx,
        true,
        &fake,
        "[ai.sent_preview]\nhosting_reply = false\n",
    );
    start_comment(cx, window, &ws, "my own draft");
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    assert!(p.read_with(cx, |p, _| p.is_open()), "Alt+E opens it");
    assert!(
        p.read_with(cx, |p, _| p.improve()),
        "Improve my draft starts ticked: there is a text"
    );
    // The instruction, then Enter in the field drafts.
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| p.set_hint("agree and ask for a test", w, cx))
    })
    .unwrap();
    key(cx, window, "enter");
    wait_until(cx, "the draft", |cx| {
        composer(cx, &ws) == "Agreed. Could you add a failing test?"
    });
    // The request carried the instruction, the draft and the conversation.
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    let user = &calls[0].1;
    assert!(user.contains("agree and ask for a test"), "{user}");
    assert!(user.contains("my own draft"), "{user}");
    assert!(
        user.contains("Pull request #1"),
        "the request it is about: {user}"
    );
    // The preview shows it, nothing was posted, and the instruction is remembered.
    let v = item(cx, &ws);
    assert_eq!(v.read_with(cx, |v, _| v.mode()), ComposerMode::Preview);
    assert_eq!(host.saw("post"), 0, "the AI only drafts");
    assert_eq!(
        p.read_with(cx, |p, _| p.recent()),
        vec!["agree and ask for a test".to_string()]
    );
    assert!(!ai::running() || !p.read_with(cx, |p, _| p.running()));
    // One undo step gives the previous text back.
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            v.set_mode(ComposerMode::Write, cx);
            v.focus_composer(w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    key(cx, window, "ctrl-z");
    assert_eq!(composer(cx, &ws), "my own draft");
}

#[gpui_kit::test]
fn escape_stops_a_running_draft_and_its_answer_never_lands(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::hanging();
    let (window, ws, _repo, _host) = open_issue(
        cx,
        true,
        &fake,
        "[ai.sent_preview]\nhosting_reply = false\n",
    );
    start_comment(cx, window, &ws, "mine");
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    cx.update_window(window, |_, w, cx| p.update(cx, |p, cx| p.start(w, cx)))
        .unwrap();
    wait_until(cx, "the request", |_| !fake.calls().is_empty());
    assert!(p.read_with(cx, |p, _| p.running()));
    key(cx, window, "escape");
    assert!(!p.read_with(cx, |p, _| p.running()), "Escape stopped it");
    assert!(
        ws.read_with(cx, |ws, _| ws.review_is_open()),
        "and left the review open"
    );
    assert!(p.read_with(cx, |p, _| p.is_open()), "and kept the panel");
    assert_eq!(composer(cx, &ws), "mine", "nothing landed");
    // Escape again closes the panel.
    key(cx, window, "escape");
    assert!(!p.read_with(cx, |p, _| p.is_open()));
}

#[gpui_kit::test]
fn up_in_the_field_walks_the_recent_instructions(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("ok");
    let (window, ws, _repo, _host) = open_issue(
        cx,
        true,
        &fake,
        "[ai.sent_preview]\nhosting_reply = false\n",
    );
    start_comment(cx, window, &ws, "");
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    for hint in ["first", "second"] {
        cx.update_window(window, |_, w, cx| {
            p.update(cx, |p, cx| {
                p.set_hint(hint, w, cx);
                p.start(w, cx);
            })
        })
        .unwrap();
        wait_until(cx, "the draft", |cx| !p.read_with(cx, |p, _| p.running()));
        // The draft took the keyboard to the text: Alt+E, twice, brings the panel back to the field.
        let v = item(cx, &ws);
        cx.update_window(window, |_, w, cx| {
            v.update(cx, |v, cx| v.set_mode(ComposerMode::Write, cx));
            p.update(cx, |p, cx| p.open(w, cx));
        })
        .unwrap();
    }
    assert_eq!(
        p.read_with(cx, |p, _| p.recent()),
        vec!["second".to_string(), "first".to_string()]
    );
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| p.set_hint("", w, cx))
    })
    .unwrap();
    key(cx, window, "up");
    assert_eq!(p.read_with(cx, |p, cx| p.hint_text(cx)), "second");
    key(cx, window, "up");
    assert_eq!(p.read_with(cx, |p, cx| p.hint_text(cx)), "first");
    key(cx, window, "down");
    assert_eq!(p.read_with(cx, |p, cx| p.hint_text(cx)), "second");
    // The list is kept in the config directory for the next sitting.
    let dir = std::env::var("GITPOULPI_CONFIG_DIR").unwrap();
    let saved = gitpoulpi_link::md_ai::load_recent(std::path::Path::new(&dir));
    assert_eq!(saved.front().map(String::as_str), Some("second"));
}

#[gpui_kit::test]
fn the_repository_box_says_why_it_is_off_and_refresh_context_needs_it_ticked(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("ok");
    let (window, ws, _repo, _host) = open_issue(
        cx,
        true,
        &fake,
        "[ai.sent_preview]\nhosting_reply = false\n",
    );
    start_comment(cx, window, &ws, "");
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    // A fake agent has no read-only mode GitPoulpi trusts: the box is off, and a click says why.
    let choice = p.read_with(cx, |p, _| p.repo_choice());
    let gitpoulpi_link::md_ai::context::Choice::Disabled(why) = choice else {
        panic!("the box is disabled, got {choice:?}");
    };
    p.update(cx, |p, cx| p.toggle_repo(cx));
    assert_eq!(
        p.read_with(cx, |p, _| p.note().map(str::to_string)),
        Some(why.full().to_string())
    );
    assert!(!p.read_with(cx, |p, _| p.repo_on()));
    // Refresh Context has nothing to do, and the palette row says so.
    let (dim, reason) = row_state(cx, window, "markdown editor: refresh the ai context");
    assert!(dim);
    assert_eq!(
        reason.as_deref(),
        Some(msg::md_editor::WHY_NO_REPO_READ.get())
    );
    run(cx, window, "palette.composer_refresh_context");
    assert_eq!(notice(cx, &ws), msg::md_editor::WHY_NO_REPO_READ.get());
    // With the box ticked it forgets the sitting.
    p.update(cx, |p, cx| p.offer_repo_for_test(true, cx));
    let (dim, _) = row_state(cx, window, "markdown editor: refresh the ai context");
    assert!(!dim, "the row works while the box is ticked");
    run(cx, window, "palette.composer_refresh_context");
    assert_eq!(notice(cx, &ws), msg::md_editor::AI_REFRESHED.get());
    assert_eq!(p.read_with(cx, |p, _| p.exchange_len()), 0);
}

#[gpui_kit::test]
fn the_requests_of_a_sitting_go_back_to_the_model_until_refresh_context(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("second answer");
    let (window, ws, _repo, _host) = open_issue(
        cx,
        true,
        &fake,
        "[ai.sent_preview]\nhosting_reply = false\n",
    );
    start_comment(cx, window, &ws, "");
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    let ask = |cx: &mut TestAppContext, hint: &str| {
        cx.update_window(window, |_, w, cx| {
            p.update(cx, |p, cx| {
                p.set_hint(hint, w, cx);
                p.start(w, cx);
            })
        })
        .unwrap();
        wait_until(cx, "the request to end", |cx| {
            !p.read_with(cx, |p, _| p.running())
        });
    };
    ask(cx, "short");
    assert_eq!(p.read_with(cx, |p, _| p.exchange_len()), 1);
    ask(cx, "shorter");
    let calls = fake.calls();
    assert_eq!(calls.len(), 2);
    assert!(
        calls[1].1.contains("short"),
        "the first request is given back: {}",
        calls[1].1
    );
    p.update(cx, |p, cx| p.refresh_context(cx));
    assert_eq!(p.read_with(cx, |p, _| p.exchange_len()), 0);
}

#[gpui_kit::test]
fn what_is_sent_shows_the_prompt_and_cancel_sends_nothing(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::agent("Drafted by the agent.");
    let (window, ws, _repo, _host) = open_issue(cx, true, &fake, "");
    start_comment(cx, window, &ws, "");
    key(cx, window, "alt-e");
    let p = panel(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| {
            p.set_hint("thank them", w, cx);
            p.start(w, cx);
        })
    })
    .unwrap();
    wait_until(cx, "the question", |cx| {
        cx.update(|cx| dialogs::any_open(cx))
    });
    let lines: Vec<String> = cx
        .update(|cx| gitpoulpi_desktop::ai::sent_view::current(cx))
        .unwrap()
        .read_with(cx, |v, _| v.lines().into_iter().map(|(t, _)| t).collect());
    assert!(
        lines.iter().any(|l| l.contains("thank them")),
        "the real prompt is shown: {lines:?}"
    );
    assert!(fake.calls().is_empty(), "nothing left before the answer");
    // Tab and Shift+Tab walk the pane, the box and the buttons, as the terminal UI's dialog does (the
    // order is Pane, Don't show again, Send, Cancel; Send has the focus when it opens).
    {
        use gitpoulpi_desktop::ai::sent_view::Focus;
        let sent = cx
            .update(|cx| gitpoulpi_desktop::ai::sent_view::current(cx))
            .unwrap();
        crate::gesture_common::settle(cx, window);
        assert_eq!(sent.read_with(cx, |v, _| v.focus()), Focus::Send);
        let mut walked = Vec::new();
        for _ in 0..4 {
            key(cx, window, "tab");
            walked.push(sent.read_with(cx, |v, _| v.focus()));
        }
        assert_eq!(
            walked,
            [Focus::Cancel, Focus::Pane, Focus::Dont, Focus::Send],
            "Tab wraps round"
        );
        key(cx, window, "shift-tab");
        assert_eq!(sent.read_with(cx, |v, _| v.focus()), Focus::Dont);
        key(cx, window, "tab");
        assert_eq!(sent.read_with(cx, |v, _| v.focus()), Focus::Send);
    }
    // Cancel (the third answer): nothing is sent and nothing is applied.
    cx.update_window(window, |_, w, cx| dialogs::answer_open(2, w, cx))
        .unwrap();
    wait_until(cx, "the run to end", |cx| {
        !p.read_with(cx, |p, _| p.running())
    });
    assert!(fake.calls().is_empty(), "Cancel sends nothing");
    assert_eq!(composer(cx, &ws), "");
    // Send (the first answer): the agent is asked and the draft lands.
    cx.update_window(window, |_, w, cx| p.update(cx, |p, cx| p.start(w, cx)))
        .unwrap();
    wait_until(cx, "the question", |cx| {
        cx.update(|cx| dialogs::any_open(cx))
    });
    cx.update_window(window, |_, w, cx| dialogs::answer_open(0, w, cx))
        .unwrap();
    wait_until(cx, "the draft", |cx| {
        composer(cx, &ws) == "Drafted by the agent."
    });
    assert_eq!(fake.calls().len(), 1);
}

#[gpui_kit::test]
fn insert_prompt_variable_fills_the_instructions_editor_and_saves_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("unused");
    let (window, _ws, _repo, _host) = open_issue(cx, true, &fake, "");
    cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::write_config_file(cx, |path| {
            gitpoulpi_config::set_in_file(path, "ai.global_instructions", "Answer briefly. ")
                .map(|_| ())
        })
        .unwrap()
    });
    run(cx, window, "palette.ai_insert_prompt_variable");
    // The editor is open with the list showing over it; choosing a variable puts it at the caret.
    let labels = chooser_labels(cx);
    assert!(
        labels.iter().any(|l| l.starts_with("${repo}")),
        "{labels:?}"
    );
    choose(cx, window, "${repo}");
    let f = cx
        .update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .expect("the editor is open");
    let text = f.read_with(cx, |f, cx| f.values(cx).texts[0].clone());
    assert!(text.contains("${repo}"), "{text}");
    assert!(text.contains("Answer briefly."), "{text}");
    cx.update_window(window, |_, w, cx| f.update(cx, |f, cx| f.submit(w, cx)))
        .unwrap();
    cx.run_until_parked();
    let saved = cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::get(cx)
            .common()
            .ai
            .global_instructions
            .clone()
    });
    assert!(
        saved.contains("${repo}") && saved.contains("Answer briefly."),
        "{saved}"
    );
}

#[gpui_kit::test]
fn with_ai_off_insert_prompt_variable_is_dimmed(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("unused");
    let (window, _ws, _repo, _host) = open_issue(cx, false, &fake, "");
    let rows = cx
        .update_window(window, |_, w, cx| {
            let ctx = commands::context::window_state(w, cx).palette_context();
            commands::palette::rows("insert prompt variable", ctx)
        })
        .unwrap();
    assert!(rows
        .iter()
        .all(|r| r.dim || !r.label.contains("Prompt Variable")));
}

/// A conversation on its own (not a review's Overview) has no "Write with AI": no button over its comment
/// box, `Alt+E` does nothing, and the palette row finds no text box with the help, as the terminal UI's
/// (only `review_view/overview.rs` binds the help). Inside the review's Overview the button is there and a
/// click on it opens the panel. Falsified: with `ItemView::ai_button` drawing outside a review again,
/// `item-ai` is drawn over the issue's comment box.
#[gpui_kit::test]
fn only_a_reviews_conversation_has_write_with_ai(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("never asked");
    let host = hosting_common::Host::new();
    let repo = hosting_common::repo();
    configure(true, &fake, "[ai.sent_preview]\nhosting_reply = false\n");
    let (window, ws) = hosting_common::open(cx, &repo, &host, true);
    hosting_common::focus_sections(cx, window, &ws);
    hosting_common::select_item(cx, &ws, "#10");
    hosting_common::key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.item().is_some_and(|v| {
                *v.read(cx).phase() == gitpoulpi_desktop::panels::item::Phase::Ready
            })
        })
    });
    let v = ws.read_with(cx, |ws, _| ws.item().cloned()).unwrap();
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            v.start_new(w, cx);
            v.set_composer_text("a draft", w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    g::settle(cx, window);
    assert!(
        g::drawn(cx, window, "item-dock-modes"),
        "the comment box is open"
    );
    assert!(
        !g::drawn(cx, window, "item-ai"),
        "no Write with AI on its own"
    );
    hosting_common::key(cx, window, "alt-e");
    assert!(
        v.read_with(cx, |v, _| v.ai_panel().is_none()),
        "Alt+E does nothing"
    );
    let (dim, _) = row_state(cx, window, "markdown editor: write with ai");
    assert!(dim, "the palette row finds no text box with the help");
    assert!(fake.calls().is_empty());
}

/// Inside the review's Overview the button over the comment box is drawn, and a click on it opens the panel.
/// Falsified: with the help bound nowhere, `item-ai` is not drawn.
#[gpui_kit::test]
fn the_reviews_conversation_has_the_button_and_a_click_opens_the_panel(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("never asked");
    let (window, ws, _repo, _host) = open_issue(
        cx,
        true,
        &fake,
        "[ai.sent_preview]\nhosting_reply = false\n",
    );
    start_comment(cx, window, &ws, "mine");
    g::settle(cx, window);
    assert!(
        g::drawn(cx, window, "item-ai"),
        "the review's conversation has it"
    );
    let at = g::centre(cx, window, "item-ai");
    g::click_at(cx, window, at, Default::default());
    g::settle(cx, window);
    assert!(
        panel(cx, &ws).read_with(cx, |p, _| p.is_open()),
        "the click opens it"
    );
}

/// The panel's label as the terminal UI draws it (`md_editor/ai.rs`): bold, in the text colour.
///
/// Falsified: with the old semibold label in the accent colour, it is not the bold width.
#[gpui_kit::test]
fn the_panel_label_is_bold_as_the_terminal_ui(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _g = serial();
    let fake = Fake::new("ok");
    let (window, ws, _repo, _host) = open_issue(cx, true, &fake, "");
    start_comment(cx, window, &ws, "draft");
    key(cx, window, "alt-e");
    assert!(panel(cx, &ws).read_with(cx, |p, _| p.is_open()));
    assert!(g::is_bold(cx, window, "write-ai-label"));
}
