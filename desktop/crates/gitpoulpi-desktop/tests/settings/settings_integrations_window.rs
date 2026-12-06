//! The Integrations page of Settings through the real window: Connect checks the token off the window's
//! thread (a recorded transport, an in-memory token store: no socket, no keychain), keeps the token only
//! in the credential store, saves the profile to `config.toml` and never shows the token anywhere.
//! Disconnect forgets the token, Remove asks first and the Radar options of a profile are saved.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use std::path::Path;
use std::sync::Arc;

use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::{Config, ConfigPaths, IntegrationKind};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::form_dialog;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::integrations::{self, Env};
use gitpoulpi_desktop::settings::{self, IntOp, SettingsView, Vis};
use gitpoulpi_hosting::RecordedTransport;
use gitpoulpi_secrets::{InMemoryTokens, TokenStore};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

const SECRET: &str = "glpat-SECRET-VALUE";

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

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(std::time::Duration::from_millis(30));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
}

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Everything the page shows as text: every row's label, value, help and warning, and the message.
fn shown(cx: &mut TestAppContext, window: AnyWindowHandle) -> String {
    on_view(cx, window, |v, _, _| {
        let mut out = String::new();
        for l in v.visible() {
            if let Vis::Item(p, i) = l {
                if let Some(it) = v.item(p, i) {
                    out.push_str(&format!("{:?} {:?}\n", it.row, it.key));
                }
            }
        }
        if let Some(m) = v.message() {
            out.push_str(&m.text);
        }
        out
    })
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    for key in keys.split(' ') {
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

/// The labels of the buttons of the profile `key`'s card.
fn profile_buttons(v: &SettingsView, key: &str) -> Vec<String> {
    v.visible()
        .iter()
        .find_map(|l| match l {
            Vis::Item(p, i) => v.item(*p, *i).and_then(|it| {
                if it.key.as_deref() != Some(key) {
                    return None;
                }
                match &it.row.control {
                    Control::Buttons(b) => Some(b.iter().map(|b| b.label.clone()).collect()),
                    _ => None,
                }
            }),
            _ => None,
        })
        .expect("the profile line")
}

#[gpui_kit::test]
fn connect_check_disconnect_and_remove_keep_the_token_in_the_store(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = gitpoulpi_desktop::daemon::Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    // No keychain and no network: an in-memory store and a recorded host.
    let tokens = Arc::new(InMemoryTokens::default());
    let transport = Arc::new(
        RecordedTransport::new()
            .on(
                "/personal_access_tokens/self",
                200,
                r#"{"scopes":["api","read_user"],"expires_at":null}"#,
            )
            .on(
                "/api/v4/user",
                200,
                r#"{"id":7,"username":"kai","name":"Kai G","web_url":"https://gitlab.example.com/kai"}"#,
            ),
    );
    cx.update(|cx| {
        integrations::install(
            cx,
            Env {
                tokens: tokens.clone(),
                transport: Some(transport.clone()),
            },
        )
    });
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Integrations), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(on_view(cx, window, |v, _, _| v
        .pages()
        .contains(&Page::Integrations)));
    assert!(config(&paths).integrations.is_empty());

    // ---- A form with no token is refused with the reason, and nothing is written.
    on_view(cx, window, |v, w, cx| {
        v.open_form(IntegrationKind::GitlabSelfManaged, None, w, cx)
    });
    let form = cx
        .update(|cx| form_dialog::current(cx))
        .expect("the form is open");
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| {
            f.set_text(0, "gitlab.example.com", w, cx);
            f.submit(w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        form.read_with(cx, |f, _| f.error().is_some()),
        "a missing token says why"
    );
    assert!(config(&paths).integrations.is_empty());

    // ---- With a token the check runs off the window's thread, then the profile is saved.
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| {
            f.set_text(1, SECRET, w, cx);
            f.submit(w, cx);
        })
    })
    .unwrap();
    settle(cx, 20);
    let c = config(&paths);
    assert_eq!(c.integrations.len(), 1, "the profile was saved");
    let profile = c.integrations[0].clone();
    assert_eq!(profile.kind, IntegrationKind::GitlabSelfManaged);
    assert_eq!(profile.user.as_ref().map(|u| u.login.as_str()), Some("kai"));
    assert!(!transport.requests().is_empty(), "the host was asked");
    // The token is in the credential store, and in no file and on no row.
    assert_eq!(
        tokens.load(&profile.token_ref).unwrap().as_deref(),
        Some(SECRET)
    );
    assert!(!read(&paths.config_file()).contains(SECRET));
    assert!(!read(&paths.desktop_file()).contains(SECRET));
    assert!(!paths.tui_file().exists(), "tui.toml is never created");
    let page = shown(cx, window);
    assert!(!page.contains(SECRET), "a token never shows");
    assert!(page.contains("kai"), "the profile line names the account");

    // ---- The connected profile's line has the terminal UI's buttons: Edit, Disconnect, Remove (no Check).
    // Falsified: with Check back on a connected line, a fourth button is drawn and the second is Check.
    let key = format!("@integration:{}", profile.id);
    on_view(cx, window, |v, w, cx| {
        v.focus_profile(&profile.id, false, w, cx)
    });
    crate::gesture_common::settle(cx, window);
    let labels = on_view(cx, window, |v, _, _| profile_buttons(v, &key));
    assert_eq!(labels, ["Edit", "Disconnect", "Remove"], "{labels:?}");
    for j in 0..3 {
        assert!(crate::gesture_common::drawn(
            cx,
            window,
            &format!("int-card-btn-{j}")
        ));
    }
    assert!(!crate::gesture_common::drawn(cx, window, "int-card-btn-3"));
    assert!(!shown(cx, window).contains(SECRET));

    // ---- The Radar options of the connected profile are saved into the profile.
    let radar_key = format!("@radar:{}:review_requests", profile.id);
    on_view(cx, window, |v, w, cx| {
        v.edit(&radar_key, Edit::Toggle(true), w, cx)
    });
    assert!(
        config(&paths).integrations[0]
            .radar_options()
            .review_requests
    );
    assert!(!read(&paths.config_file()).contains(SECRET));

    // ---- Disconnect (a click on the line's second button) forgets the token and keeps the profile.
    on_view(cx, window, |v, w, cx| {
        v.focus_profile(&profile.id, false, w, cx)
    });
    crate::gesture_common::settle(cx, window);
    let at = crate::gesture_common::centre(cx, window, "int-card-btn-1");
    crate::gesture_common::click_at(cx, window, at, Default::default());
    cx.run_until_parked();
    assert_eq!(tokens.load(&profile.token_ref).unwrap(), None);
    let c = config(&paths);
    assert_eq!(c.integrations.len(), 1, "the profile is kept");
    assert!(c.integrations[0].user.is_none());

    // ---- A profile no longer connected has Check again: with no token stored it says so and changes nothing.
    let labels = on_view(cx, window, |v, _, _| profile_buttons(v, &key));
    assert_eq!(
        labels.get(1).map(String::as_str),
        Some("Check"),
        "{labels:?}"
    );
    on_view(cx, window, |v, w, cx| v.press_key(&key, 1, w, cx));
    settle(cx, 10);
    assert!(on_view(cx, window, |v, _, _| v
        .message()
        .is_some_and(|m| m.error)));
    assert!(config(&paths).integrations[0].user.is_none());

    // ---- Remove asks first: Keep leaves it, Remove deletes the profile.
    on_view(cx, window, |v, w, cx| {
        v.focus_profile(&profile.id, false, w, cx);
        v.integration_op(IntOp::Remove, w, cx);
    });
    assert!(cx
        .update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap());
    press(cx, window, "enter");
    assert_eq!(config(&paths).integrations.len(), 1, "Keep leaves it");
    on_view(cx, window, |v, w, cx| {
        v.integration_op(IntOp::Remove, w, cx)
    });
    press(cx, window, "right enter");
    assert!(config(&paths).integrations.is_empty(), "Remove deletes it");

    // ---- Every row of the page that holds a button is a real control.
    let any_buttons = on_view(cx, window, |v, _, _| {
        v.visible().iter().any(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .is_some_and(|it| matches!(it.row.control, Control::Buttons(_))),
            _ => false,
        })
    });
    assert!(any_buttons, "the Add rows remain");
    assert!(!paths.tui_file().exists());
}

