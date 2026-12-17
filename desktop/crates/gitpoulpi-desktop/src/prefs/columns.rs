//! Log column widths: what the user prefers, and what the layout makes of it in the room there is.
//!
//! The preference is never rewritten by layout. [`resolve`] derives the widths actually drawn from it
//! each time the pane's width is known, and the user's choice comes back as soon as there is room
//! again. The rule is the terminal UI's (`log_table/columns.rs`), one of its cells being [`CELL`]
//! pixels: Message first reserves a share of the pane, every other column starts at its floor, and
//! when the floors no longer fit whole columns are given up in the terminal UI's order (Changes, Ref,
//! Date, Graph, Author, SHA) rather than squeezing every one unreadable. The survivors then grow back
//! towards their preferred widths in the terminal UI's order (SHA, Date, Changes, Ref, Graph, Author)
//! and Message takes the rest. A column given up is not hidden: it is drawn at zero width for this pane
//! width and comes back once there is room.

use gitpoulpi_config::{DesktopColumn, DesktopColumnWidths};

/// The user's preferred width of each fixed column, in logical pixels. Message takes whatever the others
/// leave, except in the `scroll` layout once it was sized there (`message_w`, `0` until then).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnWidths {
    pub ref_w: f32,
    pub graph_w: f32,
    pub author_w: f32,
    pub date_w: f32,
    pub sha_w: f32,
    /// Message's width in the `scroll` layout, `0` while automatic.
    pub message_w: f32,
}

impl Default for ColumnWidths {
    fn default() -> Self {
        DesktopColumnWidths::default().into()
    }
}

/// The stored widths (whole logical pixels, `desktop.toml`) as the layout works with them.
impl From<DesktopColumnWidths> for ColumnWidths {
    fn from(w: DesktopColumnWidths) -> Self {
        Self {
            ref_w: w.ref_w as f32,
            graph_w: w.graph_w as f32,
            author_w: w.author_w as f32,
            date_w: w.date_w as f32,
            sha_w: w.sha_w as f32,
            message_w: DesktopColumnWidths::clamp_message(w.message_w) as f32,
        }
    }
}

/// The widths to store: rounded to whole pixels and kept inside each column's limits.
impl From<ColumnWidths> for DesktopColumnWidths {
    fn from(w: ColumnWidths) -> Self {
        let mut out = DesktopColumnWidths::default();
        for col in Col::ALL {
            let px = w.get(col);
            let px = if px.is_finite() {
                px.round().max(0.0) as u32
            } else {
                0
            };
            out.set(col.shared(), px);
        }
        out.message_w = if w.message_w.is_finite() {
            DesktopColumnWidths::clamp_message(w.message_w.round().max(0.0) as u32)
        } else {
            0
        };
        out
    }
}

/// A fixed column of the Log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Col {
    Ref,
    Graph,
    Author,
    Date,
    Sha,
}

impl Col {
    pub const ALL: [Col; 5] = [Col::Ref, Col::Graph, Col::Author, Col::Date, Col::Sha];

    fn ix(self) -> usize {
        self as usize
    }

    /// The shared schema's name for this column (its limits live there).
    pub const fn shared(self) -> DesktopColumn {
        match self {
            Col::Ref => DesktopColumn::Ref,
            Col::Graph => DesktopColumn::Graph,
            Col::Author => DesktopColumn::Author,
            Col::Date => DesktopColumn::Date,
            Col::Sha => DesktopColumn::Sha,
        }
    }

    /// Smallest width the column can be dragged to; also the floor of narrow layouts.
    pub const fn min(self) -> f32 {
        self.shared().min() as f32
    }

    /// Largest width a drag or an auto-fit may give the column.
    pub const fn max(self) -> f32 {
        self.shared().max() as f32
    }
}

