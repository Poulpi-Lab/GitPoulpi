use super::*;
use crate::settings::{NoFacts, Page};
use gitpoulpi_core::domain::{WslStatus, WslUnavailableReason};
use gitpoulpi_i18n::msg::settings_value as v;

fn page(config: &Config) -> Vec<Row> {
    page_rows(&PoolCtx {
        config,
        own: config,
        facts: &NoFacts,
    })
}

#[test]
fn every_family_has_a_row_and_nothing_disappears() {
    let config = Config::default();
    let rows = page(&config);
    for family in OperationFamily::ALL {
        let row = rows
            .iter()
            .find(|r| r.label == label(*family))
            .unwrap_or_else(|| panic!("{family:?} has no row"));
        let key = family.config_key().expect("every family has a choice");
        assert_eq!(row.target, Target::Global(key));
        assert!(row.coming.is_none(), "{family:?} is editable");
        // Git in WSL only once a check found it usable (NoFacts knows nothing yet); a family only a git
        // program does never offers libgit2.
        let want: &[&str] = if family.is_locked() {
            &["inherit", "system-git"]
        } else {
            &["inherit", "libgit2", "system-git"]
        };
        assert!(
            matches!(&row.control, Control::Choice { options, index: 0 } if options == want),
            "{family:?}: {:?}",
            row.control
        );
        assert!(row.live, "{family:?} is read by the daemon");
        if family.is_locked() {
            assert_eq!(row.help.as_deref(), reason(*family));
            assert!(reason(*family).is_some(), "{family:?} says why");
        }
    }
    // The correctness fallbacks are spelled out under their rows.
    for family in [
        OperationFamily::Status,
        OperationFamily::Log,
        OperationFamily::Diff,
        OperationFamily::Stage,
        OperationFamily::Commit,
        OperationFamily::Branches,
        OperationFamily::Reset,
    ] {
        let row = rows.iter().find(|r| r.label == label(family)).unwrap();
        assert!(row.help.is_some(), "{family:?} shows its note");
    }
}

#[test]
fn the_page_order_is_main_then_both_then_locked() {
    let config = Config::default();
    let rows = page(&config);
    let at = |pred: &dyn Fn(&Row) -> bool| rows.iter().position(pred).unwrap();
    let main = at(&|r| r.key() == Some(MAIN_KEY));
    let reset_main = at(&|r| r.target == Target::Action(Action::GitBackend(GbButton::ResetMain)));
    let first_both = at(&|r| r.key() == Some("git_backend.operations.repository"));
    let last_both = at(&|r| r.key() == Some("git_backend.operations.snapshots"));
    let reset_all = at(&|r| r.target == Target::Action(Action::GitBackend(GbButton::ResetAll)));
    let locked = at(&|r| r.label == label(OperationFamily::Network));
    assert!(main < reset_main && reset_main < first_both);
    assert!(first_both < last_both && last_both < reset_all && reset_all < locked);
    assert_eq!(rows[0].label, t::HEADING_MAIN.get());
}

#[test]
fn the_reset_buttons_are_enabled_only_when_there_is_something_to_reset() {
    let enabled = |rows: &[Row], button: GbButton| {
        rows.iter()
            .find_map(|r| match &r.control {
                Control::Buttons(b) if b[0].action == Action::GitBackend(button) => {
                    Some(b[0].enabled)
                }
                _ => None,
            })
            .unwrap()
    };
    let config = Config::default();
    let rows = page(&config);
    assert!(!enabled(&rows, GbButton::ResetMain));
    assert!(!enabled(&rows, GbButton::ResetAll));

    let mut config = Config::default();
    config.git_backend.main = Some(BackendKind::SystemGit);
    config
        .git_backend
        .operations
        .set(OperationFamily::Blame, OperationBackend::Libgit2);
    let rows = page(&config);
    assert!(enabled(&rows, GbButton::ResetMain));
    assert!(enabled(&rows, GbButton::ResetAll));
    // The older key alone also has something to reset.
    let mut config = Config::default();
    config.general.default_backend = gitpoulpi_config::DefaultBackend::System;
    assert!(enabled(&page(&config), GbButton::ResetMain));
    // And it is the main backend shown.
    let main = page(&config)
        .into_iter()
        .find(|r| r.key() == Some(MAIN_KEY))
        .unwrap();
    assert_eq!(
        main.value_text(|s| s.to_string()),
        v::COUNT_SYSTEM_GIT.get()
    );
}

