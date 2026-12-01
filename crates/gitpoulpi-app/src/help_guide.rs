//! The help popup's guide tabs, shared by the terminal and the desktop UI:
//! the user docs in a few concise entries per area (what it is for, how to
//! reach it). Tab 0 is the key bindings table (`help_text`); the others are
//! tables of one message each, written `Title|text`.

use gitpoulpi_i18n::{msg::help_tabs as m, Lang, M};

/// Where the user docs live (a tab's page is appended).
const DOCS_BASE: &str = "https://github.com/Poulpi-Lab/GitPoulpi/blob/main/docs/user/";

/// One tab: its label, the docs page behind `Ctrl+D`, its entries.
pub struct Tab {
    pub label: M,
    pub page: &'static str,
    /// Empty for the key bindings tab.
    pub entries: &'static [M],
}

pub const TABS: [Tab; 8] = [
    Tab {
        label: m::TAB_KEYS,
        page: "keybindings.md",
        entries: &[],
    },
    Tab {
        label: m::TAB_START,
        page: "interface-tour.md",
        entries: &[
            m::START_1,
            m::START_2,
            m::START_3,
            m::START_4,
            m::START_5,
            m::START_6,
        ],
    },
    Tab {
        label: m::TAB_LOG,
        page: "log-and-history.md",
        entries: &[m::LOG_1, m::LOG_2, m::LOG_3, m::LOG_4, m::LOG_5, m::LOG_6],
    },
    Tab {
        label: m::TAB_CHANGES,
        page: "staging-and-committing.md",
        entries: &[
            m::CHANGES_1,
            m::CHANGES_2,
            m::CHANGES_3,
            m::CHANGES_4,
            m::CHANGES_5,
            m::CHANGES_6,
            m::CHANGES_7,
        ],
    },
    Tab {
        label: m::TAB_REFS,
        page: "log-and-history.md#branches-tags-and-the-refs-sidebar",
        entries: &[
            m::REFS_1,
            m::REFS_2,
            m::REFS_3,
            m::REFS_4,
            m::REFS_5,
            m::REFS_6,
        ],
    },
    Tab {
        label: m::TAB_HOSTING,
        page: "hosting-integration.md",
        entries: &[
            m::HOSTING_1,
            m::HOSTING_2,
            m::HOSTING_3,
            m::HOSTING_4,
            m::HOSTING_5,
            m::HOSTING_6,
            m::HOSTING_7,
        ],
    },
    Tab {
        label: m::TAB_SETUP,
        page: "settings.md",
        entries: &[
            m::SETUP_1,
            m::SETUP_2,
            m::SETUP_3,
            m::SETUP_4,
            m::SETUP_5,
            m::SETUP_6,
        ],
    },
    Tab {
        label: m::TAB_TOOLS,
        page: "ai.md",
        entries: &[m::TOOLS_1, m::TOOLS_2, m::TOOLS_3, m::TOOLS_4, m::TOOLS_5],
    },
];

/// The docs page URL of tab `i`.
pub fn docs_url(i: usize) -> String {
    format!("{DOCS_BASE}{}", TABS[i.min(TABS.len() - 1)].page)
}

/// `Title|text` split in two (a message without a bar is all text).
fn split(entry: &str) -> (&str, &str) {
    entry.split_once('|').unwrap_or(("", entry))
}

/// Whether the entry matches `needle` (lower case) in `lang` or in English.
fn matches(entry: M, lang: Lang, needle: &str) -> bool {
    needle.is_empty()
        || entry.get_in(lang).to_lowercase().contains(needle)
        || entry.english().to_lowercase().contains(needle)
}

/// The entries of guide tab `tab` matching `filter` (case-insensitive, in the
/// current language or in English), each as its title and its text.
pub fn entries(tab: usize, filter: &str) -> Vec<(String, String)> {
    let needle = filter.to_lowercase();
    let lang = gitpoulpi_i18n::current();
    TABS[tab.min(TABS.len() - 1)]
        .entries
        .iter()
        .filter(|e| matches(**e, lang, &needle))
        .map(|e| {
            let (head, text) = split(e.get());
            (head.to_string(), text.to_string())
        })
        .collect()
}
