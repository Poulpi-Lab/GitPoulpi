//! The Preferences pages' field builders. Every plain `config.toml` row is
//! built once in the pools ([`PreferencesState::row_pool`]: `general_rows`,
//! `ui_rows`, `editor_rows`) and the page tables in `pages.rs` pick them by
//! key, so where a setting lives is one table, not scattered builder code.

use super::*;
use gitpoulpi_app::settings::lists::profiles as profile_rows;

impl PreferencesState {
    /// Profiles > General: the one setting that is not a profile's own.
    pub(super) fn profile_general_fields(&self) -> Vec<Field> {
        profile_rows::general_rows(&self.config.profiles, &self.config.general.active_profile)
            .into_iter()
            .map(Field::from)
            .collect()
    }

    /// Profiles > the list tab: the rows of the selected profile.
    pub(super) fn profile_item_fields(&self) -> Vec<Field> {
        profile_rows::detail_rows(&self.config.profiles, self.profile_index)
            .into_iter()
            .map(Field::from)
            .collect()
    }

    pub(super) fn ssh_fields(&self) -> Vec<Field> {
        gitpoulpi_app::settings::ssh::rows(&self.config)
            .into_iter()
            .map(Field::from)
            .collect()
    }
}
