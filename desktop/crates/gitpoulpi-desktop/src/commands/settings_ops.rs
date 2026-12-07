//! The Settings commands: which registry ids the desktop implements as a [`SettingsOp`] and how one is
//! run. The screen is `crate::settings`; this file opens it, moves in it and runs the generated
//! `Settings: ...` rows of the command palette.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::hosting_command::HostingCommand;
use gitpoulpi_app::palette::{PaletteCommand, SettingOp};
use gitpoulpi_app::settings::{palette_rows, Page};
use gitpoulpi_i18n::msg;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Window};

use super::status;
use crate::prefs::PrefsStore;
use crate::settings::{self, edit::stored_key, edit::Edit, IntOp, ListCmd};

/// What a Settings command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsOp {
    /// Opens Settings (`Ctrl+,`).
    Open,
    /// Opens Settings on a page.
    Page(Page),
    /// Opens Settings on the row of a shared config key (`App: Theme...`: Appearance, the Theme row).
    Key(&'static str),
    /// The search field of Settings (`Ctrl+F`, `/`).
    Search,
    /// The previous or next sub-tab of the page in front (Alt+Left / Alt+Right).
    StepTab(isize),
    /// "Reset all keybindings", after the question.
    ResetKeybindings,
    /// A generated `Settings: ...` palette row.
    Setting(SettingOp),
    /// A command of the list a page shows (`preferences.list_*`).
    List(settings::ListCmd),
    /// A command of the Integrations page (`integrations.*`).
    Integration(settings::IntOp),
    /// `Integrations: Manage This Repository's Profile`: the page, on the repository's profile.
    ManageProfile,
    /// `Settings: Radar Options of a Profile`: the Radar block of the first connected code host.
    RadarOptions,
    /// `Repository: Test Connection`: the SSH & credentials page, and the test.
    RepoAuthTest,
    /// `Repository: Use Default Credentials`: the page, with the question.
    RepoAuthDefaults,
    /// Alt+K in the palette: the shortcut of the highlighted command.
    ConfigureShortcut,
}

/// The ids of the generated families this module implements (the parity table counts them).
pub const FAMILIES_DONE: &[&str] = &["settings.*"];

