//! The help popup's guide tabs: the content is `gitpoulpi_app::help_guide`
//! (shared with the desktop); this module lays it out in cells and styles it.

use crate::chrome::wrap;
use crate::th;
use gitpoulpi_app::help_guide::entries;
pub(crate) use gitpoulpi_app::help_guide::{docs_url, TABS};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

/// The text lines of guide tab `tab` at `width` cells, narrowed to the
/// entries matching `filter`.
pub(crate) fn lines(tab: usize, filter: &str, width: usize) -> Vec<Line<'static>> {
    let width = width.max(24);
    let title = Style::default()
        .fg(th().ui.accent)
        .add_modifier(Modifier::BOLD);
    let mut out: Vec<Line<'static>> = Vec::new();
    for (head, text) in entries(tab, filter) {
        if !out.is_empty() {
            out.push(Line::default());
        }
        out.push(Line::from(Span::styled(
            format!(
                "  {}",
                crate::ui_kit::truncate_with_ellipsis(&head, width - 2)
            ),
            title,
        )));
        for l in wrap(&text, width - 4, width - 4) {
            out.push(Line::from(format!("    {l}")));
        }
    }
    out
}

/// Plain text of [`lines`], for tests.
#[cfg(test)]
pub(crate) fn text(tab: usize, filter: &str, width: usize) -> String {
    lines(tab, filter, width)
        .iter()
        .map(|l| {
            l.spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}
