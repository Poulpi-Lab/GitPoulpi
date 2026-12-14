//! A right-click popup menu with submenus, driven identically by the
//! mouse and by the keyboard.
//!
//! # Cascading submenus, as on a desktop
//!
//! A submenu opens beside the row that opened it, and the parent stays on
//! screen with that row lit: to its right, or to its left when the terminal
//! has no room there (`ui_kit::flyout_rect`, the "Open with" list's rule). It
//! opens when the pointer rests on the row (`gitpoulpi_app::menu_cascade`'s
//! `HOVER_DELAY`, the desktop's), or at once on a click, `Right` or `Enter`;
//! `Left` or `Esc` closes the deepest one. A pointer resting on another row of
//! the parent closes it after the same delay, and a pointer travelling inside
//! the triangle from where it was to the submenu's near edge changes nothing,
//! so a diagonal move toward the submenu may cross other rows (`cascade`).
//!
//! The levels are one list for the caller: a row index counts the rows of
//! every open level in order ("Row indices" on [`Menu`]), so the hit targets
//! stay one flat list and the mouse and the keyboard still meet in
//! [`Menu::activate`]. A level drawn over its parent (an 80-column terminal
//! with room on neither side) takes the cells it covers out of the parent's
//! row rects, so `find_hit_target`'s first match is always the visible row.
//!
//! # The contract with the caller
//!
//! `Menu` is pure: it holds rows and a selection, answers keys and row
//! activations, and renders itself. It never touches the daemon, the
//! clipboard, or `last_message`. Every outcome the caller must act on
//! comes back as a `MenuOutcome`, so the mouse path and the keyboard path
//! run the *same* `activate`, and cannot drift -- the bug class this
//! module exists to prevent.

use crate::th;
use crate::wide_edge::Clear;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::Frame;

mod cascade;
mod scroll;
pub(crate) use cascade::next_deadline;
#[cfg(test)]
pub(crate) use cascade::painted_levels;

/// Forgets last frame's menu (its bars, its levels); called as a frame
/// starts, the paint records them again.
pub(crate) fn begin_frame() {
    scroll::begin_frame();
    cascade::begin_frame();
}

/// Offers a mouse event to the open menu before anything else sees it: a
/// pointer move feeds the submenus' hover (`cascade`; never taken, the hover
/// highlight still follows it), the wheel and a scrollbar press are taken by
/// a tall level (`scroll`). `true` when the event was taken.
pub(crate) fn on_mouse(mouse: crossterm::event::MouseEvent) -> bool {
    if mouse.kind == crossterm::event::MouseEventKind::Moved {
        cascade::on_move(mouse.column, mouse.row, std::time::Instant::now());
    }
    scroll::on_mouse(mouse)
}

use crate::{anchored_popup, display_width, ClippedRender};

/// The `>` at the end of a row that opens a submenu.
///
/// U+203A rather than the geometric triangles (U+25B8 and friends):
/// they are General Punctuation, text presentation by definition, and
/// present in every monospace font a Windows terminal falls back to (a
/// character chosen for its shape has sheared the Graph column once).
const SUBMENU_MARK: &str = "\u{203A}";

/// A row's text with its leading glyph (the glyph is code, the text a message).
pub(crate) fn glyph_label(glyph: &str, text: impl std::fmt::Display) -> String {
    format!("{glyph} {text}")
}

/// Whether this key press opens a context menu here: this app's own `.`, or
/// one of the two platform-standard aliases, `Shift+F10` and the Menu/Apps
/// key, the three a mouse right-click is equivalent to everywhere a menu
/// exists.
///
/// Every call site widens its `KeyCode::Char('.')` pattern to
/// `KeyCode::Char('.') | KeyCode::Menu | KeyCode::F(10)` and guards it with
/// `is_menu_key(key.code, key.modifiers)`: widening lets `F(10)` reach the
/// guard, and the guard tells a plain F10 apart from `Shift+F10`.
///
/// **`KeyCode::Menu` is close to unreachable on Windows.** crossterm's
/// Windows console backend has no `VK_APPS` arm, so the physical Apps/Menu
/// key produces no event under classic `conhost`. The ANSI/kitty parser
/// decodes it only once the kitty keyboard protocol is negotiated with
/// `PushKeyboardEnhancementFlags`. The arm is kept for terminals where it
/// does arrive (WezTerm and other kitty-protocol terminals). `Shift+F10`
/// works everywhere: crossterm maps `VK_F10` to `KeyCode::F(10)` and reports
/// `Shift` as an ordinary modifier bit.
pub(crate) fn is_menu_key(code: KeyCode, modifiers: KeyModifiers) -> bool {
    matches!(code, KeyCode::Char('.') | KeyCode::Menu)
        || (code == KeyCode::F(10) && modifiers.contains(KeyModifiers::SHIFT))
}

#[cfg(test)]
mod menu_key_tests {
    use super::*;

    #[test]
    fn dot_shift_f10_and_the_menu_key_are_recognized_plain_f10_is_not() {
        assert!(is_menu_key(KeyCode::Char('.'), KeyModifiers::NONE));
        assert!(is_menu_key(KeyCode::F(10), KeyModifiers::SHIFT));
        assert!(is_menu_key(KeyCode::Menu, KeyModifiers::NONE));
        assert!(!is_menu_key(KeyCode::F(10), KeyModifiers::NONE));
        assert!(!is_menu_key(KeyCode::F(9), KeyModifiers::SHIFT));
        assert!(!is_menu_key(KeyCode::Char('x'), KeyModifiers::NONE));
    }
}

/// Tells two menus apart without making equal menus unequal: ids never
/// take part in `==`.
#[derive(Debug, Clone, Copy)]
struct MenuId(u64);

impl MenuId {
    fn next() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

impl PartialEq for MenuId {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for MenuId {}

/// One row of a menu: something to do, a submenu, or a rule
/// between groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Entry<A> {
    Action {
        label: String,
        action: A,
        /// Painted red, and by convention the rows that stop at a confirm
        /// modal. Purely presentational here - the caller decides what
        /// actually confirms.
        destructive: bool,
        /// The registry action this row is the mouse twin of: its
        /// effective binding is drawn right-aligned on the row.
        key: Option<crate::keymap::Action>,
    },
    Submenu {
        label: String,
        items: Vec<Entry<A>>,
    },
    /// A horizontal rule grouping the rows above and below it. It occupies a
    /// screen row (drawn, and the caller registers a rect for it) but can
    /// never be selected or run: `activate` answers `Stay` and the arrows
    /// step over it, since a separator the keyboard can land on is a row that
    /// looks selected and does nothing.
    Separator,
    /// A row that exists but cannot run *here*, grayed out, its label saying
    /// why ("Fast-forward feature to main (diverged, ...)"). Hiding it would
    /// leave the user wondering where the entry went; offering it live would
    /// be a row whose only outcome is an error. Like a separator it can never
    /// be selected or run: the arrows step over it and a click on it is
    /// consumed.
    Disabled {
        label: String,
    },
}

impl<A> Entry<A> {
    pub(crate) fn action(label: impl Into<String>, action: A) -> Self {
        Entry::Action {
            label: label.into(),
            action,
            destructive: false,
            key: None,
        }
    }

    /// Shows `key`'s effective binding at the right of an action row
    /// (nothing when it is unbound; no effect on other rows).
    pub(crate) fn with_key(mut self, action: crate::keymap::Action) -> Self {
        if let Entry::Action { key, .. } = &mut self {
            *key = Some(action);
        }
        self
    }

    pub(crate) fn danger(label: impl Into<String>, action: A) -> Self {
        Entry::Action {
            label: label.into(),
            action,
            destructive: true,
            key: None,
        }
    }

