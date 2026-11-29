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
    let launched = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Vec<String>>::new()));
    let sink = launched.clone();
    gitpoulpi_desktop::commands::file_ops::set_spawner(move |argv, _| {
        sink.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Ai), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    on_view(cx, window, |v, w, cx| {
        v.select_list_item(0, cx);
        v.press_action(Action::Ai(AiRowButton::OpenAgent), w, cx)
    });
    let runs = launched.lock().unwrap().clone();
    assert_eq!(runs.len(), 1, "one launch: {runs:?}");
    assert!(
        runs[0].iter().any(|a| a == "/bin/true"),
        "the agent is on the launcher's command line: {:?}",
        runs[0]
    );
}
