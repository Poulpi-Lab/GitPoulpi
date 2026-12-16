//! Refusals with proposed actions through the real binary: the JSON names
//! the case (`guidance.case`), its facts, and the commands that go on
//! (`guidance.suggestions`); the flags that take a proposed action.

use std::path::Path;

use assert_cmd::Command;
use gitpoulpi_testkit::FixtureRepoBuilder;
use serde_json::Value;

fn config_dir() -> &'static Path {
    static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    DIR.get_or_init(|| gitpoulpi_testkit::process_tempdir().unwrap())
        .path()
}

fn run(root: &Path, session: &str, args: &[&str]) -> (i32, Value) {
    let out = Command::cargo_bin("gitpoulpi")
        .unwrap()
        .env("GITPOULPI_CONFIG_DIR", config_dir())
        .arg("--json")
        .args(["--session", session])
        .args(["--repo", &root.to_string_lossy()])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let json = serde_json::from_str(&stdout).unwrap_or_else(|e| {
        panic!(
            "`{}` gave no JSON ({e}): {stdout}\n{}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code().unwrap_or(-1), json)
}

fn ok(root: &Path, session: &str, args: &[&str]) -> Value {
    let (code, json) = run(root, session, args);
    assert_eq!(code, 0, "`{}` failed: {json}", args.join(" "));
    json
}

fn commands(guidance: &Value) -> Vec<String> {
    guidance["suggestions"]
        .as_array()
        .unwrap_or_else(|| panic!("no suggestions: {guidance}"))
        .iter()
        .map(|s| s["command"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn deleting_an_unmerged_branch_is_refused_with_the_count_until_forced() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base")
        .unwrap()
        .branch("topic")
        .unwrap()
        .commit_file("b.txt", "b\n", "topic one")
        .unwrap()
        .commit_file("c.txt", "c\n", "topic two")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    let s = "cli-guided-delete";
    let (code, json) = run(f.root(), s, &["branch", "delete", "topic"]);
    assert_eq!(code, 2, "{json}");
    assert_eq!(json["refused"]["reason"], "delete_unmerged");
    let g = &json["refused"]["guidance"];
    assert_eq!(g["case"], "delete_unmerged");
    assert_eq!(g["branch"], "topic");
    assert_eq!(g["commits"], 2);
    assert!(commands(g).contains(&"gitpoulpi branch delete topic --force".to_string()));
    assert!(!f.git(&["branch", "--list", "topic"]).trim().is_empty());

    let out = ok(f.root(), s, &["branch", "delete", "topic", "--force"]);
    assert_eq!(out["deleted"], "topic");
    assert!(f.git(&["branch", "--list", "topic"]).trim().is_empty());
}

#[test]
fn a_merged_branch_is_deleted_without_force() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base")
        .unwrap()
        .branch("done")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    let out = ok(f.root(), "cli-guided-merged", &["branch", "delete", "done"]);
    assert_eq!(out["deleted"], "done");
}

#[test]
fn an_existing_tag_names_the_move() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "first")
        .unwrap()
        .tag("v1")
        .unwrap()
        .commit_file("a.txt", "2\n", "second")
        .unwrap()
        .build();
    let (code, json) = run(f.root(), "cli-guided-tag", &["tag", "create", "v1"]);
    assert_ne!(code, 0, "{json}");
    let g = &json["guidance"];
    assert_eq!(g["case"], "tag_exists", "{json}");
    assert_eq!(g["name"], "v1");
    let head = f.git(&["rev-parse", "HEAD"]).trim().to_string();
    assert!(
        commands(g)
            .iter()
            .any(|c| c.starts_with("gitpoulpi tag move v1 ") && c.contains(&head)),
        "{g}"
    );
}

#[test]
fn reset_hard_with_stash_keeps_the_changes_in_a_stash() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "one")
        .unwrap()
        .commit_file("a.txt", "2\n", "two")
        .unwrap()
        .build();
    std::fs::write(f.root().join("a.txt"), "local\n").unwrap();
    let out = ok(
        f.root(),
        "cli-guided-reset",
        &["reset", "HEAD~1", "--mode", "hard", "--stash"],
    );
    assert_eq!(out["stashed"], true);
    assert_eq!(
        std::fs::read_to_string(f.root().join("a.txt")).unwrap(),
        "1\n"
    );
    assert!(f.git(&["stash", "list"]).contains("before reset"));
}

