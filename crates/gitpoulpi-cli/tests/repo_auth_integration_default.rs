//! `repo-auth show` and `hosting integrations git-https` end to end: an
//! integration's "use for git over HTTPS" default shows up as the effective
//! source, an explicit repository setting wins, and a second profile on the
//! same host is refused. The real binary, a fixture repository whose remote
//! is a URL nobody connects to, a temp config directory; the assertions are
//! on the deserialized JSON.

use std::path::Path;

use assert_cmd::Command;
use gitpoulpi_testkit::FixtureRepoBuilder;
use serde_json::Value;

gitpoulpi_testkit::isolate_binary!();

const HOST: &str = "gitlab.corp.example";

fn config_of(root: &Path) -> std::path::PathBuf {
    root.parent()
        .expect("fixture root has a parent")
        .join("config")
}

fn run(root: &Path, session: &str, args: &[&str]) -> (i32, Value) {
    let output = Command::cargo_bin("gitpoulpi")
        .unwrap()
        .env("GITPOULPI_CONFIG_DIR", config_of(root))
        .arg("--json")
        .args(["--session", session])
        .args(["--repo", &root.to_string_lossy()])
        .args(args)
        .current_dir(root)
        .output()
        .expect("failed to run gitpoulpi");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let json = serde_json::from_str(&stdout).unwrap_or_else(|e| {
        panic!(
            "output was not JSON ({e}): {stdout}\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (output.status.code().unwrap_or(-1), json)
}

fn ok(root: &Path, session: &str, args: &[&str]) -> Value {
    let (code, json) = run(root, session, args);
    assert_eq!(code, 0, "`gitpoulpi {}` failed: {json}", args.join(" "));
    json
}

fn profile(id: &str) -> String {
    format!(
        "[[integrations]]\nid = \"{id}\"\nkind = \"gitlab_self_managed\"\n\
         url = \"https://{HOST}\"\ntoken_ref = \"integration:{id}\"\n\n\
         [integrations.user]\nlogin = \"ada\"\nname = \"Ada\"\nid = \"7\"\n\n"
    )
}

#[test]
fn show_names_the_effective_source_and_an_explicit_setting_wins() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .with_origin()
        .unwrap()
        .build();
    let root = repo.root();
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        &format!("https://{HOST}/group/project.git"),
    ]);
    let config = config_of(root);
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        format!("{}{}", profile("work"), profile("second")),
    )
    .unwrap();
    let session = "ra-int-default";

    // Off by default: the machine's helpers.
    let shown = ok(root, session, &["repo-auth", "show"]);
    assert_eq!(shown["https_source"], "system", "{shown}");
    assert!(shown["integration_default"].is_null(), "{shown}");
    assert_eq!(shown["remotes"][0]["identity"], "system git", "{shown}");

    // On: the integration is the effective source.
    let set = ok(
        root,
        session,
        &[
            "hosting",
            "integrations",
            "git-https",
            "work",
            "--enabled",
            "on",
        ],
    );
    assert_eq!(set["git_https"], true, "{set}");
    assert_eq!(set["changed"], true, "{set}");
    let listed = ok(root, session, &["hosting", "integrations", "list"]);
    let work = listed["integrations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "work")
        .expect("the profile is listed");
    assert_eq!(work["git_https"], true, "{listed}");

    let shown = ok(root, session, &["repo-auth", "show"]);
    assert_eq!(shown["https_source"], "integration_default", "{shown}");
    assert_eq!(shown["integration_default"], "work", "{shown}");
    assert_eq!(
        shown["https_source_text"], "integration default: work",
        "{shown}"
    );
    assert_eq!(shown["configured"], false, "{shown}");
    assert!(shown["unavailable"].is_null(), "{shown}");
    assert_eq!(
        shown["remotes"][0]["identity"], "account work (token, integration default)",
        "{shown}"
    );

    // A second profile on the same host is refused; the first stays.
    let (code, refused) = run(
        root,
        session,
        &[
            "hosting",
            "integrations",
            "git-https",
            "second",
            "--enabled",
            "on",
        ],
    );
    assert_ne!(code, 0, "{refused}");
    let shown = ok(root, session, &["repo-auth", "show"]);
    assert_eq!(shown["integration_default"], "work", "{shown}");

    // An explicit repository setting wins; the default is still reported.
    ok(
        root,
        session,
        &[
            "repo-auth",
            "set",
            "--https",
            "system",
            "--username",
            "alice",
        ],
    );
    let shown = ok(root, session, &["repo-auth", "show"]);
    assert_eq!(shown["https_source"], "repository", "{shown}");
    assert_eq!(shown["integration_default"], "work", "{shown}");
    assert!(
        shown["https_source_text"]
            .as_str()
            .unwrap()
            .starts_with("repository profile"),
        "{shown}"
    );
    assert!(
        shown["remotes"][0]["identity"]
            .as_str()
            .unwrap()
            .starts_with("system git"),
        "{shown}"
    );

    // Off again.
    ok(root, session, &["repo-auth", "clear"]);
    let off = ok(
        root,
        session,
        &[
            "hosting",
            "integrations",
            "git-https",
            "work",
            "--enabled",
            "off",
        ],
    );
    assert_eq!(off["git_https"], false, "{off}");
    let shown = ok(root, session, &["repo-auth", "show"]);
    assert_eq!(shown["https_source"], "system", "{shown}");
}