/// The op of a key action, if the desktop implements it here.
pub fn for_action(action: Action) -> Option<SettingsOp> {
    Some(match action {
        Action::GlobalSettings | Action::NavOpenSettings => SettingsOp::Open,
        Action::PreferencesSearch => SettingsOp::Search,
        Action::PreferencesPrevTab => SettingsOp::StepTab(-1),
        Action::PreferencesNextTab => SettingsOp::StepTab(1),
        Action::PaletteConfigureShortcut => SettingsOp::ConfigureShortcut,
        Action::IntegrationsAdd => SettingsOp::Integration(IntOp::Add),
        Action::IntegrationsEdit => SettingsOp::Integration(IntOp::Edit),
        Action::IntegrationsOpenToken => SettingsOp::Integration(IntOp::OpenToken),
        Action::IntegrationsRemove => SettingsOp::Integration(IntOp::Remove),
        Action::PreferencesListAdd => SettingsOp::List(ListCmd::Add),
        Action::PreferencesListDuplicate => SettingsOp::List(ListCmd::Duplicate),
        Action::PreferencesListRemove => SettingsOp::List(ListCmd::Remove),
        Action::PreferencesListMoveUp => SettingsOp::List(ListCmd::MoveUp),
        Action::PreferencesListMoveDown => SettingsOp::List(ListCmd::MoveDown),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it here.
pub fn for_palette(command: PaletteCommand) -> Option<SettingsOp> {
    Some(match command {
        PaletteCommand::OpenPreferences => SettingsOp::Open,
        PaletteCommand::SearchSettings => SettingsOp::Search,
        PaletteCommand::Keybindings => SettingsOp::Page(Page::Keybindings),
        PaletteCommand::KeybindingsResetAll => SettingsOp::ResetKeybindings,
        // The keyboard route to the Theme row (the terminal UI's `show_page(None, Some("ui.theme"))`);
        // the list picker is `App: Change Theme...`.
        PaletteCommand::Theme => SettingsOp::Key("ui.theme"),
        PaletteCommand::Setting(op) => SettingsOp::Setting(op),
        PaletteCommand::Hosting(HostingCommand::IntegrationsPreferences) => {
            SettingsOp::ManageProfile
        }
        PaletteCommand::Hosting(HostingCommand::ConnectIntegration) => {
            SettingsOp::Integration(IntOp::Add)
        }
        PaletteCommand::Hosting(HostingCommand::RadarOptions) => SettingsOp::RadarOptions,
        PaletteCommand::RepoAuthOpen => SettingsOp::Page(Page::RepoAuth),
        PaletteCommand::RepoAuthTest => SettingsOp::RepoAuthTest,
        PaletteCommand::RepoAuthDefaults => SettingsOp::RepoAuthDefaults,
        PaletteCommand::ConflictLists => SettingsOp::Page(Page::ConflictGlobal),
        PaletteCommand::ConflictRepoPage => SettingsOp::Page(Page::ConflictPrevention),
        PaletteCommand::Flow(gitpoulpi_app::palette::vocab::flow::FlowCmd::Settings) => {
            SettingsOp::Page(Page::Workflow)
        }
        _ => return None,
    })
}

/// Runs `op`.
pub fn run(op: SettingsOp, window: &mut Window, cx: &mut App) {
    match op {
        SettingsOp::Open => {
            settings::open(None, window, cx);
        }
        SettingsOp::Page(page) => {
            settings::open(Some(page), window, cx);
        }
        SettingsOp::Key(key) => {
            settings::open_key(&stored_key(key), window, cx);
        }
        SettingsOp::Search => {
            let view = settings::open(None, window, cx);
            window.defer(cx, move |window, cx| {
                view.update(cx, |v, cx| v.focus_search(window, cx));
            });
        }
        SettingsOp::StepTab(delta) => {
            let view = settings::open(None, window, cx);
            view.update(cx, |v, cx| v.step_sub_tab(delta, window, cx));
        }
        SettingsOp::ResetKeybindings => settings::keys_page::ask_reset_all(window, cx),
        SettingsOp::Setting(op) => run_setting(op, window, cx),
        SettingsOp::Integration(op) => {
            // Already on the page (its own keys): the product and profile on show stay, as the terminal
            // UI's keys act on them; from elsewhere the page opens on the first connected profile.
            let view =
                match settings::current(cx).filter(|v| v.read(cx).page() == Page::Integrations) {
                    Some(view) => view,
                    None => settings::open_integrations(None, false, window, cx),
                };
            view.update(cx, |v, cx| v.integration_op(op, window, cx));
        }
        SettingsOp::ManageProfile => {
            // The repository's own profile, as the terminal UI's (`HostingEffect::Preferences(profile)`);
            // with none linked, the first connected one.
            let profile = crate::app::workspace_of(cx).and_then(|ws| {
                ws.read(cx)
                    .refs
                    .read(cx)
                    .hosting()
                    .read(cx)
                    .ui()
                    .linked_snapshot()
                    .and_then(|s| s.profile_id.clone())
            });
            settings::open_integrations(profile.as_deref(), false, window, cx);
        }
        SettingsOp::RadarOptions => {
            settings::open_integrations(None, true, window, cx);
        }
        SettingsOp::RepoAuthTest => {
            let view = settings::open(Some(Page::RepoAuth), window, cx);
            view.update(cx, |v, cx| v.start_auth_test(window, cx));
        }
        SettingsOp::RepoAuthDefaults => {
            let view = settings::open(Some(Page::RepoAuth), window, cx);
            view.update(cx, |v, cx| v.ask_auth_defaults(window, cx));
        }
        SettingsOp::ConfigureShortcut => configure_shortcut(window, cx),
        SettingsOp::List(cmd) => {
            if let Some(view) = settings::current(cx) {
                view.update(cx, |v, cx| v.list_or_binding(cmd, window, cx));
            }
        }
    }
}

/// The shortcut form of the command highlighted in the palette; a command with no key of its own says so.
pub(crate) fn configure_shortcut(window: &mut Window, cx: &mut App) {
    let label = super::picker::current(cx)
        .filter(|p| p.read(cx).is_palette())
        .and_then(|p| p.read(cx).selected_label());
    let action = label.and_then(|l| super::palette::bind_action_of(&l));
    let Some(action) = action else {
        return status::set(cx, msg::palette::NO_OWN_SHORTCUT.get());
    };
    // The palette closes, then Settings opens on the shortcut with its form.
    window.close_dialog(cx);
    let view = settings::open(None, window, cx);
    window.defer(cx, move |window, cx| {
        view.update(cx, |v, cx| {
            settings::keys_page::show_for(v, action, window, cx);
        });
    });
}

/// A `Settings: ...` row: a switch flips and a choice is picked without opening the screen; a number, a
/// text or a combo opens Settings on its row, ready to type.
fn run_setting(op: SettingOp, window: &mut Window, cx: &mut App) {
    let Some(row) = palette_rows::row_of(op) else {
        return;
    };
    let key = stored_key(row.key);
    let label = row.label.clone();
    let item = settings::model::pages(PrefsStore::get(cx))
        .into_iter()
        .flat_map(|p| p.items)
        .find(|i| i.key.as_deref() == Some(key.as_str()));
    let Some(item) = item else {
        return status::set(cx, format!("{label}: {}", msg::settings_screen::NONE.get()));
    };
    if item.row.coming.is_some() {
        let why = item.row.value_text(|t| t.to_string());
        return status::set(cx, format!("{label}: {why}"));
    }
    let direct = match op {
        SettingOp::Toggle(_) => match item.row.control {
            gitpoulpi_app::settings::Control::Toggle(on) => Some(Edit::Toggle(!on)),
            _ => None,
        },
        SettingOp::Choose(_, o) => Some(Edit::Index(o as usize)),
        _ => None,
    };
    if let Some(edit) = direct {
        let name = label.clone();
        let done = move |result: Result<(), String>, cx: &mut App| match result {
            Ok(()) => status::set(cx, name),
            Err(why) => status::set_error(cx, why),
        };
        let item_label = label.clone();
        if let Some(result) = settings::apply::apply(&item, edit, window, cx, done) {
            match result {
                Ok(()) => {
                    let value = settings::model::pages(PrefsStore::get(cx))
                        .into_iter()
                        .flat_map(|p| p.items)
                        .find(|i| i.key.as_deref() == Some(key.as_str()))
                        .map(|i| i.row.value_text(|t| t.to_string()))
                        .unwrap_or_default();
                    status::set(cx, format!("{item_label}: {value}"));
                }
                Err(why) => status::set_error(cx, why),
            }
        }
        return;
    }
    let view = settings::open(None, window, cx);
    let sub = matches!(op, SettingOp::Sub(_));
    window.defer(cx, move |window, cx| {
        view.update(cx, |v, cx| {
            if v.select_key(&key, window, cx) {
                if sub {
                    v.open_picker(&key, window, cx);
                } else {
                    v.activate(window, cx);
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_ids_map_to_ops() {
        assert_eq!(for_action(Action::GlobalSettings), Some(SettingsOp::Open));
        assert_eq!(
            for_action(Action::PreferencesNextTab),
            Some(SettingsOp::StepTab(1))
        );
        assert_eq!(
            for_palette(PaletteCommand::SearchSettings),
            Some(SettingsOp::Search)
        );
        assert_eq!(for_palette(PaletteCommand::Refresh), None);
        assert_eq!(
            for_action(Action::PreferencesListAdd),
            Some(SettingsOp::List(ListCmd::Add))
        );
    }
}
