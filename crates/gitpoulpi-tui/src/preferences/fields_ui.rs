//! The Preferences pages' field builders for the `ui.*` rows (a pool, see `pages.rs`) and Git & encoding.

use super::*;

pub(super) use gitpoulpi_app::settings::repo::{encoding_options, git_config_values};
/// The Language combobox's values and labels (shared with every frontend).
pub(crate) use gitpoulpi_app::settings::{language_choices, language_options};

impl PreferencesState {
    pub(super) fn git_fields(&self) -> Vec<Field> {
        self.repo_fields(&[], None, None, gitpoulpi_app::settings::repo::git_rows)
    }
}