#[test]
fn a_pull_with_no_remote_proposes_adding_one() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "one")
        .unwrap()
        .build();
    let (code, json) = run(f.root(), "cli-guided-noremote", &["pull"]);
    assert_ne!(code, 0, "{json}");
    let g = &json["guidance"];
    assert_eq!(g["case"], "no_remote", "{json}");
    assert_eq!(g["operation"], "pull");
    assert!(commands(g)
        .iter()
        .any(|c| c.starts_with("gitpoulpi remote add")));
}

#[test]
fn a_push_with_no_remote_proposes_adding_one() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "one")
        .unwrap()
        .build();
    let (code, json) = run(f.root(), "cli-guided-push-noremote", &["push"]);
    assert_ne!(code, 0, "{json}");
    let g = &json["guidance"];
    assert_eq!(g["case"], "no_remote", "{json}");
    assert_eq!(g["operation"], "push");
}

#[test]
fn a_pull_on_a_detached_head_proposes_a_branch() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "one")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("main")
        .unwrap()
        .build();
    f.git(&["checkout", "--detach", "HEAD"]);
    let (code, json) = run(f.root(), "cli-guided-detached", &["pull"]);
    assert_ne!(code, 0, "{json}");
    let g = &json["guidance"];
    assert_eq!(g["case"], "detached_head", "{json}");
    assert!(commands(g)
        .iter()
        .any(|c| c.starts_with("gitpoulpi branch create")));
}

#[test]
fn a_stale_lock_is_removed_with_if_idle_once_no_git_runs() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "one")
        .unwrap()
        .build();
    let lock = f.root().join(".git").join("index.lock");
    std::fs::write(&lock, "").unwrap();
    // A fresh lock: the plain remove refuses it (younger than 10 s), the
    // idle check removes it (this test runs no git on the repository).
    let (code, _) = run(f.root(), "cli-guided-lock", &["index-lock", "remove"]);
    assert_ne!(code, 0);
    assert!(lock.exists());
    let out = Command::cargo_bin("gitpoulpi")
        .unwrap()
        .env("GITPOULPI_CONFIG_DIR", config_dir())
        .env("GITPOULPI_TEST_GIT_RUNNING", "0")
        .args(["--json", "--session", "cli-guided-lock2"])
        .args(["--repo", &f.root().to_string_lossy()])
        .args(["index-lock", "remove", "--if-idle"])
        .current_dir(f.root())
        .output()
        .unwrap();
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{json}");
    assert_eq!(json["removed"], true);
    assert!(!lock.exists());
}

// No test reads or writes the real config, data dir or credentials of whoever runs it.
gitpoulpi_testkit::isolate_binary!();

/// `worktree remove --delete-branch` follows `branch delete`'s rule: an
/// unmerged branch is refused (exit 2) before anything is removed, with the
/// commands that go on; `--force-delete-branch` is the force path.
#[cfg(feature = "worktree")]
#[test]
fn removing_a_worktree_with_an_unmerged_branch_is_refused_until_forced() {
    let f = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n", "base")
        .unwrap()
        .branch("topic")
        .unwrap()
        .checkout("topic")
        .unwrap()
        .commit_file("b.txt", "b\n", "topic work")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    let s = "cli-guided-worktree-branch";
    let wt = f.root().parent().unwrap().join("wt-topic-guided");
    let wt_arg = wt.to_string_lossy().to_string();
    f.git(&["worktree", "add", &wt_arg, "topic"]);

    let (code, json) = run(
        f.root(),
        s,
        &["worktree", "remove", &wt_arg, "--delete-branch"],
    );
    assert_eq!(code, 2, "{json}");
    assert_eq!(json["refused"]["reason"], "delete_unmerged");
    let g = &json["refused"]["guidance"];
    assert_eq!(g["branch"], "topic");
    assert_eq!(g["commits"], 1);
    assert!(
        commands(g)
            .iter()
            .any(|c| c.contains("worktree remove") && c.ends_with("--force-delete-branch")),
        "{g}"
    );
    assert!(wt.exists(), "nothing is removed");
    assert!(!f.git(&["branch", "--list", "topic"]).trim().is_empty());

    let out = ok(
        f.root(),
        s,
        &["worktree", "remove", &wt_arg, "--force-delete-branch"],
    );
    assert_eq!(out["deleted_branch"], "topic", "{out}");
    assert!(!wt.exists());
    assert!(f.git(&["branch", "--list", "topic"]).trim().is_empty());
    // One Undo brings the branch back; the folder stays gone.
    ok(f.root(), s, &["undo"]);
    assert!(!f.git(&["branch", "--list", "topic"]).trim().is_empty());
    assert!(!wt.exists());
}
