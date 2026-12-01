//! The per-profile SSH key of the Integrations page through the real window: Generate writes a key pair
//! of its own (in a temporary folder, never `~/.ssh`), adds the public half to the provider (a recorded
//! host: no socket) and attaches it to the profile; "Use an existing key" attaches a file; Remove detaches
//! it (deleting it on the provider when GitPoulpi added it there); Delete asks first and deletes the key
//! files. The token comes from an in-memory store. A private key is never shown.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use std::path::Path;
use std::sync::Arc;

use crate::gesture_common::{bounds, click_at, drawn, reveal};
use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::{Config, ConfigPaths, SshMode};
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::settings::integrations::{self, ssh_keys, Env};
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_hosting::{Method, RecordedTransport};
use gitpoulpi_i18n::msg::integrations as msg;
use gitpoulpi_secrets::{InMemoryTokens, TokenStore};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Modifiers, TestAppContext};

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

/// The labels of the buttons of the SSH key line.
fn ssh_buttons(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .find_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).and_then(|it| {
                    it.key
                        .as_deref()
                        .is_some_and(|k| k.starts_with("@ssh:"))
                        .then(|| match &it.row.control {
                            Control::Buttons(b) => b.iter().map(|b| b.label.clone()).collect(),
                            _ => Vec::new(),
                        })
                }),
                _ => None,
            })
            .unwrap_or_default()
    })
}

/// Whether the page has a row with this key.
fn has_key(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) -> bool {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().any(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .is_some_and(|it| it.key.as_deref() == Some(key)),
            _ => false,
        })
    })
}

/// The line index of the row with this key.
fn ix_of(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) -> usize {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .position(|l| match l {
                Vis::Item(p, i) => v
                    .item(*p, *i)
                    .is_some_and(|it| it.key.as_deref() == Some(key)),
                _ => false,
            })
            .unwrap_or_else(|| panic!("no row `{key}`"))
    })
}

fn key_button_enabled(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    key: &str,
    j: usize,
) -> bool {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .find_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).and_then(|it| {
                    (it.key.as_deref() == Some(key)).then(|| match &it.row.control {
                        Control::Buttons(b) => b[j].enabled,
                        _ => false,
                    })
                }),
                _ => None,
            })
            .unwrap_or(false)
    })
}

/// A real click on a drawn thing, scrolled into view first.
fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    reveal(cx, window, sel);
    let at = bounds(cx, window, sel).center();
    click_at(cx, window, at, Modifiers::default());
}

/// A real click on button `j` of the row with `key`.
fn click_key_button(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str, j: usize) {
    let ix = ix_of(cx, window, key);
    click(cx, window, &format!("set-btn-{ix}-{j}"));
}

trait Not {
    fn not(self) -> bool;
}
impl Not for bool {
    fn not(self) -> bool {
        !self
    }
}

