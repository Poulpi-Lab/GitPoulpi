//! The two machine-looking buttons of the SSH & credentials page through the real window: "Restrict to
//! my account" makes a key file other accounts can read private to the user (the check runs off the
//! window's thread, the warning goes once it is fixed), and "Move into GitPoulpi" saves the key a
//! repository pins in its own `core.sshCommand` as the profile's key-file source, then unsets the pin.
//! Nothing here touches the real `~/.ssh`: the keys are files of a temporary folder.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use gitpoulpi_app::settings::repo_auth::{RaButton, RaTarget};
use gitpoulpi_app::settings::{Action, Page, Target};
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_core::domain::SshAuth;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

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

/// Whether the page shows a button for `button` now.
fn has_button(cx: &mut TestAppContext, window: AnyWindowHandle, button: RaButton) -> bool {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().any(|l| match l {
            Vis::Item(p, i) => v.item(*p, *i).is_some_and(|it| {
                matches!(
                    &it.row.control,
                    gitpoulpi_app::settings::Control::Buttons(b)
                        if b.iter().any(|b| b.action == Action::RepoAuth(button))
                )
            }),
            _ => false,
        })
    })
}

#[gpui_kit::test]
fn the_key_file_is_restricted_and_the_pin_moves_into_the_profile(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let keys = tempfile::tempdir().unwrap();
    let key = keys.path().join("id_test");
    std::fs::write(&key, "not a real key\n").unwrap();
    expose_to_other_accounts(&key);
    assert!(gitpoulpi_config::secure_fs::readable_by_others(&key));
    let key_text = key.display().to_string();
    // The repository pins that key in its own git config.
    repo.git(&["config", "core.sshCommand", &format!("ssh -i {key_text}")]);
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::RepoAuth), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, 5);
    assert!(on_view(cx, window, |v, _, _| v.auth().loaded));
    assert!(
        has_button(cx, window, RaButton::MovePin),
        "the pin is shown with its Move button"
    );
    assert!(!has_button(cx, window, RaButton::RestrictKey));

    // ---- A key-file source on an exposed file warns, and the button restricts it.
    let source = key_of(cx, window, Target::RepoAuth(RaTarget::SshSource));
    // System, Key file.
    on_view(cx, window, |v, w, cx| {
        v.edit(&source, Edit::Index(1), w, cx)
    });
    let key_row = key_of(cx, window, Target::RepoAuth(RaTarget::Key));
    on_view(cx, window, |v, w, cx| v.type_in(&key_row, &key_text, w, cx));
    settle(cx, 5);
    assert!(
        has_button(cx, window, RaButton::RestrictKey),
        "a key other accounts can read is flagged"
    );
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::RestrictKey), w, cx)
    });
    settle(cx, 8);
    assert!(
        !gitpoulpi_config::secure_fs::readable_by_others(&key),
        "the file is private to the user now"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&key).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    assert!(
        !has_button(cx, window, RaButton::RestrictKey),
        "the warning goes with the fix"
    );

    // ---- Moving the pin with unsaved edits asks to save first and changes nothing.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::MovePin), w, cx)
    });
    let git_config = || std::fs::read_to_string(repo.root().join(".git/config")).unwrap();
    assert!(git_config().contains("id_test"), "the pin is still there");
    // Revert the edits, then move: the key becomes the profile's, the pin is unset.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::Revert), w, cx)
    });
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::RepoAuth(RaButton::MovePin), w, cx)
    });
    settle(cx, 12);
    let stored = on_view(cx, window, |v, _, _| v.auth().stored.clone());
    match stored.ssh {
        Some(SshAuth::KeyFile { key: saved, .. }) => assert_eq!(saved, key_text),
        other => panic!("the key is the profile's: {other:?}"),
    }
    assert!(!git_config().contains("sshCommand"), "the pin is unset");
    assert!(
        !has_button(cx, window, RaButton::MovePin),
        "no pin, no Move button"
    );
}

/// Lets other accounts read `key`: `chmod 644` on Unix, a read grant for Users on Windows (by SID, so it
/// works in any display language).
fn expose_to_other_accounts(key: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(key, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    #[cfg(windows)]
    {
        let granted = std::process::Command::new("icacls")
            .arg(key)
            .args(["/grant", "*S-1-5-32-545:(R)"])
            .output()
            .unwrap();
        assert!(granted.status.success(), "{granted:?}");
    }
}
