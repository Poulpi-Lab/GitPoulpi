use super::*;
use crate::settings::{NoFacts, Page};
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
        match family.config_key() {
            Some(key) => {
                assert_eq!(row.target, Target::Global(key));
                assert!(row.coming.is_none(), "{family:?} is editable");
                assert!(
                    matches!(&row.control, Control::Choice { options, index: 0 } if options == &["inherit", "libgit2", "system-git"]),
                    "{family:?}: {:?}",
                    row.control
                );
                assert!(row.live, "{family:?} is read by the daemon");
            }
            None => {
                assert_eq!(row.coming.as_deref(), Some(t::LOCKED_VALUE.get()));
                assert!(!row.selectable(), "{family:?} cannot be changed");
                assert_eq!(row.help.as_deref(), reason(*family));
                assert!(reason(*family).is_some(), "{family:?} says why");
                // Shown as is, not as an unfinished setting.
                assert_eq!(row.value_text(|s| s.to_string()), t::LOCKED_VALUE.get());
            }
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
        OperationFamily::BOTH.len()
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