#[test]
fn a_reset_clears_the_keys_and_a_pick_writes_or_clears() {
    assert_eq!(reset_keys(GbButton::ResetMain), vec![MAIN_KEY, LEGACY_KEY]);
    assert_eq!(
        reset_keys(GbButton::ResetAll).len(),
        OperationFamily::ALL.len()
    );
    assert_eq!(
        write_plan(MAIN_KEY, "system-git").unwrap(),
        vec![
            (MAIN_KEY, Some("system-git".to_string())),
            (LEGACY_KEY, None)
        ]
    );
    assert_eq!(
        write_plan("git_backend.operations.status", "libgit2").unwrap(),
        vec![("git_backend.operations.status", Some("libgit2".to_string()))]
    );
    assert_eq!(
        write_plan("git_backend.operations.status", "inherit").unwrap(),
        vec![("git_backend.operations.status", None)]
    );
    assert_eq!(write_plan("ui.minimap", "true"), None);
}

#[test]
fn the_choices_read_as_words_not_config_values() {
    let label = |key: &str, raw: &str| crate::settings::choice_labels::label(key, raw);
    assert_eq!(label(MAIN_KEY, "libgit2"), v::COUNT_LIBGIT2.get());
    assert_eq!(
        label("git_backend.operations.diff", "system-git"),
        v::COUNT_SYSTEM_GIT.get()
    );
    assert_eq!(
        label("git_backend.operations.diff", "inherit"),
        t::INHERIT.get()
    );
}

#[test]
fn the_repository_row_sets_and_clears_its_own_main_backend() {
    let mut prefs = gitpoulpi_session::RepoPreferences::default();
    assert!(matches!(
        repo_row(&prefs).control,
        Control::Choice { index: 0, .. }
    ));
    set_repo_choice(&mut prefs, 2);
    assert_eq!(prefs.git_backend.main, Some(BackendKind::SystemGit));
    assert!(matches!(
        repo_row(&prefs).control,
        Control::Choice { index: 2, .. }
    ));
    set_repo_choice(&mut prefs, 0);
    assert!(prefs.git_backend.is_empty());
}

#[test]
fn the_page_is_built_and_addressable() {
    assert!(Page::ALL.contains(&Page::GitBackend));
    assert!(Page::GitBackend.is_built());
    assert!(!Page::GitBackend.is_repo_scoped());
    assert_eq!(Page::GitBackend.id(), "git-backend");
}

/// Facts with a fixed answer about git in WSL.
struct WslFacts(Option<WslStatus>);

impl crate::settings::Facts for WslFacts {
    fn wsl_status(&self, _distro: &str) -> Option<WslStatus> {
        self.0.clone()
    }
}

fn page_with(config: &Config, status: Option<WslStatus>) -> Vec<Row> {
    page_rows(&PoolCtx {
        config,
        own: config,
        facts: &WslFacts(status),
    })
}

