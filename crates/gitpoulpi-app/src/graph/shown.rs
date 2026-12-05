//! What the Log draws by setting: stash rows (`ui.graph_show_stashes`) and the
//! ref-to-commit connector (`ui.ref_connector`).

use std::collections::HashSet;

use crate::palette::vocab::log_table::LogColumn;

/// Whether stash rows are drawn in the Log: `ui.graph_show_stashes`, and
/// never while soloing. Solo shows the soloed refs' ancestry and nothing
/// else, and the Log's selection arithmetic under solo reads the
/// unfiltered history - a stash row there would be one more thing for
/// the two to disagree about.
pub fn stash_rows_shown(setting: bool, solo_refs: &HashSet<String>) -> bool {
    setting && solo_refs.is_empty()
}

/// Whether the ref-to-commit connector can be drawn at all in this column
/// order: only when the Ref column sits **immediately left of** the Graph
/// column (the default order). Columns are user-reorderable; with anything
/// between the two, or either one hidden, a line from the pill would have to
/// run through another column's text, so none is drawn.
pub fn ref_connector_applies(enabled: bool, visible_order: &[LogColumn]) -> bool {
    enabled
        && visible_order
            .windows(2)
            .any(|w| w == [LogColumn::Ref, LogColumn::Graph])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stashes_hide_under_solo_and_the_connector_needs_ref_then_graph() {
        let mut solo = HashSet::new();
        assert!(stash_rows_shown(true, &solo));
        assert!(!stash_rows_shown(false, &solo));
        solo.insert("main".to_string());
        assert!(!stash_rows_shown(true, &solo));
        let order = [LogColumn::Ref, LogColumn::Graph, LogColumn::Message];
        assert!(ref_connector_applies(true, &order));
        assert!(!ref_connector_applies(false, &order));
        let apart = [LogColumn::Ref, LogColumn::Message, LogColumn::Graph];
        assert!(!ref_connector_applies(true, &apart));
    }
}
