//! `Repository: Change Profile...`: which `[[profiles]]` entry signs this repository's commits.
//!
//! Like the terminal UI's toolbar combobox, the choice is stored in the repository's own state
//! (`RepoPreferences::profile`), so it follows the repository and never the machine's global default. The
//! first answer, "Default", inherits `general.active_profile`; the others pick one by id. A profile with a
//! complete identity is then offered to be written into the repository's git config (`user.name`,
//! `user.email`); "no" keeps it in GitPoulpi only. The command needs two or more profiles.
//!
//! Restated from the terminal UI's `profile_bar` (who wins, the labels, the storing): see the extraction
//! requests. The workspace default of a profile is not read here yet.

use std::path::Path;

use gitpoulpi_config::{Config, Profile};
use gitpoulpi_i18n::msg::{self, profile_bar as pb};
use gpui_kit::{App, AppContext as _, Window};

use crate::commands::status;
use crate::dialogs::{self, Choice, Spec};

/// One answer of the chooser: the id it stores (`""` inherits) and its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub id: String,
    pub label: String,
}

/// The profile `general.active_profile` names, when it exists.
fn global<'c>(config: &'c Config) -> Option<&'c Profile> {
    config.profile_for(None)
}

/// The first answer's label: what inheriting gives now.
pub fn default_label(config: &Config) -> String {
    match global(config) {
        Some(p) => pb::default_named(&p.name),
        None => pb::DEFAULT_GIT.get().to_string(),
    }
}

/// The answers, in order: the default, then every profile.
pub fn options(config: &Config) -> Vec<Pick> {
    let mut out = vec![Pick {
        id: String::new(),
        label: default_label(config),
    }];
    out.extend(config.profiles.iter().map(|p| Pick {
        id: p.id.clone(),
        label: p.name.clone(),
    }));
    out
}

/// This repository's own choice (`None` inherits).
pub fn stored(repo_root: &Path) -> Option<String> {
    gitpoulpi_session::RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(repo_root))
        .ok()
        .and_then(|s| s.preferences.profile)
}

/// The profile the repository's commits use: its own choice if it still names a profile, else the
/// inherited one.
pub fn effective<'c>(config: &'c Config, repo_root: &Path) -> Option<&'c Profile> {
    stored(repo_root)
        .and_then(|id| config.profiles.iter().find(|p| p.id == id))
        .or_else(|| global(config))
}

/// What choosing a row did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    /// The status line's answer.
    pub message: String,
    /// The identity to offer writing into the repository's git config, when the profile has a complete one.
    pub identity: Option<(String, String)>,
}

/// Stores a pick (`""` = default) in the repository's state and republishes the commit author. `Err` is
/// the status line's complaint.
pub fn choose(config: &Config, repo_root: &Path, id: &str) -> Result<Chosen, String> {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo_root);
    let mut state = gitpoulpi_session::RepoState::load(&path).map_err(|e| e.to_string())?;
    let choice = (!id.is_empty()).then(|| id.to_string());
    state.preferences.profile = choice.clone();
    state.save(&path).map_err(|e| e.to_string())?;
    let profile = effective(config, repo_root).cloned();
    gitpoulpi_link::live_settings::publish_author(profile.clone());
    let identity = profile
        .as_ref()
        .filter(|p| !p.author_name.is_empty() && !p.author_email.is_empty())
        .map(|p| (p.author_name.clone(), p.author_email.clone()));
    let message = match (&choice, &profile) {
        (Some(_), Some(p)) => pb::set_only(&p.name),
        _ => pb::CLEARED.get().to_string(),
    };
    Ok(Chosen { message, identity })
}

/// The chooser's texts.
pub fn spec_of(config: &Config, repo_root: &Path) -> Spec {
    let current = stored(repo_root);
    let options = options(config);
    Spec {
        title: pb::TOOLTIP.get().to_string(),
        lines: Vec::new(),
        choices: options
            .iter()
            .map(|o| {
                let on = current.as_deref().unwrap_or("") == o.id;
                Choice::new(if on {
                    format!("{}  (*)", o.label)
                } else {
                    o.label.clone()
                })
            })
            .collect(),
        hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
        highlight_first: false,
        yes_no_keys: false,
    }
}

/// `Repository: Change Profile...`.
pub fn change(window: &mut Window, cx: &mut App) {
    let config = crate::prefs::PrefsStore::get(cx).common().clone();
    let Some(ws) = crate::app::workspace_of(cx) else {
        status::set(cx, crate::strings::OPEN_A_REPOSITORY_FIRST);
        return;
    };
    if config.profiles.len() < 2 {
        status::set(cx, pb::NOT_ENOUGH.get());
        return;
    }
    let backend = ws.read(cx).backend().clone();
    let root = backend.repo_root();
    let options = options(&config);
    let spec = spec_of(&config, &root);
    dialogs::open(
        window,
        cx,
        spec,
        {
            let handle = window.window_handle();
            move |ix, cx| {
                let Some(pick) = options.get(ix) else {
                    return;
                };
                match choose(&config, &root, &pick.id) {
                    Ok(Chosen {
                        message,
                        identity: Some((name, email)),
                    }) if !pick.id.is_empty() => {
                        status::set(cx, message);
                        cx.spawn(async move |cx| {
                            let _ = cx.update_window(handle, |_, window, cx| {
                                ask_write(backend, name, email, window, cx)
                            });
                        })
                        .detach();
                    }
                    Ok(chosen) => status::set(cx, chosen.message),
                    Err(why) => status::set_error(cx, why),
                }
            }
        },
        || {},
    );
}

/// The identity question: write it into the repository's git config, or keep it in GitPoulpi only.
fn ask_write(
    backend: crate::daemon::Shared,
    name: String,
    email: String,
    window: &mut Window,
    cx: &mut App,
) {
    let kept = current_name(cx);
    let spec = Spec {
        title: pb::TOOLTIP.get().to_string(),
        lines: vec![pb::confirm(&name, &email)],
        choices: vec![
            Choice::new(pb::WRITE_BUTTON.get()),
            Choice::new(pb::set_only(&kept)),
        ],
        hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
        highlight_first: true,
        yes_no_keys: true,
    };
    dialogs::open(
        window,
        cx,
        spec,
        move |ix, cx| {
            if ix == 0 {
                write_identity(&backend, name, email);
                status::set(cx, pb::written(current_name(cx)));
            }
        },
        || {},
    );
}

fn current_name(cx: &App) -> String {
    let config = crate::prefs::PrefsStore::get(cx).common();
    crate::app::workspace_of(cx)
        .and_then(|ws| {
            let root = ws.read(cx).backend().repo_root();
            effective(config, &root).map(|p| p.name.clone())
        })
        .unwrap_or_default()
}

/// Writes the identity into the repository's git config (two entries, one undo story each: git config,
/// not the journal).
pub fn write_identity(backend: &crate::daemon::Shared, name: String, email: String) {
    backend.submit(gitpoulpi_link::Action::SetRepoConfig {
        key: gitpoulpi_core::repo_config::USER_NAME.into(),
        value: Some(name),
    });
    backend.submit(gitpoulpi_link::Action::SetRepoConfig {
        key: gitpoulpi_core::repo_config::USER_EMAIL.into(),
        value: Some(email),
    });
}
