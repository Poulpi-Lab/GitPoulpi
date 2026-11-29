//! The rows of the running installation (Settings > Launcher) and the MCP server's port: they are no
//! plain config keys (`installation.<field>` is one entry of the `[installation]` table, `mcp.port` the
//! port of the bind in force), so their values are read here and their writes go through
//! `gitpoulpi_app::settings::installation_edit`: the checks a value passes, then the entry of this
//! installation in `config.toml`. What needs the machine (shortcuts, aliases, the primary handover, the
//! colourways of the terminal's logo) is not offered by the desktop.

use std::path::Path;

use gitpoulpi_app::settings::installation_edit::{self as shared, BindTarget, Cleaned, Facts};
use gitpoulpi_app::settings::{Control, Row};
use gitpoulpi_config::{installation, Config};
use gitpoulpi_i18n::msg::launcher as t;
use gpui_kit::Context;

use super::edit::Edit;
use super::model::{own_item, Item};
use super::view::SettingsView;
use crate::prefs::PrefsStore;

/// Whether `key` is one of the virtual rows this module owns.
pub fn is_host_key(key: &str) -> bool {
    key.starts_with("installation.") || key == "mcp.port"
}

/// The effective settings of the installation this window is.
fn effective(store: &PrefsStore) -> installation::Effective {
    installation::effective(store.common(), store.identity())
}

fn others(store: &PrefsStore) -> Vec<(String, installation::Effective)> {
    let me = &store.identity().id;
    store
        .common()
        .installation
        .settings
        .iter()
        .filter(|(id, _)| *id != me)
        .filter_map(|(id, e)| {
            let eff = installation::effective_of(store.common(), id)?;
            Some((e.path.clone(), eff))
        })
        .collect()
}

/// The row `row` of key `key` with its value, `Some(None)` when the desktop does not offer it,
/// `None` when it is not one of this module's rows.
pub fn host_item(row: &Row, key: &str, store: &PrefsStore) -> Option<Option<Item>> {
    if !is_host_key(key) {
        return None;
    }
    let mut row = row.clone();
    let eff = effective(store);
    let entry = store
        .common()
        .installation
        .settings
        .get(&store.identity().id)
        .cloned()
        .unwrap_or_default();
    match key {
        "installation.info" => {
            let id = store.identity();
            row.control = Control::Info(t::installation_info(id.kind.as_str(), &id.root, &eff.env));
        }
        "installation.name" => {
            row.control = Control::Text(eff.name);
            if eff.primary {
                row = row.coming(t::NAME_PRIMARY.get());
            }
        }
        "installation.name_with_version" => row.control = Control::Toggle(eff.name_with_version),
        "installation.env" => {
            let mut options = vec![(t::ENV_OWN.get().to_string(), String::new())];
            for (_, other) in others(store) {
                if other.env != store.identity().id && options.iter().all(|(_, v)| *v != other.env)
                {
                    options.push((other.env.clone(), other.env));
                }
            }
            row.control = Control::Combo {
                options,
                value: entry.env.trim().to_string(),
                custom: true,
            };
        }
        "installation.folder_menu_submenu" => {
            let mut options = vec![(t::SUBMENU_NONE.get().to_string(), String::new())];
            for (_, other) in others(store) {
                let name = other.folder_menu_submenu.trim().to_string();
                if !name.is_empty() && options.iter().all(|(_, v)| !v.eq_ignore_ascii_case(&name)) {
                    options.push((name.clone(), name));
                }
            }
            row.control = Control::Combo {
                options,
                value: entry.folder_menu_submenu.trim().to_string(),
                custom: true,
            };
        }
        "mcp.port" => {}
        // The primary handover, the colourways and the command aliases belong to a terminal and its
        // shortcuts; the token and the port suggestion of the MCP server are not rows of the desktop.
        _ => return Some(None),
    }
    Some(Some(own_item_with_key(row, key)))
}

/// A row of this module as an item that keeps its config key (the edit finds it by that).
fn own_item_with_key(row: Row, key: &str) -> Item {
    let mut item = own_item(row);
    item.key = Some(key.to_string());
    item
}

impl SettingsView {
    /// An edit of one of these rows. `None`: it is not one of them.
    pub(super) fn edit_host(
        &mut self,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        let key = item.key.as_deref().filter(|k| is_host_key(k))?;
        let value = match (&item.row.control, edit) {
            (Control::Toggle(_), Edit::Toggle(on)) => on.to_string(),
            (_, Edit::Text(v)) => v.trim().to_string(),
            _ => return Some(Ok(())),
        };
        let result = if key == "mcp.port" {
            self.write_mcp_port(&value, cx)
        } else {
            let field = key.strip_prefix("installation.").unwrap_or(key);
            self.write_installation(field, &value, cx)
        };
        self.rebuild(cx);
        Some(result)
    }

    fn write_mcp_port(&mut self, value: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let store = PrefsStore::get(cx);
        let own = store
            .common()
            .installation
            .settings
            .get(&store.identity().id)
            .map(|e| e.mcp_bind.clone())
            .unwrap_or_default();
        let target = shared::mcp_port_target(&store.common().mcp, &own, value).map_err(|bad| {
            gitpoulpi_i18n::msg::settings_screen::not_whole_number("mcp.port", bad.quoted)
        })?;
        match target {
            BindTarget::Global(bind) => PrefsStore::set_setting(cx, "mcp.bind", &bind),
            BindTarget::OwnEntry(bind) => self.write_entry(cx, |entry| entry.mcp_bind = bind),
        }
    }

    /// Writes `installation.<field>` of this installation after the checks of the shared module.
    pub fn write_installation(
        &mut self,
        field: &str,
        value: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let store = PrefsStore::get(cx);
        let eff = effective(store);
        let others: Vec<String> = others(store)
            .into_iter()
            .filter(|(path, _)| !path.is_empty() && Path::new(path).exists())
            .map(|(_, e)| e.name)
            .collect();
        let facts = Facts {
            primary: eff.primary,
            other_names: &others,
            logo_slugs: &[],
        };
        let text = match shared::clean(field, value.trim(), &facts) {
            Ok(Cleaned::Text(text)) => text,
            Ok(Cleaned::Nothing | Cleaned::Primary(_)) => return Ok(()),
            Err(refusal) => return Err(refusal.text()),
        };
        let value = value.to_string();
        self.write_entry(cx, |entry| shared::apply(entry, field, &text, &value))?;
        self.say(
            crate::commands::status::Notice::info(shared::written_text(field, &value)),
            cx,
        );
        Ok(())
    }

    /// Changes this installation's entry in the file (seeded from what it is when it has none yet).
    fn write_entry(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut gitpoulpi_config::InstallationEntry),
    ) -> Result<(), String> {
        let store = PrefsStore::get(cx);
        let identity = store.identity().clone();
        let seeded = store
            .common()
            .installation
            .settings
            .get(&identity.id)
            .cloned()
            .unwrap_or_default();
        PrefsStore::write_config_file(cx, |path| {
            installation::set_installation_in_file(path, |table| {
                let entry = shared::seed_entry(table, &identity, &seeded);
                change(entry);
            })
        })
    }
}

/// The `config` as the entry of this installation says (tests read it back).
pub fn entry_of(config: &Config, id: &str) -> gitpoulpi_config::InstallationEntry {
    config
        .installation
        .settings
        .get(id)
        .cloned()
        .unwrap_or_default()
}
