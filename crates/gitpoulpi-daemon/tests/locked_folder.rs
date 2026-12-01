//! A checkout that leaves a folder it cannot remove completes, and the
//! warning travels with the response (and nowhere near an error), whichever
//! backend runs the daemon.

use std::sync::Arc;

use gitpoulpi_core::domain::{CheckoutTarget, OperationKind};
use gitpoulpi_core::warnings::OpWarning;
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{Client, Request};
use gitpoulpi_testkit::contract::{locked_folder_fixture, Held};
use serde_json::json;

#[tokio::test]
async fn a_folder_left_in_place_is_reported_with_the_response() {
    let backends: Vec<(&str, Arc<dyn GitBackend>)> = vec![
        (
            "system",
            Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
        ),
        ("git2", Arc::new(gitpoulpi_git2_backend::Git2Backend::new())),
    ];
    for (name, backend) in backends {
        let (repo, _next) = locked_folder_fixture();
        let handle = Daemon::new("locked-folder-test")
            .spawn(backend)
            .await
            .unwrap();
        let mut client = Client::connect(&handle.endpoint()).await.unwrap();
        let held = Held::new(repo.root());
        let response = client
            .call(&Request {
                id: 1,
                session: "locked-folder-test".into(),
                repo: Some(repo.repo_ref().id),
                command: OperationKind::Checkout,
                args: json!({"target": CheckoutTarget::Branch("next".into())}),
            })
            .await
            .unwrap();
        drop(held);
        assert!(response.result.is_ok(), "{name}: {:?}", response.result);
        assert_eq!(
            response.warnings,
            vec![OpWarning::FolderLeftInPlace {
                path: "legacy".into()
            }],
            "{name}"
        );
        assert!(repo.root().join("legacy").is_dir(), "{name}");
    }
}
