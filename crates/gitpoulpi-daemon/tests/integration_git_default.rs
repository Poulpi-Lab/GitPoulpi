//! An integration's "use for git over HTTPS" default: which `NetworkAuth` a
//! repository's transfers get when no repository setting names an HTTPS
//! source. Precedence: the repository's own HTTPS setting, then the
//! integration default, then the machine's helpers.
//!
//! No network: the remotes are URLs nobody connects to (the transfer is not
//! run, only the authentication it would get is resolved) and the tokens are
//! fake ones in an in-memory store.
#![cfg(feature = "hosting")]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_config::{ConnectedUser, Integration, IntegrationKind};
use gitpoulpi_core::domain::{HttpsAuth, NetworkAuth, RepoAuthProfile, SshAuth};
use gitpoulpi_core::Error;
use gitpoulpi_secrets::{InMemoryTokens, TokenStore};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};

gitpoulpi_testkit::isolate_binary!();

const TOKEN: &str = "fakeplain-0123456789-abcdef";
const HOST: &str = "gitlab.corp.example";

fn config_dir() -> PathBuf {
    PathBuf::from(std::env::var("GITPOULPI_CONFIG_DIR").unwrap())
}

fn setup() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        let store = InMemoryTokens::default();
        // `no-token` has none.
        for id in ["work", "second", "other"] {
            store.store(id, TOKEN).unwrap();
        }
        gitpoulpi_daemon::set_token_store(Some(Arc::new(store)));
    });
}

/// The tests share one `config.toml`: they take turns.
async fn exclusive() -> tokio::sync::MutexGuard<'static, ()> {
    static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    LOCK.lock().await
}

fn profile(id: &str, url: &str, git_https: bool) -> Integration {
    let mut i = Integration::new(id, IntegrationKind::GitlabSelfManaged, url);
    i.token_ref = id.into();
    // Connected before: its trust record is written at first use.
    i.user = Some(ConnectedUser {
        login: "ada".into(),
        name: String::new(),
        id: "7".into(),
    });
    i.git_https = git_https;
    i
}

fn write(integrations: &[Integration]) {
    gitpoulpi_config::set_list_in_file(
        &config_dir().join("config.toml"),
        "integrations",
        integrations,
    )
    .unwrap();
}

fn repo_with(url: &str) -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .with_origin()
        .unwrap()
        .build();
    repo.git(&["remote", "set-url", "origin", url]);
    repo
}

fn store_profile(repo: &FixtureRepo, profile: &RepoAuthProfile) {
    let paths = gitpoulpi_config::ConfigPaths::discover().unwrap();
    gitpoulpi_session::save_repo_auth(&paths, repo.root(), profile, 1).unwrap();
}

fn clear_profile(repo: &FixtureRepo) {
    let paths = gitpoulpi_config::ConfigPaths::discover().unwrap();
    gitpoulpi_session::clear_repo_auth(&paths, repo.root()).unwrap();
}

fn auth_of(repo: &FixtureRepo) -> Result<Option<NetworkAuth>, Error> {
    let backend = SystemGitBackend::new();
    gitpoulpi_daemon::network_auth_for_tests(&backend, &repo.repo_ref(), "a-session")
}

/// What carries the account's credential: git's helper list holds exactly
/// the credential-helper command, the grant id is in the environment, and
/// the token is nowhere in it.
fn assert_account_credential(auth: &NetworkAuth) {
    let helpers = auth.credential_helpers.as_ref().expect("a helper list");
    assert_eq!(helpers.len(), 1, "{helpers:?}");
    assert!(
        helpers[0].ends_with("--gitpoulpi-git-credential"),
        "{helpers:?}"
    );
    assert!(auth.no_prompt && auth.reset_extra_header);
    let names: Vec<&str> = auth.env.iter().map(|(k, _)| k.as_str()).collect();
    assert!(names.contains(&"GITPOULPI_CREDENTIAL_GRANT"), "{names:?}");
    assert!(!format!("{auth:?}").contains(TOKEN));
}

#[tokio::test]
async fn off_by_default_the_system_helpers_stay_in_charge() {
    setup();
    let _turn = exclusive().await;
    write(&[profile("work", &format!("https://{HOST}"), false)]);
    let repo = repo_with(&format!("https://{HOST}/group/project.git"));
    assert!(auth_of(&repo).unwrap().is_none());
}

#[tokio::test]
async fn on_every_repository_of_the_host_uses_the_accounts_credential() {
    setup();
    let _turn = exclusive().await;
    write(&[profile("work", &format!("https://{HOST}"), true)]);
    // Spelling of the remote does not matter: case, userinfo, default port.
    for url in [
        format!("https://{HOST}/group/project.git"),
        format!("https://{}/group/project.git", HOST.to_uppercase()),
        format!("https://someone@{HOST}:443/group/sub/project.git"),
    ] {
        let repo = repo_with(&url);
        let auth = auth_of(&repo)
            .unwrap_or_else(|e| panic!("{url}: {e}"))
            .unwrap_or_else(|| panic!("{url}: no account auth"));
        assert_account_credential(&auth);
    }
}

