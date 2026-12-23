//! The pages of the Settings screen as plain data, built from the shared model
//! (`gitpoulpi_app::settings`): which rows a page lists, their labels, kinds, choices and limits come
//! from there; this file only supplies what the desktop knows (its theme list, the values of
//! `desktop.toml`) and says where each row writes.

use gitpoulpi_app::settings::{
    self as shared, desktop_key, offered_to, pages, Action, Control, Facts, Interface, Page,
    PoolCtx, Row, Target,
};
use gitpoulpi_config::split::{home_of, Home};
use gitpoulpi_config::Config;
use gitpoulpi_i18n::msg::settings_ui;
use std::collections::HashMap;

use super::lists::{self, ListKind, ListPane};
use super::repo_pages::{self, RepoSnapshot};
use crate::prefs::PrefsStore;
use crate::theme;

/// One row of a page: the shared row and where it writes.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub row: Row,
    /// The key the desktop reads and writes (`desktop.ui.minimap`, `general.undo_depth`); `None` for a
    /// heading, a preview or a button row.
    pub key: Option<String>,
}

impl Item {
    pub fn selectable(&self) -> bool {
        self.row.selectable()
    }
}

/// One page and its rows. A page that is a list (Profiles, Open in, Images) also holds the list, drawn
/// before the item at `ListPane::at`.
#[derive(Debug, Clone, PartialEq)]
pub struct PageModel {
    pub page: Page,
    pub items: Vec<Item>,
    pub list: Option<(ListPane, usize)>,
}

/// What the pages are built from besides the files: the selection of each list.
#[derive(Debug, Clone, Default)]
pub struct Extras {
    pub selected: HashMap<ListKind, usize>,
    /// The repository of the active tab, for the repository pages.
    pub repo: Option<RepoSnapshot>,
    /// What the Integrations page knows besides the configuration.
    pub integrations: super::integrations::Facts,
    /// A token check is running.
    pub integrations_pending: bool,
    /// The draft of the Workflow page.
    pub workflow: super::workflow_page::WfState,
    /// The selection of the Sequences page.
    pub seq: super::sequences_page::SeqState,
    /// The SSH & credentials page's draft and last answers.
    pub auth: super::repo_auth_page::AuthState,
    /// The lines of the last connection test, shown until closed.
    pub auth_results: Vec<String>,
    /// The AI profiles page's selection, tests and key probes.
    #[cfg(feature = "ai")]
    pub ai: super::ai_page::AiState,
    /// What the machine said about the shortcuts, aliases and the MCP token.
    pub host: super::host_page::HostFacts,
    /// The chips of the Colors row (the theme in force), read from the skin by the view.
    pub swatches: Vec<shared::Swatch>,
}

/// The key a row that is not a plain config key is known by: its target (and button), unique on a page.
pub fn own_key(row: &Row) -> String {
    match (&row.target, &row.control) {
        (Target::Global(key), _) => super::edit::stored_key(key),
        (target, Control::Buttons(buttons)) => format!(
            "@{target:?}:{}",
            buttons
                .first()
                .map(|b| b.label.as_str())
                .unwrap_or_default()
        ),
        (target, _) => format!("@{target:?}"),
    }
}

/// A row built by a page of its own as an item: headings and read-only lines carry no key.
pub fn own_item(row: Row) -> Item {
    let key = match &row.control {
        Control::Heading | Control::Info(_) | Control::Swatches(_) => None,
        _ => Some(own_key(&row)),
    };
    Item { row, key }
}

/// What the shared builders ask the desktop: the Colors row's chips and whether `--lang` chose the language.
struct DesktopFacts<'a>(
    &'a [shared::Swatch],
    bool,
    &'a gitpoulpi_cli_backend::wsl::check::WslChecker,
);