/// One terminal cell in logical pixels. A terminal cell is about 9 pixels at the same window width; the
/// desktop's Log pane is a little wider than the terminal UI's and its text a little wider per letter,
/// so 10 gives up the same columns as the terminal UI at the same window width (Ref goes at 1000 x 700,
/// the graph stays).
pub const CELL: f32 = 10.0;
/// The least Message is reserved (the terminal UI's 8-cell `min_width`).
pub const MESSAGE_FLOOR: f32 = 8.0 * CELL;
/// The most Message is reserved before the other columns grow (the terminal UI's 16 cells): it gets
/// more from what they leave at every usual width.
pub const MESSAGE_MIN: f32 = 16.0 * CELL;
/// The Changes column's floor (the terminal UI's 6 cells).
pub const CHANGES_FLOOR: f32 = 6.0 * CELL;
/// A text cell's two `px_2` paddings at 100 % (`panels::log::cell_text::CELL_PAD_REMS` on both sides).
pub const CELL_PADDING: f32 = 16.0;
/// The width of the ellipsis a cut cell ends with, at 100 %.
pub const ELLIPSIS_ROOM: f32 = 16.0;

/// What Message is reserved in a pane `available` wide (the terminal UI's `message_reservation`: 45 %,
/// between 8 and 16 cells), less the padding and ellipsis room the Author floor keeps ([`Col::floor`]): the floors and the
/// reservation add up as the terminal UI's, so columns are given up at the same widths and the Graph keeps
/// what it had.
pub fn message_reservation(available: f32) -> f32 {
    ((available * 0.45).clamp(MESSAGE_FLOOR, MESSAGE_MIN) - CELL_PADDING - ELLIPSIS_ROOM)
        .max(MESSAGE_FLOOR)
}

/// A column the automatic layout sizes: one of the five, or Changes (the Log's, fixed width).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Changes,
    Fixed(Col),
}

/// The order columns are given up in when the floors do not fit (the terminal UI's `SACRIFICE_ORDER`).
const SACRIFICE_ORDER: [Slot; 6] = [
    Slot::Changes,
    Slot::Fixed(Col::Ref),
    Slot::Fixed(Col::Date),
    Slot::Fixed(Col::Graph),
    Slot::Fixed(Col::Author),
    Slot::Fixed(Col::Sha),
];

/// The order the survivors grow from their floors to their preferred widths (the terminal UI's).
const GROWTH_ORDER: [Slot; 6] = [
    Slot::Fixed(Col::Sha),
    Slot::Fixed(Col::Date),
    Slot::Changes,
    Slot::Fixed(Col::Ref),
    Slot::Fixed(Col::Graph),
    Slot::Fixed(Col::Author),
];

impl Col {
    /// The floor of the automatic layout: the terminal UI's `min_width` in cells. The Author column also
    /// keeps its cell's padding ([`CELL_PADDING`]) and the room of the ellipsis a cut name ends with
    /// ([`ELLIPSIS_ROOM`]): a terminal cell has neither, so its cells show 4 letters of the name ("Dana"),
    /// where 40 px less the padding showed only an ellipsis and 40 px plus it "Da...".
    pub const fn floor(self) -> f32 {
        let cells = match self {
            Col::Ref | Col::Date => 10.0,
            Col::Graph | Col::Author | Col::Sha => 4.0,
        };
        match self {
            Col::Author => cells * CELL + CELL_PADDING + ELLIPSIS_ROOM,
            _ => cells * CELL,
        }
    }
}

impl ColumnWidths {
    fn to_array(self) -> [f32; 5] {
        [
            self.ref_w,
            self.graph_w,
            self.author_w,
            self.date_w,
            self.sha_w,
        ]
    }

    pub fn get(&self, col: Col) -> f32 {
        self.to_array()[col.ix()]
    }

    /// Sets one preference, kept inside the column's own limits.
    pub fn set(&mut self, col: Col, width: f32) {
        let w = clamp_pref(col, width);
        match col {
            Col::Ref => self.ref_w = w,
            Col::Graph => self.graph_w = w,
            Col::Author => self.author_w = w,
            Col::Date => self.date_w = w,
            Col::Sha => self.sha_w = w,
        }
    }

    /// A copy with every preference inside its column's limits (what a hand-edited file may break).
    pub fn sanitized(self) -> Self {
        let mut out = self;
        for col in Col::ALL {
            out.set(col, self.get(col));
        }
        out.set_message(self.message_w);
        out
    }

    /// Sizes Message for the `scroll` layout, kept inside its limits (`0` makes it automatic again).
    pub fn set_message(&mut self, width: f32) {
        self.message_w = if width.is_finite() && width > 0.0 {
            width.clamp(
                DesktopColumnWidths::MESSAGE_MIN as f32,
                DesktopColumnWidths::MESSAGE_MAX as f32,
            )
        } else {
            0.0
        };
    }
}

