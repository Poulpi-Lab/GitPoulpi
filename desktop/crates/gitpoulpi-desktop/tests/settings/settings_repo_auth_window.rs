//! The SSH & credentials page of Settings through the real window: the page edits a draft, a token
//! command is confirmed first (verbatim, no default answer) and only then sent to the daemon, "Use
//! defaults" asks before it forgets the profile, the connection test shows its results with a close
//! control, and the repository's own settings (Post as) are saved at once.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use gitpoulpi_app::settings::repo_auth::{RaButton, RaTarget};
use gitpoulpi_app::settings::{Action, Page, Target};
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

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

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(std::time::Duration::from_millis(60));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
}

fn dialog_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
}

#[gpui_kit::test]
fn the_credentials_page_confirms_a_command_and_asks_before_defaults(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    let state_path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());

    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::RepoAuth), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, 5);
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::RepoAuth);
    assert!(on_view(cx, window, |v, _, _| v.auth().loaded));
    assert!(!on_view(cx, window, |v, _, _| v.auth().view.configured));

    // ---- A token command as the HTTPS source: the draft is dirty and nothing is sent yet.
    let source = key_of(cx, window, Target::RepoAuth(RaTarget::HttpsSource));
    // System, Account, Helper, Token command.
    on_view(cx, window, |v, w, cx| {
        v.edit(
            &source,
            gitpoulpi_desktop::settings::edit::Edit::Index(3),
            w,
            cx,
        )
    });
    let command = key_of(cx, window, Target::RepoAuth(RaTarget::Command));
    on_view(cx, window, |v, w, cx| {
        v.type_in(&command, "echo secret-token", w, cx)
    });
    assert!(on_view(cx, window, |v, _, _| v.auth().dirty()));
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::Test), w, cx)
    });
    assert!(
        on_view(cx, window, |v, _, _| v.auth().status.is_some()),
        "a test with unsaved edits says to save first"
    );

    // ---- Save asks first; Cancel (focused) sends nothing, the answer (Right, Enter) stores it.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::Save), w, cx)
    });
    assert!(dialog_open(cx, window), "the command is confirmed first");
    press(cx, window, "enter");
    settle(cx, 3);
    assert!(!on_view(cx, window, |v, _, _| v.auth().view.configured));
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::Save), w, cx)
    });
    press(cx, window, "right");
    press(cx, window, "enter");
    settle(cx, 6);
    assert!(
        on_view(cx, window, |v, _, _| v.auth().view.configured),
        "the daemon stored the profile"
    );
    assert!(!on_view(cx, window, |v, _, _| v.auth().dirty()));

    // ---- The test runs on the saved profile and shows its results; Esc closes the panel.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::Test), w, cx)
    });
    settle(cx, 8);
    assert!(
        !on_view(cx, window, |v, _, _| v.auth_results().is_empty()),
        "the results are shown"
    );
    on_view(cx, window, |v, _, cx| v.focus_list_line(cx));
    press(cx, window, "escape");
    assert!(on_view(cx, window, |v, _, _| v.auth_results().is_empty()));

    // ---- "Post as" is a setting of the repository, saved at once without a Save.
    let post_as = key_of(cx, window, Target::RepoAuth(RaTarget::PostAs));
    on_view(cx, window, |v, w, cx| v.type_in(&post_as, "robot", w, cx));
    let state = gitpoulpi_session::RepoState::load(&state_path).unwrap();
    assert_eq!(state.hosting_post_as.as_deref(), Some("robot"));

    // ---- "Use defaults" asks; Cancel keeps the profile, the answer forgets it.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::UseDefaults), w, cx)
    });
    assert!(dialog_open(cx, window));
    press(cx, window, "enter");
    settle(cx, 3);
    assert!(on_view(cx, window, |v, _, _| v.auth().view.configured));
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::UseDefaults), w, cx)
    });
    press(cx, window, "right");
    press(cx, window, "enter");
    settle(cx, 6);
    assert!(!on_view(cx, window, |v, _, _| v.auth().view.configured));
}
