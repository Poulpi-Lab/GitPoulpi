//! The help overlay's content lives in `gitpoulpi_app::help_text`, shared with
//! the desktop UI; this module re-exports it at its old path.

pub(crate) use gitpoulpi_app::help_text::*;

#[cfg(test)]
use super::*;

/// The width `filter_help_text` lays out for (no terminal at hand).
#[cfg(test)]
const DEFAULT_WIDTH: usize = 100;

#[cfg(test)]
/// Narrows the help to the paragraphs matching `filter` (an empty filter
/// keeps everything). A paragraph is a section title and its rows: it stays
/// whole when any of its text, in the current language or in English,
/// contains `filter` case-insensitively. Pure, so it is unit-tested here
/// rather than through a pty run.
pub(crate) fn filter_help_text(filter: &str) -> String {
    filter_help_text_with(&keymap::current(), filter)
}

#[cfg(test)]
/// [`filter_help_text`] under `km`'s bindings, laid out at a default width.
pub(crate) fn filter_help_text_with(km: &keymap::Keymap, filter: &str) -> String {
    help_lines(km, filter, DEFAULT_WIDTH).join("\n")
}