impl Facts for DesktopFacts<'_> {
    fn theme_swatches(&self) -> Vec<shared::Swatch> {
        self.0.to_vec()
    }

    fn language_from_command_line(&self) -> bool {
        self.1
    }

    fn theme_options(&self) -> Vec<(String, String)> {
        let mut out = vec![(
            // The desktop's own word: `system` follows the desktop's light or dark appearance.
            gitpoulpi_i18n::msg::desktop::THEME_SYSTEM.get().to_string(),
            gitpoulpi_config::THEME_SYSTEM.to_string(),
        )];
        out.extend(theme::all_presets().into_iter().map(|t| (t.name, t.slug)));
        out
    }

    fn lane_options(&self, current: &str) -> Vec<(String, String)> {
        let mut out = vec![(
            settings_ui::FOLLOW_THEME.get().to_string(),
            gitpoulpi_config::GRAPH_COLOR_FOLLOW_THEME.to_string(),
        )];
        let palettes = gitpoulpi_config::theme::lane_palettes();
        if current != gitpoulpi_config::GRAPH_COLOR_FOLLOW_THEME
            && !palettes.iter().any(|p| p.slug == current)
        {
            out.push((
                settings_ui::graph_color_missing(current),
                current.to_string(),
            ));
        }
        out.extend(palettes.into_iter().map(|p| (p.label, p.slug)));
        out
    }

    fn format_date_now(&self, pattern: &str) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        gitpoulpi_app::dates::format_date(pattern, now, false)
    }

    /// Only a read: these rows are built for every page, the palette's values and every settings
    /// re-read, so they never start a look at WSL (the Git backend page does, `git_backend_page::ask`).
    fn wsl_status(&self, distro: &str) -> Option<gitpoulpi_core::domain::WslStatus> {
        self.2.status(distro)
    }

    /// The machine policy's locks and the install record, as the terminal UI reads them: a row the
    /// administrator sets shows "Set by your administrator" in place of its control.
    fn updates(&self) -> shared::UpdateFacts {
        let view = gitpoulpi_link::updates::settings_view();
        shared::UpdateFacts {
            mode_locked: view.mode_locked,
            channel_locked: view.channel_locked,
            installed_with: view.installed_with,
        }
    }
}

/// The desktop-only rows the palette lists itself (the shared catalogue has no row for them): the fonts
/// of the window's parts, the Log's look and the menu bar, labels in the current language, values as built in.
pub fn desktop_only_rows_for_palette() -> Vec<gitpoulpi_app::settings::Row> {
    gitpoulpi_app::settings::desktop_only::font_rows(
        &gitpoulpi_config::DesktopUiConfig::default(),
        &[],
        |a| crate::fonts::builtin_family(a).to_string(),
    )
    .into_iter()
    .filter(|(_, key)| key.is_some())
    .map(|(row, _)| row)
    .chain(
        gitpoulpi_app::settings::desktop_only::log_look_rows(
            &gitpoulpi_config::DesktopUiConfig::default(),
        )
        .into_iter()
        .map(|(row, _)| row),
    )
    // The menu bar's Always / When Alt is pressed / Never: with the bar never shown, the palette is the one
    // way back to it.
    .chain(std::iter::once(
        gitpoulpi_app::settings::desktop_only::menu_bar_row(Default::default()).row,
    ))
    .collect()
}

/// The pages the desktop lists, in the Settings order. A page with no row for the desktop is left out.
pub fn pages(store: &PrefsStore) -> Vec<PageModel> {
    pages_with(store, &Extras::default())
}

