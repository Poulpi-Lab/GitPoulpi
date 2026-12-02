//! A checkout that leaves a folder it cannot remove succeeds (JSON payload as
//! ever) and says so on stderr.

use assert_cmd::Command;
use gitpoulpi_testkit::contract::{locked_folder_fixture, Held};

#[test]
fn checkout_reports_a_folder_left_in_place_on_stderr() {
    let config = tempfile::tempdir().unwrap();
    let (repo, _next) = locked_folder_fixture();
    let held = Held::new(repo.root());
    let output = Command::cargo_bin("gitpoulpi")
        .unwrap()
        .env("GITPOULPI_CONFIG_DIR", config.path())
        .arg("--json")
        .args(["--session", "cli-test-locked-folder"])
        .args(["--repo", &repo.root().to_string_lossy()])
        .args(["checkout", "next"])
        .current_dir(repo.root())
        .output()
        .expect("failed to run gitpoulpi");
    drop(held);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "stdout: {stdout}\nstderr: {stderr}"
    );
    let payload: serde_json::Value = serde_json::from_str(&stdout).expect("stdout is JSON");
    assert_eq!(payload["checked_out"]["Branch"], "next");
    assert!(
        stderr
            .lines()
            .any(|l| l == "warning: Folder legacy left in place: in use by another program"),
        "stderr: {stderr}"
    );
    assert!(repo.root().join("legacy").is_dir());
}
