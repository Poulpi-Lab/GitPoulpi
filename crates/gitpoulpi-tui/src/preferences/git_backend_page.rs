//! The Git backend page (Settings > Git backend): its writes and buttons.
//!
//! The rows are the shared ones (`gitpoulpi_app::settings::git_backend`). A
//! pick writes `config.toml` here and nothing else: the daemon reads the
//! Git backend settings again with the next request (`gitpoulpi_daemon::
//! backend`), so there is nothing to tell it. Inherit and the resets remove
//! keys rather than writing defaults, so the file only holds real choices.

use super::*;
use gitpoulpi_app::settings::git_backend::{self as shared, GbButton};

impl PreferencesState {
    /// Writes one pick of the page (`write_plan`). `false` when the file
    /// refused it (the message says why).
    pub(super) fn write_git_backend(&mut self, key: &str, value: &str) -> bool {
        let Some(plan) = shared::write_plan(key, value) else {
            return false;
        };
        // Git in WSL while it cannot run here: refused, with the reason.
        let status = self.wsl.status(&self.config.git_backend.wsl_distro);
        if let Some(why) = shared::refusal(key, value, status.as_ref()) {
            self.message = Some(why);
            return false;
        }
        let shown = format!("{key} = {value}");
        let done = self.apply_git_backend_plan(&plan, shown);
        let picked_wsl = value == gitpoulpi_config::BackendKind::Wsl.as_str();
        if done && (key == shared::WSL_DISTRO_KEY || (picked_wsl && status.is_none())) {
            // Another distribution, or git in WSL picked before any look:
            // list the distributions (never a command inside one).
            self.ask_wsl();
        }
        done
    }

    /// Asks the checker to look at the distribution the settings name, once
    /// per distribution while this screen is open: `wsl.exe --list` only,
    /// never a command inside the distribution (that starts the WSL virtual
    /// machine, whose WSLg window takes the keyboard focus). Called by the
    /// Git backend page when it is on screen, never by the row builders:
    /// they run for every page, the palette and the search.
    pub(super) fn ask_wsl(&self) {
        let key = self.config.git_backend.wsl_distro.trim().to_string();
        if self.wsl_asked.borrow_mut().insert(key.clone()) {
            self.wsl.check(&key);
        }
    }

    /// The page's buttons: clear what they reset.
    pub(super) fn git_backend_button(&mut self, button: GbButton) {
        let plan: Vec<(&'static str, Option<String>)> = shared::reset_keys(button)
            .into_iter()
            .map(|k| (k, None))
            .collect();
        let shown = match button {
            GbButton::ResetMain => format!(
                "{} = {}",
                shared::MAIN_KEY,
                gitpoulpi_config::BackendKind::default().as_str()
            ),
            GbButton::ResetAll => gitpoulpi_i18n::msg::settings_backend::RESET_ALL
                .get()
                .to_string(),
        };
        self.apply_git_backend_plan(&plan, shown);
    }

    fn apply_git_backend_plan(
        &mut self,
        plan: &[(&'static str, Option<String>)],
        shown: String,
    ) -> bool {
        let Some(path) = self.config_file() else {
            self.message = Some(
                gitpoulpi_i18n::msg::settings_screen::NO_CONFIG_DIR
                    .get()
                    .into(),
            );
            return false;
        };
        for (key, value) in plan {
            let done = match value {
                Some(value) => gitpoulpi_config::set_in_file(&path, key, value).map(|_| ()),
                None => gitpoulpi_config::unset_in_file(&path, key),
            };
            if let Err(err) = done {
                let text = format!("{key}: {err}");
                crate::activity_log::report_problem(
                    crate::activity_log::ProblemSource::Save,
                    &text,
                );
                self.message = Some(text);
                return false;
            }
        }
        self.config = Config::load(&path).unwrap_or_else(|_| self.config.clone());
        self.message = Some(shown);
        true
    }
}
