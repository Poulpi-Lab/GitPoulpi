//! Who the repository signs in as, as the terminal UI shows it (`activity_log/identity.rs`): the Push
//! dropdown ends with the identity line (a click on it opens the SSH & credentials page), with
//! "integration default" when the account comes from an integration's git over HTTPS default; and the
//! Activity Log entry of a push names it. Real clicks on the headless window.
//!
//! Both tests write process-wide files the daemon reads (the configuration, the private sign-in
//! profiles), so they run with no other window alive.

use crate::gesture_common::{centre, click_at, drawn};
use crate::refs_ops_common::*;

use gitpoulpi_config::ConfigPaths;
use gitpoulpi_core::domain::{HttpsAuth, RepoAuthProfile};
use gitpoulpi_desktop::panels::activity::log_model::entry_details;
use gpui_kit::{Modifiers, TestAppContext};

const HOST: &str = "gitlab.corp.example";

/// The configuration file of the daemon (the process's isolated one), removed again on drop.
struct Config(std::path::PathBuf);

impl Config {
    fn write(text: &str) -> Config {
        let paths = ConfigPaths::discover().expect("the isolated config folder");
        let file = paths.config_file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        Config(file)
    }
}

impl Drop for Config {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Opens the Push dropdown with a click on its arrow, until `line` is drawn in it (the status that carries
/// the identity lands after the first frame).
fn open_push_menu_until(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    line: &str,
) -> bool {
    let sel = format!("tb-push-text-{line}");
    for _ in 0..40 {
        if !drawn(cx, window, "tb-push-row-0") {
            let at = centre(cx, window, "tb-push-arrow");
            click_at(cx, window, at, Modifiers::default());
        }
        if drawn(cx, window, &sel) {
            return true;
        }
        press(cx, window, "escape");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

#[gpui_kit::test]
fn the_push_menu_names_the_integration_default_account_and_opens_its_page(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let _config = Config::write(&format!(
        "[[integrations]]\nid = \"work\"\nkind = \"gitlab_self_managed\"\n\
         url = \"https://{HOST}\"\ntoken_ref = \"integration:work\"\ngit_https = true\n\n\
         [integrations.user]\nlogin = \"ada\"\nname = \"Ada\"\nid = \"7\"\n"
    ));
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        &format!("https://{HOST}/group/project.git"),
    ]);
    let (window, _ws) = open(cx, &repo);
    let line = "Signs in as: work (token, integration default)";
    assert!(
        open_push_menu_until(cx, window, line),
        "the Push dropdown names the integration default account"
    );
    assert!(
        !drawn(cx, window, "tb-push-text-Signs in as: work (token)"),
        "the account no repository setting chose is marked as the default"
    );
    // The line is a row: a click opens the SSH & credentials page of Settings.
    let at = centre(cx, window, &format!("tb-push-text-{line}"));
    click_at(cx, window, at, Modifiers::default());
    wait_until(cx, "the SSH & credentials page", |cx| {
        cx.update(|cx| gitpoulpi_desktop::settings::current(cx))
            .is_some_and(|v| {
                v.read_with(cx, |v, _| {
                    v.page() == gitpoulpi_app::settings::Page::RepoAuth
                })
            })
    });
}

#[gpui_kit::test]
fn the_activity_entry_of_a_push_says_who_it_signed_in_as(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let paths = ConfigPaths::discover().expect("the isolated config folder");
    let profile = RepoAuthProfile {
        https: Some(HttpsAuth::System {
            username: Some("ada".into()),
            ignore_repo_helpers: false,
        }),
        ssh: None,
    };
    gitpoulpi_session::save_repo_auth(&paths, repo.root(), &profile, 0).unwrap();
    let (window, ws) = open(cx, &repo);
    std::fs::write(repo.root().join("m.txt"), "m\n").unwrap();
    repo.git(&["add", "m.txt"]);
    repo.git(&["commit", "-q", "-m", "more"]);
    let line = "Signs in as: ada";
    assert!(open_push_menu_until(cx, window, line), "the push menu line");
    // Push to the default remote: the dropdown's first row.
    let at = centre(cx, window, "tb-push-row-0");
    click_at(cx, window, at, Modifiers::default());
    let local = repo.git(&["rev-parse", "main"]).trim().to_string();
    wait_until(cx, "pushed", |_| {
        repo.git(&["ls-remote", "origin", "refs/heads/main"])
            .starts_with(&local)
    });
    wait_until(cx, "the push in the feed", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend()
                .host()
                .feed()
                .iter()
                .any(|e| e.details.iter().any(|d| d == line))
        })
    });
    // The Activity Log lists it; a click on its header opens the details, which name the identity.
    run(cx, window, "nav_prefix.activity_log");
    let view = cx
        .update(|cx| gitpoulpi_desktop::panels::activity::activity_log::current(cx))
        .expect("the Activity Log is open");
    let at = view
        .read_with(cx, |v, _| {
            v.git
                .iter()
                .position(|e| e.details.iter().any(|d| d == line))
        })
        .expect("the push is listed");
    let header = centre(cx, window, &format!("activity-header-{at}"));
    click_at(cx, window, header, Modifiers::default());
    let details = view.read_with(cx, |v, _| {
        assert!(v.expanded.len() == 1, "the header opened its details");
        entry_details(&v.git[at])
    });
    assert!(
        details.iter().any(|(t, _)| t == line),
        "details: {details:?}"
    );
    gitpoulpi_session::clear_repo_auth(&paths, repo.root()).unwrap();
}
