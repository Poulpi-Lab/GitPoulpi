//! The commit column: its states, parts and commands.
//!
//! Pure vocabulary: it names no terminal type, so a frontend other than the
//! terminal can share it. The module that owns the feature re-exports it.

/// What the one column left of a file's view shows: nothing (a strip brings
/// it back), the commits of that one file (the File History's list), or the
/// Log's commits with its graph. The bar's `File | All` selector, the cross,
/// the strip, `Alt+C` and the palette rows all move between these three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColumnState {
    Off,
    File,
    Graph,
}

/// A part of a Graph row: the refs, the lanes, the title (the message), the
/// author, the date, the changes and the short hash: the Log's seven
/// columns. Each has a width of its own the user can drag; the title takes
/// what the others leave until it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Refs,
    Graph,
    Title,
    Author,
    Date,
    Changes,
    Sha,
}

/// How many parts a row can have (`Part::ORDER.len()`).
pub const PARTS: usize = 7;

impl Part {
    /// Every part, in the order a row shows them.
    pub const ORDER: [Part; PARTS] = [
        Part::Refs,
        Part::Graph,
        Part::Title,
        Part::Author,
        Part::Date,
        Part::Changes,
        Part::Sha,
    ];

    /// Its slot in the saved widths and in the shown flags.
    pub fn slot(self) -> usize {
        match self {
            Part::Graph => 0,
            Part::Author => 1,
            Part::Date => 2,
            Part::Refs => 3,
            Part::Title => 4,
            Part::Changes => 5,
            Part::Sha => 6,
        }
    }

    /// The part the keyboard sizes after this one, among the shown ones.
    pub fn next_sized(self, shown: [bool; PARTS]) -> Part {
        let at = Part::ORDER.iter().position(|p| *p == self).unwrap_or(0);
        (1..=Part::ORDER.len())
            .map(|i| Part::ORDER[(at + i) % Part::ORDER.len()])
            .find(|p| shown[p.slot()])
            .unwrap_or(self)
    }

    /// The Log column this part mirrors: its name in the saved list of
    /// shown parts (`LogColumn::config_name`) and its header word.
    pub fn log_column(self) -> super::log_table::LogColumn {
        use super::log_table::LogColumn;
        match self {
            Part::Refs => LogColumn::Ref,
            Part::Graph => LogColumn::Graph,
            Part::Title => LogColumn::Message,
            Part::Author => LogColumn::Author,
            Part::Date => LogColumn::Date,
            Part::Changes => LogColumn::Changes,
            Part::Sha => LogColumn::Sha,
        }
    }

    /// The stable name saved in the lists of shown / ordered parts: the
    /// Log column's `config.toml` name.
    pub fn config_name(self) -> &'static str {
        match self {
            Part::Refs => "ref",
            Part::Graph => "graph",
            Part::Title => "message",
            Part::Author => "author",
            Part::Date => "date",
            Part::Changes => "changes",
            Part::Sha => "sha",
        }
    }

    /// The part a saved column name stands for.
    pub fn from_name(name: &str) -> Option<Part> {
        Part::ORDER
            .iter()
            .copied()
            .find(|p| p.config_name() == name)
    }

    /// Whether the menu may hide it: the message never goes, as in the Log.
    pub fn hideable(self) -> bool {
        self != Part::Title
    }
}

/// The way a part moves in the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

/// The palette's commands on the column. Each is the keyboard twin of a
/// mouse action: the cross and the strip (Toggle), a click on a segment of the
/// bar's selector (Set; on the selected one, off), a click on a row
/// (Focus, then the arrows), a drag of the splitter (Widen / Narrow), the
/// wheel and a drag of a header boundary (the scroll and part commands).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColumnCmd {
    Toggle,
    Set(ColumnState),
    Focus,
    Widen,
    Narrow,
    ScrollLeft,
    ScrollRight,
    /// The next part the keyboard sizes (among the shown ones).
    NextPart,
    /// Moves the part the keyboard sizes one place left or right among the
    /// shown ones (the twin of dragging its header).
    MovePart(Side),
    PartWider,
    PartNarrower,
    /// Every part back to its automatic width.
    ResetWidths,
    /// Fits the part the keyboard sizes to its content (the twin of
    /// double-clicking its boundary).
    Fit,
    /// Fits every shown part to its content.
    FitAll,
    /// Shows or hides one part of the rows (the header menu's twin).
    ToggleShown(Part),
    /// The header's right-click menu: which parts are shown.
    ColumnsMenu,
    /// The context menu of the selected commit.
    Menu,
    /// One of the menu's rows on the selected commit.
    Show(super::log_menu::ColumnOp),
}

impl ColumnState {
    pub fn label(self) -> &'static str {
        match self {
            ColumnState::Off => gitpoulpi_i18n::msg::commit_column::STATE_OFF.get(),
            ColumnState::File => gitpoulpi_i18n::msg::commit_column::STATE_FILE.get(),
            ColumnState::Graph => gitpoulpi_i18n::msg::commit_column::STATE_GRAPH.get(),
        }
    }
}
