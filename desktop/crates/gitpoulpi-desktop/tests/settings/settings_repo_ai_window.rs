//! Repo-Specific Settings > AI through the real window: the repository's instructions, the profile of an
//! action and its own instructions are written to the repository's `repo-state.toml` (never to
//! `config.toml`), and "Reset to global" drops an override.
//!
//! The keymap and the language are process-wide, so this binary holds one test.
#![cfg(feature = "ai")]

use gitpoulpi_app::settings::ai::{AiRowButton, AiRowTarget, AiScope, AiSection};
use gitpoulpi_app::settings::{Action, Page, Target};
use gitpoulpi_config::{AiAction, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_session::RepoState;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

fn key_of(cx: &mut TestAppContext, window: AnyWindowHandle, target: Target) -> String {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| it.row.target == target)
                .and_then(|it| it.key.clone()),
            _ => None,
        })
    })
    .unwrap_or_else(|| panic!("no row for {target:?}"))
}

#[gpui_kit::test]
fn the_repo_ai_page_writes_overrides_to_the_repository_state(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(
        paths.config_file(),
        "[ai]\nenabled = true\n\n[[ai.profiles]]\nid = \"fake\"\nname = \"Fake\"\nkind = \"local_agent\"\ncommand = \"/bin/true\"\nargs = []\n",
    )
    .unwrap();
    let state_path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::RepoAi), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::RepoAi);

    // The repository's instructions.
    let general = key_of(
        cx,
        window,
        Target::Ai(AiRowTarget::Instructions(AiScope::Repo, AiSection::Global)),
    );
    on_view(cx, window, |v, w, cx| {
        v.type_in(&general, "Use the glossary.", w, cx)
    });
    let state = RepoState::load(&state_path).unwrap();
    assert_eq!(state.preferences.ai_instructions.text, "Use the glossary.");
    // The instructions are a several-line area (the terminal's `area_lines`: its label, then the text in
    // up to five framed rows), not a one-line field: a one-line text takes one row.
    let held = on_view(cx, window, |v, _, cx| {
        v.area_of(&general).map(|a| a.read(cx).value().to_string())
    });
    assert_eq!(held.as_deref(), Some("Use the glossary."));
    let areas: Vec<usize> = (0..80)
        .filter(|ix| crate::gesture_common::drawn(cx, window, &format!("set-area-{ix}")))
        .collect();
    assert!(!areas.is_empty(), "an area row is drawn");
    let h = crate::gesture_common::size_of(cx, window, &format!("set-area-{}", areas[0])).height;
    assert!(
        h > gpui_kit::px(10.0) && h < gpui_kit::px(50.0),
        "one row for a one-line text, got {h:?}"
    );

    // An action's profile: "Use global" is first, the profile "fake" next.
    let profile = key_of(
        cx,
        window,
        Target::Ai(AiRowTarget::ActionProfile(
            AiScope::Repo,
            AiAction::CommitMessage,
        )),
    );
    on_view(cx, window, |v, w, cx| {
        v.edit(&profile, Edit::Index(1), w, cx)
    });
    let state = RepoState::load(&state_path).unwrap();
    assert_eq!(
        state.preferences.ai_overrides["commit_message"].profile,
        "fake"
    );
    assert!(
        !std::fs::read_to_string(paths.config_file())
            .unwrap()
            .contains("commit_message"),
        "nothing goes to config.toml"
    );

    // Reset to global drops the override.
    on_view(cx, window, |v, w, cx| {
        v.press_action(
            Action::Ai(AiRowButton::ResetRepo(AiAction::CommitMessage)),
            w,
            cx,
        )
    });
    let state = RepoState::load(&state_path).unwrap();
    assert!(!state
        .preferences
        .ai_overrides
        .contains_key("commit_message"));

    // ---- "Open the agent..." starts the profile's agent in a terminal (recorded, nothing runs).
    // The terminal is a fake program of a temp dir that records its arguments: `$TERMINAL` on Linux,
    // `wt` first on PATH on Windows (the platform terminal there when it is on PATH).
    let tools = tempfile::tempdir().unwrap();
    let log = tools.path().join("launch.log");
    let name = if cfg!(windows) { "wt" } else { "term" };
    let term = gitpoulpi_testkit::fake_program::FakeProgram::new(name)
        .log_args(&log, "")
        .write(tools.path());
    let old_path = std::env::var_os("PATH");
    if cfg!(windows) {
        let mut dirs = vec![tools.path().to_path_buf()];
        dirs.extend(std::env::split_paths(&old_path.clone().unwrap_or_default()));
        std::env::set_var("PATH", std::env::join_paths(dirs).unwrap());
    } else {
        std::env::set_var("TERMINAL", &term);
    }
    cx.update_window(window, |_, w, cx| {
        let view = settings::open(Some(Page::Ai), w, cx);
        view.update(cx, |v, cx| v.set_sub_tab(settings::SubTab::List, w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    on_view(cx, window, |v, w, cx| {
        v.select_list_item(0, cx);
        v.press_action(Action::Ai(AiRowButton::OpenAgent), w, cx)
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let text = loop {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        if !text.is_empty() || std::time::Instant::now() > deadline {
            break text;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    if let Some(path) = old_path {
        std::env::set_var("PATH", path);
    }
    assert_eq!(text.lines().count(), 1, "one launch: {text:?}");
    assert!(
        text.contains("/bin/true"),
        "the agent is on the launcher's command line: {text:?}"
    );
}