    pub(crate) fn submenu(label: impl Into<String>, items: Vec<Entry<A>>) -> Self {
        Entry::Submenu {
            label: label.into(),
            items,
        }
    }

    /// A grayed-out row whose label says why it cannot run.
    pub(crate) fn disabled(label: impl Into<String>, why: &str) -> Self {
        Entry::Disabled {
            label: format!("{} ({why})", label.into()),
        }
    }

    fn is_selectable(&self) -> bool {
        !matches!(self, Entry::Separator | Entry::Disabled { .. })
    }
}

/// Drops a leading, a trailing or a doubled separator. Menus are built by
/// concatenating optional groups, and an empty group would leave its rule
/// behind; running this once at construction means no builder has to reason
/// about which neighbors happened to be empty.
pub(crate) fn tidy_separators<A>(entries: Vec<Entry<A>>) -> Vec<Entry<A>> {
    let mut out: Vec<Entry<A>> = Vec::with_capacity(entries.len());
    for e in entries {
        if matches!(e, Entry::Separator)
            && (out.is_empty() || matches!(out.last(), Some(Entry::Separator)))
        {
            continue;
        }
        out.push(e);
    }
    while matches!(out.last(), Some(Entry::Separator)) {
        out.pop();
    }
    out
}

/// What the caller must do about a key or a click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MenuOutcome<A> {
    /// Handled entirely inside the menu; it stays open.
    Stay,
    /// Run this, then close the menu.
    Run(A),
    /// Close the menu, having done nothing.
    Close,
    /// Not a menu key - the caller's other handlers should see it.
    NotHandled,
}

/// Where the last painted menu's levels were and which row was activated, so
/// a list opened by that row (the "Open with" programs) can hang beside it
/// like a submenu. The menu closes the moment its action runs; this outlives
/// it.
static PAINTED: std::sync::Mutex<Option<Painted>> = std::sync::Mutex::new(None);

#[derive(Debug, Clone)]
struct Painted {
    /// Each open level's frame and the rows scrolled out of view above its
    /// first drawn one.
    levels: Vec<(Rect, usize)>,
    /// The row last activated: its level and its index in that level.
    row: (usize, usize),
}

/// The menu the last frame painted and the row of it that was activated:
/// `(the rect of that row's level, the screen y of that row)`. `None` before
/// any menu was painted. Read it when the activated row's action runs; it is
/// the parent a flyout list hangs off ([`crate::ui_kit::flyout_rect`]).
pub(crate) fn activated_row() -> Option<(Rect, u16)> {
    let p = PAINTED.lock().ok()?.clone()?;
    let (depth, row) = p.row;
    let &(popup, offset) = p.levels.get(depth).or(p.levels.first())?;
    let y = popup.y + 1 + row.saturating_sub(offset) as u16;
    Some((popup, y.min(popup.bottom().saturating_sub(2))))
}

/// Where the keyboard is: the open submenus and the row it highlights.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Nav {
    /// Which submenus are open, as a path of row indices from the root (each
    /// an index in its own level); empty is the top level alone. A path
    /// rather than an `Option<usize>` means "one level only" is not an
    /// invariant anyone can break by nesting two deep.
    path: Vec<usize>,
    /// The row highlighted for the keyboard in the deepest open level.
    /// Always in range: every mutation clamps.
    selected: usize,
}

/// An open context menu: its rows, where the user is inside them, and
/// where on screen it was opened.
///
/// # Row indices
///
/// Every open level is drawn, the top-level menu first and each submenu
/// beside the row that opened it. A row index (`activate`, `row_label`, the
/// hit targets `render` returns) counts the rows of every open level in that
/// order: with `Reset` (row 2 of three) open, rows 3 and 4 are its `soft` and
/// `hard`. The keyboard works in the deepest level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Menu<A> {
    /// What the menu is about - a short SHA, a ref name. A menu whose
    /// rows all say "here" has to say where "here" is.
    caption: String,
    entries: Vec<Entry<A>>,
    /// The open submenus and the keyboard's row. In a cell because a pointer
    /// resting on a row opens its submenu when the menu paints next
    /// (`cascade`), and `render` takes `&self`.
    nav: std::cell::RefCell<Nav>,
    pub(crate) anchor_col: u16,
    pub(crate) anchor_row: u16,
    /// Longer explanations of grayed-out rows, by the start of their label:
    /// the row itself carries a few words, the status line the rest.
    notes: Vec<(String, String)>,
    /// Whether the frame carries a close cross (`closable`), and where the
    /// last paint put it.
    closable: bool,
    cross: std::cell::Cell<Option<Rect>>,
    /// The rows were swapped for a different number of rows since the last
    /// paint (a late answer added or dropped one): the row a press or Enter
    /// names was counted on the old rows and would run a neighbour. Cleared
    /// by the next paint; until then [`Menu::activate`] does nothing.
    reshaped: std::cell::Cell<bool>,
    /// Which menu this is, for the scroll and hover state (`scroll`,
    /// `cascade`).
    id: MenuId,
}

impl<A: Clone> Menu<A> {
    pub(crate) fn new(
        caption: impl Into<String>,
        entries: Vec<Entry<A>>,
        anchor_col: u16,
        anchor_row: u16,
    ) -> Self {
        let menu = Self {
            caption: caption.into(),
            entries: tidy_separators(entries),
            nav: std::cell::RefCell::new(Nav::default()),
            anchor_col,
            anchor_row,
            notes: Vec::new(),
            closable: false,
            cross: std::cell::Cell::new(None),
            reshaped: std::cell::Cell::new(false),
            id: MenuId::next(),
        };
        let first = menu.edge(false);
        menu.nav.borrow_mut().selected = first;
        menu
    }

    /// Gives the frame the app's close cross (a checklist that stays open
    /// until it is dismissed).
    pub(crate) fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// Where the last paint put the close cross: the click target, which
    /// exists exactly when a cross was drawn.
    pub(crate) fn cross_rect(&self) -> Option<Rect> {
        self.cross.get()
    }

    /// The rows, to carry them over to an open menu (`replace_entries`).
    pub(crate) fn into_entries(self) -> Vec<Entry<A>> {
        self.entries
    }

    fn path(&self) -> Vec<usize> {
        self.nav.borrow().path.clone()
    }

    fn selected_local(&self) -> usize {
        self.nav.borrow().selected
    }

    /// Swaps the rows for `entries` keeping the cursor where it is (clamped):
    /// a checklist redraws its boxes after a click without closing. An open
    /// submenu stays open when the new rows still have it at the same place
    /// under the same label (a row refreshed by a late answer must not shut
    /// the submenu the user just opened).
    pub(crate) fn replace_entries(&mut self, entries: Vec<Entry<A>>) {
        let path = self.path();
        let open: Vec<String> = {
            let mut here = &self.entries;
            let mut labels = Vec::new();
            for &i in &path {
                match here.get(i) {
                    Some(Entry::Submenu { label, items }) => {
                        labels.push(label.clone());
                        here = items;
                    }
                    _ => break,
                }
            }
            labels
        };
        let entries = tidy_separators(entries);
        if entries.len() != self.entries.len() {
            self.reshaped.set(true);
        }
        self.entries = entries;
        let mut here = &self.entries;
        let still_open = path.len() == open.len()
            && path.iter().zip(&open).all(|(&i, want)| match here.get(i) {
                Some(Entry::Submenu { label, items }) if label == want => {
                    here = items;
                    true
                }
                _ => false,
            });
        if !still_open {
            self.nav.get_mut().path.clear();
        }
        let last = self.deepest().len().saturating_sub(1);
        let nav = self.nav.get_mut();
        nav.selected = nav.selected.min(last);
    }

