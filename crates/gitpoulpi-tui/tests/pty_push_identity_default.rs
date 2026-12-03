//! The push menu's identity line says when the account comes from the
//! integration default: a repository with no sign-in setting of its own,
//! whose https remote is on the host of an account with "Use this account for
//! git over HTTPS" on, reads "Signs in as: work (token, integration default)"
//! under the remotes of the Push dropdown.
//!
//! Real binary and daemon through a pty (`xtask::pty`); the remote's address is
//! a host nobody connects to (nothing is fetched or pushed), the config
//! directory is temporary.
//!
//! Falsified: with the TUI's `integration_default` arm removed the line reads
//! "(token)" only, and with the daemon's summary back on the stored profile
//! alone there is no line at all.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::Screen;

const HOST: &str = "gitlab.corp.example";

/// The ▾ of the toolbar's Push button: the first arrow right of it.
fn push_arrow(screen: &Screen) -> (u16, u16) {
    let (x, y) = screen
        .find_all("\u{21E7} Push")
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no Push button:\n{}", screen.text()));
    let chars: Vec<char> = screen.line(y).chars().collect();
    let arrow = (usize::from(x)..chars.len())
        .find(|i| chars[*i] == '\u{25BE}')
        .unwrap_or_else(|| panic!("no arrow after Push:\n{}", screen.text()));
    (arrow as u16, y)
}

#[test]
fn the_push_menu_names_the_integration_default_account() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("identity base")
        .unwrap()
        .with_origin()
        .unwrap()
        .build();
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        &format!("https://{HOST}/group/project.git"),
    ]);
    let config = format!(
        "[[integrations]]\nid = \"work\"\nkind = \"gitlab_self_managed\"\n\
         url = \"https://{HOST}\"\ntoken_ref = \"integration:work\"\ngit_https = true\n\n\
         [integrations.user]\nlogin = \"ada\"\nname = \"Ada\"\nid = \"7\"\n"
    );
    let (mut term, _config) = common::launch(repo.root())
        .session("pty-push-identity-default")
        .size(180, 48)
        .config(config)
        .no_exit_pause()
        .ready("identity base")
        .start();
    let line = "Signs in as: work (token, integration default)";
    // The status that carries the identity lands after the first frame:
    // reopen the dropdown until it is there.
    let menu = common::retry_until(
        &mut term,
        "the push menu with the identity line",
        8,
        Duration::from_secs(5),
        |term| {
            // Closes the menu a try before opened (nothing open: no effect).
            term.send_keys("Escape").unwrap();
            let screen = term
                .wait_for("no push menu", Duration::from_secs(10), |s| {
                    !s.contains("Push main to")
                })
                .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
            let (c, r) = push_arrow(&screen);
            term.click(c, r).unwrap();
        },
        |s| s.contains("Push main to") && s.contains(line),
    );
    assert!(menu.contains(line), "{}", menu.text());
}
