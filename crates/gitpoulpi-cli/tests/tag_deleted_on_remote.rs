//! Tags a remote deleted that are still here, through the real binary:
//! `fetch` names them (`deleted_on_remote`), `tag list --deleted-on-remote`
//! lists them with `deleted_on`, `tag delete a b` deletes several as one undo
//! entry and `tag keep` stops offering them. Asserted on deserialized JSON;
//! the remote is a local bare repository (never a server).

use std::path::Path;

use assert_cmd::Command;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use serde_json::{json, Value};

fn config_dir() -> &'static Path {
    static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    DIR.get_or_init(|| gitpoulpi_testkit::process_tempdir().expect("temp config dir"))
        .path()
}

fn run(repo: &FixtureRepo, session: &str, args: &[&str]) -> (i32, Value) {
    let output = Command::cargo_bin("gitpoulpi")
        .unwrap()
        .env("GITPOULPI_CONFIG_DIR", config_dir())
        .env("GITPOULPI_GENERAL_JOURNAL_OUTSIDE", "false")
        .arg("--json")
        .args(["--session", session])
        .args(["--repo", &repo.root().to_string_lossy()])
        .args(args)
        .current_dir(repo.root())
        .output()
        .expect("failed to run gitpoulpi");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let json = serde_json::from_str(&stdout).unwrap_or_else(|e| {
        panic!(
            "not JSON ({e}): {stdout}\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (output.status.code().unwrap_or(-1), json)
}

fn ok(repo: &FixtureRepo, session: &str, args: &[&str]) -> Value {
    let (code, json) = run(repo, session, args);
    assert_eq!(code, 0, "`gitpoulpi {}` failed: {json}", args.join(" "));
    json
}

/// `a`, `b` and `c` pushed to `origin`, then deleted there with plain git,
/// and a fetch here.
fn deleted_on_origin(session: &str) -> (FixtureRepo, Value) {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .build();
    for name in ["a", "b", "c", "kept-there"] {
        ok(&repo, session, &["tag", "create", name]);
    }
    ok(
        &repo,
        session,
        &["tag", "push", "a", "b", "c", "kept-there"],
    );
    repo.git_in_remote(&["tag", "-d", "a", "b", "c"]);
    let fetched = ok(&repo, session, &["fetch"]);
    (repo, fetched)
}

fn names(rows: &Value) -> Vec<String> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_fetch_names_the_tags_and_the_list_filters_them() {
    let session = "cli-test-tag-deleted-on-remote-list";
    let (repo, fetched) = deleted_on_origin(session);
    let mut gone: Vec<(String, String)> = fetched["deleted_on_remote"]
        .as_array()
        .unwrap_or_else(|| panic!("the fetch names them: {fetched}"))
        .iter()
        .map(|g| {
            (
                g["remote"].as_str().unwrap().to_string(),
                g["tag"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    gone.sort();
    assert_eq!(
        gone,
        ["a", "b", "c"].map(|t| ("origin".to_string(), t.to_string()))
    );

    let rows = ok(&repo, session, &["tag", "list", "--deleted-on-remote"]);
    assert_eq!(names(&rows), ["a", "b", "c"]);
    for row in rows.as_array().unwrap() {
        assert_eq!(row["deleted_on"], json!(["origin"]), "{row}");
    }
    // The plain list still has them all; a tag still on the remote is not
    // deleted on it.
    let all = ok(&repo, session, &["tag", "list"]);
    let kept = all
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "kept-there")
        .unwrap();
    assert_eq!(kept["where"], "both");
    assert!(
        kept.get("deleted_on").is_none_or(|d| d == &json!([])),
        "{kept}"
    );
}

#[test]
fn several_names_delete_as_one_undo_entry() {
    let session = "cli-test-tag-deleted-on-remote-delete";
    let (repo, _) = deleted_on_origin(session);
    let out = ok(&repo, session, &["tag", "delete", "a", "b"]);
    assert_eq!(out["deleted"], json!(["a", "b"]));
    assert_eq!(out["scope"], "local");
    let rows = ok(&repo, session, &["tag", "list", "--deleted-on-remote"]);
    assert_eq!(names(&rows), ["c"]);

    // One undo brings both back, and they are offered again.
    ok(&repo, session, &["undo", "--yes"]);
    let rows = ok(&repo, session, &["tag", "list", "--deleted-on-remote"]);
    assert_eq!(names(&rows), ["a", "b", "c"]);

    // Several names with a remote scope are refused, nothing deleted.
    let (code, json) = run(&repo, session, &["tag", "delete", "a", "b", "--both"]);
    assert_ne!(code, 0, "{json}");
    let rows = ok(&repo, session, &["tag", "list", "--deleted-on-remote"]);
    assert_eq!(names(&rows), ["a", "b", "c"]);
}

#[test]
fn keep_stops_offering_them_and_a_later_fetch_does_not_bring_them_back() {
    let session = "cli-test-tag-deleted-on-remote-keep";
    let (repo, _) = deleted_on_origin(session);
    let out = ok(&repo, session, &["tag", "keep", "a", "c"]);
    assert_eq!(out["kept"], json!(["a", "c"]));
    let rows = ok(&repo, session, &["tag", "list", "--deleted-on-remote"]);
    assert_eq!(names(&rows), ["b"]);
    let fetched = ok(&repo, session, &["fetch"]);
    assert!(
        fetched
            .get("deleted_on_remote")
            .is_none_or(|d| d == &json!([])),
        "a second fetch finds nothing new: {fetched}"
    );
    let rows = ok(&repo, session, &["tag", "list", "--deleted-on-remote"]);
    assert_eq!(names(&rows), ["b"]);
    // The kept tags are still here.
    assert!(names(&ok(&repo, session, &["tag", "list"])).contains(&"a".to_string()));
}