    /// Takes from `fresh` only the rows `slot` names, each into the open
    /// row with the same slot; every other row stays exactly as it was. A
    /// late answer (git's binary verdict) rebuilds an open menu from the
    /// current state, and that state may have grown or lost a row meanwhile
    /// (the LFS submenu once LFS status lands): a plain
    /// [`Menu::replace_entries`] would move every row below it, under a
    /// pointer already aimed at the row the user read.
    pub(crate) fn refresh_rows<K: PartialEq>(
        &mut self,
        fresh: Vec<Entry<A>>,
        slot: impl Fn(&Entry<A>) -> Option<K>,
    ) {
        let mut entries = self.entries.clone();
        for row in &mut entries {
            let Some(key) = slot(row) else { continue };
            if let Some(new) = fresh.iter().find(|f| slot(f).as_ref() == Some(&key)) {
                *row = new.clone();
            }
        }
        self.replace_entries(entries);
    }

    /// Explains the grayed-out rows whose label starts with `label_start`
    /// in full: [`Menu::disabled_note`] hands the text to the status line
    /// when such a row is clicked.
    #[cfg_attr(not(feature = "hosting"), allow(dead_code))]
    pub(crate) fn with_note(
        mut self,
        label_start: impl Into<String>,
        note: impl Into<String>,
    ) -> Self {
        self.notes.push((label_start.into(), note.into()));
        self
    }

    /// The full explanation of grayed-out row `row`, when it has one.
    pub(crate) fn disabled_note(&self, row: usize) -> Option<&str> {
        if !self.row_is_disabled(row) {
            return None;
        }
        let label = self.row_label_raw(row);
        self.notes
            .iter()
            .find(|(start, _)| label.starts_with(start.as_str()))
            .map(|(_, note)| note.as_str())
    }

    /// The entry list of every open level: the root, then each submenu the
    /// path opens.
    fn levels(&self) -> Vec<&[Entry<A>]> {
        let mut out: Vec<&[Entry<A>]> = vec![&self.entries];
        for i in self.path() {
            match out.last().and_then(|l| l.get(i)) {
                Some(Entry::Submenu { items, .. }) => out.push(items),
                // Unreachable by construction: `path` only ever grows on a
                // `Submenu`. Degrading to the levels reached beats
                // panicking in a draw closure.
                _ => break,
            }
        }
        out
    }

    /// The deepest open level: the one the keyboard works in.
    fn deepest(&self) -> &[Entry<A>] {
        self.levels().last().copied().unwrap_or(&[])
    }

    /// The level and the index in it of row `row` (see "Row indices").
    fn locate(&self, row: usize) -> Option<(usize, usize)> {
        let mut rest = row;
        for (depth, level) in self.levels().iter().enumerate() {
            if rest < level.len() {
                return Some((depth, rest));
            }
            rest -= level.len();
        }
        None
    }

    /// The row index of row `local` of level `depth`.
    fn flat(&self, depth: usize, local: usize) -> usize {
        self.levels()
            .iter()
            .take(depth)
            .map(|l| l.len())
            .sum::<usize>()
            + local
    }

    /// Rows on screen, every open level's.
    pub(crate) fn row_count(&self) -> usize {
        self.levels().iter().map(|l| l.len()).sum()
    }

    /// The entry row `row` shows.
    fn entry_at(&self, row: usize) -> Option<&Entry<A>> {
        let (depth, local) = self.locate(row)?;
        self.levels().get(depth)?.get(local)
    }

    /// The text of one screen row, submenu marker and all. A separator
    /// has no text of its own - `render` draws its rule at the row's
    /// full width, which `row_label` cannot know.
    pub(crate) fn row_label(&self, row: usize) -> String {
        crate::terminology::tr(&self.row_label_raw(row)).into_owned()
    }

    /// The action a screen row runs, `None` for separators, grayed rows and
    /// submenus.
    pub(crate) fn row_action(&self, row: usize) -> Option<&A> {
        match self.entry_at(row) {
            Some(Entry::Action { action, .. }) => Some(action),
            _ => None,
        }
    }

    /// The effective key hint of one row, `""` when it has none.
    pub(crate) fn row_hint(&self, row: usize) -> String {
        match self.entry_at(row) {
            Some(Entry::Action { key: Some(a), .. }) => crate::keymap::current().shown(*a),
            _ => String::new(),
        }
    }

    fn row_label_raw(&self, row: usize) -> String {
        match self.entry_at(row) {
            Some(Entry::Action { label, .. } | Entry::Disabled { label }) => label.clone(),
            Some(Entry::Submenu { label, .. }) => format!("{label} {SUBMENU_MARK}"),
            Some(Entry::Separator) | None => String::new(),
        }
    }

    /// Whether the keyboard and the mouse may land on this row: not on a
    /// separator or a grayed-out row.
    #[cfg(test)]
    pub(crate) fn row_is_selectable(&self, row: usize) -> bool {
        self.entry_at(row).is_some_and(Entry::is_selectable)
    }

    /// Steps the keyboard's row by `delta`, wrapping, and keeps stepping
    /// over separators. Gives up after a full lap, so a menu of nothing but
    /// separators cannot spin forever.
    fn step(&mut self, delta: isize) {
        let selectable: Vec<bool> = self.deepest().iter().map(Entry::is_selectable).collect();
        let rows = selectable.len();
        if rows == 0 {
            return;
        }
        let nav = self.nav.get_mut();
        for _ in 0..rows {
            let next = (nav.selected as isize + delta).rem_euclid(rows as isize) as usize;
            nav.selected = next;
            if selectable[next] {
                return;
            }
        }
    }

    /// The first/last selectable row of the deepest level, for Home/End and
    /// for the initial cursor - a menu that opens on its own separator would
    /// be a highlight sitting on a rule.
    fn edge(&self, from_end: bool) -> usize {
        let level = self.deepest();
        let it = 0..level.len();
        let found = if from_end {
            it.rev().find(|&r| level[r].is_selectable())
        } else {
            it.clone().find(|&r| level[r].is_selectable())
        };
        found.unwrap_or(0)
    }

    fn row_is_separator(&self, row: usize) -> bool {
        matches!(self.entry_at(row), Some(Entry::Separator))
    }

    fn row_is_disabled(&self, row: usize) -> bool {
        matches!(self.entry_at(row), Some(Entry::Disabled { .. }))
    }

    fn row_is_destructive(&self, row: usize) -> bool {
        matches!(
            self.entry_at(row),
            Some(Entry::Action {
                destructive: true,
                ..
            })
        )
    }

    /// What the menu is about, on the top-level frame.
    pub(crate) fn title(&self) -> String {
        crate::terminology::tr(&self.caption).into_owned()
    }

    /// The keyboard's row, as a row index (see "Row indices").
    pub(crate) fn selected(&self) -> usize {
        let depth = self.levels().len() - 1;
        self.flat(depth, self.selected_local())
    }

    /// How many levels are open (1: no submenu).
    #[cfg(test)]
    pub(crate) fn levels_open(&self) -> usize {
        self.levels().len()
    }

    /// Opens the submenu of row `local` of level `depth`, closing whatever
    /// was open under `depth`; the keyboard moves to its first row.
    fn open_submenu(&self, depth: usize, local: usize) {
        {
            let mut nav = self.nav.borrow_mut();
            nav.path.truncate(depth);
            nav.path.push(local);
            nav.selected = 0;
        }
        // Start on the first real entry: a submenu opening on a separator
        // would be a highlight sitting on a rule.
        let first = self.edge(false);
        self.nav.borrow_mut().selected = first;
    }

