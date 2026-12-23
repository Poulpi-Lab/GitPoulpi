//! Every palette label of one language spells its category colon one way: the
//! ASCII `": "` or, in a catalog that writes full-width punctuation, `"："`.
//! Mixed forms read as two styles side by side in the palette and the menus
//! (`Git：stage` next to `Git: Push`).

use gitpoulpi_app::palette::PALETTE_COMMANDS;
use gitpoulpi_i18n::Lang;

/// The colon after a label's category, if it has one: the first `:` or `：`
/// within the first few words.
fn category_colon(label: &str) -> Option<&'static str> {
    let at = label.find([':', '\u{ff1a}'])?;
    // A category is short ("Git", "Commit 详情"); a colon further on is text.
    if label[..at].chars().count() > 24 {
        return None;
    }
    let rest = &label[at..];
    if rest.starts_with('\u{ff1a}') {
        Some("\u{ff1a}")
    } else if rest.starts_with(": ") {
        Some(": ")
    } else {
        None
    }
}

#[test]
fn a_language_spells_its_palette_category_colon_one_way() {
    for lang in Lang::ALL {
        if !lang.is_built() {
            continue;
        }
        for git_terms in [false, true] {
            let _l = gitpoulpi_i18n::override_lang(lang);
            let _g = gitpoulpi_i18n::override_git_terms(git_terms);
            let mut forms: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
            for entry in PALETTE_COMMANDS {
                let name = entry.name();
                // The English text (": ") is the category: a label without one
                // in English has none to compare.
                if !entry.english().contains(": ") {
                    continue;
                }
                if let Some(form) = category_colon(name) {
                    forms.entry(form).or_default().push(name);
                }
            }
            assert!(
                forms.len() <= 1,
                "{} (git terms {git_terms}) mixes category colons: {:?}",
                lang.code(),
                forms
                    .iter()
                    .map(|(f, names)| (*f, names.len(), names.iter().take(5).collect::<Vec<_>>()))
                    .collect::<Vec<_>>()
            );
        }
    }
}
