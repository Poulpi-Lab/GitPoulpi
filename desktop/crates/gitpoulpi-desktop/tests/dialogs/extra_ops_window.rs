//! Headless tests of three more palette commands of `commands::extra_ops` on the real main window:
//! `Composer: Move File to Commit...` (and the key `m`), `AI: Open the Agent...` and `Sensitive Files: Show
//! in File`. Fake agent and terminal are scripts of a temporary folder; nothing real opens, no socket.

use crate::commit_ops_common;

use std::sync::{Mutex, MutexGuard};

use commit_ops_common::*;
use gitpoulpi_desktop::commands::context::window_state;
use gitpoulpi_desktop::dialogs;
use gpui_kit::{AppContext as _, TestAppContext};

/// The prefs, the author and the question flag are process state.
static LOCK: Mutex<()> = Mutex::new(());

fn guard() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn dialog_choices(cx: &mut TestAppContext) -> Vec<String> {
    cx.update(|cx| dialogs::current(cx))
        .map(|d| {
            d.read_with(cx, |d, _| {
                d.spec().choices.iter().map(|c| c.label.clone()).collect()
            })
        })
        .unwrap_or_default()
}

fn dialogs_open(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| dialogs::current(cx).is_some())
}

#[cfg(feature = "ai")]
#[gpui_kit::test]
fn composer_move_file_lists_the_other_commits_and_a_new_one_and_the_key_m_opens_it(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::ai::compose;
    use gitpoulpi_i18n::msg::compose_ui as cm;
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    // No composer open: the status line says what to open first.
    run(cx, window, "palette.composer_move_file");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::palette::WHY_OPEN_THE_COMMIT_COMPOSER_REVIEW_FIRST_AI_SPLIT.get()
    );
    let plan = vec![
        (
            "one".to_string(),
            vec!["a.txt".to_string(), "b.txt".to_string()],
        ),
        ("two".to_string(), vec!["c.txt".to_string()]),
    ];
    let view = cx
        .update_window(window, |_, w, cx| compose::open(plan, w, cx, |_, _, _| {}))
        .unwrap();
    cx.run_until_parked();
    let state = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| window_state(w, cx))
            .unwrap()
    };
    let s = state(cx);
    assert!(s.compose_open && !s.compose_file, "no file is selected yet");
    let ctx = s.palette_context();
    assert!(ctx.compose_open && !ctx.compose_file);
    // Without a selected file the review says so and opens no list.
    run(cx, window, "palette.composer_move_file");
    assert!(!dialogs_open(cx));
    assert!(view.read_with(cx, |v, _| v.error().is_some()));
    // A click on a file selects it: the row is available and lists the other commit and a new one.
    cx.update_window(window, |_, w, cx| {
        view.update(cx, |v, cx| v.select_file(0, 0, w, cx))
    })
    .unwrap();
    assert!(state(cx).compose_file);
    run(cx, window, "palette.composer_move_file");
    assert_eq!(
        dialog_choices(cx),
        vec![
            "2. two".to_string(),
            cm::NEW_COMMIT_OPTION.get().to_string()
        ]
    );
    answer(cx, window, 0);
    let plan = view.read_with(cx, |v, cx| v.plan(cx));
    assert_eq!(plan.items[0].files, ["b.txt"]);
    assert_eq!(plan.items[1].files, ["c.txt", "a.txt"]);
    assert_eq!(view.read_with(cx, |v, _| v.selected()), Some((1, 1)));
    // The key m, with the review holding the keyboard, opens the list again; "a new commit" splits it out.
    press(cx, window, "m");
    assert_eq!(
        dialog_choices(cx),
        vec![
            "1. one".to_string(),
            cm::NEW_COMMIT_OPTION.get().to_string()
        ]
    );
    answer(cx, window, 1);
    cx.run_until_parked();
    let plan = view.read_with(cx, |v, cx| v.plan(cx));
    assert_eq!(plan.items.len(), 3);
    assert_eq!(plan.items[1].files, ["c.txt"]);
    assert_eq!(plan.items[2].files, ["a.txt"]);
    assert_eq!(
        plan.items
            .iter()
            .map(|i| i.message.clone())
            .collect::<Vec<_>>(),
        ["one", "two", cm::NEW_COMMIT_MESSAGE.get()]
    );
}

#[cfg(all(unix, feature = "ai"))]
#[gpui_kit::test]
fn open_the_agent_starts_the_default_profiles_agent_through_the_users_terminal(
    cx: &mut TestAppContext,
) {
    use std::os::unix::fs::PermissionsExt as _;
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let log = prefs.path().join("launched.txt");
    let script = |name: &str| {
        let path = prefs.path().join(name);
        std::fs::write(
            &path,
            format!("#!/bin/sh\necho \"{name} $@\" >> '{}'\n", log.display()),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    };
    let (term, agent) = (script("term"), script("agent"));
    // A default local agent profile, and a terminal template that records what it is asked to run.
    std::fs::write(
        prefs.path().join("config.toml"),
        format!(
            "[ui]\nterminal_launch = \"custom\"\nterminal_launch_command = \"{term} here {{{{repo}}}}\"\n\n\
[ai]\nenabled = true\ndefault_profile = \"fake\"\n\n\
[[ai.profiles]]\nid = \"fake\"\nname = \"Fake agent\"\nkind = \"local_agent\"\ncommand = '{agent}'\nargs = []\n"
        ),
    )
    .unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, window, "palette.ai_open_agent");
    wait_until(cx, "the terminal", |_| log.exists());
    let launched = std::fs::read_to_string(&log).unwrap();
    assert!(launched.starts_with("term here"), "{launched}");
}

#[cfg(feature = "ai")]
#[gpui_kit::test]
fn open_the_agent_without_a_profile_says_there_is_no_agent(cx: &mut TestAppContext) {
    let _lock = guard();
    let prefs = tempfile::tempdir().unwrap();
    let repo = repo_with_side();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, window, "palette.ai_open_agent");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::ai_page::OPEN_AGENT_NO_AGENT.get()
    );
}