    /// The pointer rested on row `local` of level `depth` (`cascade`):
    /// every level under it closes, and its own submenu opens when it has
    /// one. The keyboard follows the pointer.
    fn rest(&self, depth: usize, local: usize) {
        let levels = self.levels();
        let Some(level) = levels.get(depth).copied() else {
            return;
        };
        match level.get(local) {
            Some(Entry::Submenu { .. }) => self.open_submenu(depth, local),
            Some(entry) => {
                let selectable = entry.is_selectable();
                let mut nav = self.nav.borrow_mut();
                let opener = nav.path.get(depth).copied();
                nav.path.truncate(depth);
                nav.selected = if selectable {
                    local
                } else {
                    opener.unwrap_or(nav.selected.min(level.len().saturating_sub(1)))
                };
            }
            None => {}
        }
    }

    /// Runs the row the *mouse* clicked or the *keyboard* selected. Both
    /// paths land here, which is what keeps them from disagreeing.
    pub(crate) fn activate(&mut self, row: usize) -> MenuOutcome<A> {
        // Rows moved since the frame the pointer (or the cursor) was aimed
        // at: wait for the repaint rather than run the row now at that index.
        if self.reshaped.get() {
            return MenuOutcome::Stay;
        }
        // A click or a key acts now: a pointer resting elsewhere does not.
        cascade::cancel(self.id.0);
        let Some((depth, local)) = self.locate(row) else {
            return MenuOutcome::Stay;
        };
        if let Ok(mut p) = PAINTED.lock() {
            if let Some(p) = p.as_mut() {
                p.row = (depth, local);
            }
        }
        match self.levels()[depth].get(local) {
            Some(Entry::Action { action, .. }) => MenuOutcome::Run(action.clone()),
            Some(Entry::Submenu { .. }) => {
                self.open_submenu(depth, local);
                MenuOutcome::Stay
            }
            // A separator or a grayed-out row: consume the click and leave
            // the menu exactly as it was.
            Some(Entry::Separator | Entry::Disabled { .. }) | None => MenuOutcome::Stay,
        }
    }

    /// Closes the deepest submenu, the keyboard back on the row that opened
    /// it, so `Enter`, `Esc` lands where it started.
    fn go_back(&mut self) {
        let nav = self.nav.get_mut();
        if let Some(came_from) = nav.path.pop() {
            nav.selected = came_from;
        }
    }

    /// Whether the keyboard's row opens a submenu - what `Right` acts on.
    fn selected_is_submenu(&self) -> bool {
        matches!(
            self.deepest().get(self.selected_local()),
            Some(Entry::Submenu { .. })
        )
    }

    /// The whole keyboard model, in one place. It works in the deepest open
    /// level: `Right`/`Enter` open a submenu, `Left`/`Esc` close it.
    ///
    /// `j`/`k` join the arrows because every other list in this UI takes
    /// them. `Home`/`End` clamp rather than wrap (the repository
    /// overlay's rule); the arrows wrap, because a six-row popup is
    /// exactly where wrapping saves keystrokes.
    pub(crate) fn on_key(&mut self, code: KeyCode) -> MenuOutcome<A> {
        cascade::cancel(self.id.0);
        let in_submenu = !self.path().is_empty();
        let back = matches!(
            code,
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Backspace | KeyCode::Esc
        );
        if back {
            return if in_submenu {
                self.go_back();
                MenuOutcome::Stay
            } else {
                MenuOutcome::Close
            };
        }
        if self.deepest().is_empty() {
            // Cannot happen for a menu built with entries, but a caller
            // that hands over an empty list must still be able to escape.
            return MenuOutcome::NotHandled;
        }
        match code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.step(-1);
                MenuOutcome::Stay
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.step(1);
                MenuOutcome::Stay
            }
            KeyCode::Home => {
                self.nav.get_mut().selected = self.edge(false);
                MenuOutcome::Stay
            }
            KeyCode::End => {
                self.nav.get_mut().selected = self.edge(true);
                MenuOutcome::Stay
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let row = self.selected();
                self.activate(row)
            }
            // Right only ever opens: on an action row it would otherwise
            // fire the action, and a stray arrow key must not commit a
            // reset.
            KeyCode::Right | KeyCode::Char('l') if self.selected_is_submenu() => {
                let row = self.selected();
                self.activate(row)
            }
            _ => MenuOutcome::NotHandled,
        }
    }

    /// The width one level's frame needs for its rows `rows` (and, at the
    /// top, its title and close cross).
    fn level_width(&self, depth: usize, rows: std::ops::Range<usize>) -> u16 {
        let rows_width = rows
            .map(|r| {
                let hint = self.row_hint(r);
                let gap = if hint.is_empty() {
                    0
                } else {
                    display_width(&hint) + 2
                };
                (display_width(&self.row_label(r)) + gap) as u16
            })
            .max()
            .unwrap_or(0);
        let title = if depth == 0 {
            display_width(&self.title()) as u16 + if self.closable { 6 } else { 0 }
        } else {
            0
        };
        rows_width.max(title) + 2
    }

    /// Draws the menu and returns one rect per screen row, in order, so the
    /// caller registers hit targets from the same walk that painted the
    /// glyphs (the `log_table` rule: a second walk recomputing the geometry
    /// is how clicks land a cell off).
    ///
    /// Every open level is drawn: the top level where the menu was opened,
    /// each submenu beside the row that opened it (right of the parent, or
    /// left with no room there, `ui_kit::flyout_rect`), that row lit with
    /// the selection. A row's rect leaves out what a deeper level covers.
    ///
    /// `hovered` is the row the mouse is over; it gets the subtler `HOVER_BG`
    /// while the keyboard/click-driven selection keeps the stronger
    /// `SELECTION_BG` and wins when both coincide.
    pub(crate) fn render(&self, frame: &mut Frame, hovered: Option<usize>) -> Vec<Rect> {
        // A pointer that rested on a row opens or closes its submenu now.
        if let Some((depth, local)) = cascade::take_due(self.id.0, std::time::Instant::now()) {
            self.rest(depth, local);
        }
        let nav = self.nav.borrow().clone();
        let lens: Vec<usize> = self.levels().iter().map(|l| l.len()).collect();
        let area = frame.area();
        let mut frames: Vec<(Rect, usize)> = Vec::new();
        let mut rects: Vec<(usize, usize, Rect)> = Vec::new();
        let mut base = 0;
        for (depth, &n) in lens.iter().enumerate() {
            let deepest = depth + 1 == lens.len();
            let width = self.level_width(depth, base..base + n);
            let height = n as u16 + 2;
            let popup = match frames.last() {
                None => anchored_popup(area, self.anchor_col, self.anchor_row, width, height),
                Some(&(parent, offset)) => {
                    // The submenu's first row level with the row that opened
                    // it (that row clamped into its frame when scrolled away).
                    let opener = nav.path[depth - 1];
                    let inner_bottom = parent.bottom().saturating_sub(2).max(parent.y + 1);
                    let y = (parent.y + 1 + opener.saturating_sub(offset) as u16).min(inner_bottom);
                    crate::ui_kit::flyout_rect(parent, y.saturating_sub(1), width, height, area)
                }
            };
            let lit = if deepest {
                nav.selected
            } else {
                nav.path[depth]
            };
            let visible = popup.height.saturating_sub(2) as usize;
            let (offset, bar) =
                scroll::frame(self.id.0, depth, &nav.path[..depth], n, visible, lit, popup);
            let level = Level {
                depth,
                base,
                n,
                popup,
                offset,
                lit,
            };
            self.paint_level(frame, level, hovered);
            if let Some(track) = bar {
                crate::scrollbar::render(frame, track, true, false);
            }
            if depth == 0 {
                self.cross.set(if self.closable {
                    crate::chrome::close_cross::paint(frame.buffer_mut(), popup, false)
                } else {
                    None
                });
            }
            for i in 0..n {
                let rect = if i < offset || i >= offset + visible {
                    Rect::new(0, 0, 0, 0)
                } else {
                    Rect::new(
                        popup.x + 1,
                        popup.y + 1 + (i - offset) as u16,
                        popup.width.saturating_sub(2),
                        1,
                    )
                };
                rects.push((depth, i, rect));
            }
            frames.push((popup, offset));
            base += n;
        }
        // A level drawn over its parent (no room on either side) hides part
        // of the parent's rows: those cells are the submenu's.
        for (depth, _, rect) in rects.iter_mut() {
            for &(over, _) in frames.iter().skip(*depth + 1) {
                *rect = uncovered(*rect, over);
            }
        }
        self.reshaped.set(false);
        if let Ok(mut p) = PAINTED.lock() {
            *p = Some(Painted {
                levels: frames.clone(),
                row: (lens.len() - 1, nav.selected),
            });
        }
        let levels = self.levels();
        cascade::painted(
            self.id.0,
            frames.iter().map(|&(r, _)| r).collect(),
            rects
                .iter()
                .map(|&(depth, row, rect)| cascade::PaintedRow {
                    depth,
                    row,
                    rect,
                    submenu: matches!(levels[depth].get(row), Some(Entry::Submenu { .. })),
                })
                .collect(),
            nav.path.clone(),
        );
        // One rect per row, in row order, so callers can `enumerate()`
        // them into hit targets: a row scrolled out of view gets an empty
        // rect no pointer can be inside.
        rects.into_iter().map(|(_, _, r)| r).collect()
    }

    /// Paints one open level, its row `lit` carrying the selection.
    fn paint_level(&self, frame: &mut Frame, level: Level, hovered: Option<usize>) {
        let Level {
            depth,
            base,
            n,
            popup,
            offset,
            lit,
        } = level;
        frame.render_clipped(Clear, popup);
        let inner_width = popup.width.saturating_sub(2) as usize;
        let lines: Vec<Line> = (0..n)
            .map(|i| {
                let r = base + i;
                if self.row_is_separator(r) {
                    // A rule, drawn to the popup's inner width in the
                    // border's own color so it reads as part of the
                    // frame rather than as a row of text.
                    return Line::from(Span::styled(
                        "\u{2500}".repeat(inner_width),
                        Style::default().fg(th().ui.accent),
                    ));
                }
                let mut label = self.row_label(r);
                let hint = self.row_hint(r);
                if !hint.is_empty() {
                    // Right-aligned: pad between label and hint.
                    let gap = inner_width
                        .saturating_sub(display_width(&label) + display_width(&hint))
                        .max(1);
                    label.push_str(&" ".repeat(gap));
                    label.push_str(&hint);
                }
                // Pad so the selection band spans the whole row rather
                // than stopping at the end of the text -- the repository
                // overlay's rule, and the difference between "selected"
                // reading as a highlight and as a smudge.
                let pad = inner_width.saturating_sub(display_width(&label));
                label.push_str(&" ".repeat(pad));
                if self.row_is_disabled(r) {
                    // Never highlighted: it cannot be selected, and a
                    // hover band would say "clickable".
                    return Line::from(Span::styled(label, Style::default().fg(th().ui.disabled)));
                }
                let mut style = if self.row_is_destructive(r) {
                    Style::default().fg(th().status.danger)
                } else {
                    Style::default().fg(th().ui.text)
                };
                if i == lit {
                    style = style.bg(th().ui.selection);
                } else if Some(r) == hovered {
                    style = style.bg(th().ui.hover);
                }
                Line::from(Span::styled(label, style))
            })
            .collect();
        // A level taller than the screen (the merged ref+commit menu is ~35
        // rows) shows a window of its rows with a scrollbar in the right
        // border: the selection is followed, the wheel and the bar move it.
        let visible = popup.height.saturating_sub(2) as usize;
        let lines: Vec<Line> = lines.into_iter().skip(offset).take(visible).collect();
        let mut block = Block::default()
            .border_type(BorderType::Rounded)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(th().ui.accent))
            .style(Style::default().bg(th().ui.panel));
        if depth == 0 {
            block = block.title(self.title());
        }
        frame.render_clipped(Paragraph::new(lines).block(block), popup);
    }
}

