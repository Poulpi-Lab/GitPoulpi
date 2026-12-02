//! The Radar's comboboxes: the terminal UI's `Combo` as plain data. A field shows its current choice and a
//! chevron; opened, a list hangs under it (a search line above it when it holds more than `SEARCH_ABOVE`
//! rows), the current choice is marked `✓`, Up and Down move the highlight, Enter picks, Esc and a click
//! away close, typing narrows a searchable list.

/// A list longer than this gets a search line (the terminal's combobox).
pub const SEARCH_ABOVE: usize = 7;

/// What a combobox is for: one of the four header lists, or the snooze durations of the row at `index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Scope,
    View,
    Who,
    Profile,
    Snooze(usize),
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComboRow {
    pub label: String,
    pub value: String,
    /// The choice in force (marked).
    pub current: bool,
    /// Offered but not usable now (an unset folder): drawn disabled, still pickable (it opens its Settings).
    pub greyed: bool,
}

/// What a key did to an open combobox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Handled; stays open.
    Stay,
    /// Handled; closed without a choice.
    Closed,
    /// A row was picked (its value).
    Picked(String),
}

/// An open combobox.
#[derive(Debug, Clone)]
pub struct Combo {
    pub target: Target,
    pub rows: Vec<ComboRow>,
    /// The highlighted row, as an index into `shown()`.
    pub cursor: usize,
    pub filter: String,
}

impl Combo {
    pub fn new(target: Target, rows: Vec<ComboRow>) -> Self {
        let cursor = rows.iter().position(|r| r.current).unwrap_or(0);
        Self {
            target,
            rows,
            cursor,
            filter: String::new(),
        }
    }

    /// Whether the list has a search line.
    pub fn searchable(&self) -> bool {
        self.rows.len() > SEARCH_ABOVE
    }

    /// The rows the search keeps (substring of the label, any case), as indexes into `rows`.
    pub fn shown(&self) -> Vec<usize> {
        let q = self.filter.trim().to_lowercase();
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, r)| q.is_empty() || r.label.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    fn pick_at(&self, shown_ix: usize) -> Outcome {
        match self.shown().get(shown_ix).and_then(|i| self.rows.get(*i)) {
            Some(row) => Outcome::Picked(row.value.clone()),
            None => Outcome::Stay,
        }
    }

    /// A click on the row at `shown_ix`: picks it.
    pub fn click(&self, shown_ix: usize) -> Outcome {
        self.pick_at(shown_ix)
    }

    /// A paste into the search line (one line, control characters dropped). Nothing when the list has
    /// no search line.
    pub fn paste(&mut self, text: &str) {
        if self.searchable() {
            self.filter
                .push_str(&crate::paste::clean(text, crate::paste::Rule::OneLine, 0));
            self.cursor = 0;
        }
    }

    /// A key while the list is open. `typed` is what the key writes (a letter, a space).
    pub fn key(&mut self, key: &str, typed: Option<&str>, ctrl: bool) -> Outcome {
        let n = self.shown().len();
        let last = n.saturating_sub(1);
        match key {
            "escape" | "tab" => return Outcome::Closed,
            "enter" => return self.pick_at(self.cursor),
            "down" => self.cursor = (self.cursor + 1).min(last),
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "n" | "j" if ctrl => self.cursor = (self.cursor + 1).min(last),
            "p" | "k" if ctrl => self.cursor = self.cursor.saturating_sub(1),
            "home" => self.cursor = 0,
            "end" => self.cursor = last,
            "pageup" => self.cursor = self.cursor.saturating_sub(SEARCH_ABOVE),
            "pagedown" => self.cursor = (self.cursor + SEARCH_ABOVE).min(last),
            "backspace" if self.searchable() => {
                self.filter.pop();
                self.cursor = 0;
            }
            "u" if ctrl && self.searchable() => {
                self.filter.clear();
                self.cursor = 0;
            }
            _ if !ctrl && self.searchable() => {
                if let Some(text) = typed.filter(|t| t.chars().all(|c| !c.is_control())) {
                    if !text.is_empty() {
                        self.filter.push_str(text);
                        self.cursor = 0;
                    }
                }
            }
            _ => {}
        }
        Outcome::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> Vec<ComboRow> {
        (0..n)
            .map(|i| ComboRow {
                label: format!("item{i}"),
                value: format!("v{i}"),
                current: i == 1,
                greyed: false,
            })
            .collect()
    }

    #[test]
    fn it_opens_on_the_current_choice_moves_and_picks() {
        let mut c = Combo::new(Target::View, rows(3));
        assert_eq!(c.cursor, 1);
        c.key("down", None, false);
        c.key("down", None, false);
        assert_eq!(c.cursor, 2, "stops at the end");
        assert_eq!(c.key("enter", None, false), Outcome::Picked("v2".into()));
        assert_eq!(c.key("escape", None, false), Outcome::Closed);
    }

    #[test]
    fn a_long_list_is_searchable_and_a_short_one_is_not() {
        let mut long = Combo::new(Target::Scope, rows(20));
        for ch in ["m", "1"] {
            long.key(ch, Some(ch), false);
        }
        assert_eq!(long.shown().len(), 11, "item1, item10..item19");
        assert_eq!(long.key("enter", None, false), Outcome::Picked("v1".into()));
        let mut short = Combo::new(Target::Scope, rows(3));
        short.key("x", Some("x"), false);
        assert_eq!(short.shown().len(), 3, "no search line, keys ignored");
    }
}
