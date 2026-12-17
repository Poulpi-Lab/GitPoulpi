//! Which Log columns are shown and in what order: `ui.log_columns_order` and `ui.log_columns_hidden`,
//! the terminal UI's own keys (names `ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), kept
//! in `desktop.toml` here. The rules are the terminal UI's: unknown names are ignored, a column the order
//! leaves out follows in default order, Message is never hidden, and Changes stays hidden until an order
//! that names it was saved.
//!
//! The Log draws all seven (Changes asks the daemon for the visible commits' statistics, like the terminal
//! UI); the commit column does not draw Changes, so an `Order` serving it leaves `changes_drawn` off.

use std::collections::HashSet;

use gitpoulpi_app::palette::vocab::commit_column::Side;
pub use gitpoulpi_app::palette::vocab::log_table::LogColumn;
use gitpoulpi_i18n::msg;

use crate::prefs::Col;

/// Every column, in the default order.
pub const ALL: [LogColumn; 7] = [
    LogColumn::Ref,
    LogColumn::Graph,
    LogColumn::Message,
    LogColumn::Author,
    LogColumn::Date,
    LogColumn::Changes,
    LogColumn::Sha,
];

/// The stable name written to the settings file.
pub fn name(col: LogColumn) -> &'static str {
    match col {
        LogColumn::Ref => "ref",
        LogColumn::Graph => "graph",
        LogColumn::Message => "message",
        LogColumn::Author => "author",
        LogColumn::Date => "date",
        LogColumn::Changes => "changes",
        LogColumn::Sha => "sha",
    }
}

/// The column a stored name stands for.
pub fn from_name(text: &str) -> Option<LogColumn> {
    ALL.iter().copied().find(|c| name(*c) == text)
}

/// The header text in the current language.
pub fn title(col: LogColumn) -> &'static str {
    match col {
        LogColumn::Ref => msg::log_table::COL_REF,
        LogColumn::Graph => msg::log_table::COL_GRAPH,
        LogColumn::Message => msg::log_table::COL_MESSAGE,
        LogColumn::Author => msg::log_table::COL_AUTHOR,
        LogColumn::Date => msg::log_table::COL_DATE,
        LogColumn::Changes => msg::log_table::COL_CHANGES,
        LogColumn::Sha => msg::log_table::COL_SHA,
    }
    .get()
}

/// The sized column behind `col`: every one but Message (which takes what the others leave) and Changes.
pub fn sized(col: LogColumn) -> Option<Col> {
    match col {
        LogColumn::Ref => Some(Col::Ref),
        LogColumn::Graph => Some(Col::Graph),
        LogColumn::Author => Some(Col::Author),
        LogColumn::Date => Some(Col::Date),
        LogColumn::Sha => Some(Col::Sha),
        LogColumn::Message | LogColumn::Changes => None,
    }
}

/// Whether the commit column draws the column (the Log draws every one, see [`Order::draws`]).
pub fn drawn(col: LogColumn) -> bool {
    col != LogColumn::Changes
}

/// Message is the one column that cannot be hidden.
pub fn hideable(col: LogColumn) -> bool {
    col != LogColumn::Message
}

/// The order and the hidden set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    /// Every column, shown or not, in order.
    pub order: Vec<LogColumn>,
    pub hidden: HashSet<LogColumn>,
    /// The surface draws the Changes column (the Log does, the commit column does not).
    pub changes_drawn: bool,
}

impl Default for Order {
    fn default() -> Self {
        Self::from_lists(&[], &[])
    }
}

impl Order {
    /// Reads the stored name lists.
    pub fn from_lists(order: &[String], hidden: &[String]) -> Self {
        let mut full: Vec<LogColumn> = Vec::new();
        for c in order.iter().filter_map(|n| from_name(n)) {
            if !full.contains(&c) {
                full.push(c);
            }
        }
        for c in ALL {
            if !full.contains(&c) {
                full.push(c);
            }
        }
        let mut hidden: HashSet<LogColumn> = hidden
            .iter()
            .filter_map(|n| from_name(n))
            .filter(|c| hideable(*c))
            .collect();
        // Every save writes the complete order, so one that does not name Changes means it was never decided.
        if !order.iter().any(|n| n == "changes") {
            hidden.insert(LogColumn::Changes);
        }
        Self {
            order: full,
            hidden,
            changes_drawn: false,
        }
    }

    /// The same lists for a surface that draws every column (the Log).
    pub fn drawing_changes(mut self) -> Self {
        self.changes_drawn = true;
        self
    }

    /// Whether this surface draws `col` at all, shown or hidden.
    pub fn draws(&self, col: LogColumn) -> bool {
        self.changes_drawn || drawn(col)
    }

    /// The name lists to store: `(order, hidden)`.
    pub fn names(&self) -> (Vec<String>, Vec<String>) {
        let order = self.order.iter().map(|c| name(*c).to_string()).collect();
        let hidden = ALL
            .iter()
            .filter(|c| self.hidden.contains(c))
            .map(|c| name(*c).to_string())
            .collect();
        (order, hidden)
    }

    /// The columns on screen, left to right.
    pub fn shown(&self) -> Vec<LogColumn> {
        self.order
            .iter()
            .copied()
            .filter(|c| self.draws(*c) && !self.hidden.contains(c))
            .collect()
    }

    /// The sized columns on screen.
    pub fn shown_sized(&self) -> Vec<Col> {
        self.shown().into_iter().filter_map(sized).collect()
    }