fn options_of(rows: &[Row], key: &str) -> Vec<String> {
    match &rows.iter().find(|r| r.key() == Some(key)).unwrap().control {
        Control::Choice { options, .. } => options.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn git_in_wsl_is_offered_only_where_it_can_run() {
    let config = Config::default();
    let missing = WslStatus::Unavailable(WslUnavailableReason::NotInstalled);
    let ready = WslStatus::Ready {
        distro: "Ubuntu".into(),
        git_version: "2.43.0".into(),
    };
    // Unavailable: not offered, anywhere.
    let rows = page_with(&config, Some(missing.clone()));
    assert!(!options_of(&rows, MAIN_KEY).contains(&"wsl".to_string()));
    assert!(!options_of(&rows, "git_backend.operations.status").contains(&"wsl".to_string()));
    // Ready: offered on Windows only.
    let rows = page_with(&config, Some(ready));
    assert_eq!(
        options_of(&rows, MAIN_KEY).contains(&"wsl".to_string()),
        cfg!(windows)
    );
    // The distribution row is there on Windows, with what the check found.
    let distro = rows.iter().find(|r| r.key() == Some(WSL_DISTRO_KEY));
    if cfg!(windows) {
        let help = distro.unwrap().help.clone().unwrap();
        assert!(help.contains("Ubuntu") && help.contains("2.43.0"), "{help}");
    } else {
        assert!(distro.is_none(), "no WSL row off Windows");
    }
}

#[test]
fn a_distribution_found_by_the_list_is_offered_with_its_git_not_checked_yet() {
    let mut config = Config::default();
    // Named, so the row shows off Windows too.
    config.git_backend.wsl_distro = "Ubuntu".into();
    let found = WslStatus::Found {
        distro: "Ubuntu".into(),
    };
    let rows = page_with(&config, Some(found.clone()));
    assert_eq!(
        options_of(&rows, MAIN_KEY).contains(&"wsl".to_string()),
        cfg!(windows)
    );
    let distro = rows
        .iter()
        .find(|r| r.key() == Some(WSL_DISTRO_KEY))
        .unwrap();
    let help = distro.help.clone().unwrap();
    assert!(help.starts_with(&t::wsl_found("Ubuntu")), "{help}");
    assert_eq!(distro.warning, None);
    if cfg!(windows) {
        assert_eq!(refusal(MAIN_KEY, "wsl", Some(&found)), None);
    }
}

#[test]
fn a_wsl_choice_synced_from_windows_still_shows_with_the_reason() {
    let mut config = Config::default();
    config.git_backend.main = Some(BackendKind::Wsl);
    let missing = WslStatus::Unavailable(WslUnavailableReason::GitMissing {
        distro: "Ubuntu".into(),
    });
    let rows = page_with(&config, Some(missing.clone()));
    // The value in force is shown, not replaced by another.
    let main = rows.iter().find(|r| r.key() == Some(MAIN_KEY)).unwrap();
    assert_eq!(main.value_text(|s| s.to_string()), v::BACKEND_WSL.get());
    // The distribution row warns why it cannot run.
    let distro = rows
        .iter()
        .find(|r| r.key() == Some(WSL_DISTRO_KEY))
        .unwrap();
    let warning = distro.warning.clone().unwrap();
    assert!(warning.contains("Ubuntu"), "{warning}");
    // And a new pick of it is refused with the reason.
    let why = refusal(MAIN_KEY, "wsl", Some(&missing)).unwrap();
    assert!(why.contains("Ubuntu"), "{why}");
    assert_eq!(refusal(MAIN_KEY, "libgit2", Some(&missing)), None);
    assert_eq!(refusal(WSL_DISTRO_KEY, "wsl", Some(&missing)), None);
    if !cfg!(windows) {
        assert!(refusal("git_backend.operations.log", "wsl", None).is_some());
    }
}

#[test]
fn a_split_between_wsl_and_windows_is_warned_on_the_distribution_row() {
    let mut config = Config::default();
    config
        .git_backend
        .operations
        .set(OperationFamily::Status, OperationBackend::Wsl);
    let ready = WslStatus::Ready {
        distro: "Ubuntu".into(),
        git_version: "2.43.0".into(),
    };
    let rows = page_with(&config, Some(ready));
    let distro = rows
        .iter()
        .find(|r| r.key() == Some(WSL_DISTRO_KEY))
        .unwrap();
    assert_eq!(distro.warning.as_deref(), Some(t::WSL_MIXED.get()));
}

#[test]
fn every_wsl_reason_has_its_text_and_the_distro_pick_writes_or_clears() {
    for reason in [
        WslUnavailableReason::NotWindows,
        WslUnavailableReason::NotInstalled,
        WslUnavailableReason::NoDistribution,
        WslUnavailableReason::DistributionMissing {
            name: "Arch".into(),
        },
        WslUnavailableReason::GitMissing { distro: "U".into() },
        WslUnavailableReason::GitTooOld {
            distro: "U".into(),
            version: "2.17.1".into(),
        },
        WslUnavailableReason::HelperNotBuilt,
        WslUnavailableReason::PathUnreachable {
            path: r"\\server\share".into(),
        },
        WslUnavailableReason::Broken { detail: "x".into() },
    ] {
        assert!(!wsl_reason(&reason).is_empty(), "{reason:?}");
    }
    assert!(wsl_reason(&WslUnavailableReason::GitTooOld {
        distro: "U".into(),
        version: "2.17.1".into()
    })
    .contains("2.34"));
    assert_eq!(
        write_plan(WSL_DISTRO_KEY, " Debian ").unwrap(),
        vec![(WSL_DISTRO_KEY, Some("Debian".to_string()))]
    );
    assert_eq!(
        write_plan(WSL_DISTRO_KEY, "").unwrap(),
        vec![(WSL_DISTRO_KEY, None)]
    );
    assert_eq!(
        crate::settings::choice_labels::label(MAIN_KEY, "wsl"),
        v::BACKEND_WSL.get()
    );
}

#[test]
fn the_repository_row_can_choose_git_in_wsl() {
    let mut prefs = gitpoulpi_session::RepoPreferences::default();
    set_repo_choice(&mut prefs, 3);
    assert_eq!(prefs.git_backend.main, Some(BackendKind::Wsl));
    match repo_row(&prefs).control {
        Control::Choice { index, options } => {
            assert_eq!(index, 3);
            assert_eq!(options.len(), 4);
        }
        other => panic!("{other:?}"),
    }
    let fresh = gitpoulpi_session::RepoPreferences::default();
    match repo_row(&fresh).control {
        Control::Choice { options, .. } => {
            assert_eq!(options.len(), if cfg!(windows) { 4 } else { 3 });
        }
        other => panic!("{other:?}"),
    }
}
