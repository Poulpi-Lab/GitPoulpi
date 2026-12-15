#![cfg(all(feature = "radar", feature = "review"))]
//! The task boxes of a merge request's description tick through the host:
//! Space on the selected description ticks the keyboard's box, a click on
//! another box unticks it, and each sends the description back with only
//! that box changed -- the real binary and daemon, driven through a pty by
//! `xtask::pty`, against `xtask mock-host` (a `TcpListener` on 127.0.0.1; no
//! other network). The mock keeps the edited description, so the next read
//! shows what was sent.
//!
//! One GitLab profile (`lab`) with its review requests on: the review of
//! `!58` of `northwind/billing` is opened over the Radar through the API.

#![allow(dead_code)]

#[path = "common/mod.rs"]
mod common;

use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::mock_host::{self, MockHost, Options};
use xtask::pty::{Screen, Terminal};

const STARTUP: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_secs(30);
const COLS: u16 = 160;
const ROWS: u16 = 50;
const ROW: &str = "Round invoice totals";
const NEWEST: &str = "Newest remark from the mock.";

struct Setup {
    term: Terminal,
    mock: MockHost,
    _config: tempfile::TempDir,
    _repo: FixtureRepo,
}

fn setup(session: &str) -> Setup {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .expect("the mock host");
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "a\n", "review-tasks-start-commit")
        .unwrap()
        .build();
    let config = tempfile::tempdir().expect("temp config dir");
    std::fs::write(
        config.path().join("config.toml"),
        format!(
            "[[integrations]]\nid = \"lab\"\nkind = \"gitlab_self_managed\"\nurl = \"http://127.0.0.1:{port}\"\ntoken_ref = \"integration:lab\"\nname = \"lab\"\nuser = {{ login = \"{login}\" }}\n\n[integrations.radar]\nreview_requests = true\n",
            port = mock.port,
            login = mock_host::GITLAB_LOGIN,
        ),
    )
    .expect("seed config.toml");
    std::fs::create_dir_all(config.path().join("sessions")).unwrap();
    std::fs::write(
        config
            .path()
            .join("sessions")
            .join(format!("{session}.toml")),
        format!(
            "[[tabs]]\nrepo_path = '{}'\nactive = true\n",
            repo.root().display()
        ),
    )
    .expect("seed the session");
    let term = common::launch(repo.root())
        .session(session)
        .config_dir(config.path())
        .size(COLS, ROWS)
        .env("GITPOULPI_NO_BROWSER", "1")
        .env("GITPOULPI_TOKEN_LAB", "test-token")
        .env("GITPOULPI_DESKTOP_NO_HOOKS", "1")
        .spawn();
    term.wait_for("the repository loaded", STARTUP, |s| {
        s.contains("review-tasks-start-commit")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    Setup {
        term,
        mock,
        _config: config,
        _repo: repo,
    }
}

/// The review of `!58` over the Radar, on its Overview.
fn open_review(s: &mut Setup) -> Screen {
    s.term.send_keys("M-r").expect("Alt+R");
    let screen = s
        .term
        .wait_for("the far request", STARTUP, |s| {
            s.contains("Radar") && s.contains(ROW) && s.contains("Not cloned")
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let (col, row) = screen.find(ROW).unwrap();
    s.term.click(col + 2, row).expect("select the row");
    s.term.send_keys("e").expect("e");
    s.term
        .wait_for("the question", STEP, |s| {
            s.contains("Review through the API")
        })
        .unwrap_or_else(|e| panic!("{e}"));
    s.term.send_keys("a").expect("a");
    s.term
        .wait_for("the Overview's timeline", STEP, |s| {
            s.contains("Review !58") && s.contains(NEWEST) && s.contains("New comment")
        })
        .unwrap_or_else(|e| panic!("{e}"))
}

/// The descriptions the host was sent, oldest first.
fn sent(mock: &MockHost) -> Vec<String> {
    mock.requests()
        .iter()
        .filter(|r| r.method == "PUT" && r.target.ends_with("/merge_requests/58"))
        .map(|r| {
            let v: serde_json::Value = serde_json::from_str(&r.body).expect("a JSON body");
            v["description"].as_str().unwrap_or_default().to_string()
        })
        .collect()
}

fn wait_sent(mock: &MockHost, n: usize) -> Vec<String> {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let got = sent(mock);
        if got.len() >= n {
            return got;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for description write {n}: {got:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn space_and_a_click_tick_the_description_boxes_through_the_host() {
    let mut s = setup("pty-review-tasks");
    let screen = open_review(&mut s);
    assert!(
        screen.contains("[ ] sorted by planet") && screen.contains("[x] tested"),
        "{}",
        screen.text()
    );
    assert!(sent(&s.mock).is_empty(), "nothing is sent by reading");

    // The description is the selected entry: Space ticks its first box.
    s.term.send_keys("Space").expect("Space");
    let got = wait_sent(&s.mock, 1);
    assert_eq!(
        got[0],
        "Adds the **moons** column and the data behind it.\n\n- [x] sorted by planet\n- [x] tested"
    );
    let screen = s
        .term
        .wait_for("the ticked box", STEP, |s| {
            s.contains("[x] sorted by planet")
        })
        .unwrap_or_else(|e| panic!("{e}"));

    // A click on the other box unticks it.
    let (col, row) = screen.find("[x] tested").expect("the second box");
    s.term.click(col + 1, row).expect("click the box");
    let got = wait_sent(&s.mock, 2);
    assert_eq!(
        got[1],
        "Adds the **moons** column and the data behind it.\n\n- [x] sorted by planet\n- [ ] tested"
    );
    s.term
        .wait_for("the unticked box", STEP, |s| s.contains("[ ] tested"))
        .unwrap_or_else(|e| panic!("{e}"));
    // Only the description was written: no comment edit, no other write.
    assert!(
        !s.mock.saw("PUT", "/notes/"),
        "{:?}",
        s.mock
            .requests()
            .iter()
            .map(|r| &r.target)
            .collect::<Vec<_>>()
    );
}
