//! Every config key is documented on the page of the file that holds it:
//! each key of a default `Config`, and every key some component reads
//! (`LIVE_KEYS`), must be named in `docs/user/config-toml.md` when
//! `KEY_HOME` says `Common` (or does not know the key: every table outside
//! `[ui]`, `[keybindings]` and `[merge]` lives in `config.toml`), and in
//! `docs/user/tui-toml.md` when it says `Tui` or `PerInterface`. So a new
//! setting cannot ship undocumented, nor documented on the page of a file
//! that ignores it.
//!
//! `desktop.toml` has its own page, `docs/user/desktop-toml.md`: every key of
//! a default `DesktopConfig`, every `DESKTOP_ONLY_KEYS` entry (the window
//! position is absent from the default) and every `PerInterface` key of
//! `KEY_HOME` must be named there, and no `tui.toml`-only key may have a row
//! of its own there.

use gitpoulpi_config::split::{classified, Home, KEY_HOME};
use gitpoulpi_config::{Config, DesktopConfig, DESKTOP_ONLY_KEYS, LIVE_KEYS};

const CONFIG_PAGE: &str = "docs/user/config-toml.md";
const TUI_PAGE: &str = "docs/user/tui-toml.md";
const DESKTOP_PAGE: &str = "docs/user/desktop-toml.md";

fn page(path: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The page a key is documented on, from its home in `KEY_HOME`.
fn page_of(key: &str) -> &'static str {
    // `[[name]] field` and `[[name]]` entries are named by their table.
    let table = key
        .trim_start_matches("[[")
        .split("]]")
        .next()
        .unwrap_or(key);
    match classified(table).unwrap_or(Home::Common) {
        Home::Common => CONFIG_PAGE,
        Home::Tui | Home::PerInterface => TUI_PAGE,
    }
}

/// The six `ai.actions.<action>` tables are documented once, generically.
fn doc_spelling(key: &str) -> String {
    let parts: Vec<&str> = key.split('.').collect();
    if parts.len() == 4 && parts[0] == "ai" && parts[1] == "actions" {
        return format!("ai.actions.<action>.{}", parts[3]);
    }
    // The ten `ai.sent_preview.<action>` switches are documented once too.
    if parts.len() == 3 && parts[0] == "ai" && parts[1] == "sent_preview" {
        return "ai.sent_preview.<action>".to_string();
    }
    // The checkbox of each `[ai.limits]` number: one row for the twelve.
    if parts.len() == 3
        && parts[0] == "ai"
        && parts[1] == "limits"
        && parts[2].ends_with("_enabled")
    {
        return "ai.limits.<limit>_enabled".to_string();
    }
    key.to_string()
}

/// Dotted keys of a TOML table: leaves, empty tables and arrays, and
/// non-empty arrays of tables as `[[name]]` plus `[[name]] field` for each
/// field of their first entry.
fn keys(prefix: &str, table: &toml::Table, out: &mut Vec<String>) {
    for (name, value) in table {
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        match value {
            toml::Value::Table(t) if !t.is_empty() => keys(&key, t, out),
            toml::Value::Array(items)
                if !items.is_empty() && items.iter().all(toml::Value::is_table) =>
            {
                out.push(format!("[[{key}]]"));
                if let Some(toml::Value::Table(first)) = items.first() {
                    for field in first.keys() {
                        out.push(format!("[[{key}]] {field}"));
                    }
                }
            }
            _ => out.push(key),
        }
    }
}

fn documented(doc: &str, key: &str) -> bool {
    if let Some(rest) = key.strip_prefix("[[") {
        return match rest.split_once("]] ") {
            // A field of an array of tables: shown as `field =` in its example.
            Some((_, field)) => doc.contains(&format!("\n{field} =")),
            None => doc.contains(key),
        };
    }
    let key = doc_spelling(key);
    doc.contains(&format!("`{key}`"))
        || doc.contains(&format!("`[{key}]`"))
        || doc.contains(&format!("[[{key}]]"))
        // A table keyed by name, shown as `[repos."<path>"]`.
        || doc.contains(&format!("`[{key}."))
}

/// Whether `doc` *defines* `key`: a table row whose first cell names it, or
/// the `**Dates**` paragraph (the date keys are described in prose).
/// Mentions elsewhere (a cross reference, an example) do not count.
fn defines(doc: &str, key: &str) -> bool {
    let needle = format!("`{key}`");
    doc.split("\n## ").skip(1).any(|section| {
        section.lines().any(|l| {
            let first_cell = l
                .strip_prefix("| ")
                .map(|r| r.split(" | ").next().unwrap_or(""));
            first_cell.is_some_and(|c| c.contains(&needle))
                || (l.starts_with("**Dates**") && section.contains(&needle))
        })
    })
}