    /// The column after (or before) `current` among the shown ones, wrapping; the first one when nothing
    /// is picked or the picked one went away.
    pub fn step_pick(&self, current: Option<LogColumn>, forward: bool) -> Option<LogColumn> {
        let shown = self.shown();
        let n = shown.len();
        if n == 0 {
            return None;
        }
        let Some(i) = current.and_then(|c| shown.iter().position(|v| *v == c)) else {
            return Some(shown[0]);
        };
        Some(
            shown[if forward {
                (i + 1) % n
            } else {
                (i + n - 1) % n
            }],
        )
    }

    /// Swaps `col` with its shown neighbour on `side` (hidden columns keep their places). `false` at the
    /// edge.
    pub fn move_column(&mut self, col: LogColumn, side: Side) -> bool {
        let shown = self.shown();
        let Some(i) = shown.iter().position(|c| *c == col) else {
            return false;
        };
        let other = match side {
            Side::Left => i.checked_sub(1),
            Side::Right => (i + 1 < shown.len()).then_some(i + 1),
        }
        .map(|j| shown[j]);
        let Some(other) = other else {
            return false;
        };
        let (Some(a), Some(b)) = (
            self.order.iter().position(|c| *c == col),
            self.order.iter().position(|c| *c == other),
        ) else {
            return false;
        };
        self.order.swap(a, b);
        true
    }

    /// Moves `col` to the shown slot `slot` (`0..=shown.len()`, before the shown column there; hidden columns
    /// keep their places), like dropping a dragged header. `false` when that is where it already is.
    pub fn drop_column(&mut self, col: LogColumn, slot: usize) -> bool {
        let visible = self.shown();
        let Some(from) = visible.iter().position(|c| *c == col) else {
            return false;
        };
        if slot == from || slot == from + 1 {
            return false;
        }
        let before = visible.get(slot).copied();
        let Some(pos) = self.order.iter().position(|c| *c == col) else {
            return false;
        };
        self.order.remove(pos);
        let at = match before {
            Some(b) => self.order.iter().position(|c| *c == b),
            None => visible
                .iter()
                .rev()
                .find(|c| **c != col)
                .and_then(|last| self.order.iter().position(|c| c == last))
                .map(|i| i + 1),
        }
        .unwrap_or(self.order.len());
        self.order.insert(at, col);
        true
    }

    /// Shows or hides `col` (Message cannot be hidden). `false` when nothing changed.
    pub fn toggle(&mut self, col: LogColumn) -> bool {
        if !hideable(col) {
            return false;
        }
        if !self.hidden.remove(&col) {
            self.hidden.insert(col);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(order: &Order) -> Vec<&'static str> {
        order.shown().into_iter().map(name).collect()
    }

    #[test]
    fn the_default_shows_every_drawn_column_in_order_with_changes_off() {
        let o = Order::default();
        assert_eq!(
            names(&o),
            ["ref", "graph", "message", "author", "date", "sha"]
        );
        assert!(o.hidden.contains(&LogColumn::Changes));
    }

    #[test]
    fn a_stored_order_wins_and_the_rest_follows_in_default_order() {
        let o = Order::from_lists(
            &["date".into(), "bogus".into(), "message".into()],
            &["sha".into(), "message".into()],
        );
        assert_eq!(names(&o), ["date", "message", "ref", "graph", "author"]);
        assert!(!o.hidden.contains(&LogColumn::Message), "never hidden");
    }

    #[test]
    fn a_moved_column_swaps_with_its_shown_neighbour_and_stops_at_the_edge() {
        let mut o = Order::from_lists(&[], &["graph".into()]);
        // Ref, (Graph hidden), Message: Message moves left past the hidden one.
        assert!(o.move_column(LogColumn::Message, Side::Left));
        assert_eq!(names(&o), ["message", "ref", "author", "date", "sha"]);
        assert!(!o.move_column(LogColumn::Message, Side::Left));
        assert!(!o.move_column(LogColumn::Sha, Side::Right));
        assert!(!o.move_column(LogColumn::Graph, Side::Right), "not shown");
    }

    #[test]
    fn dropping_a_header_lands_before_the_slot_and_its_own_place_is_a_no_op() {
        let mut o = Order::default();
        assert!(o.drop_column(LogColumn::Sha, 0));
        assert_eq!(
            names(&o),
            ["sha", "ref", "graph", "message", "author", "date"]
        );
        assert!(!o.drop_column(LogColumn::Sha, 0));
        assert!(!o.drop_column(LogColumn::Sha, 1));
        assert!(o.drop_column(LogColumn::Sha, 6));
        assert_eq!(
            names(&o),
            ["ref", "graph", "message", "author", "date", "sha"]
        );
        // A hidden column in between keeps its place in the full order.
        let mut o = Order::from_lists(&[], &["graph".into()]);
        assert!(o.drop_column(LogColumn::Date, 1));
        assert_eq!(names(&o), ["ref", "date", "message", "author", "sha"]);
    }

    #[test]
    fn picking_steps_through_the_shown_columns_and_wraps() {
        let o = Order::default();
        assert_eq!(o.step_pick(None, true), Some(LogColumn::Ref));
        assert_eq!(
            o.step_pick(Some(LogColumn::Sha), true),
            Some(LogColumn::Ref)
        );
        assert_eq!(
            o.step_pick(Some(LogColumn::Ref), false),
            Some(LogColumn::Sha)
        );
    }

    #[test]
    fn the_lists_round_trip_and_name_every_column() {
        let mut o = Order::default();
        assert!(o.toggle(LogColumn::Date));
        assert!(!o.toggle(LogColumn::Message));
        let (order, hidden) = o.names();
        assert_eq!(order.len(), 7);
        assert_eq!(hidden, ["date", "changes"]);
        assert_eq!(Order::from_lists(&order, &hidden), o);
    }
}