/// [`pages`] with the selections the view keeps.
pub fn pages_with(store: &PrefsStore, extras: &Extras) -> Vec<PageModel> {
    let common = store.common();
    let cx = PoolCtx {
        config: common,
        own: common,
        facts: &DesktopFacts(
            &extras.swatches,
            store.language_from_command_line(),
            store.wsl(),
        ),
    };
    let pool = shared::pool(&cx);
    let tables = pages::tables();
    let mut out = Vec::new();
    for page in Page::ALL.iter().copied().filter(|p| p.is_built()) {
        let mut items = Vec::new();
        for (_, table) in tables.iter().filter(|(p, _)| *p == page) {
            items.extend(page_items(table, pool.clone(), store, &extras.host));
        }
        // The global SSH & credentials page: its rows are not a page table (they carry buttons).
        if page == Page::Ssh {
            items.extend(
                shared::ssh::rows(common)
                    .into_iter()
                    .filter_map(|row| item_of(row, store, &extras.host)),
            );
        }
        // The Git backend page's buttons, notes and locked families, placed by the shared model.
        if page == Page::GitBackend {
            items = super::git_backend_page::assemble(items, common);
        }
        let mut items = tidy(items, ListKind::of(page).is_some());
        // The Theme row's help in the desktop's own words: `system` follows the desktop's appearance (not a
        // terminal's background), and there are no theme files to list.
        for item in items.iter_mut().filter(|i| {
            i.key
                .as_deref()
                .is_some_and(|k| k.strip_prefix("desktop.").unwrap_or(k) == "ui.theme")
        }) {
            item.row.help = Some(gitpoulpi_i18n::msg::desktop::THEME_HELP.get().to_string());
        }
        // The rows only this window has (`desktop.ui.menu_bar`, `desktop.ui.zoom_percent`), on the page
        // the shared model names: on Appearance, at the end of its Layout group (the window's frame and
        // size belong with the toolbar, status bar and tab positions, not with the dates).
        let mut at = layout_group_end(&items);
        for only in gitpoulpi_app::settings::desktop_only::desktop_only_rows(
            store.ui().menu_bar,
            store.ui().zoom_percent,
        )
        .into_iter()
        .filter(|o| o.page == page)
        {
            let item = Item {
                row: only.row,
                key: Some(only.key.to_string()),
            };
            match at.as_mut() {
                Some(i) => {
                    items.insert(*i, item);
                    *i += 1;
                }
                None => items.push(item),
            }
        }
        // The font of a Chinese, Japanese or Korean interface, right under the Language that asks for it.
        if let Some(i) = items
            .iter()
            .position(|i| i.key.as_deref() == Some(LANGUAGE_KEY))
        {
            let rows = crate::cjk_font::ui::settings_rows();
            items.splice(i + 1..i + 1, rows.into_iter().map(own_item));
        }
        // The fonts of the window's parts (`desktop.ui.font_*`), under their own heading.
        if page == Page::Appearance {
            let families = crate::fonts::family_choices();
            for (row, key) in
                gitpoulpi_app::settings::desktop_only::font_rows(store.ui(), &families, |a| {
                    crate::fonts::builtin_family(a).to_string()
                })
            {
                items.push(Item {
                    row,
                    key: key.map(str::to_string),
                });
            }
        }
        // The Log's look (row spacing, circle size, author tooltip avatar), desktop-only.
        if page == Page::LogGraph {
            for (row, key) in gitpoulpi_app::settings::desktop_only::log_look_rows(store.ui()) {
                items.push(Item {
                    row,
                    key: Some(key.to_string()),
                });
            }
        }
        let repo_rows = extras
            .repo
            .as_ref()
            .and_then(|snap| repo_pages::rows(page, snap, common));
        let mut repo_page = repo_rows.is_some();
        items.extend(repo_rows.into_iter().flatten().map(own_item));
        if page == Page::RepoAuth {
            if let Some(rows) = super::repo_auth_page::rows(extras, common) {
                repo_page = true;
                items.extend(rows.into_iter().map(own_item));
            }
        }
        #[cfg(feature = "ai")]
        if page == Page::RepoAi {
            if let Some(rows) = super::ai_page::repo_rows(extras, common) {
                repo_page = true;
                items.extend(rows);
            }
        }
        if page == Page::Launcher {
            items.extend(super::host_page::launcher_items(&extras.host));
        }
        if page == Page::AgentsMcp {
            let text = &extras.host.mcp_fingerprint;
            if !text.is_empty() {
                let fingerprint = own_item(
                    Row::plain(
                        gitpoulpi_i18n::msg::mcp_security::FINGERPRINT.get(),
                        Control::Info(text.clone()),
                        Target::None,
                    )
                    .with_help(gitpoulpi_i18n::msg::mcp_security::FINGERPRINT_HELP.get()),
                );
                // It sits under the key path, as the terminal UI puts it.
                let at = items
                    .iter()
                    .position(|i| i.key.as_deref() == Some("mcp.tls_key"))
                    .map_or(items.len(), |i| i + 1);
                items.insert(at, fingerprint);
            }
        }
        if page == Page::ConflictGlobal {
            items.extend(
                shared::repo::conflict_global_rows(common)
                    .into_iter()
                    .map(own_item),
            );
        }
        if page == Page::Integrations {
            items.extend(super::integrations::rows::items(
                common,
                &extras.integrations,
            ));
        }
        let mut list = None;
        if let Some(kind) = ListKind::of(page) {
            let built = match kind {
                ListKind::Workflow => super::workflow_page::build(extras, common),
                ListKind::Sequences => Some(super::sequences_page::build(extras, common)),
                #[cfg(feature = "ai")]
                ListKind::Ai => Some(super::ai_page::build(extras, common)),
                #[cfg(not(feature = "ai"))]
                ListKind::Ai => None,
                _ => Some(lists::build(
                    kind,
                    store.common(),
                    extras.selected.get(&kind).copied().unwrap_or(0),
                )),
            };
            if let Some(built) = built {
                items.extend(built.general.into_iter().map(own_item));
                let at = items.len();
                items.extend(built.detail.into_iter().map(own_item));
                list = Some((built.pane, at));
            }
        }
        if items.iter().any(Item::selectable)
            || page == Page::Keybindings
            || list.is_some()
            || repo_page
        {
            out.push(PageModel { page, items, list });
        }
    }
    out
}

