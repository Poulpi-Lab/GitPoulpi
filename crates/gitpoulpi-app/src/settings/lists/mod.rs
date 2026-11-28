//! The master-detail pages of Settings as data: Profiles, Open in and the
//! Images editors (more list pages follow the same pattern).
//!
//! A page hands a frontend a [`ListSpec`] (the master list), the detail
//! [`Row`](super::Row)s of the selected item, and applies each [`ListOp`] the
//! list reports through the page's writer. A writer takes the items by value
//! and returns what changed ([`profiles::ProfilesEdit`],
//! [`editors::EditorEdit`]); the frontend then writes the whole array to
//! `config.toml` and keeps its own selection, status line and focus.

pub mod ai_profiles;
pub mod editors;
pub mod profiles;

/// What a row's gutter says about its item.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Mark {
    #[default]
    None,
    /// The page's default entry.
    Default,
    /// The page's active entry.
    Active,
    /// The item is not usable; the reason replaces its `sub` text.
    Problem(String),
}

/// One item of a master list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListItem {
    pub label: String,
    /// Dim text at the row's right edge.
    pub sub: Option<String>,
    pub mark: Mark,
    /// Added in this session and never edited: removing it asks nothing.
    pub pristine: bool,
    /// The group header this item sits under (a header row is painted where
    /// the group changes). Moves never cross groups. `None` everywhere = a
    /// plain list.
    pub group: Option<String>,
    /// Always there: it cannot be removed (the Workflow page's "General").
    pub fixed: bool,
}

impl ListItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }
}

/// How the list's `+ Add` behaves.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AddKind {
    /// `+ Add` adds one blank item.
    #[default]
    Plain,
    /// `+ Add` opens a dropdown of these presets; the pick's index goes in
    /// [`ListOp::Add`].
    Menu(Vec<String>),
}

/// A master list: its title, items and which buttons it offers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListSpec {
    pub title: String,
    pub items: Vec<ListItem>,
    pub add: AddKind,
    /// Offer the Duplicate button and key.
    pub duplicate: bool,
    /// Offer the up/down buttons and drag to reorder.
    pub reorder: bool,
    /// Remove is disabled at or below this many items.
    pub min_len: usize,
}

/// What the page must do to its vector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListOp {
    /// The selection moved.
    Select(usize),
    /// Add an item: `None` for a plain add, else the menu index picked.
    Add(Option<usize>),
    Duplicate(usize),
    /// Remove the item (confirmed already, or pristine).
    Remove(usize),
    /// Move the item at `from` so it ends up at `to`.
    Move {
        from: usize,
        to: usize,
    },
    /// Enter, Right or a double click: focus the detail's first field.
    FocusDetail,
    /// Left: back to the page list.
    Back,
}

/// `stem`, `stem-2`, `stem-3`, ... the first one `taken` does not refuse.
pub fn unique_id(stem: &str, taken: impl Fn(String) -> bool) -> String {
    if !taken(stem.to_string()) {
        return stem.to_string();
    }
    (2..)
        .map(|n| format!("{stem}-{n}"))
        .find(|candidate| !taken(candidate.clone()))
        .expect("the range is unbounded")
}
