//! The global SSH & credentials page: the key paths and type, the HTTPS
//! credential mode, "Forget all usernames and passwords" and "Generate a key
//! pair". Not a page table: its rows are not in the pool (they carry buttons
//! and read the `ssh` / `credentials` tables as they are).

use gitpoulpi_config::Config;
use gitpoulpi_i18n::msg;

use super::{Action, Control, Row};

/// The key types `ssh.key_type` offers, in the order the row lists them.
pub const KEY_TYPES: [&str; 3] = ["ed25519", "rsa", "ecdsa"];

/// The rows of the page, in order.
pub fn rows(config: &Config) -> Vec<Row> {
    let ssh = &config.ssh;
    vec![
        Row::global(
            msg::settings_ssh::PRIVATE_KEY_PATH.get(),
            "ssh.private_key_path",
            Control::Text(ssh.private_key_path.clone().unwrap_or_default()),
        )
        .with_help(msg::settings_ssh::PRIVATE_KEY_PATH_HELP.get()),
        Row::global(
            msg::settings_ssh::PUBLIC_KEY_PATH.get(),
            "ssh.public_key_path",
            Control::Text(ssh.public_key_path.clone().unwrap_or_default()),
        )
        .with_help(msg::settings_ssh::PUBLIC_KEY_PATH_HELP.get()),
        Row::global(
            msg::settings_ssh::KEY_TYPE.get(),
            "ssh.key_type",
            Control::Choice {
                options: KEY_TYPES.iter().map(|t| t.to_string()).collect(),
                index: KEY_TYPES
                    .iter()
                    .position(|t| *t == ssh.key_type.as_str())
                    .unwrap_or(0),
            },
        ),
        Row::heading(msg::settings_ssh::HEADING_HTTPS_CREDENTIALS.get()),
        Row::global(
            msg::settings_ssh::HTTPS_MODE.get(),
            "credentials.https_mode",
            Control::Choice {
                options: gitpoulpi_config::HttpsMode::ALL
                    .iter()
                    .map(|m| m.as_str().into())
                    .collect(),
                index: gitpoulpi_config::HttpsMode::ALL
                    .iter()
                    .position(|m| *m == config.credentials.https_mode)
                    .unwrap_or(0),
            },
        )
        .with_help(msg::settings_ssh::HTTPS_MODE_HELP.get()),
        Row::button(
            msg::settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS.get(),
            Action::ForgetCredentials,
        )
        .with_help(msg::settings_general::FORGET_ALL_USERNAMES_AND_PASSWORDS_HELP.get()),
        Row::heading(msg::settings_ssh::HEADING_KEYS.get()),
        Row::button(
            msg::settings_ssh::GENERATE_KEY_PAIR.get(),
            Action::GenerateSshKey,
        )
        .with_help(msg::settings_ssh::GENERATE_KEY_PAIR_HELP.get()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_lists_the_keys_then_the_two_buttons() {
        let rows = rows(&Config::default());
        let keys: Vec<_> = rows.iter().filter_map(Row::key).collect();
        assert_eq!(
            keys,
            [
                "ssh.private_key_path",
                "ssh.public_key_path",
                "ssh.key_type",
                "credentials.https_mode"
            ]
        );
        let actions: Vec<_> = rows
            .iter()
            .filter_map(|r| match r.target {
                super::super::Target::Action(a) => Some(a),
                _ => None,
            })
            .collect();
        assert_eq!(
            actions,
            [Action::ForgetCredentials, Action::GenerateSshKey]
        );
    }
}