/// The key of the Language row.
const LANGUAGE_KEY: &str = "desktop.ui.language";

/// The rows of one page table, as the desktop shows them.
fn page_items(
    table: &[pages::Entry],
    pool: Vec<Row>,
    store: &PrefsStore,
    host: &super::host_page::HostFacts,
) -> Vec<Item> {
    pages::pick(
        table,
        pool,
        |r| r.key(),
        |r| {
            matches!(r.target, Target::None)
                && matches!(r.control, Control::Info(_) | Control::Swatches(_))
        },
        Row::heading,
    )
    .into_iter()
    .filter_map(|row| item_of(row, store, host))
    .collect()
}

/// A row as an item, with its value taken from where the desktop stores it. `None` for a row the
/// desktop does not offer (a terminal-only one, a row of the installation that is not a plain key).
fn item_of(mut row: Row, store: &PrefsStore, host: &super::host_page::HostFacts) -> Option<Item> {
    let Some(shared_key) = row.key() else {
        // A heading, a live preview, a button row.
        // A heading, or a live preview that follows its pattern row; never a button or a colour strip
        // (the buttons need the machine, the strip the terminal's palette).
        return match (&row.target, &row.control) {
            // The SSH page's two buttons: they need nothing of the terminal.
            (Target::Action(Action::GenerateSshKey | Action::ForgetCredentials), _) => {
                Some(own_item(row))
            }
            (_, Control::Swatches(chips)) if !chips.is_empty() => Some(Item { row, key: None }),
            (Target::Action(_), _) | (_, Control::Swatches(_) | Control::Buttons(_)) => None,
            _ => Some(Item { row, key: None }),
        };
    };
    if let Some(host) = super::installation_page::host_item(&row, shared_key, store, host) {
        return host;
    }
    if !offered_to(Interface::Desktop, shared_key)
        || !is_plain_key(shared_key)
        || matches!(row.control, Control::Buttons(_))
    {
        return None;
    }
    let home = home_of(shared_key);
    let key = if home == Home::PerInterface {
        desktop_key(shared_key)
    } else {
        shared_key.to_string()
    };
    if home == Home::PerInterface {
        if let Some(json) = desktop_value(store, shared_key) {
            apply_value(&mut row.control, &json, store);
        }
    }
    // The shared row greys the strength out from the terminal UI's tints; here it follows this window's.
    if shared_key == "ui.graph_row_tint_strength" {
        row.coming =
            (store.row_tints().0 == gitpoulpi_config::GraphLaneBackground::Off).then(|| {
                settings_ui::GRAPH_ROW_TINT_STRENGTH_COMING
                    .get()
                    .to_string()
            });
    }
    // The developer-mode Build row (the shared row only says it is a choice): the terminal UI's two
    // builds, with the stored one chosen (`preferences/launcher_page.rs`).
    if shared_key == "ui.launcher_build" {
        use gitpoulpi_i18n::msg::launcher as t;
        row.control = Control::Combo {
            options: vec![
                (t::BUILD_CURRENT.get().to_string(), "current".to_string()),
                (t::BUILD_NEWEST.get().to_string(), "newest".to_string()),
            ],
            value: store.common().ui.launcher_build.as_str().to_string(),
            custom: false,
        };
    }
    // Single window (`launch::single_window`): the desktop's own words, the shared row speaks of the terminal
    // UI's shortcut clicks. The value is `desktop.toml`'s, on by default (`UiConfig::default`).
    if shared_key == "ui.reuse_window" {
        use gitpoulpi_i18n::msg::launcher as t;
        row.label = t::REUSE_DESKTOP.get().to_string();
        row.help = Some(t::REUSE_DESKTOP_HELP.get().to_string());
    }
    Some(Item {
        row,
        key: Some(key),
    })
}

/// A key `config set` can write: the installation's own rows and the MCP port are virtual keys that
/// have a writer of their own.
fn is_plain_key(key: &str) -> bool {
    Config::default().get(key).is_ok()
        || gitpoulpi_config::DesktopConfig::default()
            .get(key.strip_prefix("desktop.").unwrap_or(key))
            .is_ok()
}

/// What `desktop.toml` holds for the shared key `ui.minimap`, with the colour keys as this
/// installation shows them.
fn desktop_value(store: &PrefsStore, shared_key: &str) -> Option<serde_json::Value> {
    if let Some(look) = shared_key
        .strip_prefix("ui.")
        .filter(|k| gitpoulpi_config::installation::LOOK_KEYS.contains(k))
    {
        if let Some(v) = store.look_value(look) {
            return Some(serde_json::Value::String(v.to_string()));
        }
    }
    store.desktop().get(shared_key).ok()
}