#[tokio::test]
async fn an_explicit_repository_setting_wins_over_the_default() {
    setup();
    let _turn = exclusive().await;
    write(&[
        profile("work", &format!("https://{HOST}"), true),
        profile("other", "https://other.example", false),
    ]);
    let repo = repo_with(&format!("https://{HOST}/group/project.git"));

    // The system source, chosen on purpose: the machine's helpers, no account.
    store_profile(
        &repo,
        &RepoAuthProfile {
            https: Some(HttpsAuth::System {
                username: Some("alice".into()),
                ignore_repo_helpers: false,
            }),
            ssh: None,
        },
    );
    let auth = auth_of(&repo).unwrap().unwrap();
    assert!(auth.credential_helpers.is_none(), "{auth:?}");
    assert_eq!(auth.credential_username.as_deref(), Some("alice"));
    assert!(auth.env.is_empty());

    // Another account chosen on purpose: that one, whatever the host says.
    store_profile(
        &repo,
        &RepoAuthProfile {
            https: Some(HttpsAuth::Integration {
                integration: "other".into(),
                username: Some("explicit-user".into()),
            }),
            ssh: None,
        },
    );
    assert_account_credential(&auth_of(&repo).unwrap().unwrap());

    // An explicit setting that cannot be used refuses: it never falls
    // through to the default.
    store_profile(
        &repo,
        &RepoAuthProfile {
            https: Some(HttpsAuth::Integration {
                integration: "gone".into(),
                username: None,
            }),
            ssh: None,
        },
    );
    assert!(matches!(
        auth_of(&repo),
        Err(Error::RepoAuthUnavailable { .. })
    ));

    // A profile that only names ssh leaves HTTPS to the default.
    store_profile(
        &repo,
        &RepoAuthProfile {
            https: None,
            ssh: Some(SshAuth::System),
        },
    );
    assert_account_credential(&auth_of(&repo).unwrap().unwrap());
    clear_profile(&repo);
    assert_account_credential(&auth_of(&repo).unwrap().unwrap());
}

#[tokio::test]
async fn the_default_applies_only_where_the_refusal_rules_allow() {
    setup();
    let _turn = exclusive().await;
    let https = format!("https://{HOST}");

    // Another host, an ssh remote and a plain http remote of the same host:
    // the token is never offered there.
    write(&[profile("work", &https, true)]);
    for url in [
        "https://elsewhere.example/group/project.git".to_string(),
        format!("git@{HOST}:group/project.git"),
        format!("ssh://git@{HOST}/group/project.git"),
        format!("http://{HOST}/group/project.git"),
    ] {
        assert!(auth_of(&repo_with(&url)).unwrap().is_none(), "{url}");
    }

    // A profile at an http:// address, a disabled one and an issue tracker
    // are not candidates.
    let mut disabled = profile("work", &https, true);
    disabled.enabled = false;
    let mut tracker = profile("work", &https, true);
    tracker.kind = IntegrationKind::Redmine;
    for candidate in [
        profile("work", &format!("http://{HOST}"), true),
        disabled,
        tracker,
    ] {
        write(&[candidate]);
        let repo = repo_with(&format!("https://{HOST}/group/project.git"));
        assert!(auth_of(&repo).unwrap().is_none());
    }

    // A candidate without a token refuses the transfer: no fallback to the
    // machine's credentials, as with an explicit setting.
    write(&[profile("no-token", &https, true)]);
    let repo = repo_with(&format!("https://{HOST}/group/project.git"));
    match auth_of(&repo) {
        Err(Error::RepoAuthUnavailable { reason }) => {
            assert!(
                reason.contains("no-token") && reason.contains("no token"),
                "{reason}"
            );
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn two_accounts_on_one_host_the_first_in_the_file_is_used() {
    setup();
    let _turn = exclusive().await;
    let https = format!("https://{HOST}");
    // Hand-edited: the toggle refuses the second (the config crate's own
    // test), the file can still hold both. `no-token` first: it is the one
    // that is picked, so its missing token is what the refusal names.
    write(&[
        profile("no-token", &https, true),
        profile("second", &https, true),
    ]);
    let repo = repo_with(&format!("https://{HOST}/group/project.git"));
    match auth_of(&repo) {
        Err(Error::RepoAuthUnavailable { reason }) => {
            assert!(reason.contains("no-token"), "{reason}");
        }
        other => panic!("expected the first account's refusal, got {other:?}"),
    }
    // Swapped, the other one is the pick and it has a token.
    write(&[
        profile("second", &https, true),
        profile("no-token", &https, true),
    ]);
    assert_account_credential(&auth_of(&repo).unwrap().unwrap());
}