fn clamp_pref(col: Col, width: f32) -> f32 {
    if width.is_finite() {
        width.clamp(col.min(), col.max())
    } else {
        ColumnWidths::default().get(col)
    }
}

/// The widths drawn for one pane width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnLayout {
    pub ref_w: f32,
    pub graph_w: f32,
    pub author_w: f32,
    pub date_w: f32,
    pub sha_w: f32,
    pub message_w: f32,
}

impl ColumnLayout {
    pub fn get(&self, col: Col) -> f32 {
        match col {
            Col::Ref => self.ref_w,
            Col::Graph => self.graph_w,
            Col::Author => self.author_w,
            Col::Date => self.date_w,
            Col::Sha => self.sha_w,
        }
    }

    /// Sets one sized column's width (as drawn: no clamping, unlike the preferences).
    pub fn set(&mut self, col: Col, width: f32) {
        match col {
            Col::Ref => self.ref_w = width,
            Col::Graph => self.graph_w = width,
            Col::Author => self.author_w = width,
            Col::Date => self.date_w = width,
            Col::Sha => self.sha_w = width,
        }
    }

    /// Every width times `f` (the window's zoom): the preferences are widths at 100 %.
    pub fn scaled(self, f: f32) -> Self {
        Self {
            ref_w: self.ref_w * f,
            graph_w: self.graph_w * f,
            author_w: self.author_w * f,
            date_w: self.date_w * f,
            sha_w: self.sha_w * f,
            message_w: self.message_w * f,
        }
    }

    #[cfg(test)]
    fn fixed_total(&self) -> f32 {
        self.ref_w + self.graph_w + self.author_w + self.date_w + self.sha_w
    }
}

/// Resolves `prefs` for a pane `available` pixels wide.
pub fn resolve(prefs: &ColumnWidths, available: f32) -> ColumnLayout {
    resolve_shown(prefs, available, &Col::ALL)
}

/// The `scroll` layout: every shown column keeps its preferred width, Message its own once sized there, else
/// what is left but never less than [`SCROLL_MESSAGE_MIN`], and what does not fit scrolls. Returns the
/// widths and the width of the whole row.
pub fn scroll_layout(prefs: &ColumnWidths, available: f32, show: &[Col]) -> (ColumnLayout, f32) {
    let prefs = prefs.sanitized();
    let mut w = prefs.to_array();
    for c in Col::ALL {
        if !show.contains(&c) {
            w[c.ix()] = 0.0;
        }
    }
    let fixed: f32 = w.iter().sum();
    let message_w = if prefs.message_w > 0.0 {
        prefs.message_w
    } else {
        (available.max(0.0) - fixed).max(SCROLL_MESSAGE_MIN)
    };
    let layout = ColumnLayout {
        ref_w: w[0],
        graph_w: w[1],
        author_w: w[2],
        date_w: w[3],
        sha_w: w[4],
        message_w,
    };
    (layout, fixed + message_w)
}

/// Message keeps at least this much in the `scroll` layout.
pub const SCROLL_MESSAGE_MIN: f32 = 320.0;

/// [`resolve`] for the columns in `show` only: a hidden column takes no room.
pub fn resolve_shown(prefs: &ColumnWidths, available: f32, show: &[Col]) -> ColumnLayout {
    resolve_fit(prefs, available, show, None).0
}

