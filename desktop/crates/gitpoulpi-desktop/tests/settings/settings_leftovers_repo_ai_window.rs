//! The repository's AI page has the code review context rows inside its Code review block, as the terminal
//! UI has them: each an override of the global value, Browse, "No extra file", and a Reset button while
//! the repository keeps values of its own. Pressed with real clicks; written to the repository's state.

#![cfg(feature = "ai")]

use crate::gesture_common::{bounds, click_at, reveal, settle};
use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::{ConfigPaths, RunInRepo};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::form_dialog::Chooser;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_i18n::msg::{ai_page as t, review_options as msg};
use gitpoulpi_session::RepoState;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx.update(|cx| settings::current(cx)).expect("open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    settle(cx, window);
    out
}

fn rows(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<(Option<String>, String)> {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v
                    .item(*p, *i)
                    .map(|it| (it.key.clone(), it.row.label.clone())),
                _ => None,
            })
            .collect()
    })
}

fn click_button(cx: &mut TestAppContext, window: AnyWindowHandle, label: &str) {
    let ix = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .position(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).is_some_and(|it| {
                    it.row.label == label && matches!(it.row.control, Control::Buttons(_))
                }),
                _ => false,
            })
            .unwrap_or_else(|| panic!("no button row `{label}`"))
    });
    let sel = format!("set-btn-{ix}-0");
    reveal(cx, window, &sel);
    let at = bounds(cx, window, &sel).center();
    click_at(cx, window, at, Modifiers::default());
}

#[gpui_kit::test]
fn the_repository_ai_page_has_the_code_review_rows_and_writes_them_to_the_repo_state(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(paths.config_file(), "[ai]\nenabled = true\n").unwrap();
    let state_path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::RepoAi), w, cx);
    })
    .unwrap();
    settle(cx, window);

    // ---- The rows sit inside the Code review block, in the terminal's order, with no Reset yet.
    let labels: Vec<String> = rows(cx, window).into_iter().map(|(_, l)| l).collect();
    let at = labels
        .iter()
        .position(|l| l == msg::RUN_LABEL.get())
        .expect("the run row");
    assert_eq!(
        labels[at..at + 6],
        [
            msg::RUN_LABEL.get(),
            msg::CLAUDE_LABEL.get(),
            msg::AGENTS_LABEL.get(),
            msg::EXTRA_LABEL.get(),
            gitpoulpi_i18n::msg::dialog::BROWSE.get(),
            msg::NO_EXTRA_LABEL.get(),
        ]
    );
    assert!(!labels.iter().any(|l| l == t::RESET_TO_GLOBAL.get()));

    // ---- A pick writes the repository's own value; the Reset button appears.
    let key = |name: &str| format!("@ai-review:{name}");
    on_view(cx, window, |v, w, cx| {
        v.edit(&key("run"), Edit::Index(2), w, cx)
    });
    on_view(cx, window, |v, w, cx| {
        v.edit(&key("claude"), Edit::Index(1), w, cx)
    });
    let own = RepoState::load(&state_path).unwrap().preferences.ai_review;
    assert_eq!(own.run_in_repository, Some(RunInRepo::Yes));
    assert_eq!(own.include_claude_md, Some(true));
    assert!(rows(cx, window)
        .iter()
        .any(|(_, l)| l == t::RESET_TO_GLOBAL.get()));

    // ---- Browse: a file inside the repository is kept relative to its root.
    let inside = repo.root().join("docs/notes.md");
    cx.update(|cx| {
        let inside = inside.clone();
        cx.set_global(Chooser(std::rc::Rc::new(move |_| Some(inside.clone()))))
    });
    click_button(cx, window, gitpoulpi_i18n::msg::dialog::BROWSE.get());
    let own = RepoState::load(&state_path).unwrap().preferences.ai_review;
    assert_eq!(own.extra_file.as_deref(), Some("docs/notes.md"));
    // "No extra file" and a file exclude each other.
    on_view(cx, window, |v, w, cx| {
        v.edit(&key("no_extra"), Edit::Toggle(true), w, cx)
    });
    let own = RepoState::load(&state_path).unwrap().preferences.ai_review;
    assert_eq!(own.no_extra_file, Some(true));
    assert_eq!(own.extra_file, None);

    // ---- Reset to global drops all of it.
    click_button(cx, window, t::RESET_TO_GLOBAL.get());
    assert!(RepoState::load(&state_path)
        .unwrap()
        .preferences
        .ai_review
        .is_empty());
    assert!(!rows(cx, window)
        .iter()
        .any(|(_, l)| l == t::RESET_TO_GLOBAL.get()));
}
