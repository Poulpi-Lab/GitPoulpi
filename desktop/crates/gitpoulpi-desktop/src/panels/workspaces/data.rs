//! The Workspaces tab's data, free of any window: the page's rows (the shared
//! `gitpoulpi_link::workspaces_store::entries`), the colours and the rule for a workspace's name. The draft
//! the New / Edit form produces, its writing and the walks over a workspace are
//! `gitpoulpi_link::workspace_task`'s.

use std::path::Path;

use gitpoulpi_app::home_workspaces::WsEntry;
use gitpoulpi_i18n::msg::workspaces as m;
use gitpoulpi_i18n::M;
use gitpoulpi_link::workspaces_store as store;

/// The colours a workspace can wear: theme roles by name, so a theme change recolours them.
pub const COLORS: [(&str, M); 6] = [
    ("accent", m::COLOR_ACCENT),
    ("green", m::COLOR_GREEN),
    ("yellow", m::COLOR_YELLOW),
    ("red", m::COLOR_RED),
    ("blue", m::COLOR_BLUE),
    ("purple", m::COLOR_PURPLE),
];

/// The page's data for `session`: the rows and the session's active workspace id.
pub fn load_page(
    config_dir: &Path,
    session: &str,
    profiles: &[(String, String)],
) -> (Vec<WsEntry>, Option<String>) {
    let all = store::load_in(config_dir);
    let active = store::active_in(config_dir, session).map(|w| w.id);
    (store::entries(&all, profiles), active)
}

/// A repository's name in a line of text: its folder.
pub fn label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Why `name` cannot name a workspace: empty, or taken (ignoring case) by one of `taken`.
pub fn name_problem(name: &str, taken: &[String]) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some(m::NAME_EMPTY.get().to_string());
    }
    if taken.iter().any(|t| t.trim().eq_ignore_ascii_case(name)) {
        return Some(m::name_taken(name));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_must_be_new_and_not_empty() {
        let taken = vec!["Acme".to_string()];
        assert!(name_problem("  ", &taken).is_some());
        assert!(name_problem("acme", &taken).is_some());
        assert!(name_problem("Beta", &taken).is_none());
    }
}
