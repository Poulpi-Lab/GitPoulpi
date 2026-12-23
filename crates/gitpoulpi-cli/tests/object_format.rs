//! A SHA-256 repository on the command line: every command fails with the one refusal, typed in the JSON
//! (`kind`, `format`) beside the English message, with either backend. Asserts on the deserialized JSON.

use std::path::Path;

use assert_cmd::Command;
use gitpoulpi_testkit::TestRepoBuilder;
use serde_json::Value;

fn failure(root: &Path, config: &Path, backend: &str, args: &[&str]) -> Value {
    let output = Command::cargo_bin("gitpoulpi")
        .unwrap()
        .env("GITPOULPI_CONFIG_DIR", config)
        // The command line answers in English whatever the interface speaks.
        .env("GITPOULPI_LANG", "fr")
        .args(["--json", "--backend", backend, "--session", "sha256-cli"])
        .args(["--repo", &root.to_string_lossy()])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{backend} {args:?}: {stdout}"
    );
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{backend} {args:?}: {e}: {stdout}"))
}

#[test]
fn a_sha256_repository_is_a_typed_error_in_the_json() {
    let repo = TestRepoBuilder::sha256()
        .with_initial()
        .write_worktree("staged.txt", b"staged\n")
        .stage("staged.txt")
        .build();
    let head = repo.git(&["rev-parse", "HEAD"]);
    let config = tempfile::tempdir().unwrap();
    let root = repo.root().to_string_lossy().into_owned();
    for backend in ["git2", "system"] {
        for args in [
            &["log"][..],
            &["status"],
            &["commit", "-m", "not made"],
            &["repo", "discover", &root],
            &["repo", "open", &root],
        ] {
            let value = failure(repo.root(), config.path(), backend, args);
            assert_eq!(value["kind"], "unsupported_object_format", "{value}");
            assert_eq!(value["format"], "sha256", "{value}");
            assert_eq!(
                value["error"],
                "This repository uses SHA-256 object ids, which GitPoulpi cannot read yet. Your \
                 files are fine: use git on the command line.",
                "{backend} {args:?}"
            );
        }
    }
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head, "no commit was made");
}

// No test reads or writes the real config, data dir or credentials of whoever runs it.
gitpoulpi_testkit::isolate_binary!();