#[gpui_kit::test]
fn a_profile_generates_attaches_removes_and_deletes_its_ssh_key(cx: &mut TestAppContext) {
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
        "[[integrations]]\nid = \"gl\"\nkind = \"gitlab_self_managed\"\nurl = \"https://gitlab.example.com\"\ntoken_ref = \"integration:gl\"\n",
    )
    .unwrap();
    let keys = tempfile::tempdir().unwrap();
    let backend = gitpoulpi_desktop::daemon::Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let tokens = Arc::new(InMemoryTokens::default());
    tokens.store("integration:gl", "glpat-SECRET").unwrap();
    let transport = Arc::new(
        RecordedTransport::new()
            .on("/user/keys?", 200, "[]")
            .on("/user/keys/42", 204, "")
            .on(
                "/user/keys",
                201,
                r#"{"id":42,"title":"GitPoulpi test","key":"ssh-ed25519 AAAA"}"#,
            ),
    );
    cx.update(|cx| {
        integrations::install(
            cx,
            Env {
                tokens: tokens.clone(),
                transport: Some(transport.clone()),
            },
        );
        ssh_keys::install_dir(cx, keys.path().to_path_buf());
    });
    let (window, _ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Integrations), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    on_view(cx, window, |v, w, cx| v.focus_profile("gl", false, w, cx));

    // ---- No key yet: the three radios, the default key picked, its note under them (as the terminal).
    let labels = ssh_buttons(cx, window);
    assert_eq!(
        labels,
        vec![
            msg::RADIO_DEFAULT.get().to_string(),
            msg::RADIO_GENERATE.get().to_string(),
            msg::RADIO_CUSTOM.get().to_string()
        ]
    );
    assert!(
        has_key(cx, window, "@ssh-go:gl").not(),
        "the default key has no fields"
    );
    assert!(drawn(cx, window, "int-radios"));

    // ---- Generate: click the radio; the title field, the upload checkbox and the button appear; the key
    // pair is written in the folder and added at the host.
    click(cx, window, "int-radio-1");
    assert!(has_key(cx, window, "@ssh-title:gl"));
    assert!(has_key(cx, window, "@ssh-upload:gl"));
    on_view(cx, window, |v, w, cx| {
        v.type_in("@ssh-title:gl", "GitPoulpi test", w, cx)
    });
    click(cx, window, "int-check-gl");
    click(cx, window, "int-check-gl");
    click_key_button(cx, window, "@ssh-go:gl", 0);
    settle(cx, 20);
    let ssh = config(&paths).integrations[0].ssh.clone().expect("a key");
    assert_eq!(ssh.mode, SshMode::Generated);
    assert_eq!(ssh.remote_key_id.as_deref(), Some("42"));
    let private = ssh.private_key_path.clone().unwrap();
    assert!(
        private.starts_with(&keys.path().display().to_string()),
        "{private}"
    );
    assert!(Path::new(&private).is_file());
    assert!(transport
        .requests()
        .iter()
        .any(|r| r.method == Method::Post));
    // The row names the key by its path and fingerprint, never its content.
    let key_text = std::fs::read_to_string(&private).unwrap();
    let shown = on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).map(|it| format!("{:?}", it.row)),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    assert!(
        !shown.contains(key_text.lines().nth(1).unwrap_or("##")),
        "no key content"
    );
    assert!(drawn(cx, window, "int-ssh-key"), "the attached key's lines");
    assert_eq!(ssh_buttons(cx, window).len(), 2, "Remove and Delete now");
    assert!(
        !drawn(cx, window, "int-radios"),
        "the radios are gone once a key is attached"
    );

    // ---- Remove detaches the key and deletes it at the host; the files stay.
    click_key_button(cx, window, "@ssh:gl", 0);
    settle(cx, 20);
    assert!(config(&paths).integrations[0].ssh.is_none());
    assert!(Path::new(&private).is_file(), "Remove keeps the files");
    assert!(transport
        .requests()
        .iter()
        .any(|r| r.method == Method::Delete));

    // ---- Use an existing key: the third radio; Use this key waits for a path; a path that is no file is
    // refused with the reason, then a real one is attached.
    click(cx, window, "int-radio-2");
    assert!(has_key(cx, window, "@ssh-path:gl"));
    assert!(
        !key_button_enabled(cx, window, "@ssh-use:gl", 1),
        "no path, no Use"
    );
    on_view(cx, window, |v, w, cx| {
        v.type_in("@ssh-path:gl", "/no/such/key", w, cx)
    });
    click_key_button(cx, window, "@ssh-use:gl", 1);
    settle(cx, 3);
    assert!(config(&paths).integrations[0].ssh.is_none());
    let said = on_view(cx, window, |v, _, _| {
        v.message().map(|m| m.text.clone()).unwrap_or_default()
    });
    assert!(said.contains("/no/such/key"), "{said}");
    on_view(cx, window, |v, w, cx| {
        v.type_in("@ssh-path:gl", private.as_str(), w, cx)
    });
    click_key_button(cx, window, "@ssh-use:gl", 1);
    settle(cx, 5);
    let ssh = config(&paths).integrations[0]
        .ssh
        .clone()
        .expect("custom key");
    assert_eq!(ssh.mode, SshMode::Custom);
    assert_eq!(ssh.private_key_path.as_deref(), Some(private.as_str()));

    // ---- Delete asks first; Keep changes nothing, Delete removes the files too.
    click_key_button(cx, window, "@ssh:gl", 1);
    assert!(cx.update(|cx| dialogs::current(cx)).is_some());
    cx.update_window(window, |_, w, cx| dialogs::answer_open(0, w, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(config(&paths).integrations[0].ssh.is_some());
    click_key_button(cx, window, "@ssh:gl", 1);
    cx.update_window(window, |_, w, cx| dialogs::answer_open(1, w, cx))
        .unwrap();
    settle(cx, 20);
    assert!(config(&paths).integrations[0].ssh.is_none());
    assert!(
        !Path::new(&private).exists(),
        "Delete removes the key files"
    );
}
