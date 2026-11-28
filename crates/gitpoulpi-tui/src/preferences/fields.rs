//! The Preferences pages' field builders. Every plain `config.toml` row is
//! built once in the pools ([`PreferencesState::row_pool`]: `general_rows`,
//! `ui_rows`, `editor_rows`) and the page tables in `pages.rs` pick them by
//! key, so where a setting lives is one table, not scattered builder code.

use super::*;
use gitpoulpi_app::settings::lists::profiles as profile_rows;
use gitpoulpi_i18n::msg;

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
        let ssh = &self.config.ssh;
        vec![
            Field::global(
                msg::settings_ssh::PRIVATE_KEY_PATH.get(),
                "ssh.private_key_path",
                Control::Text(ssh.private_key_path.clone().unwrap_or_default()),
            )
            .with_help(msg::settings_ssh::PRIVATE_KEY_PATH_HELP.get()),
            Field::global(
                msg::settings_ssh::PUBLIC_KEY_PATH.get(),
                "ssh.public_key_path",
                Control::Text(ssh.public_key_path.clone().unwrap_or_default()),
            )
            .with_help(msg::settings_ssh::PUBLIC_KEY_PATH_HELP.get()),
            Field::global(
                msg::settings_ssh::KEY_TYPE.get(),
                "ssh.key_type",
                Control::Choice {
                    options: vec!["ed25519".into(), "rsa".into(), "ecdsa".into()],
                    index: match ssh.key_type.as_str() {
                        "rsa" => 1,
                        "ecdsa" => 2,
                        _ => 0,
                    },
                },
            ),
            Field::heading(msg::settings_ssh::HEADING_HTTPS_CREDENTIALS.get()),
            Field::global(
                msg::settings_ssh::HTTPS_MODE.get(),
                "credentials.https_mode",
                Control::Choice {
                    options: gitpoulpi_config::HttpsMode::ALL
                        .iter()
                        .map(|m| m.as_str().into())
                        .collect(),
                    index: gitpoulpi_config::HttpsMode::ALL
                        .iter()
                        .position(|m| *m == self.config.credentials.https_mode)
                        .unwrap_or(0),
                },
            )
            .with_help(msg::settings_ssh::HTTPS_MODE_HELP.get()),
            Field::button(
                msg::settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS.get(),
                PrefAction::ForgetCredentials,
            )
            .with_help(msg::settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS_HELP.get()),
            Field::heading(msg::settings_ssh::HEADING_KEYS.get()),
            Field::button(
                msg::settings_ssh::GENERATE_KEY_PAIR.get(),
                PrefAction::GenerateSshKey,
            )
            .with_help(msg::settings_ssh::GENERATE_KEY_PAIR_HELP.get()),
        ]
    }
}