/// Puts the stored value `json` into the control.
fn apply_value(control: &mut Control, json: &serde_json::Value, store: &PrefsStore) {
    let text = || match json {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    };
    match control {
        Control::Toggle(on) => {
            if let Some(b) = json.as_bool() {
                *on = b;
            }
        }
        Control::Number { value, .. } => {
            if let Some(n) = json.as_i64() {
                *value = n;
            }
        }
        Control::Text(value) => *value = text(),
        Control::Choice { options, index } => {
            let want = text();
            if let Some(at) = options.iter().position(|o| *o == want) {
                *index = at;
            }
        }
        Control::Combo { value, .. } => *value = text(),
        Control::Quantity {
            value,
            unit,
            units,
            unit_key,
            ..
        } => {
            let unit_stored = store
                .desktop()
                .get(unit_key)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string));
            if let Some(at) =
                unit_stored.and_then(|k| units.iter().position(|u| u.key == k.as_str()))
            {
                *unit = at;
            }
            if let (Some(total), Some(u)) = (json.as_i64(), units.get(*unit)) {
                *value = total / u.weight.max(1);
            }
        }
        _ => {}
    }
}

/// Drops the headings that lead nowhere (nothing selectable before the next heading), and a preview
/// whose pattern row is gone.
/// Where the Layout group of a page ends: the index of the first heading after the Layout heading, or
/// the end of the page when Layout is its last group. `None` on a page without a Layout heading.
fn layout_group_end(items: &[Item]) -> Option<usize> {
    let layout = gitpoulpi_i18n::msg::settings_ui::HEADING_LAYOUT.get();
    let heading = items
        .iter()
        .position(|i| matches!(i.row.control, Control::Heading) && i.row.label == layout)?;
    Some(
        items
            .iter()
            .enumerate()
            .skip(heading + 1)
            .find(|(_, i)| matches!(i.row.control, Control::Heading))
            .map_or(items.len(), |(ix, _)| ix),
    )
}

fn tidy(items: Vec<Item>, keep_tail: bool) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    for item in items {
        let is_heading = matches!(item.row.control, Control::Heading);
        if is_heading
            && out
                .last()
                .is_some_and(|l| matches!(l.row.control, Control::Heading))
        {
            out.pop();
        }
        out.push(item);
    }
    if !keep_tail
        && out
            .last()
            .is_some_and(|l| matches!(l.row.control, Control::Heading))
    {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::Overrides;

    fn store() -> PrefsStore {
        PrefsStore::open(None, Overrides::default())
    }

    #[test]
    fn the_pages_hold_the_rows_the_desktop_offers() {
        let pages = pages(&store());
        assert!(pages.len() >= 6, "{} pages", pages.len());
        let keys: Vec<String> = pages
            .iter()
            .flat_map(|p| p.items.iter().filter_map(|i| i.key.clone()))
            .collect();
        // Per-interface settings are the desktop's own keys, common ones stay common.
        assert!(keys.contains(&"desktop.ui.minimap".to_string()));
        assert!(keys.contains(&"general.undo_depth".to_string()));
        // What only a terminal has is not shown.
        assert!(!keys.iter().any(|k| k.ends_with("color_depth")));
        assert!(!keys.iter().any(|k| k.ends_with("mouse_enabled")));
    }

    /// The Settings theme list leaves out the 16-colour `terminal` preset (not readable in a window).
    #[test]
    fn the_theme_options_leave_out_the_terminal_preset() {
        let slugs: Vec<String> = DesktopFacts(
            &[],
            false,
            &gitpoulpi_cli_backend::wsl::check::WslChecker::inert(),
        )
        .theme_options()
        .into_iter()
        .map(|(_, slug)| slug)
        .collect();
        assert_eq!(slugs[0], gitpoulpi_config::THEME_SYSTEM);
        assert!(slugs.iter().any(|s| s == "nord"), "{slugs:?}");
        assert!(!slugs.iter().any(|s| s == "terminal"), "{slugs:?}");
    }

    #[test]
    fn no_page_ends_or_starts_on_a_lone_heading() {
        for p in pages(&store()) {
            // A list page ends on its detail, which may be a heading (no entries yet).
            if let Some(last) = p.items.last().filter(|_| p.list.is_none()) {
                assert!(!matches!(last.row.control, Control::Heading));
            }
            assert!(
                p.page == Page::Keybindings
                    || p.list.is_some()
                    || p.items.iter().any(Item::selectable)
            );
        }
    }
}
