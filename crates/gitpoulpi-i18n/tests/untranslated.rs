//! Catalog lint: no message is left in English in another language's catalog.
//!
//! A message whose text in a shipped language is exactly the English text, and that
//! holds a word (three letters or more, outside `{placeholders}`), is either a word
//! the language writes alike (a brand, a technical word, a cognate such as fr
//! "Description") or a translation that was forgotten. The accepted ones are listed
//! per language in `tests/untranslated/<code>.toml` (`same_as_english`). The test
//! fails on a new one and on a stale entry (now translated or removed), so a new key
//! copied from English without a translation is caught. Rewrite the lists after a
//! deliberate change with
//! `UPDATE_UNTRANSLATED=1 cargo test -p gitpoulpi-i18n --test untranslated`.
//!
//! What an agent reads (`agent_reason`) is English by design and not linted, nor are
//! the `[term]` tables (their `git` side is English on purpose).

#![cfg(feature = "all-langs")]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use gitpoulpi_i18n::{Lang, SHIPPED};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn load(code: &str) -> toml::Table {
    let path = root().join("locales").join(format!("{code}.toml"));
    fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .parse()
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `section.key` and its value, for every message of a catalog that is linted.
fn messages(cat: &toml::Table) -> Vec<(String, &toml::Value)> {
    let mut out = Vec::new();
    for (section, table) in cat {
        if matches!(section.as_str(), "_meta" | "term" | "agent_reason") {
            continue;
        }
        let Some(table) = table.as_table() else {
            continue;
        };
        for (key, value) in table {
            out.push((format!("{section}.{key}"), value));
        }
    }
    out
}

fn strings(value: &toml::Value, out: &mut Vec<String>) {
    match value {
        toml::Value::String(s) => out.push(s.clone()),
        toml::Value::Table(t) => t.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

/// True when the text, placeholders left out, holds a word of three letters or more.
fn has_prose(value: &toml::Value) -> bool {
    let mut texts = Vec::new();
    strings(value, &mut texts);
    texts.iter().any(|text| {
        let mut outside = String::new();
        let mut depth = 0usize;
        for c in text.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ if depth == 0 => outside.push(c),
                _ => {}
            }
        }
        outside
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|w| w.len() >= 3)
    })
}

fn same_as_english(english: &toml::Table, lang: Lang) -> BTreeSet<String> {
    let cat = load(lang.code());
    let local: std::collections::HashMap<String, &toml::Value> =
        messages(&cat).into_iter().collect();
    messages(english)
        .into_iter()
        .filter(|(key, en)| local.get(key) == Some(en) && has_prose(en))
        .map(|(key, _)| key)
        .collect()
}

fn baseline_path(lang: Lang) -> PathBuf {
    root()
        .join("tests")
        .join("untranslated")
        .join(format!("{}.toml", lang.code()))
}

fn baseline(lang: Lang) -> BTreeSet<String> {
    let Ok(text) = fs::read_to_string(baseline_path(lang)) else {
        return BTreeSet::new();
    };
    let table: toml::Table = text.parse().expect("baseline parses");
    table
        .get("same_as_english")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn no_message_is_left_in_english() {
    let english = load("en");
    let update = std::env::var_os("UPDATE_UNTRANSLATED").is_some();
    let mut problems = Vec::new();
    for lang in SHIPPED.iter().copied().filter(|l| *l != Lang::En) {
        let found = same_as_english(&english, lang);
        if update {
            let mut text = String::from(
                "# Messages written the same as in English on purpose (brand, technical word,\n\
                 # cognate). See tests/untranslated.rs.\nsame_as_english = [\n",
            );
            for key in &found {
                text.push_str(&format!("  \"{key}\",\n"));
            }
            text.push_str("]\n");
            fs::create_dir_all(baseline_path(lang).parent().unwrap()).unwrap();
            fs::write(baseline_path(lang), text).unwrap();
            continue;
        }
        let accepted = baseline(lang);
        for key in found.difference(&accepted) {
            problems.push(format!("{}: {key} is still the English text", lang.code()));
        }
        for key in accepted.difference(&found) {
            problems.push(format!(
                "{}: {key} is listed but no longer the English text (remove it)",
                lang.code()
            ));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The lint really catches a message copied from English.
#[test]
fn has_prose_tells_words_from_placeholders() {
    let v = |s: &str| toml::Value::String(s.to_owned());
    assert!(has_prose(&v("Open the file")));
    assert!(!has_prose(&v("{name}")));
    assert!(!has_prose(&v("{n} %")));
    assert!(!has_prose(&v("{$Merge} {name}")));
}
