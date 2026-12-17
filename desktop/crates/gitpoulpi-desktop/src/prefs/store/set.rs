//! The Settings screen's writer: one setting, wherever the shared model homes it.
//!
//! A key of `desktop.ui.*` goes to `desktop.toml` (the colour keys of an installation the way every
//! frontend writes them), every other key to `config.toml`; `tui.toml` is never opened. After the write
//! the files are read again and applied, so the window shows what is on disk.

use gitpoulpi_config::installation::{self, LOOK_KEYS};
use gitpoulpi_config::DesktopConfig;
use gpui_kit::App;

use super::super::load::Loaded;
use super::super::watch::Fingerprint;
use super::PrefsStore;
use gitpoulpi_i18n::msg::settings_screen as screen;

impl PrefsStore {
    /// The colour key `key` (`theme`, `graph_color_theme`...) as this installation shows it.
    pub fn look_value(&self, key: &str) -> Option<&str> {
        self.loaded.look.get(key).map(String::as_str)
    }

    /// Writes one setting from its text. `key` is what `settings::rows_for(Interface::Desktop)` names:
    /// `desktop.ui.<key>` for a per-interface setting, the common key otherwise. `Err` is the message
    /// to show; nothing changed then.
    pub fn set_setting(cx: &mut App, key: &str, value: &str) -> Result<(), String> {
        let store = cx.global_mut::<PrefsStore>();
        let Some(paths) = store.paths.clone() else {
            return Err(screen::NO_CONFIG_DIR.get().to_string());
        };
        let identity = store.identity.clone();
        let real = store.real_identity;
        let written = match key.strip_prefix(gitpoulpi_config::desktop_ui_file::KEY_PREFIX) {
            Some(rest) => {
                // An explicit pick ends the command line's say for the rest of the run.
                match rest {
                    "ui.theme" => store.overrides.theme = None,
                    "ui.graph_color_theme" => store.overrides.lane_theme = None,
                    "ui.language" => store.overrides.lang = None,
                    _ => {}
                }
                match rest
                    .strip_prefix("ui.")
                    .filter(|k| real && LOOK_KEYS.contains(k))
                {
                    Some(look) => {
                        installation::set_desktop_look_in_file(&paths, &identity, look, value)
                            .map(|_| ())
                    }
                    None => DesktopConfig::set_in_file(&paths, rest, value).map(|_| ()),
                }
            }
            None => gitpoulpi_config::set_in_file(&paths.config_file(), key, value).map(|_| ()),
        };
        written.map_err(|e| e.to_string())?;
        let loaded = Loaded::read(&paths, &identity);
        let store = cx.global_mut::<PrefsStore>();
        store.watch.rebase(Fingerprint::of(&paths));
        Self::apply(cx, loaded);
        Ok(())
    }

    /// Writes a list setting of `desktop.toml` (`ui.sidebar_sections_hidden`): `set_setting` cannot, a list
    /// has no text form. `Err` is the message to show; nothing changed then.
    pub fn set_list(cx: &mut App, key: &str, items: &[String]) -> Result<(), String> {
        let store = cx.global_mut::<PrefsStore>();
        let Some(paths) = store.paths.clone() else {
            return Err(screen::NO_CONFIG_DIR.get().to_string());
        };
        let identity = store.identity.clone();
        DesktopConfig::set_list_in_file(&paths, key, items).map_err(|e| e.to_string())?;
        let loaded = Loaded::read(&paths, &identity);
        let store = cx.global_mut::<PrefsStore>();
        store.watch.rebase(Fingerprint::of(&paths));
        Self::apply(cx, loaded);
        Ok(())
    }

    /// Binds `action` (`ctx` and name as in `[keybindings.<ctx>]`) to `chords`; an empty list unbinds it.
    pub fn set_keybinding(
        cx: &mut App,
        ctx: &str,
        action: &str,
        chords: &[String],
    ) -> Result<(), String> {
        Self::keybinding_write(cx, |paths| {
            DesktopConfig::set_keybinding(paths, ctx, action, chords)
        })
    }

    /// Back to the shipped keys of one action.
    pub fn reset_keybinding(cx: &mut App, ctx: &str, action: &str) -> Result<(), String> {
        Self::keybinding_write(cx, |paths| {
            DesktopConfig::reset_keybinding(paths, ctx, action)
        })
    }

    /// Back to the shipped keys of every action.
    pub fn reset_all_keybindings(cx: &mut App) -> Result<(), String> {
        Self::keybinding_write(cx, DesktopConfig::reset_all_keybindings)
    }

    /// Runs `write` on the path of `config.toml`, then reads the files again (a list the screen edits as a
    /// whole: `[[profiles]]`, `[[ui.open_in]]`, `[[integrations]]`...). `Err` is the message to show.
    pub fn write_config_file(
        cx: &mut App,
        write: impl FnOnce(&std::path::Path) -> gitpoulpi_config::Result<()>,
    ) -> Result<(), String> {
        Self::keybinding_write(cx, |paths| write(&paths.config_file()))
    }

    fn keybinding_write(
        cx: &mut App,
        write: impl FnOnce(&gitpoulpi_config::ConfigPaths) -> gitpoulpi_config::Result<()>,
    ) -> Result<(), String> {
        let store = cx.global_mut::<PrefsStore>();
        let Some(paths) = store.paths.clone() else {
            return Err(screen::NO_CONFIG_DIR.get().to_string());
        };
        let identity = store.identity.clone();
        write(&paths).map_err(|e| e.to_string())?;
        let loaded = Loaded::read(&paths, &identity);
        cx.global_mut::<PrefsStore>()
            .watch
            .rebase(Fingerprint::of(&paths));
        Self::apply(cx, loaded);
        Ok(())
    }
}
