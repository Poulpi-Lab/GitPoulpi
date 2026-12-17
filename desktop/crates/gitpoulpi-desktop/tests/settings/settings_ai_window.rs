//! The AI page of Settings through the real window: the list of connection profiles (add, kind, a
//! local agent's type from the catalog and the options of the arguments), the key (typed in a masked
//! form, stored only in the credential helper, never in a row or a file) and the connection test, with a
//! fake client and no socket.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

#![cfg(feature = "ai")]

use std::sync::{Arc, Mutex};

use gitpoulpi_ai::AiClient;
use gitpoulpi_app::settings::ai::{AiRowButton, AiRowTarget, TestView};
use gitpoulpi_app::settings::lists::ListOp;
use gitpoulpi_app::settings::{Action, Control, Page, Target};
use gitpoulpi_config::{AiProviderKind, Config, ConfigPaths};
use gitpoulpi_desktop::ai;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::form_dialog;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::integrations::{self, Env};
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_secrets::{InMemoryTokens, TokenStore};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

/// Answers every request; the test connection only needs it to answer.
struct Fake {
    fail: Mutex<bool>,
}

#[async_trait::async_trait]
impl AiClient for Fake {
    async fn complete(&self, _: &str, _: &str) -> gitpoulpi_ai::Result<String> {
        if *self.fail.lock().unwrap() {
            Err(gitpoulpi_ai::Error::Invalid("no route to the model".into()))
        } else {
            Ok("OK".into())
        }
    }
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

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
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
fn the_ai_page_edits_profiles_keeps_keys_secret_and_tests_the_connection(cx: &mut TestAppContext) {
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
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    // No keychain and no network: an in-memory store and a fake client.
    let tokens = Arc::new(InMemoryTokens::default());
    cx.update(|cx| {
        integrations::install(
            cx,
            Env {
                tokens: tokens.clone(),
                transport: None,
            },
        )
    });
    let fake = Arc::new(Fake {
        fail: Mutex::new(false),
    });
    let client: Arc<dyn AiClient> = fake.clone();
    ai::set_test_client(Some(client));
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    cx.update_window(window, |_, w, cx| {
        let view = settings::open(Some(Page::Ai), w, cx);
        view.update(cx, |v, cx| v.set_sub_tab(settings::SubTab::List, w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, 3);
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Ai);
    assert!(on_view(cx, window, |v, _, _| v.list_pane().is_some()));

    // ---- Add a profile; the provider choice makes it a local agent; the catalog gives its type.
    let n0 = config(&paths).ai.profiles.len();
    on_view(cx, window, |v, w, cx| v.list_op(ListOp::Add(None), w, cx));
    assert_eq!(config(&paths).ai.profiles.len(), n0 + 1);
    let at = n0;
    let kind = key_of(cx, window, Target::Ai(AiRowTarget::ProfileKind));
    let local = AiProviderKind::ALL
        .iter()
        .position(|k| *k == AiProviderKind::LocalAgent)
        .unwrap();
    on_view(cx, window, |v, w, cx| {
        v.edit(&kind, Edit::Index(local), w, cx)
    });
    assert_eq!(
        config(&paths).ai.profiles[at].kind,
        AiProviderKind::LocalAgent
    );
    let harness = key_of(cx, window, Target::Ai(AiRowTarget::ProfileHarness));
    on_view(cx, window, |v, w, cx| {
        v.edit(&harness, Edit::Text("codex".into()), w, cx)
    });
    let p = &config(&paths).ai.profiles[at];
    assert_eq!(p.harness, "codex");
    assert_eq!(p.command, "codex", "picking a type writes its command");
    // An option of the arguments toggles its flags in and out.
    let options = key_of(cx, window, Target::Ai(AiRowTarget::ProfileOptions));
    let before = config(&paths).ai.profiles[at].active_args().to_vec();
    on_view(cx, window, |v, w, cx| {
        v.edit(&options, Edit::Text("0".into()), w, cx)
    });
    assert_ne!(
        config(&paths).ai.profiles[at].active_args().to_vec(),
        before
    );
    // A timeout that is no number is refused with the reason, nothing is written.
    let timeout = key_of(cx, window, Target::Ai(AiRowTarget::ProfileTimeout));
    on_view(cx, window, |v, w, cx| v.type_in(&timeout, "soon", w, cx));
    assert!(on_view(cx, window, |v, _, _| v.message().is_some()));

    // ---- The connection test runs off the thread and the row says how it went.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::Ai(AiRowButton::Test), w, cx)
    });
    settle(cx, 6);
    assert_eq!(
        on_view(cx, window, |v, _, cx| v.ai_test_state(cx).cloned()),
        Some(TestView::Ok)
    );
    *fake.fail.lock().unwrap() = true;
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::Ai(AiRowButton::Test), w, cx)
    });
    settle(cx, 6);
    assert!(matches!(
        on_view(cx, window, |v, _, cx| v.ai_test_state(cx).cloned()),
        Some(TestView::Failed(_))
    ));

    // ---- An HTTP provider's key goes only into the credential helper and is never shown.
    let openai = AiProviderKind::ALL
        .iter()
        .position(|k| *k == AiProviderKind::OpenAi)
        .unwrap();
    on_view(cx, window, |v, w, cx| {
        v.edit(&kind, Edit::Index(openai), w, cx)
    });
    let key_row = key_of(cx, window, Target::Ai(AiRowTarget::ProfileKey));
    assert!(
        on_view(cx, window, |v, _, _| v.input_of(&key_row).is_none()),
        "the key row has no text input"
    );
    on_view(cx, window, |v, w, cx| v.open_ai_key_form(w, cx));
    let form = cx
        .update(|cx| form_dialog::current(cx))
        .expect("the key form");
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| f.set_text(0, "sk-very-secret", w, cx));
        form.update(cx, |f, cx| f.submit(w, cx));
    })
    .unwrap();
    settle(cx, 4);
    let token_ref = config(&paths).ai.profiles[at].token_ref.clone();
    assert!(!token_ref.is_empty());
    assert_eq!(
        tokens.load(&token_ref).unwrap().as_deref(),
        Some("sk-very-secret")
    );
    assert_eq!(
        on_view(cx, window, |v, _, cx| v.ai_key_stored(cx)),
        Some(true)
    );
    let file = std::fs::read_to_string(paths.config_file()).unwrap();
    assert!(
        !file.contains("sk-very-secret"),
        "the key is not in config.toml"
    );
    let shown = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).map(|it| format!("{:?}", it.row)),
                _ => None,
            })
            .collect::<String>()
    });
    assert!(!shown.contains("sk-very-secret"), "no row shows the key");
    assert!(on_view(cx, window, |v, _, _| matches!(
        v.item_of(&key_row)
            .and_then(|(p, i)| v.item(p, i))
            .map(|it| &it.row.control),
        Some(Control::Text(_))
    )));

    // ---- A profile can be removed again; the list is never emptier than one.
    on_view(cx, window, |v, w, cx| v.list_op(ListOp::Remove(at), w, cx));
    assert_eq!(config(&paths).ai.profiles.len(), n0);
    ai::set_test_client(None);
}
