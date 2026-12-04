//! The Git backend page's keys (`git_backend.*`) through the precedence
//! ladder, and the older `general.default_backend` that still chooses the
//! main backend.

use super::*;
use crate::{BackendKind, OperationBackend, OperationFamily};

fn resolve(body: Option<&str>, env: &[(&str, &str)], flag: Option<DefaultBackend>) -> Settings {
    let dir = tempfile::tempdir().unwrap();
    let path = body.map(|b| {
        let path = dir.path().join("config.toml");
        std::fs::write(&path, b).unwrap();
        path
    });
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    Settings::resolve_from(
        path.as_deref(),
        |name| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()),
        &Overrides {
            default_backend: flag,
        },
    )
    .unwrap()
}

#[test]
fn the_main_backend_defaults_to_libgit2_and_every_family_inherits() {
    let settings = resolve(None, &[], None);
    let config = settings.config();
    assert_eq!(config.git_backend_main(), BackendKind::Libgit2);
    assert_eq!(config.git_backend.main, None);
    for family in OperationFamily::BOTH {
        assert_eq!(
            config.git_backend.operations.get(*family),
            OperationBackend::Inherit
        );
        assert_eq!(
            config.git_backend_for(*family, None, None),
            BackendKind::Libgit2
        );
    }
    assert_eq!(settings.source_of("git_backend.main"), Source::Default);
}

#[test]
fn the_older_default_backend_key_still_chooses_the_main_backend() {
    let settings = resolve(Some("[general]\ndefault_backend = \"system\"\n"), &[], None);
    assert_eq!(settings.config().git_backend_main(), BackendKind::SystemGit);
    // The file's new key wins over its older one.
    let settings = resolve(
        Some("[general]\ndefault_backend = \"system\"\n[git_backend]\nmain = \"libgit2\"\n"),
        &[],
        None,
    );
    assert_eq!(settings.config().git_backend_main(), BackendKind::Libgit2);
    assert_eq!(settings.source_of("git_backend.main"), Source::File);
}

#[test]
fn the_env_or_the_flag_for_the_older_key_beats_the_files_main() {
    let body = "[git_backend]\nmain = \"libgit2\"\n";
    let env = resolve(
        Some(body),
        &[("GITPOULPI_GENERAL_DEFAULT_BACKEND", "system")],
        None,
    );
    assert_eq!(env.config().git_backend_main(), BackendKind::SystemGit);
    assert_eq!(env.source_of("git_backend.main"), Source::Env);
    let flag = resolve(Some(body), &[], Some(DefaultBackend::System));
    assert_eq!(flag.config().git_backend_main(), BackendKind::SystemGit);
    assert_eq!(flag.source_of("git_backend.main"), Source::Flag);
    // The new key's own variable beats the older key's.
    let both = resolve(
        Some(body),
        &[
            ("GITPOULPI_GENERAL_DEFAULT_BACKEND", "system"),
            ("GITPOULPI_GIT_BACKEND_MAIN", "libgit2"),
        ],
        None,
    );
    assert_eq!(both.config().git_backend_main(), BackendKind::Libgit2);
}

#[test]
fn a_family_choice_reads_from_the_file_and_the_env() {
    let settings = resolve(
        Some("[git_backend.operations]\nstatus = \"system-git\"\n"),
        &[("GITPOULPI_GIT_BACKEND_OPERATIONS_DIFF", "system-git")],
        None,
    );
    let config = settings.config();
    assert_eq!(
        config.git_backend_for(OperationFamily::Status, None, None),
        BackendKind::SystemGit
    );
    assert_eq!(
        config.git_backend_for(OperationFamily::Diff, None, None),
        BackendKind::SystemGit
    );
    assert_eq!(
        config.git_backend_for(OperationFamily::Log, None, None),
        BackendKind::Libgit2
    );
    assert_eq!(
        settings.source_of("git_backend.operations.diff"),
        Source::Env
    );
    // A `--backend` pin replaces the main backend, never a family's choice.
    assert_eq!(
        config.git_backend_for(OperationFamily::Log, None, Some(BackendKind::SystemGit)),
        BackendKind::SystemGit
    );
}

#[test]
fn an_unknown_backend_word_is_refused_with_its_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[git_backend]\nmain = \"mercurial\"\n").unwrap();
    assert!(Settings::resolve_from(Some(&path), |_| None, &Overrides::default()).is_err());
    let err = Settings::resolve_from(
        None,
        |name| (name == "GITPOULPI_GIT_BACKEND_OPERATIONS_STATUS").then(|| "cvs".to_string()),
        &Overrides::default(),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("GITPOULPI_GIT_BACKEND_OPERATIONS_STATUS"),
        "{err}"
    );
}

#[test]
fn every_family_key_is_live_so_settings_never_says_not_wired() {
    assert!(Settings::key_is_implemented("git_backend.main"));
    for family in OperationFamily::BOTH {
        let key = family.config_key().unwrap();
        assert!(Settings::key_is_implemented(key), "{key}");
    }
}

#[test]
fn set_and_unset_in_file_round_trip_a_choice_and_reset_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[general]\ndefault_backend = \"system\"\n").unwrap();
    crate::set_in_file(&path, "git_backend.operations.status", "system-git").unwrap();
    crate::set_in_file(&path, "git_backend.main", "libgit2").unwrap();
    assert!(crate::set_in_file(&path, "git_backend.main", "mercurial").is_err());
    let config = crate::Config::load(&path).unwrap();
    assert_eq!(config.git_backend_main(), BackendKind::Libgit2);
    assert_eq!(
        config.git_backend.operations.status,
        OperationBackend::SystemGit
    );
    // Reset: the choice leaves the file, and so does the emptied table.
    crate::unset_in_file(&path, "git_backend.operations.status").unwrap();
    crate::unset_in_file(&path, "git_backend.main").unwrap();
    crate::unset_in_file(&path, "general.default_backend").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("git_backend"), "{text}");
    assert!(!text.contains("default_backend"), "{text}");
    assert_eq!(
        crate::Config::load(&path).unwrap().git_backend_main(),
        BackendKind::Libgit2
    );
    // Unsetting what is not there is fine; an unknown key is not.
    crate::unset_in_file(&path, "git_backend.main").unwrap();
    assert!(crate::unset_in_file(&path, "git_backend.nope").is_err());
}

#[test]
fn git_in_wsl_is_written_only_on_windows_and_read_everywhere() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "").unwrap();
    let main = crate::set_in_file(&path, "git_backend.main", "wsl");
    let family = crate::set_in_file(&path, "git_backend.operations.status", "wsl");
    let distro = crate::set_in_file(&path, "git_backend.wsl_distro", "Debian");
    assert!(distro.is_ok(), "{distro:?}");
    if cfg!(windows) {
        assert!(main.is_ok(), "{main:?}");
        assert!(family.is_ok(), "{family:?}");
    } else {
        // Refused with the reason, the file untouched.
        let err = main.unwrap_err().to_string();
        assert!(err.contains("only available on Windows"), "{err}");
        assert!(family.is_err());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("main"), "{text}");
    }
    // A file written on Windows still reads here.
    let settings = resolve(
        Some("[git_backend]\nmain = \"wsl\"\nwsl_distro = \"Debian\"\n"),
        &[],
        None,
    );
    assert_eq!(settings.config().git_backend_main(), BackendKind::Wsl);
    assert_eq!(settings.config().git_backend.wsl_distro, "Debian");
    assert!(LIVE_KEYS.contains(&"git_backend.wsl_distro"));
}
