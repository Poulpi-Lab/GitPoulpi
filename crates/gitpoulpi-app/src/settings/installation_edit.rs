//! Writing the Installation page's virtual `installation.<field>` rows (and
//! `mcp.port`): the checks a value passes and what it changes in this
//! installation's entry, without touching a file.
//!
//! A frontend asks [`clean`] what an `installation.<field>` value becomes
//! ([`Cleaned`]) or why it is refused ([`Refusal`], with its text), applies it
//! to the entry with [`apply`] inside its own file writer
//! (`gitpoulpi_config::set_installation_in_file`, through [`seed_entry`]),
//! mirrors the keys older builds read ([`mirrored_key`]), reloads, and does
//! the follow-ups it owns (publishing the look, renaming shortcuts when the
//! launcher name changed, the status line).
//!
//! The runtime facts (is this installation the primary one, which names the
//! other installations hold, which colorways the build has) are passed in:
//! this module reads nothing.

use gitpoulpi_config::desktop::alias::NameError as AliasError;
use gitpoulpi_config::installation::{self, Identity};
use gitpoulpi_config::{InstallationConfig, InstallationEntry};
use gitpoulpi_i18n::msg::{launcher as t, settings_screen as screen};

/// What the checks of a value need to know about the machine.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    /// This installation is the primary one (its name is fixed).
    pub primary: bool,
    /// The effective names of the other installations that still exist.
    pub other_names: &'a [String],
    /// The colorway slugs this build has.
    pub logo_slugs: &'a [String],
    /// The file's `ui.logo_color` (the primary's terminal colour when its entry has none): what the
    /// desktop wears before a terminal colour pick pins it.
    pub ui_logo_color: &'a str,
}

/// What a checked value becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cleaned {
    /// Nothing to write (the `info` row).
    Nothing,
    /// The "Become the primary" checkbox: a job, not a value (`true`: on).
    Primary(bool),
    /// The text the entry takes (the flag rows read `value == "true"`).
    Text(String),
}

/// Why a value was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The primary installation's name is fixed.
    NamePrimary,
    NameInvalid,
    NameTaken(String),
    /// `installation.logo_color: "<value>"` (or `desktop_logo_color`).
    LogoColor(String),
    Alias(AliasError),
    /// `installation.env: "<value>"`.
    Env(String),
    /// `installation.<field>: unknown`.
    Unknown(String),
}

impl Refusal {
    /// The line the status bar shows.
    pub fn text(&self) -> String {
        match self {
            Self::NamePrimary => t::NAME_PRIMARY.get().to_string(),
            Self::NameInvalid => t::NAME_INVALID.get().to_string(),
            Self::NameTaken(name) => t::name_taken(name),
            Self::LogoColor(v) => format!("installation.logo_color: {v:?}"),
            Self::Alias(e) => alias_error_text(*e).to_string(),
            Self::Env(v) => format!("installation.env: {v:?}"),
            Self::Unknown(field) => format!("installation.{field}: unknown"), // i18n-english
        }
    }
}

/// The text of a command alias name error.
pub fn alias_error_text(e: AliasError) -> &'static str {
    match e {
        AliasError::Empty => t::ALIAS_SET_NAME.get(),
        AliasError::Space => t::ALIAS_BAD_SPACE.get(),
        AliasError::Separator => t::ALIAS_BAD_SEPARATOR.get(),
        AliasError::BadChar => t::ALIAS_BAD_CHAR.get(),
        AliasError::BadStart => t::ALIAS_BAD_START.get(),
        AliasError::TooLong => t::ALIAS_BAD_LONG.get(),
    }
}

/// The line when there is no config folder to write to.
pub fn no_config_dir() -> String {
    screen::NO_CONFIG_DIR.get().to_string()
}

/// Checks `value` for `installation.<field>`. `value` is trimmed here.
pub fn clean(field: &str, value: &str, facts: &Facts<'_>) -> Result<Cleaned, Refusal> {
    let value = value.trim();
    Ok(match field {
        "info" => Cleaned::Nothing,
        "primary" => Cleaned::Primary(value == "true"),
        "name" => {
            if facts.primary {
                return Err(Refusal::NamePrimary);
            }
            if !value.is_empty() && installation::validate_name(value).is_err() {
                return Err(Refusal::NameInvalid);
            }
            if facts
                .other_names
                .iter()
                .any(|n| n.trim().eq_ignore_ascii_case(value))
            {
                return Err(Refusal::NameTaken(value.to_string()));
            }
            Cleaned::Text(value.to_string())
        }
        // The desktop launcher's own name: empty goes back to the computed default. Whether another
        // installation holds the name is the desktop's check (it knows their desktop names).
        "desktop_name" => {
            if !value.is_empty() && installation::validate_name(value).is_err() {
                return Err(Refusal::NameInvalid);
            }
            Cleaned::Text(value.to_string())
        }
        "name_with_version" => Cleaned::Text(value.to_string()),
        // The terminal UI's colour and the desktop program's, independent of each other.
        "logo_color" | "desktop_logo_color" => {
            if !facts.logo_slugs.iter().any(|s| s == value) {
                return Err(Refusal::LogoColor(value.to_string()));
            }
            Cleaned::Text(value.to_string())
        }
        "command_alias" | "command_alias_add" => {
            if !value.is_empty() {
                if let Err(e) = gitpoulpi_config::desktop::alias::validate_name(value) {
                    return Err(Refusal::Alias(e));
                }
            }
            Cleaned::Text(value.to_string())
        }
        "env" => {
            let clean = installation::sanitize(value);
            if clean.is_empty() && !value.is_empty() {
                return Err(Refusal::Env(value.to_string()));
            }
            Cleaned::Text(clean)
        }
        "folder_menu_submenu" => Cleaned::Text(value.replace(|c: char| c.is_control(), " ")),
        other => return Err(Refusal::Unknown(other.to_string())),
    })
}