/// One open level as `render` lays it out: rows `base..base + n` of the
/// menu, in `popup`, `offset` rows scrolled away, its row `lit` carrying the
/// selection (the keyboard's row, or the row whose submenu is open).
#[derive(Clone, Copy)]
struct Level {
    depth: usize,
    base: usize,
    n: usize,
    popup: Rect,
    offset: usize,
    lit: usize,
}

/// `rect` (one row) without the cells `over` covers: the larger side left,
/// or nothing when `over` covers it whole.
fn uncovered(rect: Rect, over: Rect) -> Rect {
    if rect.intersection(over).is_empty() {
        return rect;
    }
    let left = over.x.saturating_sub(rect.x);
    let right = rect.right().saturating_sub(over.right());
    if left == 0 && right == 0 {
        Rect::new(0, 0, 0, 0)
    } else if left >= right {
        Rect::new(rect.x, rect.y, left, rect.height)
    } else {
        Rect::new(over.right(), rect.y, right, rect.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum A {
        One,
        Two,
        Soft,
        Hard,
    }

    fn menu() -> Menu<A> {
        Menu::new(
            "a1b2c3d",
            vec![
                Entry::action("One", A::One),
                Entry::action("Two", A::Two),
                Entry::submenu(
                    "Reset",
                    vec![
                        Entry::action("soft", A::Soft),
                        Entry::danger("hard", A::Hard),
                    ],
                ),
            ],
            4,
            6,
        )
    }

    /// A late refresh of the rows keeps the submenu the user opened, and
    /// closes it only when that submenu is gone from the new rows.
    #[test]
    fn replacing_the_rows_keeps_an_open_submenu_that_still_exists() {
        let mut m = menu();
        assert_eq!(m.activate(2), MenuOutcome::Stay);
        assert_eq!(m.levels_open(), 2, "Reset is open");
        m.replace_entries(menu().into_entries());
        assert_eq!(m.levels_open(), 2, "same rows: still open");
        assert_eq!(m.row_label(3), "soft");
        m.replace_entries(vec![Entry::action("One", A::One)]);
        assert_eq!(
            m.levels_open(),
            1,
            "the submenu is gone: back to the top level"
        );
    }

    /// A late answer that adds a row above the one aimed at shifts every row
    /// below it: a press counted on the painted rows must not run the row now
    /// at that index. It does nothing until the new rows are painted.
    #[test]
    fn a_row_added_since_the_last_paint_makes_activation_wait_for_the_repaint() {
        use ratatui::backend::TestBackend;
        let mut m = menu();
        let mut terminal = ratatui::Terminal::new(TestBackend::new(60, 12)).unwrap();
        terminal.draw(|f| drop(m.render(f, None))).unwrap();
        assert_eq!(m.activate(1), MenuOutcome::Run(A::Two));
        m.replace_entries(vec![
            Entry::action("Zero", A::Soft),
            Entry::action("One", A::One),
            Entry::action("Two", A::Two),
            Entry::action("Three", A::Hard),
        ]);
        assert_eq!(m.activate(1), MenuOutcome::Stay, "rows moved, not painted");
        terminal.draw(|f| drop(m.render(f, None))).unwrap();
        assert_eq!(m.activate(1), MenuOutcome::Run(A::One));
    }

    /// A grayed-out row shows its reason, is stepped over by the arrows
    /// and does nothing when clicked - never a row that looks live.
    #[test]
    fn a_disabled_row_is_shown_with_its_reason_but_never_selected_or_run() {
        let mut m = Menu::new(
            "x",
            vec![
                Entry::action("One", A::One),
                Entry::disabled("Two", "not now"),
                Entry::action("Soft", A::Soft),
            ],
            0,
            0,
        );
        assert_eq!(m.row_label(1), "Two (not now)");
        assert!(!m.row_is_selectable(1));
        m.on_key(KeyCode::Down);
        assert_eq!(m.selected(), 2, "Down steps over the disabled row");
        assert_eq!(m.activate(1), MenuOutcome::Stay);
        assert_eq!(m.on_key(KeyCode::Enter), MenuOutcome::Run(A::Soft));
    }

    /// A long reason stays off the row: the row carries a few words and
    /// the status line gets the whole sentence when the row is clicked.
    #[test]
    fn a_grayed_row_keeps_a_short_label_and_hands_its_full_note_to_the_status_line() {
        let m = Menu::new(
            "x",
            vec![
                Entry::action("One", A::One),
                Entry::disabled("Open in Obsidian", "no vault"),
            ],
            0,
            0,
        )
        .with_note(
            "Open in Obsidian",
            "This folder is not inside an Obsidian vault",
        );
        assert_eq!(m.row_label(1), "Open in Obsidian (no vault)");
        assert_eq!(
            m.disabled_note(1),
            Some("This folder is not inside an Obsidian vault")
        );
        assert_eq!(m.disabled_note(0), None, "a live row has no note");
    }

    #[test]
    fn a_tall_menu_scrolls_to_keep_the_selection_visible() {
        use super::scroll::follow;
        assert_eq!(follow(0, 9, 10), 0);
        assert_eq!(follow(0, 10, 10), 1);
        assert_eq!(follow(0, 29, 10), 20);
        assert_eq!(follow(20, 25, 10), 20, "inside the window: it stays");
        assert_eq!(follow(20, 5, 10), 5);
    }

    #[test]
    fn enter_on_an_action_row_runs_it() {
        let mut m = menu();
        assert_eq!(m.on_key(KeyCode::Down), MenuOutcome::Stay);
        assert_eq!(m.on_key(KeyCode::Enter), MenuOutcome::Run(A::Two));
    }

    #[test]
    fn enter_on_a_submenu_row_opens_it_beside_and_esc_comes_back_to_it() {
        let mut m = menu();
        m.on_key(KeyCode::End);
        assert_eq!(m.selected(), 2);
        assert_eq!(m.on_key(KeyCode::Enter), MenuOutcome::Stay);
        // The parent's three rows stay, the submenu's two follow them, and
        // the cursor is on the submenu's first row.
        assert_eq!(m.levels_open(), 2);
        assert_eq!(m.row_count(), 5);
        assert_eq!(m.selected(), 3);
        assert_eq!(m.row_label(2), format!("Reset {SUBMENU_MARK}"));
        assert_eq!(m.row_label(3), "soft");
        assert_eq!(m.title(), "a1b2c3d", "the caption stays the parent's");
        // Down moves inside the submenu.
        m.on_key(KeyCode::Down);
        assert_eq!(m.selected(), 4);
        assert_eq!(m.on_key(KeyCode::Esc), MenuOutcome::Stay);
        assert_eq!(m.levels_open(), 1);
        assert_eq!(m.row_count(), 3);
        assert_eq!(
            m.selected(),
            2,
            "Esc must restore the cursor to the row that opened the submenu"
        );
        // Right opens it again, Left closes it.
        assert_eq!(m.on_key(KeyCode::Right), MenuOutcome::Stay);
        assert_eq!(m.levels_open(), 2);
        assert_eq!(m.on_key(KeyCode::Left), MenuOutcome::Stay);
        assert_eq!(m.levels_open(), 1);
    }

    #[test]
    fn esc_at_the_top_level_closes_but_esc_inside_a_submenu_does_not() {
        let mut m = menu();
        assert_eq!(m.on_key(KeyCode::Esc), MenuOutcome::Close);
        let mut m = menu();
        m.activate(2);
        assert_eq!(m.on_key(KeyCode::Esc), MenuOutcome::Stay);
        assert_eq!(m.on_key(KeyCode::Esc), MenuOutcome::Close);
    }

    /// The parent stays live while a submenu is open: a click on one of its
    /// action rows runs it, a click on the open row keeps the submenu.
    #[test]
    fn the_parent_rows_stay_clickable_while_a_submenu_is_open() {
        let mut m = menu();
        m.activate(2);
        assert_eq!(m.activate(2), MenuOutcome::Stay);
        assert_eq!(m.levels_open(), 2, "the open row keeps its submenu");
        assert_eq!(m.activate(0), MenuOutcome::Run(A::One));
    }

    #[test]
    fn clicking_a_submenu_row_opens_it_rather_than_running_anything() {
        let mut m = menu();
        assert_eq!(m.activate(2), MenuOutcome::Stay);
        assert_eq!(m.activate(4), MenuOutcome::Run(A::Hard));
    }

    /// Two submenus side by side in one level: opening the second closes the
    /// first, and a nested submenu adds a third level.
    #[test]
    fn opening_a_sibling_submenu_closes_the_open_one() {
        let mut m = Menu::new(
            "x",
            vec![
                Entry::submenu("A", vec![Entry::action("a1", A::One)]),
                Entry::submenu(
                    "B",
                    vec![
                        Entry::action("b1", A::Two),
                        Entry::submenu("C", vec![Entry::action("c1", A::Soft)]),
                    ],
                ),
            ],
            0,
            0,
        );
        m.activate(0);
        assert_eq!(m.row_label(2), "a1");
        m.activate(1);
        assert_eq!(m.levels_open(), 2);
        assert_eq!(m.row_label(2), "b1");
        m.activate(3);
        assert_eq!(m.levels_open(), 3);
        assert_eq!(m.activate(4), MenuOutcome::Run(A::Soft));
        // A click on the top level's other submenu closes both.
        m.activate(0);
        assert_eq!(m.levels_open(), 2);
        assert_eq!(m.row_label(2), "a1");
    }

    /// `Right` is an "open" key, never a "run" key: pressing it on an
    /// action row must not commit a reset.
    #[test]
    fn right_opens_a_submenu_and_does_nothing_on_an_action_row() {
        let mut m = menu();
        assert_eq!(m.on_key(KeyCode::Right), MenuOutcome::NotHandled);
        m.on_key(KeyCode::End);
        assert_eq!(m.on_key(KeyCode::Right), MenuOutcome::Stay);
        assert_eq!(m.levels_open(), 2);
    }

    #[test]
    fn the_arrows_wrap_and_home_end_clamp() {
        let mut m = menu();
        m.on_key(KeyCode::Up);
        assert_eq!(m.selected(), 2);
        m.on_key(KeyCode::Down);
        assert_eq!(m.selected(), 0);
        m.on_key(KeyCode::End);
        assert_eq!(m.selected(), 2);
        m.on_key(KeyCode::End);
        assert_eq!(m.selected(), 2);
        m.on_key(KeyCode::Home);
        assert_eq!(m.selected(), 0);
        m.on_key(KeyCode::Home);
        assert_eq!(m.selected(), 0);
    }

    /// `menu()`'s fixture has no separator, so it cannot tell a real
    /// skip-the-separator implementation from one that naively steps by
    /// one row - with only actions and a submenu, every row is
    /// selectable and the two behave identically. A leading/trailing
    /// separator is auto-stripped by `tidy_separators` (that is its own
    /// job, exercised elsewhere), so the only way to keep one in the
    /// fixture is between two actions - which is exactly the row
    /// Up/Down/wrap/Home/End all have to step past.
    #[test]
    fn the_arrows_skip_a_separator_between_two_actions() {
        let mut m: Menu<A> = Menu::new(
            "a1b2c3d",
            vec![
                Entry::action("One", A::One),
                Entry::Separator,
                Entry::action("Two", A::Two),
            ],
            4,
            6,
        );
        assert_eq!(m.selected(), 0, "opens on the first action, not the rule");
        m.on_key(KeyCode::Down);
        assert_eq!(m.selected(), 2, "stepping down must skip the rule at 1");
        m.on_key(KeyCode::Down);
        assert_eq!(
            m.selected(),
            0,
            "wrapping down from the last row must skip the rule and land on the first action"
        );
        m.on_key(KeyCode::Up);
        assert_eq!(
            m.selected(),
            2,
            "wrapping up from the first row must skip the rule and land on the last action"
        );
        m.on_key(KeyCode::Home);
        assert_eq!(m.selected(), 0);
        m.on_key(KeyCode::End);
        assert_eq!(m.selected(), 2);
    }

    #[test]
    fn a_submenu_row_is_marked_and_an_action_row_is_not() {
        let m = menu();
        assert_eq!(m.row_label(0), "One");
        assert_eq!(m.row_label(2), format!("Reset {SUBMENU_MARK}"));
    }

    #[test]
    fn a_key_the_menu_does_not_own_falls_through() {
        let mut m = menu();
        assert_eq!(m.on_key(KeyCode::Char('q')), MenuOutcome::NotHandled);
        assert_eq!(m.on_key(KeyCode::Tab), MenuOutcome::NotHandled);
    }

    /// Paints `m` in a `w` x `h` screen: its row rects and the text.
    fn paint_in(m: &Menu<A>, w: u16, h: u16) -> (Vec<Rect>, Vec<String>) {
        use ratatui::backend::TestBackend;
        let mut terminal = ratatui::Terminal::new(TestBackend::new(w, h)).unwrap();
        crate::scrollbar::begin_frame();
        begin_frame();
        let mut rects = Vec::new();
        terminal.draw(|f| rects = m.render(f, None)).unwrap();
        let buf = terminal.backend().buffer().clone();
        let lines = (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect();
        (rects, lines)
    }

    /// Every row is drawn *and* registered, in the same order, from one
    /// walk: the parent's rows, then the submenu's, drawn beside the row
    /// that opened it, the parent still on screen.
    #[test]
    fn a_submenu_is_drawn_beside_its_row_and_the_parent_stays() {
        let mut m = menu();
        m.activate(2);
        let (rects, lines) = paint_in(&m, 60, 20);
        assert_eq!(rects.len(), m.row_count());
        // The parent hangs below the anchor (4, 6): rows at y 8, 9, 10.
        let parent: Vec<(u16, u16)> = rects[..3].iter().map(|r| (r.x, r.y)).collect();
        assert_eq!(parent, vec![(5, 8), (5, 9), (5, 10)]);
        // The submenu starts right of the parent's frame, its first row
        // level with `Reset`.
        let parent_right = rects[0].right() + 1;
        assert_eq!((rects[3].x, rects[3].y), (parent_right + 1, 10));
        assert_eq!((rects[4].x, rects[4].y), (parent_right + 1, 11));
        assert!(lines[8].contains("One"), "the parent is still drawn");
        assert!(
            lines[10].contains(&format!("Reset {SUBMENU_MARK}")) && lines[10].contains("soft"),
            "the submenu's first row is beside its parent row: {:?}",
            lines[10]
        );
        assert!(lines[11].contains("hard"));
        // Only the top level carries the caption: the submenu's top edge is
        // a plain rule.
        assert_eq!(lines.iter().filter(|l| l.contains("a1b2c3d")).count(), 1);
        let top: String = lines[9]
            .chars()
            .skip(usize::from(rects[3].x))
            .take(usize::from(rects[3].width))
            .collect();
        assert!(top.chars().all(|c| c == '\u{2500}'), "{top:?}");
    }

    /// With no room on the right, the submenu opens on the parent's left.
    #[test]
    fn a_submenu_with_no_room_on_the_right_opens_on_the_left() {
        let mut m = Menu::new(
            "a1b2c3d",
            menu().into_entries(),
            58, // the parent is pushed against the right edge
            2,
        );
        m.activate(2);
        let (rects, lines) = paint_in(&m, 60, 20);
        let parent_x = rects[0].x - 1;
        assert_eq!(rects[0].right() + 1, 60, "the parent ends at the edge");
        assert!(rects[3].right() < parent_x, "{rects:?}");
        assert_eq!(rects[3].y, rects[2].y, "level with its row");
        assert!(lines[rects[3].y as usize].contains("soft"));
    }

    /// With room on neither side the submenu covers part of its parent, and
    /// the parent's row rects give up the covered cells: a press there is
    /// the submenu's.
    #[test]
    fn a_submenu_over_its_parent_takes_the_cells_it_covers() {
        let mut m = Menu::new(
            "x",
            vec![
                Entry::action("One", A::One),
                Entry::submenu("Reset", vec![Entry::action("long child", A::Soft)]),
            ],
            0,
            0,
        );
        m.activate(1);
        let (rects, lines) = paint_in(&m, 14, 10);
        let child = rects[2];
        // The parent's frame is 9 wide from column 0: the submenu's frame
        // starts inside it.
        assert!(
            child.x - 1 < 8,
            "the submenu is drawn over the parent: {rects:?}"
        );
        let child_frame = Rect::new(child.x - 1, child.y - 1, child.width + 2, 3);
        for parent in &rects[..2] {
            assert!(
                parent.intersection(child_frame).is_empty(),
                "a parent row still claims a cell under the submenu: {rects:?}"
            );
            assert!(parent.width > 0, "the uncovered cells stay clickable");
        }
        assert!(lines[child.y as usize].contains("long child"));
    }

    /// A pointer resting on a submenu row opens it when the menu paints next;
    /// resting on another row closes it. (The PTY tests drive the same with
    /// real motion reports, `pty_menu_cascade.rs`.)
    #[test]
    fn a_resting_pointer_opens_and_closes_a_submenu() {
        use gitpoulpi_app::menu_cascade::HOVER_DELAY;
        use std::time::Instant;
        let m = menu();
        let (rects, _) = paint_in(&m, 60, 20);
        let rested = Instant::now() - HOVER_DELAY * 2;
        let reset = rects[2];
        cascade::on_move(reset.x + 2, reset.y, rested);
        assert_eq!(m.levels_open(), 1, "nothing before the next paint");
        let (rects, lines) = paint_in(&m, 60, 20);
        assert_eq!(m.levels_open(), 2, "the rested row opened its submenu");
        assert!(lines[rects[3].y as usize].contains("soft"));
        // Moved before the delay: nothing changes.
        let one = rects[0];
        cascade::on_move(one.x + 2, one.y, Instant::now());
        paint_in(&m, 60, 20);
        assert_eq!(m.levels_open(), 2, "not rested yet");
        // Out of the menu (that forgets the row), then rested on `One`: the
        // submenu closes.
        cascade::on_move(0, 0, rested);
        cascade::on_move(one.x + 2, one.y, rested);
        let (_, lines) = paint_in(&m, 60, 20);
        assert_eq!(m.levels_open(), 1);
        assert!(!lines.iter().any(|l| l.contains("soft")));
    }

    fn hinted() -> Menu<A> {
        Menu::new(
            "x",
            vec![
                Entry::action("Pull", A::One).with_key(crate::keymap::Action::GitPull),
                Entry::action("Plain", A::Two),
                Entry::action("Unbound", A::Soft).with_key(crate::keymap::Action::GitPush),
            ],
            0,
            0,
        )
    }

    fn drawn(m: &Menu<A>) -> Vec<String> {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
        terminal.draw(|f| drop(m.render(f, None))).unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    /// A row that is the mouse twin of a registry action shows the
    /// effective binding at its right edge; rows without a twin do not.
    #[test]
    fn a_closable_menu_paints_a_cross_on_its_frame_and_hands_back_its_rect() {
        use ratatui::backend::TestBackend;
        let mut terminal = ratatui::Terminal::new(TestBackend::new(60, 12)).unwrap();
        let plain = menu();
        terminal
            .draw(|f| {
                plain.render(f, None);
            })
            .unwrap();
        assert!(plain.cross_rect().is_none());
        let closable = menu().closable();
        terminal
            .draw(|f| {
                closable.render(f, None);
            })
            .unwrap();
        let cross = closable.cross_rect().expect("a cross rect");
        let buf = terminal.backend().buffer().clone();
        let at: String = (cross.x..cross.x + cross.width)
            .map(|x| buf[(x, cross.y)].symbol().to_string())
            .collect();
        assert!(at.contains('\u{2715}'), "{at:?}");
    }

    #[test]
    fn a_row_shows_the_effective_binding_of_its_action_right_aligned() {
        let m = hinted();
        assert_eq!(m.row_hint(0), "Ctrl+G p");
        assert_eq!(m.row_hint(1), "");
        let rows = drawn(&m);
        let pull = rows.iter().find(|r| r.contains("Pull")).expect("row");
        let plain = rows.iter().find(|r| r.contains("Plain")).expect("row");
        assert!(pull.contains("Ctrl+G p"), "{pull}");
        assert!(!plain.contains("Ctrl"), "{plain}");
        // Right-aligned: the hint ends where the border begins.
        assert!(pull.trim_end().ends_with("Ctrl+G p\u{2502}"), "{pull:?}");
    }

    /// Rebinding the action changes the hint; unbinding drops it.
    #[test]
    fn the_hint_follows_a_rebinding_and_disappears_when_unbound() {
        let km = crate::keymap::test_keymap(&[
            ("git_prefix", "pull", &["z"]),
            ("git_prefix", "push", &[]),
        ]);
        crate::keymap::with_test_keymap(km, || {
            let m = hinted();
            assert_eq!(m.row_hint(0), "Ctrl+G z");
            assert_eq!(m.row_hint(2), "");
            let rows = drawn(&m);
            assert!(rows
                .iter()
                .any(|r| r.contains("Pull") && r.contains("Ctrl+G z")));
            assert!(!rows.iter().any(|r| r.contains("Ctrl+G p")));
        });
    }

    /// The real menus tag their rows: the ref menu's Push carries Push's
    /// binding, the file menu's Stage carries Stage's.
    #[test]
    fn the_shipped_menus_tag_their_key_twins() {
        use crate::log_menu::MenuContext;
        use crate::ref_menu::ref_menu_entries;
        use crate::refs_sidebar::SidebarSection;
        let entries = ref_menu_entries(
            SidebarSection::Local,
            "feature",
            &MenuContext::default(),
            false,
            false,
            false,
        );
        let keyed: Vec<_> = entries
            .iter()
            .filter_map(|e| match e {
                Entry::Action { key: Some(k), .. } => Some(*k),
                _ => None,
            })
            .collect();
        assert!(keyed.contains(&crate::keymap::Action::GitPush), "{keyed:?}");
        assert!(
            keyed.contains(&crate::keymap::Action::RefsSolo),
            "{keyed:?}"
        );
    }

    /// 30 rows `r00`..`r29` in a 60x12 screen: 10 fit.
    fn tall() -> Menu<A> {
        Menu::new(
            "tall",
            (0..30)
                .map(|i| Entry::action(format!("r{i:02}"), A::One))
                .collect(),
            0,
            0,
        )
    }

    fn paint(m: &Menu<A>) -> ratatui::buffer::Buffer {
        use ratatui::backend::TestBackend;
        let mut terminal = ratatui::Terminal::new(TestBackend::new(60, 12)).unwrap();
        crate::scrollbar::begin_frame();
        begin_frame();
        terminal.draw(|f| drop(m.render(f, None))).unwrap();
        terminal.backend().buffer().clone()
    }

    fn mouse(
        kind: crossterm::event::MouseEventKind,
        col: u16,
        row: u16,
    ) -> crossterm::event::MouseEvent {
        crossterm::event::MouseEvent {
            kind,
            column: col,
            row,
            modifiers: KeyModifiers::NONE,
        }
    }

    fn text_of(buf: &ratatui::buffer::Buffer) -> String {
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_menu_taller_than_the_screen_draws_a_bar_and_one_that_fits_does_not() {
        let m = tall();
        let buf = paint(&m);
        let track = scroll::track().expect("a bar");
        assert_eq!(buf[(track.rect.x, track.rect.y)].symbol(), "\u{2191}");
        assert_eq!(
            buf[(track.rect.x, track.rect.bottom() - 1)].symbol(),
            "\u{2193}"
        );
        paint(&menu());
        assert!(scroll::track().is_none(), "a menu that fits has no bar");
    }

    #[test]
    fn the_bar_drags_the_wheel_scrolls_and_the_selection_is_followed() {
        use crossterm::event::{MouseButton, MouseEventKind};
        let mut m = tall();
        paint(&m);
        let track = scroll::track().unwrap();
        let x = track.rect.x;
        // The thumb dragged past the bottom: the window is at the end and the
        // selection did not move.
        let down = track.rect.y + track.thumb_start;
        assert!(on_mouse(mouse(
            MouseEventKind::Down(MouseButton::Left),
            x,
            down
        )));
        assert!(on_mouse(mouse(
            MouseEventKind::Drag(MouseButton::Left),
            x,
            track.rect.bottom() + 2
        )));
        assert!(on_mouse(mouse(
            MouseEventKind::Up(MouseButton::Left),
            x,
            track.rect.bottom() + 2
        )));
        let buf = paint(&m);
        assert_eq!(scroll::top(), 20);
        assert!(text_of(&buf).contains("r29"));
        assert_eq!(m.selected(), 0);
        // The wheel over the popup scrolls it back; off the popup it is not ours.
        assert!(on_mouse(mouse(MouseEventKind::ScrollUp, 5, 5)));
        assert_eq!(scroll::top(), 17);
        assert!(!on_mouse(mouse(MouseEventKind::ScrollUp, 59, 11)));
        // A key moves the selection and the window comes to it.
        paint(&m);
        for _ in 0..3 {
            m.on_key(KeyCode::Up);
        }
        assert_eq!(m.selected(), 27);
        let buf = paint(&m);
        assert!(text_of(&buf).contains("r27"), "{}", text_of(&buf));
        m.on_key(KeyCode::Home);
        paint(&m);
        assert_eq!(scroll::top(), 0);
    }

    #[test]
    fn a_closed_menu_takes_no_click() {
        use crossterm::event::{MouseButton, MouseEventKind};
        let m = tall();
        paint(&m);
        let track = scroll::track().unwrap();
        // The next frame paints no menu: the registry is empty.
        begin_frame();
        assert!(!on_mouse(mouse(
            MouseEventKind::Down(MouseButton::Left),
            track.rect.x,
            track.rect.y + 2
        )));
    }
}