/// The connect form offers each trust switch only while the address calls for it, as the terminal UI's
/// form (`strict_offered`, `plain_http_offered`): "Allow plain http" with its red warning for an http://
/// address to another machine, strict pinning with its help line for an https:// one, neither before an
/// address is typed.
///
/// Falsified: with `set_hidden` never hiding (both boxes always drawn), the first assertion fails.
#[gpui_kit::test]
fn the_plain_http_box_shows_only_for_an_http_address(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::trust_dialog as tmsg;
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = gitpoulpi_desktop::daemon::Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    cx.update(|cx| {
        integrations::install(
            cx,
            Env {
                tokens: Arc::new(InMemoryTokens::default()),
                transport: Some(Arc::new(RecordedTransport::new())),
            },
        )
    });
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Integrations), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    on_view(cx, window, |v, w, cx| {
        v.open_form(IntegrationKind::GitlabSelfManaged, None, w, cx)
    });
    let form = cx
        .update(|cx| form_dialog::current(cx))
        .expect("the form is open");
    // Host, token, strict pinning, plain http.
    let drawn = |cx: &mut TestAppContext, sel: &'static str| {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.update(|w, _| w.refresh());
        v.run_until_parked();
        v.debug_bounds(sel).is_some()
    };
    // The example sits under the address and the scopes line under the token and its switches (the
    // terminal UI's hint box), not above the form.
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.update(|w, _| w.refresh());
        v.run_until_parked();
        let host = v.debug_bounds("form-field-0").expect("the host field");
        let token = v.debug_bounds("form-field-1").expect("the token field");
        let example = v.debug_bounds("form-note-0-0").expect("the example line");
        let scopes = v.debug_bounds("form-preview").expect("the scopes line");
        assert!(example.top() >= host.bottom() && example.bottom() <= token.top());
        assert!(scopes.top() >= token.bottom());
        // The profile strip stays above the open form, "+ Add profile" in it.
        let add = v.debug_bounds("int-add-chip").expect("+ Add profile stays");
        assert!(add.bottom() <= host.top());
    }
    assert!(
        !drawn(cx, "form-check-3"),
        "no plain http box for no address"
    );
    assert!(
        !drawn(cx, "form-check-2"),
        "no strict pinning box for no address"
    );
    // Typed into the host field: an http:// address to another machine.
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let field = v.debug_bounds("form-field-0").expect("the host field");
    v.simulate_click(field.center(), gpui_kit::Modifiers::default());
    v.run_until_parked();
    v.simulate_input("http://git.example.org");
    v.run_until_parked();
    assert!(drawn(cx, "form-check-3"), "offered for an http:// address");
    assert!(drawn(cx, "form-check-note-3-0"), "with its warning");
    assert!(!drawn(cx, "form-check-2"), "no pinning for http://");
    assert!(form.read_with(cx, |f, _| f.field_shown(3)));
    let _ = tmsg::PLAIN_WARNING;
    // An https address takes it away again.
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| f.set_text(0, "https://git.example.org", w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!drawn(cx, "form-check-3"), "gone for an https address");
    assert!(
        drawn(cx, "form-check-2"),
        "the strict pinning box for https://"
    );
    assert!(drawn(cx, "form-check-note-2-0"), "with its help line");
}
