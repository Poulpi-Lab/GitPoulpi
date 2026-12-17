//! The commit column's parts: how the shared vocabulary's `Part` maps to the Log's columns (the rows are
//! the Log's own), and how the two lists in `desktop.toml` (`ui.commit_column_columns_visible`, `..._order`)
//! become the order and the hidden set the column draws, and back.
//!
//! The terminal UI states the same rules on its own `Part` trait; this is the thin desktop restatement.

use std::collections::HashSet;

use gitpoulpi_app::palette::vocab::commit_column::Part;

use crate::panels::log::order::{self, LogColumn, Order};

/// The Log column a part is drawn as.
pub fn column_of(part: Part) -> LogColumn {
    match part {
        Part::Refs => LogColumn::Ref,
        Part::Graph => LogColumn::Graph,
        Part::Title => LogColumn::Message,
        Part::Author => LogColumn::Author,
        Part::Date => LogColumn::Date,
        Part::Changes => LogColumn::Changes,
        Part::Sha => LogColumn::Sha,
    }
}

/// What the column shows until the user chose: lanes, message, author and date.
fn default_hidden() -> HashSet<LogColumn> {
    [LogColumn::Ref, LogColumn::Changes, LogColumn::Sha]
        .into_iter()
        .collect()
}

/// The order and hidden set the two saved lists stand for (an empty list is the default).
pub fn from_lists(visible: &[String], order_names: &[String]) -> Order {
    // Changes is drawn too (the Log's own cell, its numbers asked of the daemon for the rows on screen).
    let mut o = Order::from_lists(order_names, &[]).drawing_changes();
    o.hidden = if visible.is_empty() {
        default_hidden()
    } else {
        order::ALL
            .into_iter()
            .filter(|c| order::hideable(*c) && !visible.iter().any(|n| n == order::name(*c)))
            .collect()
    };
    o
}

/// The lists to save: `(visible, order)`, each empty while it is the default.
pub fn to_lists(o: &Order) -> (Vec<String>, Vec<String>) {
    let visible = if o.hidden == default_hidden() {
        Vec::new()
    } else {
        order::ALL
            .into_iter()
            .filter(|c| !o.hidden.contains(c))
            .map(|c| order::name(c).to_string())
            .collect()
    };
    let default_order: Vec<LogColumn> = order::ALL.to_vec();
    let names = if o.order == default_order {
        Vec::new()
    } else {
        o.order
            .iter()
            .map(|c| order::name(*c).to_string())
            .collect()
    };
    (visible, names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::palette::vocab::commit_column::Side;

    fn shown(o: &Order) -> Vec<&'static str> {
        o.shown().into_iter().map(order::name).collect()
    }

    #[test]
    fn nothing_saved_shows_lanes_message_author_and_date() {
        let o = from_lists(&[], &[]);
        assert_eq!(shown(&o), ["graph", "message", "author", "date"]);
        assert_eq!(to_lists(&o), (vec![], vec![]));
    }

    #[test]
    fn a_saved_choice_round_trips_and_the_message_stays() {
        let mut o = from_lists(&[], &[]);
        assert!(o.toggle(LogColumn::Sha));
        assert!(o.toggle(LogColumn::Date));
        let (visible, names) = to_lists(&o);
        assert_eq!(visible, ["graph", "message", "author", "sha"]);
        assert_eq!(from_lists(&visible, &names), o);
        let only_sha = from_lists(&["sha".to_string()], &[]);
        assert_eq!(shown(&only_sha), ["message", "sha"]);
    }

    #[test]
    fn a_moved_part_is_saved_in_the_order_list() {
        let mut o = from_lists(&[], &[]);
        assert!(o.move_column(LogColumn::Date, Side::Left));
        let (_, names) = to_lists(&o);
        assert_eq!(names.len(), 7);
        assert_eq!(from_lists(&[], &names), o);
    }

    #[test]
    fn every_part_maps_to_its_own_column() {
        use Part::*;
        let cols: HashSet<LogColumn> = [Refs, Graph, Title, Author, Date, Changes, Sha]
            .into_iter()
            .map(column_of)
            .collect();
        assert_eq!(cols.len(), 7);
    }
}
