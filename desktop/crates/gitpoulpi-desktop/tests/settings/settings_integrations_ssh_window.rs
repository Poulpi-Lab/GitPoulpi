//! The per-profile SSH key of the Integrations page through the real window: Generate writes a key pair
//! of its own (in a temporary folder, never `~/.ssh`), adds the public half to the provider (a recorded
//! host: no socket) and attaches it to the profile; "Use an existing key" attaches a file; Remove detaches
//! it (deleting it on the provider when GitPoulpi added it there); Delete asks first and deletes the key
//! files. The token comes from an in-memory store. A private key is never shown.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use std::path::Path;
use std::sync::Arc;

use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::{Config, ConfigPaths, SshMode};
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::form_dialog;
use gitpoulpi_desktop::settings::integrations::{self, ssh_keys, Env};
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_hosting::{Method, RecordedTransport};
use gitpoulpi_secrets::{InMemoryTokens, TokenStore};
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

fn press_ssh(cx: &mut TestAppContext, window: AnyWindowHandle, j: usize) {
    on_view(cx, window, |v, w, cx| v.press_key("@ssh:gl", j, w, cx));
}

fn submit_form(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    texts: &[&str],
    check: Option<bool>,
) {
    let form = cx
        .update(|cx| form_dialog::current(cx))
        .expect("a form is open");
    let texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
    cx.update_window(window, |_, w, cx| {
        form.update(cx, |f, cx| {
            for (i, t) in texts.iter().enumerate() {
                f.set_text(i, t, w, cx);
            }
            if let Some(on) = check {
                f.set_check(1, on, cx);
            }
            f.submit(w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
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

    // ---- No key yet: the default one, with the two ways to give the profile its own.
    let labels = ssh_buttons(cx, window);
    assert_eq!(labels.len(), 2, "{labels:?}");

    // ---- Generate: the form asks for a title; the key pair is written in the folder and added at the host.
    press_ssh(cx, window, 0);
    submit_form(cx, window, &["GitPoulpi test"], Some(true));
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
    assert!(shown.contains("gitpoulpi_"), "{shown}");
    assert!(
        !shown.contains(key_text.lines().nth(1).unwrap_or("##")),
        "no key content"
    );
    assert_eq!(ssh_buttons(cx, window).len(), 2, "Remove and Delete now");

    // ---- Remove detaches the key and deletes it at the host; the files stay.
    press_ssh(cx, window, 0);
    settle(cx, 20);
    assert!(config(&paths).integrations[0].ssh.is_none());
    assert!(Path::new(&private).is_file(), "Remove keeps the files");
    assert!(transport
        .requests()
        .iter()
        .any(|r| r.method == Method::Delete));

    // ---- Use an existing key: a path that is no file is refused with the reason, then a real one is attached.
    press_ssh(cx, window, 1);
    submit_form(cx, window, &["/no/such/key"], None);
    settle(cx, 3);
    assert!(config(&paths).integrations[0].ssh.is_none());
    let said = on_view(cx, window, |v, _, _| {
        v.message().map(|m| m.text.clone()).unwrap_or_default()
    });
    assert!(said.contains("/no/such/key"), "{said}");
    press_ssh(cx, window, 1);
    submit_form(cx, window, &[private.as_str()], None);
    settle(cx, 5);
    let ssh = config(&paths).integrations[0]
        .ssh
        .clone()
        .expect("custom key");
    assert_eq!(ssh.mode, SshMode::Custom);
    assert_eq!(ssh.private_key_path.as_deref(), Some(private.as_str()));

    // ---- Delete asks first; Keep changes nothing, Delete removes the files too.
    press_ssh(cx, window, 1);
    assert!(cx.update(|cx| dialogs::current(cx)).is_some());
    cx.update_window(window, |_, w, cx| dialogs::answer_open(0, w, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(config(&paths).integrations[0].ssh.is_some());
    press_ssh(cx, window, 1);
    cx.update_window(window, |_, w, cx| dialogs::answer_open(1, w, cx))
        .unwrap();
    settle(cx, 20);
    assert!(config(&paths).integrations[0].ssh.is_none());
    assert!(
        !Path::new(&private).exists(),
        "Delete removes the key files"
    );
}