/// [`resolve_shown`] with the Log's Changes column, `changes` wide when shown: it is the first given
/// up. Returns the widths and the width Changes is drawn at (zero when given up or not shown).
pub fn resolve_fit(
    prefs: &ColumnWidths,
    available: f32,
    show: &[Col],
    changes: Option<f32>,
) -> (ColumnLayout, f32) {
    let prefs = prefs.sanitized();
    let available = if available.is_finite() {
        available.max(0.0)
    } else {
        0.0
    };
    let want = |s: Slot| match s {
        Slot::Changes => changes.unwrap_or(0.0).max(0.0),
        Slot::Fixed(c) => prefs.get(c),
    };
    let floor = |s: Slot| match s {
        Slot::Changes => CHANGES_FLOOR.min(want(s)),
        Slot::Fixed(c) => c.floor().min(want(s)),
    };
    let mut live: Vec<Slot> = SACRIFICE_ORDER
        .into_iter()
        .filter(|s| match s {
            Slot::Changes => changes.is_some(),
            Slot::Fixed(c) => show.contains(c),
        })
        .collect();
    let floors = |live: &[Slot]| -> f32 { live.iter().map(|s| floor(*s)).sum() };
    let reserved = message_reservation(available);
    while !live.is_empty() && floors(&live) + reserved > available {
        live.remove(0);
    }
    let mut w = [0.0f32; 5];
    let mut changes_w = 0.0;
    let mut spare = (available - reserved - floors(&live)).max(0.0);
    // A column with a width of its own (dragged, stepped or fitted away from the default) is served
    // first, so what it asks for is what it gets: the others fall back to their floors, never the reverse.
    let defaults = ColumnWidths::default();
    let pinned = |s: &Slot| match s {
        Slot::Changes => false,
        Slot::Fixed(c) => (prefs.get(*c) - defaults.get(*c)).abs() >= 0.5,
    };
    let growth = GROWTH_ORDER
        .into_iter()
        .filter(pinned)
        .chain(GROWTH_ORDER.into_iter().filter(|s| !pinned(s)));
    for s in growth {
        if !live.contains(&s) {
            continue;
        }
        let extra = (want(s) - floor(s)).max(0.0).min(spare);
        spare -= extra;
        let width = floor(s) + extra;
        match s {
            Slot::Changes => changes_w = width,
            Slot::Fixed(c) => w[c.ix()] = width,
        }
    }
    let fixed: f32 = w.iter().sum::<f32>() + changes_w;
    let layout = ColumnLayout {
        ref_w: w[0],
        graph_w: w[1],
        author_w: w[2],
        date_w: w[3],
        sha_w: w[4],
        message_w: (available - fixed).max(0.0),
    };
    (layout, changes_w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(l: &ColumnLayout) -> f32 {
        l.fixed_total() + l.message_w
    }

    #[test]
    fn wide_pane_keeps_the_preferences_and_gives_message_the_rest() {
        let prefs = ColumnWidths::default();
        let l = resolve(&prefs, 1400.0);
        assert_eq!(l.ref_w, prefs.ref_w);
        assert_eq!(l.graph_w, prefs.graph_w);
        assert_eq!(l.sha_w, prefs.sha_w);
        assert!((l.message_w - (1400.0 - 704.0)).abs() < 0.01);
    }

    #[test]
    fn a_narrow_pane_grows_sha_date_ref_graph_author_in_that_order_and_message_keeps_its_share() {
        let prefs = ColumnWidths::default();
        // Floors 336 + Message's 160 - 16 = 480; of the 120 px left SHA takes 32, Date 32, Ref the last 56.
        let l = resolve(&prefs, 600.0);
        assert_eq!(l.sha_w, prefs.sha_w);
        assert_eq!(l.date_w, prefs.date_w);
        assert!((l.ref_w - (Col::Ref.floor() + 56.0)).abs() < 0.01);
        assert_eq!(l.graph_w, Col::Graph.floor());
        assert_eq!(l.author_w, Col::Author.floor());
        assert!(
            (l.message_w - (MESSAGE_MIN - CELL_PADDING - ELLIPSIS_ROOM)).abs() < 0.01,
            "message {}",
            l.message_w
        );
        assert!((sum(&l) - 600.0).abs() < 0.01);
    }

    #[test]
    fn when_the_floors_do_not_fit_ref_goes_first_and_the_graph_stays() {
        // Every floor (320) and Message's reservation (160) do not fit in 400; without Ref (220) they do.
        let l = resolve(&ColumnWidths::default(), 400.0);
        assert_eq!(l.ref_w, 0.0);
        assert!(l.graph_w > 0.0 && l.date_w > 0.0 && l.author_w > 0.0 && l.sha_w > 0.0);
        assert!((sum(&l) - 400.0).abs() < 0.01);
    }

    #[test]
    fn columns_are_given_up_in_the_terminal_uis_order() {
        let order = [Col::Ref, Col::Date, Col::Graph, Col::Author, Col::Sha];
        let mut width = 1400.0;
        while width > 0.0 {
            let l = resolve(&ColumnWidths::default(), width);
            let gone = order.iter().take_while(|c| l.get(**c) == 0.0).count();
            for c in &order[gone..] {
                assert!(l.get(*c) > 0.0, "{c:?} gone before its turn at {width}");
            }
            assert!(l.message_w > 0.0);
            assert!((sum(&l) - width).abs() < 0.01, "tiles at {width}");
            width -= 7.0;
        }
        let l = resolve(&ColumnWidths::default(), 60.0);
        assert_eq!(l.fixed_total(), 0.0);
        assert!((l.message_w - 60.0).abs() < 0.01);
    }

    #[test]
    fn changes_is_the_first_given_up() {
        let prefs = ColumnWidths::default();
        let (l, changes) = resolve_fit(&prefs, 1400.0, &Col::ALL, Some(150.0));
        assert_eq!(changes, 150.0);
        assert!((sum(&l) + changes - 1400.0).abs() < 0.01);
        // Floors 320 + Changes 60 + Message 160 = 540 do not fit in 500: Changes goes, Ref stays.
        let (l, changes) = resolve_fit(&prefs, 500.0, &Col::ALL, Some(150.0));
        assert_eq!(changes, 0.0);
        assert!(l.ref_w > 0.0);
    }

    #[test]
    fn layout_never_changes_the_preferences() {
        let prefs = ColumnWidths::default();
        let before = prefs;
        let _ = resolve(&prefs, 400.0);
        assert_eq!(prefs, before);
    }

    #[test]
    fn preferences_come_back_when_there_is_room_again() {
        let prefs = ColumnWidths {
            ref_w: 250.0,
            ..ColumnWidths::default()
        };
        let narrow = resolve(&prefs, 600.0);
        let wide = resolve(&prefs, 1600.0);
        assert!(narrow.ref_w < 250.0);
        assert_eq!(wide.ref_w, 250.0);
    }

    #[test]
    fn a_column_with_a_width_of_its_own_is_served_first() {
        let prefs = ColumnWidths {
            author_w: 200.0,
            ..ColumnWidths::default()
        };
        // 120 px past the floors and Message's share: all of it goes to Author.
        let l = resolve(&prefs, 600.0);
        assert!((l.author_w - (Col::Author.floor() + 120.0)).abs() < 0.01);
        assert_eq!(l.sha_w, Col::Sha.floor());
        assert_eq!(l.date_w, Col::Date.floor());
    }

    #[test]
    fn a_sized_message_keeps_its_width_in_the_scroll_layout_only() {
        let mut prefs = ColumnWidths::default();
        let (auto, row) = scroll_layout(&prefs, 500.0, &Col::ALL);
        assert_eq!(
            auto.message_w, SCROLL_MESSAGE_MIN,
            "automatic: never under the floor"
        );
        prefs.set_message(900.0);
        let (sized, wider) = scroll_layout(&prefs, 500.0, &Col::ALL);
        assert_eq!(sized.message_w, 900.0);
        assert!((wider - row - (900.0 - SCROLL_MESSAGE_MIN)).abs() < 0.01);
        // The fit layout never reads it: Message takes what the others leave.
        let fit = resolve(&prefs, 1400.0);
        assert!((fit.message_w - (1400.0 - 704.0)).abs() < 0.01);
        prefs.set_message(5.0);
        assert_eq!(prefs.message_w, DesktopColumnWidths::MESSAGE_MIN as f32);
        prefs.set_message(0.0);
        assert_eq!(prefs.message_w, 0.0, "back to automatic");
    }

    #[test]
    fn set_clamps_to_the_column_limits() {
        let mut prefs = ColumnWidths::default();
        prefs.set(Col::Ref, 5.0);
        assert_eq!(prefs.ref_w, Col::Ref.min());
        prefs.set(Col::Graph, 99_999.0);
        assert_eq!(prefs.graph_w, Col::Graph.max());
        prefs.set(Col::Sha, f32::NAN);
        assert_eq!(prefs.sha_w, ColumnWidths::default().sha_w);
    }

    #[test]
    fn hand_edited_values_are_pulled_into_range() {
        let wild = ColumnWidths {
            ref_w: -3.0,
            graph_w: 1e9,
            author_w: 0.0,
            date_w: 5.0,
            sha_w: 5000.0,
            message_w: -7.0,
        };
        let l = resolve(&wild, 2000.0);
        for col in Col::ALL {
            assert!(l.get(col) >= col.min() && l.get(col) <= col.max());
        }
    }
}