fn all_keys() -> Vec<String> {
    let default = toml::Table::try_from(Config::default()).unwrap();
    let mut all = Vec::new();
    keys("", &default, &mut all);
    all.extend(LIVE_KEYS.iter().map(|k| k.to_string()));
    all.sort();
    all.dedup();
    all
}

#[test]
fn every_config_key_is_on_the_page_of_its_file() {
    let config_page = page(CONFIG_PAGE);
    let tui_page = page(TUI_PAGE);
    let missing: Vec<String> = all_keys()
        .into_iter()
        .filter(|k| {
            let doc = if page_of(k) == CONFIG_PAGE {
                &config_page
            } else {
                &tui_page
            };
            !documented(doc, k)
        })
        .map(|k| format!("{k} (want {})", page_of(&k)))
        .collect();
    assert!(
        missing.is_empty(),
        "keys not documented on the page of their file: {missing:#?}"
    );
}

/// No key is defined (a table row of its own) on the page of the other file:
/// a reader would edit a file that ignores it.
#[test]
fn no_key_is_defined_on_the_other_page() {
    let config_page = page(CONFIG_PAGE);
    let tui_page = page(TUI_PAGE);
    let wrong: Vec<String> = all_keys()
        .into_iter()
        .filter(|k| !k.starts_with("[["))
        .filter_map(|k| {
            let (other, name) = if page_of(&k) == CONFIG_PAGE {
                (&tui_page, TUI_PAGE)
            } else {
                (&config_page, CONFIG_PAGE)
            };
            defines(other, &doc_spelling(&k)).then(|| format!("{k} is defined in {name}"))
        })
        .collect();
    assert!(wrong.is_empty(), "keys on the wrong page: {wrong:#?}");
    // The whole `[keybindings]` table has no fixed keys: its section is on
    // the page of `tui.toml` only.
    assert!(tui_page.contains("\n## `[keybindings]`"));
    assert!(!config_page.contains("\n## `[keybindings]`"));
}

/// Every key `desktop.toml` can hold: its default serialization, the
/// desktop-only keys (an absent window position is not serialized) and the
/// per-interface keys of `KEY_HOME`.
fn desktop_keys() -> Vec<String> {
    let default = toml::Table::try_from(DesktopConfig::default()).unwrap();
    let mut all = Vec::new();
    keys("", &default, &mut all);
    all.extend(DESKTOP_ONLY_KEYS.iter().map(|k| format!("ui.{k}")));
    all.extend(
        KEY_HOME
            .iter()
            .filter(|(_, home)| *home == Home::PerInterface)
            .map(|(k, _)| k.to_string()),
    );
    all.sort();
    all.dedup();
    all
}

#[test]
fn every_desktop_key_is_on_the_desktop_page() {
    let desktop_page = page(DESKTOP_PAGE);
    let missing: Vec<String> = desktop_keys()
        .into_iter()
        .filter(|k| !documented(&desktop_page, k))
        .collect();
    assert!(
        missing.is_empty(),
        "desktop.toml keys not documented in {DESKTOP_PAGE}: {missing:#?}"
    );
}

/// A `tui.toml`-only key has no row on the desktop page, and a desktop-only
/// key has none on the pages of the other two files.
#[test]
fn desktop_and_terminal_only_keys_stay_on_their_page() {
    let desktop_page = page(DESKTOP_PAGE);
    let mut wrong: Vec<String> = KEY_HOME
        .iter()
        .filter(|(_, home)| *home == Home::Tui)
        .filter(|(k, _)| defines(&desktop_page, k))
        .map(|(k, _)| format!("{k} is defined in {DESKTOP_PAGE}"))
        .collect();
    for other in [CONFIG_PAGE, TUI_PAGE] {
        let doc = page(other);
        wrong.extend(
            DESKTOP_ONLY_KEYS
                .iter()
                .map(|k| format!("ui.{k}"))
                .filter(|k| defines(&doc, k))
                .map(|k| format!("{k} is defined in {other}")),
        );
    }
    assert!(wrong.is_empty(), "keys on the wrong page: {wrong:#?}");
    assert!(desktop_page.contains("\n## `[keybindings]`"));
}
