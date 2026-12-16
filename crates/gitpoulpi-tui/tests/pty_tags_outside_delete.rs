//! A tag deleted outside GitPoulpi (`git tag -d` in a terminal, another
//! tool) leaves the TAGS section live, whether git kept it as a loose ref
//! under `refs/tags/` or as a line of `packed-refs`.
//!
//! Real binary, real daemon, real `git`; no remote, so the delete leaves
//! nothing behind (a tag a remote still has stays listed as remote only).

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;

const STARTUP: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_secs(30);

/// The sidebar row of a tag only here: `name <up arrow>` (see
/// `tag_where_ui`; the Log pill has the tag icon between the two).
fn row(name: &str) -> String {
    format!("{name} \u{2B06}")
}

#[test]
fn tags_deleted_with_plain_git_leave_the_tags_section() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("base commit")
        .unwrap()
        .tag("packed-tag")
        .unwrap()
        .tag("kept-tag")
        .unwrap()
        .build();
    // `packed-tag` and `kept-tag` go to `packed-refs`; `loose-tag` stays a
    // file under `refs/tags/`.
    repo.git(&["pack-refs", "--all"]);
    repo.git(&["tag", "loose-tag"]);

    let config = tempfile::tempdir().expect("temp config dir");
    let term = common::launch(repo.root())
        .session("pty-tags-outside-delete")
        .config_dir(config.path())
        .size(200, 50)
        .spawn();
    let _config = common::share(&term, config);
    term.wait_for("every tag in the TAGS section", STARTUP, |s| {
        s.contains(&row("loose-tag"))
            && s.contains(&row("packed-tag"))
            && s.contains(&row("kept-tag"))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    repo.git(&["tag", "-d", "loose-tag"]);
    term.wait_for("the loose tag gone", STEP, |s| {
        !s.contains(&row("loose-tag")) && s.contains(&row("kept-tag"))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    repo.git(&["tag", "-d", "packed-tag"]);
    term.wait_for("the packed tag gone", STEP, |s| {
        !s.contains(&row("packed-tag")) && s.contains(&row("kept-tag"))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

/// What "does not disappear" was in the field: a tag the last fetch saw on a
/// remote is still listed after a plain `git tag -d`, as remote only (down
/// arrow), because the remote still has it as far as anyone here knows. When
/// the remote lost it too (a push of the delete with plain git, another
/// tool's prune), only a fetch can tell; GitPoulpi's fetch does, and the row
/// goes.
#[test]
fn a_tag_still_on_a_remote_turns_remote_only_until_a_fetch_says_otherwise() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("base commit")
        .unwrap()
        .with_origin()
        .unwrap()
        .tag("shared-tag")
        .unwrap()
        .tag("kept-tag")
        .unwrap()
        .push("main")
        .unwrap()
        .push("refs/tags/shared-tag")
        .unwrap()
        .build();
    let config = tempfile::tempdir().expect("temp config dir");
    let mut term = common::launch(repo.root())
        .session("pty-tags-outside-delete-remote")
        .config_dir(config.path())
        .size(200, 50)
        .spawn();
    let _config = common::share(&term, config);
    term.wait_for("the fixture loaded", STARTUP, |s| s.contains("base commit"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    fetch(&mut term);
    let both = "shared-tag \u{2194}";
    let remote_only = "shared-tag \u{2B07}";
    term.wait_for("shared-tag on both sides", STEP, |s| s.contains(both))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    repo.git(&["tag", "-d", "shared-tag"]);
    term.wait_for("shared-tag remote only", STEP, |s| {
        s.contains(remote_only) && !s.contains(both)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    repo.git(&["push", "origin", ":refs/tags/shared-tag"]);
    fetch(&mut term);
    term.wait_for("shared-tag gone after the fetch", STEP, |s| {
        !s.contains(remote_only) && !s.contains(both) && s.contains(&row("kept-tag"))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

fn fetch(term: &mut xtask::pty::Terminal) {
    // Retried: under load the chord's second key can arrive before the git
    // mode is armed, and a second fetch is harmless.
    common::retry_until(
        term,
        "the fetch's result",
        3,
        Duration::from_secs(15),
        |t| {
            t.send_keys("C-g").unwrap();
            t.send_keys("f").unwrap();
        },
        |s| s.contains("fetched every remote"),
    );
}
