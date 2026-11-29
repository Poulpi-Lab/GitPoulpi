//! The machine's pages of Settings through the real window: the Launcher page's installation rows
//! (name, version, environment, written to this installation's entry after the shared checks), the MCP
//! page (the port of the bind in force, never a token), and the SSH page (a key pair generated in the
//! isolated home, "Forget all usernames and passwords" asking first and clearing the in-memory store).
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use std::sync::Arc;

use gitpoulpi_app::settings::{Action, Control, Page};
use gitpoulpi_config::{set_list_in_file, Config, ConfigPaths, Integration, IntegrationKind};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::integrations::{self, Env};
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_secrets::{InMemoryTokens, TokenStore};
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

fn key_where(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    want: impl Fn(&str) -> bool,
) -> String {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .and_then(|it| it.key.clone())
                .filter(|k| want(k)),
            _ => None,
        })
    })
    .expect("the row is on the page")
}

fn open(cx: &mut TestAppContext, window: AnyWindowHandle, page: Page) {
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(page), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(std::time::Duration::from_millis(60));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn the_machine_pages_write_the_installation_the_port_and_the_ssh_key(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let profile = Integration::new("lab", IntegrationKind::Gitlab, "https://gitlab.example.com");
    set_list_in_file(
        &paths.config_file(),
        "integrations",
        std::slice::from_ref(&profile),
    )
    .unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let tokens = Arc::new(InMemoryTokens::default());
    tokens.store(&profile.token_ref, "glpat-secret").unwrap();
    cx.update(|cx| {
        integrations::install(
            cx,
            Env {
                tokens: tokens.clone(),
                transport: None,
            },
        )
    });
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    let id = cx.update(|cx| {
        gitpoulpi_desktop::prefs::PrefsStore::get(cx)
            .identity()
            .id
            .clone()
    });

    // ---- Launcher: the installation's name goes to its own entry; a bad name says why.
    open(cx, window, Page::Launcher);
    let name = key_where(cx, window, |k| k == "installation.name");
    on_view(cx, window, |v, w, cx| v.type_in(&name, "Desk:top", w, cx));
    assert!(on_view(cx, window, |v, _, _| v.message().is_some()));
    assert!(Config::load(&paths.config_file())
        .unwrap()
        .installation
        .settings
        .get(&id)
        .is_none_or(|e| e.name.is_empty()));
    on_view(cx, window, |v, w, cx| v.type_in(&name, "Desktop", w, cx));
    let entry = |paths: &ConfigPaths| {
        Config::load(&paths.config_file())
            .unwrap()
            .installation
            .settings
            .get(&id)
            .cloned()
            .unwrap_or_default()
    };
    assert_eq!(entry(&paths).name, "Desktop");
    let version = key_where(cx, window, |k| k == "installation.name_with_version");
    on_view(cx, window, |v, w, cx| {
        v.edit(
            &version,
            gitpoulpi_desktop::settings::edit::Edit::Toggle(true),
            w,
            cx,
        )
    });
    assert!(entry(&paths).name_with_version);
    let env = key_where(cx, window, |k| k == "installation.env");
    on_view(cx, window, |v, w, cx| v.type_in(&env, "work", w, cx));
    assert_eq!(entry(&paths).env, "work");

    // ---- MCP: the port is the port of the bind in force; a word is refused.
    open(cx, window, Page::AgentsMcp);
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::AgentsMcp);
    let port = key_where(cx, window, |k| k == "mcp.port");
    on_view(cx, window, |v, w, cx| v.type_in(&port, "abc", w, cx));
    assert!(on_view(cx, window, |v, _, _| v.message().is_some()));
    on_view(cx, window, |v, w, cx| v.type_in(&port, "4477", w, cx));
    assert!(
        Config::load(&paths.config_file())
            .unwrap()
            .mcp
            .bind
            .ends_with(":4477"),
        "{:?}",
        Config::load(&paths.config_file()).unwrap().mcp.bind
    );
    // No row of the page ever shows a token.
    assert!(!on_view(cx, window, |v, _, _| {
        v.visible().iter().any(|l| match l {
            Vis::Item(p, i) => v.item(*p, *i).is_some_and(
                |it| matches!(&it.row.control, Control::Text(t) if t.contains("glpat")),
            ),
            _ => false,
        })
    }));

    // ---- SSH: a key pair is generated in the isolated home and its paths are stored.
    open(cx, window, Page::Ssh);
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::GenerateSshKey, w, cx)
    });
    settle(cx, 6);
    let private = Config::load(&paths.config_file())
        .unwrap()
        .ssh
        .private_key_path
        .clone()
        .unwrap_or_default();
    assert!(
        private.contains("gitpoulpi_") && std::path::Path::new(&private).exists(),
        "{private}"
    );
    assert!(on_view(cx, window, |v, _, _| v
        .message()
        .is_some_and(|m| !m.error)));

    // ---- Forget asks first: Cancel keeps the token, the answer clears it.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::ForgetCredentials, w, cx)
    });
    assert!(cx
        .update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap());
    press(cx, window, "1");
    settle(cx, 2);
    assert!(tokens.load(&profile.token_ref).unwrap().is_some());
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::ForgetCredentials, w, cx)
    });
    press(cx, window, "2");
    settle(cx, 4);
    assert!(tokens.load(&profile.token_ref).unwrap().is_none());
}