/// This installation's entry in the table, created from `seeded` (the
/// entry as it stands, from this or the shared file) or, when that has no
/// path yet, from what the installation is.
pub fn seed_entry<'a>(
    table: &'a mut InstallationConfig,
    identity: &Identity,
    seeded: &InstallationEntry,
) -> &'a mut InstallationEntry {
    table
        .settings
        .entry(identity.id.clone())
        .or_insert_with(|| {
            if seeded.path.is_empty() {
                InstallationEntry {
                    path: identity.root.clone(),
                    kind: identity.kind,
                    ..Default::default()
                }
            } else {
                seeded.clone()
            }
        })
}

/// Puts the checked value of `field` into the entry. `value` is the text as
/// given to [`clean`] (the flag rows read it). A new terminal colour first pins
/// the desktop colour to what the desktop wears (see
/// [`installation::pin_desktop_logo_color`]); the desktop colour is its own.
pub fn apply(
    entry: &mut InstallationEntry,
    field: &str,
    text: &str,
    value: &str,
    facts: &Facts<'_>,
) {
    let flag = value.trim() == "true";
    if field == "logo_color" {
        installation::pin_desktop_logo_color(entry, facts.primary, facts.ui_logo_color);
    }
    match field {
        "name" => entry.name = text.to_string(),
        "desktop_name" => entry.desktop_name = text.to_string(),
        "name_with_version" => entry.name_with_version = flag,
        "logo_color" => entry.logo_color = text.to_string(),
        "desktop_logo_color" => entry.desktop_logo_color = text.to_string(),
        "command_alias" => entry.command_alias = text.to_string(),
        "command_alias_add" => entry.command_alias_add = text.to_string(),
        "env" => entry.env = text.to_string(),
        "folder_menu_submenu" => entry.folder_menu_submenu = text.to_string(),
        _ => {}
    }
}

/// The `ui.*` key older builds read that the primary installation also
/// owns, for `field` (`None`: no twin).
pub fn mirrored_key(field: &str) -> Option<&'static str> {
    match field {
        "logo_color" => Some("ui.logo_color"),
        "command_alias" => Some("ui.command_alias"),
        "command_alias_add" => Some("ui.command_alias_add"),
        _ => None,
    }
}

/// Whether changing `field` can change the launcher's name (and so the
/// shortcuts that carry it).
pub fn renames_launcher(field: &str) -> bool {
    matches!(field, "name" | "name_with_version")
}

/// The status line after `field` was written.
pub fn written_text(field: &str, value: &str) -> String {
    if field == "env" {
        t::ENV_RESTART.get().to_string()
    } else {
        format!("installation.{field} = {value}")
    }
}

/// The bind this installation serves on: its own override when it has one,
/// else `[mcp] bind`.
pub fn mcp_bind_in_force(own_bind: &str, global_bind: &str) -> String {
    if own_bind.trim().is_empty() {
        global_bind.to_string()
    } else {
        own_bind.to_string()
    }
}

/// Where a `mcp.port` value is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindTarget {
    /// This installation's own `mcp_bind` (it already has an override).
    OwnEntry(String),
    /// The shared `mcp.bind` key.
    Global(String),
}

/// Why a `mcp.port` value was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAPort {
    /// `"<value>"` as the status line quotes it.
    pub quoted: String,
}

