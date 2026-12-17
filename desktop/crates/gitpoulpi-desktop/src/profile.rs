//! `Repository: Change Profile...`: which `[[profiles]]` entry signs this repository's commits.
//!
//! Like the terminal UI's toolbar combobox, the choice is stored in the repository's own state
//! (`RepoPreferences::profile`), so it follows the repository and never the machine's global default. The
//! first answer, "Default", inherits `general.active_profile`; the others pick one by id. A profile with a
//! complete identity is then offered to be written into the repository's git config (`user.name`,
//! `user.email`); "no" keeps it in GitPoulpi only. The command needs two or more profiles.
//!
//! The model (who wins, the labels) is `gitpoulpi_link::profile_choice`, shared with the terminal UI; the
//! field and its list are drawn by the toolbar (`app/workspace/profile_field.rs`).

use std::path::Path;

use gitpoulpi_config::{Config, Profile};
use gitpoulpi_i18n::msg::{self, profile_bar as pb};
use gitpoulpi_link::profile_choice::{self, ProfileChoice};
use gpui_kit::{App, Window};

use crate::commands::status;
use crate::dialogs::{self, Choice, Spec};

/// The resolution's inputs read from disk: this repository's own choice and the active workspace (its
/// name and default profile) when the repository is one of its members. Read once per window and after a
/// pick, never while painting.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoSide {
    pub repo: Option<String>,
    pub workspace: Option<(String, Option<String>)>,
}

/// Reads this repository's stored choice and the session's active workspace.
pub fn read_side(repo_root: &Path, session: &str) -> RepoSide {
    let workspace = (!session.is_empty())
        .then(|| gitpoulpi_link::workspaces_store::active(session))
        .flatten()
        .filter(|w| w.contains(repo_root))
        .map(|w| (w.name, w.profile));
    RepoSide {
        repo: profile_choice::stored(repo_root),
        workspace,
    }
}

/// The toolbar field's model: the profiles and the global default from the settings, the rest from
/// [`RepoSide`].
pub fn choice(config: &Config, side: &RepoSide) -> ProfileChoice {
    ProfileChoice {
        profiles: config.profiles.clone(),
        global: config.general.active_profile.clone(),
        repo: side.repo.clone(),
        workspace: side.workspace.clone(),
    }
}

/// The field's rows: "Default (...)" (`""`), then every profile; the one in force marked.
pub fn rows(choice: &ProfileChoice) -> Vec<crate::combo_popup::ComboRow> {
    let on = choice.selected_value();
    choice
        .options()
        .into_iter()
        .map(|(label, value)| {
            let current = value == on;
            crate::combo_popup::ComboRow::new(label, value, current)
        })
        .collect()
}

/// This repository's own choice (`None` inherits).
pub fn stored(repo_root: &Path) -> Option<String> {
    profile_choice::stored(repo_root)
}

/// The profile `general.active_profile` names, when it exists.
fn global(config: &Config) -> Option<&Profile> {
    config.profile_for(None)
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

/// What a pick in the profile field does: stores the choice for this repository, then asks whether to
/// write the identity into its git config too.
pub fn apply_pick(backend: crate::daemon::Shared, id: String, window: &mut Window, cx: &mut App) {
    let config = crate::prefs::PrefsStore::get(cx).common().clone();
    let root = backend.repo_root();
    match choose(&config, &root, &id) {
        Ok(Chosen {
            message,
            identity: Some((name, email)),
        }) => {
            status::set(cx, message);
            ask_write(backend, name, email, window, cx);
        }
        Ok(chosen) => status::set(cx, chosen.message),
        Err(why) => status::set_error(cx, why),
    }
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
