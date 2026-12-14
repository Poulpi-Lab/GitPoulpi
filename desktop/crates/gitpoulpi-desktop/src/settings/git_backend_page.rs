//! The Git backend page (Settings > Git backend): its rows, writes and buttons, as the terminal UI's
//! `preferences::git_backend_page` does them.
//!
//! The rows are the shared ones (`gitpoulpi_app::settings::git_backend`): the choice rows come from the
//! pool like any key, and [`assemble`] places the reset buttons, the notes and the families only system
//! git implements among them. A pick writes `config.toml` and nothing else: the daemon reads the Git
//! backend settings again with the next request, so there is nothing to tell it. Inherit and the resets
//! remove keys rather than writing defaults, so the file only holds real choices. Git in WSL while it
//! cannot run here is refused with the reason ([`shared::refusal`]).

use gitpoulpi_app::settings::git_backend::{self as shared, GbButton};
use gitpoulpi_app::settings::Target;
use gitpoulpi_config::Config;
use gitpoulpi_core::domain::WslStatus;
use gpui_kit::App;

use super::model::{own_item, Item};
use crate::prefs::PrefsStore;

/// Whether `key` is one of this page's keys (its writes go through [`write`]).
pub fn owns(key: &str) -> bool {
    key.starts_with("git_backend.")
}

/// What the last look at git in WSL found for the distribution `distro` names (`None`: not looked at
/// yet, or the look runs). Only a read: it never runs `wsl.exe`.
pub fn wsl_status(store: &PrefsStore, distro: &str) -> Option<WslStatus> {
    store.wsl().status(distro)
}

/// Looks at the distribution the settings name: `wsl.exe --list` on a background thread, never a command
/// inside the distribution (that starts the WSL virtual machine, whose WSLg window takes the keyboard
/// focus). Called when the Git backend page is on screen (once per distribution per opening of Settings,
/// `SettingsView::ask_wsl`) and when git in WSL or another distribution is picked; never by the row
/// builders, which run for every page, the palette's values and every settings re-read.
pub fn ask(cx: &App) {
    let store = PrefsStore::get(cx);
    store.wsl().check(&store.common().git_backend.wsl_distro);
}

/// The page's items: the picked choice rows with the page's own rows placed among them.
pub fn assemble(picked: Vec<Item>, config: &Config) -> Vec<Item> {
    shared::assemble(
        picked,
        config,
        |item| match item.row.target {
            Target::Global(key) => Some(key),
            _ => None,
        },
        own_item,
    )
}

/// Writes one pick of the page (`write_plan`); `Err` is the message (a refusal, or the file's error).
pub fn write(key: &str, value: &str, cx: &mut App) -> Result<(), String> {
    let Some(plan) = shared::write_plan(key, value) else {
        return Err(gitpoulpi_i18n::msg::settings_screen::NONE.get().to_string());
    };
    let store = PrefsStore::get(cx);
    let status = wsl_status(store, &store.common().git_backend.wsl_distro);
    if let Some(why) = shared::refusal(key, value, status.as_ref()) {
        return Err(why);
    }
    apply_plan(&plan, cx)?;
    let picked_wsl = value == gitpoulpi_config::BackendKind::Wsl.as_str();
    if key == shared::WSL_DISTRO_KEY || (picked_wsl && status.is_none()) {
        // Another distribution, or git in WSL picked before any look: list the distributions.
        ask(cx);
    }
    Ok(())
}

/// A button of the page: clears what it resets. `Ok` is the line the page says.
pub fn press(button: GbButton, cx: &mut App) -> Result<String, String> {
    let plan: Vec<(&'static str, Option<String>)> = shared::reset_keys(button)
        .into_iter()
        .map(|k| (k, None))
        .collect();
    apply_plan(&plan, cx)?;
    Ok(match button {
        GbButton::ResetMain => format!(
            "{} = {}",
            shared::MAIN_KEY,
            gitpoulpi_config::BackendKind::default().as_str()
        ),
        GbButton::ResetAll => gitpoulpi_i18n::msg::settings_backend::RESET_ALL
            .get()
            .to_string(),
    })
}

/// Writes `plan` into `config.toml` (`None` removes the key), then reads the files again.
fn apply_plan(plan: &[(&'static str, Option<String>)], cx: &mut App) -> Result<(), String> {
    let plan = plan.to_vec();
    PrefsStore::write_config_file(cx, move |path| {
        for (key, value) in &plan {
            match value {
                Some(value) => gitpoulpi_config::set_in_file(path, key, value).map(|_| ())?,
                None => gitpoulpi_config::unset_in_file(path, key)?,
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_keys_are_its_own() {
        assert!(owns("git_backend.main"));
        assert!(owns("git_backend.operations.status"));
        assert!(!owns("general.default_backend"));
    }
}