/// `mcp.port` is no stored key: it is the port of the bind in force. Returns
/// the bind to write and where (`own_bind` is this installation's override,
/// empty when it has none; `global` is `[mcp]`).
pub fn mcp_port_target(
    global: &gitpoulpi_config::McpConfig,
    own_bind: &str,
    value: &str,
) -> Result<BindTarget, NotAPort> {
    let Ok(port) = value.parse::<u16>() else {
        return Err(NotAPort {
            quoted: format!("{value:?}"),
        });
    };
    let mut in_force = global.clone();
    in_force.bind = mcp_bind_in_force(own_bind, &global.bind);
    let bind = in_force.bind_with_port(port);
    Ok(if own_bind.trim().is_empty() {
        BindTarget::Global(bind)
    } else {
        BindTarget::OwnEntry(bind)
    })
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    fn facts<'a>(primary: bool, others: &'a [String], slugs: &'a [String]) -> Facts<'a> {
        Facts {
            primary,
            other_names: others,
            logo_slugs: slugs,
            ui_logo_color: "",
        }
    }

    #[test]
    fn names_are_checked_against_the_primary_and_the_others() {
        let others = vec!["Work".to_string()];
        let f = facts(false, &others, &[]);
        assert_eq!(
            clean("name", " Mine ", &f),
            Ok(Cleaned::Text("Mine".into()))
        );
        assert_eq!(
            clean("name", "work", &f),
            Err(Refusal::NameTaken("work".into()))
        );
        assert_eq!(
            clean("name", "x", &facts(true, &others, &[])),
            Err(Refusal::NamePrimary)
        );
    }

    #[test]
    fn colours_aliases_and_unknown_fields() {
        let teal = vec!["teal".to_string()];
        let f = facts(false, &[], &teal);
        assert_eq!(
            clean("logo_color", "teal", &f),
            Ok(Cleaned::Text("teal".into()))
        );
        assert_eq!(
            clean("logo_color", "nope", &f),
            Err(Refusal::LogoColor("nope".into()))
        );
        assert!(matches!(
            clean("command_alias", "a b", &f),
            Err(Refusal::Alias(_))
        ));
        assert_eq!(clean("info", "x", &f), Ok(Cleaned::Nothing));
        assert_eq!(clean("primary", "true", &f), Ok(Cleaned::Primary(true)));
        assert_eq!(
            clean("what", "x", &f).unwrap_err().text(),
            "installation.what: unknown"
        );
    }

    #[test]
    fn apply_fills_the_entry_and_the_primary_mirrors_the_look_keys() {
        let mut e = InstallationEntry::default();
        let f = facts(false, &[], &[]);
        apply(&mut e, "name_with_version", "true", "true", &f);
        apply(&mut e, "logo_color", "teal", "teal", &f);
        assert!(e.name_with_version && e.logo_color == "teal");
        assert_eq!(mirrored_key("logo_color"), Some("ui.logo_color"));
        assert_eq!(mirrored_key("name"), None);
        assert!(renames_launcher("name") && !renames_launcher("env"));
    }

    /// The terminal colour and the desktop colour are written apart: a terminal pick leaves the desktop on
    /// the colour it wore (pinned), a desktop pick never touches the terminal colour.
    #[test]
    fn a_colour_pick_of_one_frontend_never_moves_the_others() {
        let teal = vec!["teal".to_string(), "magenta".to_string(), "sun".to_string()];
        let f = facts(false, &[], &teal);
        assert_eq!(
            clean("desktop_logo_color", "magenta", &f),
            Ok(Cleaned::Text("magenta".into()))
        );
        assert_eq!(
            clean("desktop_logo_color", "nope", &f),
            Err(Refusal::LogoColor("nope".into()))
        );
        // The owner's dev entry: both frontends wore `magenta` (one colour for both before the split).
        let mut e = InstallationEntry {
            kind: gitpoulpi_config::Kind::Dev,
            logo_color: "magenta".into(),
            ..InstallationEntry::default()
        };
        apply(&mut e, "logo_color", "sun", "sun", &f);
        assert_eq!(
            (e.logo_color.as_str(), e.desktop_logo_color.as_str()),
            ("sun", "magenta")
        );
        apply(&mut e, "desktop_logo_color", "teal", "teal", &f);
        assert_eq!(
            (e.logo_color.as_str(), e.desktop_logo_color.as_str()),
            ("sun", "teal")
        );
        assert_eq!(mirrored_key("desktop_logo_color"), None);
        // The primary with no entry colour wore `ui.logo_color` on both.
        let ui = Facts {
            ui_logo_color: "violet",
            ..facts(true, &[], &teal)
        };
        let mut e = InstallationEntry::default();
        apply(&mut e, "logo_color", "sun", "sun", &ui);
        assert_eq!(e.desktop_logo_color, "violet");
    }

    #[test]
    fn the_port_goes_to_the_bind_in_force() {
        let mut mcp = gitpoulpi_config::McpConfig::default();
        mcp.bind = "127.0.0.1:7000".into();
        assert_eq!(
            mcp_port_target(&mcp, "", "8000"),
            Ok(BindTarget::Global("127.0.0.1:8000".into()))
        );
        assert_eq!(
            mcp_port_target(&mcp, "10.0.0.1:1", "2"),
            Ok(BindTarget::OwnEntry("10.0.0.1:2".into()))
        );
        assert!(mcp_port_target(&mcp, "", "x").is_err());
        assert_eq!(mcp_bind_in_force(" ", "g"), "g");
    }
}
