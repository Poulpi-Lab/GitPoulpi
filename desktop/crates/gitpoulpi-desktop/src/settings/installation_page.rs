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
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::model::{own_item, Item};
use super::view::SettingsView;
use crate::prefs::PrefsStore;

/// Whether `key` is one of the virtual rows this module owns.
pub fn is_host_key(key: &str) -> bool {
    key.starts_with("installation.") || key == "mcp.port"
}

/// The rows built here: the virtual ones, and the plain keys whose options or buttons need the machine.
/// `ui.launch_terminal` (the terminal the terminal UI's launcher opens) is not one: it means nothing to a
/// desktop window, so the desktop leaves it out like every terminal-only key (the shortcut jobs still read
/// it from `config.toml` for the terminal UI's launchers).
fn is_host_row(key: &str) -> bool {
    is_host_key(key) || matches!(key, "mcp.token" | "mcp.suggest_port")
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
pub fn host_item(
    row: &Row,
    key: &str,
    store: &PrefsStore,
    host: &super::host_page::HostFacts,
) -> Option<Option<Item>> {
    use super::host_page as hp;
    if !is_host_row(key) {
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
            // The terminal UI's line and help: the kind, the folder (cut in the middle when narrow) and
            // the environment, then what the row means and the folder in full. A stand-in identity (a
            // test, a configuration folder of its own) has no folder: the running program's is shown.
            let id = store.identity();
            let root = if id.root.is_empty() {
                installation::current().identity.root.clone()
            } else {
                id.root.clone()
            };
            row.control = Control::Info(t::installation_info(id.kind.as_str(), &root, &eff.env));
            row = row
                .with_help(&format!(
                    "{} {}",
                    t::INSTALLATION_HELP.get(),
                    t::installation_folder(&root)
                ))
                .with_ellipsis_of(&root);
        }
        // The desktop names its own launchers: the terminal UI's name row becomes the desktop's here, under
        // the same label (the terminal name is the terminal UI's to pick, in its Settings).
        "installation.name" | "installation.desktop_name" => {
            let key = gitpoulpi_app::settings::desktop_only::DESKTOP_NAME_KEY;
            let row =
                gitpoulpi_app::settings::desktop_only::desktop_launcher_name_row(&eff.desktop_name);
            return Some(Some(own_item_with_key(row, key)));
        }
        "installation.name_with_version" => {
            row.control = Control::Toggle(eff.name_with_version);
        }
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
            if cfg!(target_os = "macos") {
                row = row.coming(t::SUBMENU_UNAVAILABLE.get());
            }
        }
        // The desktop wears a colour of its own: the terminal UI's colour row becomes the desktop's here
        // (the terminal colour is the terminal UI's to pick, in its About or Settings).
        "installation.logo_color" | "installation.desktop_logo_color" => {
            let key = gitpoulpi_app::settings::desktop_only::DESKTOP_COLOR_KEY;
            let mut row = gitpoulpi_app::settings::desktop_only::desktop_logo_color_row();
            row.control = Control::Combo {
                options: gitpoulpi_link::logo_colors::ways()
                    .iter()
                    .map(|w| {
                        (
                            gitpoulpi_link::logo_colors::name(&w.slug).to_string(),
                            w.slug.clone(),
                        )
                    })
                    .collect(),
                value: gitpoulpi_link::logo_colors::ways()
                    [gitpoulpi_link::logo_colors::index_of(&eff.desktop_logo_color)]
                .slug
                .clone(),
                custom: false,
            };
            return Some(Some(own_item_with_key(row, key)));
        }
        "installation.primary" => {
            row.control = Control::Toggle(eff.primary);
        }
        "installation.command_alias" | "installation.command_alias_add" => {
            let add = key.ends_with("_add");
            let (value, warning) = if add {
                (
                    eff.command_alias_add.clone(),
                    host.alias_add_warning.clone(),
                )
            } else {
                (eff.command_alias.clone(), host.alias_warning.clone())
            };
            row.control = Control::Combo {
                options: hp::alias_options(host, add, &eff.command_alias),
                value,
                custom: true,
            };
            row = row.with_help(if add {
                t::ALIAS_ADD_HELP.get()
            } else {
                t::ALIAS_HELP.get()
            });
            if let Some(w) = warning {
                row = row.with_warning(&w);
            }
        }
        "mcp.token" => row = hp::token_row(&row, host),
        "mcp.suggest_port" => {
            if host.mcp_suggest_busy {
                row = row.coming(gitpoulpi_i18n::msg::mcp_security::SUGGEST_PORT_WORKING.get());
            }
        }
        "mcp.port" => {}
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
        window: &mut Window,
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
        } else if key == "installation.primary" {
            self.set_primary(value == "true", window, cx);
            Ok(())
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
        let slugs: Vec<String> = gitpoulpi_link::logo_colors::ways()
            .iter()
            .map(|w| w.slug.clone())
            .collect();
        let ui_logo = store.common().ui.logo_color.clone();
        let facts = Facts {
            primary: eff.primary,
            other_names: &others,
            logo_slugs: &slugs,
            ui_logo_color: &ui_logo,
        };
        // The desktop launcher's name is unique among the installations' desktop names.
        if field == "desktop_name" {
            let mine = store.identity().id.clone();
            let taken = installation::desktop_names(store.common(), &mine);
            let want = value.trim();
            if !want.is_empty()
                && taken
                    .iter()
                    .any(|(id, n)| *id != mine && n.trim().eq_ignore_ascii_case(want))
            {
                return Err(shared::Refusal::NameTaken(want.to_string()).text());
            }
        }
        let text = match shared::clean(field, value.trim(), &facts) {
            Ok(Cleaned::Text(text)) => text,
            Ok(Cleaned::Nothing | Cleaned::Primary(_)) => return Ok(()),
            Err(refusal) => return Err(refusal.text()),
        };
        let value = value.to_string();
        let old_window = installation::desktop_launcher_name(
            &eff.desktop_name,
            eff.name_with_version,
            env!("CARGO_PKG_VERSION"),
        );
        let old_name = installation::launcher_name(
            &eff.name,
            eff.name_with_version,
            env!("CARGO_PKG_VERSION"),
        );
        self.write_entry(cx, |entry| {
            shared::apply(entry, field, &text, &value, &facts)
        })?;
        // The primary also owns the keys older builds read.
        if eff.primary {
            if let Some(key) = shared::mirrored_key(field) {
                let _ = PrefsStore::set_setting(cx, key, &text);
            }
        }
        // The shortcuts carry the launcher name: they move to the new one now.
        if shared::renames_launcher(field) {
            self.host_rename(old_name, cx);
        }
        // The desktop's own launchers follow its name (or the version in it).
        if field == "desktop_name" || field == "name_with_version" {
            self.host_rename_window(old_window, cx);
        }
        self.say(
            crate::commands::status::Notice::info(shared::written_text(field, &value)),
            cx,
        );
        Ok(())
    }

    /// Changes this installation's entry in the file (seeded from what it is when it has none yet).
    pub(super) fn write_entry(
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

/// The colourway slug the desktop program of this installation wears (the About window's octopus, the
/// title bar, the launchers): the entry's `desktop_logo_color`, else the terminal colour. Never the
/// terminal UI's own setting once either was picked: the two are independent.
pub fn logo_color(cx: &gpui_kit::App) -> String {
    let store = PrefsStore::get(cx);
    installation::desktop_logo_color(store.common(), store.identity())
}

/// Saves `slug` as the desktop program's colourway (About, Settings): this installation's entry's
/// `desktop_logo_color`, never its terminal colour (`logo_color`, `ui.logo_color`), so the terminal UI and
/// its launchers keep theirs.
pub fn write_logo_color(cx: &mut gpui_kit::App, slug: &str) -> Result<(), String> {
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
            entry.desktop_logo_color = slug.to_string();
        })
    })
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
