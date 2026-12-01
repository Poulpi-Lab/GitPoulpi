//! Where each column of a Radar row starts, in cells: the terminal UI's `radar/render.rs` `Geo`, with the same
//! constants and the same order in which a narrow window gives columns up (the state chip, the author, the age,
//! the Actions column's host buttons, its words, then the Branches column last). The view turns cells into
//! pixels (`CELL_PX`), so the same window width keeps the same columns and drops them in the same order.

use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::age_label;
use gitpoulpi_link::radar::item_rules::{action_buttons, Slot};
use gitpoulpi_link::radar::model::{iso_to_unix, Item, ItemKind};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The narrowest a column the user sizes goes.
pub const MIN_WIDTH: usize = 1;
/// The widest a user-sized column goes.
pub const MAX_WIDTH: usize = 60;
/// The widest the `#` column goes.
pub const MAX_NUM_WIDTH: usize = 24;
const AUTO_MIN: usize = 4;
const AUTO_REPO_CAP: usize = 40;
const AUTO_AUTHOR_CAP: usize = 14;
const AUTO_BRANCHES_CAP: usize = 28;
const KEEP_FOR_TITLE: usize = 36;

/// Cells the title keeps before the Actions column takes any.
const TITLE_KEEP: usize = 8;
/// Cells the title keeps to let the Actions column keep its words.
const TITLE_KEEP_WORDS: usize = 24;
/// Cells the title keeps to let the Actions column keep its host buttons.
const TITLE_KEEP_HOST: usize = 30;
const TITLE_FLOOR: usize = 40;
const AUTHOR_FLOOR: usize = 8;
const BRANCH_FLOOR: usize = 8;
const BRANCH_TITLE_KEEP: usize = 24;
const BRANCH_TITLE_MIN: usize = 8;
const BRANCH_TITLE_LEAST: usize = 16;
const BRANCH_COMFORT: usize = 16;
const BRANCH_RESERVE: usize = 24;

/// The globe the app uses for "remote" (two cells wide).
pub const BROWSER_GLYPH: &str = "\u{1F310}";

/// A string's width in terminal cells.
pub fn display_width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// The longest prefix of `s` that fits in `max` cells, whole characters only.
fn take_width(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > max {
            break;
        }
        out.push(c);
        used += w;
    }
    out
}

/// `text` cut to `width` cells, ending in an ellipsis when cut.
pub fn fit(text: &str, width: usize) -> String {
    if display_width(text) <= width {
        return text.to_string();
    }
    if width == 0 {
        return String::new();
    }
    let mut out = take_width(text, width - 1);
    out.push('\u{2026}');
    out
}

/// `text` cut to `width` cells (an ellipsis when cut) and padded to it.
pub fn fit_pad(text: &str, width: usize) -> String {
    let mut out = fit(text, width);
    let used = display_width(&out);
    out.push_str(&" ".repeat(width.saturating_sub(used)));
    out
}

/// A request's `source -> target` cut to `width` cells: the target stays whole while the source gives way, the
/// target is cut only when the source cannot keep three cells. Padded to `width`.
pub fn fit_branches(source: &str, target: Option<&str>, width: usize) -> String {
    const ARROW: &str = " \u{2192} ";
    let Some(target) = target else {
        return fit_pad(source, width);
    };
    let whole = format!("{source}{ARROW}{target}");
    if display_width(&whole) <= width {
        return fit_pad(&whole, width);
    }
    let arrow = display_width(ARROW);
    let target_w = display_width(target);
    if width >= target_w + arrow + 3 {
        let cut = fit(source, width - target_w - arrow);
        return fit_pad(&format!("{cut}{ARROW}{target}"), width);
    }
    if width >= arrow + 2 {
        let cut = fit(target, width - arrow - 1);
        return fit_pad(&format!("\u{2026}{ARROW}{cut}"), width);
    }
    fit_pad(&whole, width)
}

/// The repository column's width: the user's, else the content's, within the room the window gives it.
/// Returns `(width, limit)`.
pub fn repo_width(content: usize, set: Option<u16>, window: u16) -> (usize, usize) {
    let limit = (window as usize)
        .saturating_sub(KEEP_FOR_TITLE)
        .clamp(AUTO_MIN, MAX_WIDTH);
    let auto = content.clamp(
        AUTO_MIN,
        AUTO_REPO_CAP.min((window as usize / 3).max(AUTO_MIN)),
    );
    let width = match set {
        Some(w) => (w as usize).clamp(MIN_WIDTH, limit),
        None => auto,
    };
    (width, limit)
}

/// The author column's width (0 = no author on any row).
pub fn author_width(content: usize, set: Option<u16>) -> usize {
    match set {
        Some(w) => (w as usize).clamp(MIN_WIDTH, MAX_WIDTH),
        None => content.min(AUTO_AUTHOR_CAP),
    }
}

/// The branches column's width (0 = no request names its branches).
pub fn branches_width(content: usize, set: Option<u16>) -> usize {
    match set {
        Some(w) if content > 0 => (w as usize).clamp(MIN_WIDTH, MAX_WIDTH),
        _ => content.min(AUTO_BRANCHES_CAP),
    }
}

/// The age column's width (0 = no age on any row).
pub fn age_width(content: usize, set: Option<u16>) -> usize {
    match set {
        Some(w) if content > 0 => (w as usize).clamp(MIN_WIDTH, MAX_WIDTH),
        _ => content,
    }
}

/// The `#` column's width: the user's, else the widest label plus the room for the checks / conflict marks.
/// 0 when no row has a label.
pub fn num_width(label: usize, status: usize, set: Option<u16>) -> usize {
    if label == 0 {
        return 0;
    }
    match set {
        Some(w) => (w as usize).clamp(MIN_WIDTH, MAX_NUM_WIDTH),
        None => label + status,
    }
}

/// What the Actions column holds on at least one row of the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spec {
    /// The widest primary word.
    pub primary_word: usize,
    pub primary: bool,
    pub browser: bool,
    pub conversation: bool,
    pub ready: bool,
    pub merge: bool,
    pub close: bool,
    pub clone: bool,
}

impl Spec {
    pub fn of<'a>(items: impl Iterator<Item = &'a Item>) -> Self {
        let mut spec = Spec::default();
        for item in items {
            for b in action_buttons(item) {
                match b.slot {
                    Slot::Primary => {
                        spec.primary = true;
                        spec.primary_word = spec.primary_word.max(display_width(b.label));
                    }
                    Slot::Browser => spec.browser = true,
                    Slot::Conversation => spec.conversation = true,
                    Slot::Ready => spec.ready = true,
                    Slot::Merge => spec.merge = true,
                    Slot::Close => spec.close = true,
                    Slot::Clone => spec.clone = true,
                }
            }
        }
        spec
    }

    pub fn any(&self) -> bool {
        self.primary || self.browser || self.conversation || self.has_extras()
    }

    /// Whether any row has a host button.
    pub fn has_extras(&self) -> bool {
        self.ready || self.merge || self.close || self.clone
    }

    /// The same column without the host buttons (what a narrow window keeps).
    pub fn core(self) -> Self {
        Self {
            ready: false,
            merge: false,
            close: false,
            clone: false,
            ..self
        }
    }

    /// The width of one slot (a space either side of its text).
    pub fn slot_width(&self, slot: Slot, icons: bool) -> usize {
        match slot {
            Slot::Primary if !icons => self.primary_word + 2,
            Slot::Primary => 3,
            Slot::Browser => display_width(BROWSER_GLYPH) + 2,
            Slot::Conversation | Slot::Ready | Slot::Merge | Slot::Close | Slot::Clone => 3,
        }
    }

    /// The slots the column holds, left to right.
    pub fn slots(&self) -> Vec<Slot> {
        let mut out = Vec::new();
        if self.primary {
            out.push(Slot::Primary);
        }
        if self.browser {
            out.push(Slot::Browser);
        }
        if self.conversation {
            out.push(Slot::Conversation);
        }
        for (on, slot) in [
            (self.ready, Slot::Ready),
            (self.merge, Slot::Merge),
            (self.close, Slot::Close),
            (self.clone, Slot::Clone),
        ] {
            if on {
                out.push(slot);
            }
        }
        out
    }

    /// The column's width: its slots and one cell between them.
    pub fn width(&self, icons: bool) -> usize {
        let slots = self.slots();
        slots
            .iter()
            .map(|s| self.slot_width(*s, icons))
            .sum::<usize>()
            + slots.len().saturating_sub(1)
    }
}

/// The glyph of a button, the terminal's.
pub fn glyph_of(slot: Slot, review: bool) -> &'static str {
    match slot {
        Slot::Primary if review => "\u{25CE}",
        Slot::Primary => "\u{2192}",
        Slot::Browser => BROWSER_GLYPH,
        Slot::Conversation => "\u{2261}",
        Slot::Ready => "\u{00BB}",
        Slot::Merge => "\u{2295}",
        Slot::Close => "\u{00D7}",
        Slot::Clone => "\u{21E3}",
    }
}

/// The widths one frame measures over every item.
#[derive(Debug, Clone, Copy, Default)]
pub struct Widths {
    pub chip: usize,
    pub label: usize,
    pub num: usize,
    pub status: usize,
    pub branches: usize,
    /// The widest row title that has branches.
    pub title: usize,
    pub author: usize,
    pub state: usize,
    pub age: usize,
    pub actions: Spec,
}

/// Where each column starts (cells from the body's left edge).
#[derive(Debug, Clone, Copy)]
pub struct Geo {
    pub repo_x: u16,
    pub chip_w: usize,
    pub branch: Option<(u16, usize)>,
    pub label_x: Option<u16>,
    pub num_w: usize,
    pub status_w: usize,
    pub title_x: u16,
    pub title_w: usize,
    /// Where the right-hand columns end (the row menu button sits here).
    pub edge: u16,
    pub state: Option<(u16, usize)>,
    pub author: Option<(u16, usize)>,
    pub age: Option<(u16, usize)>,
    /// Where the Actions column starts, how wide, and whether it shows glyphs only.
    pub actions: Option<(u16, usize, bool)>,
    pub spec: Spec,
}

impl Geo {
    /// The geometry for a body `width` cells wide.
    pub fn new(width: u16, w: Widths) -> Self {
        let repo_x = 5u16;
        let mut x = repo_x + w.chip as u16 + 1;
        let label_x = (w.label > 0).then_some(x);
        let mut num_w = 0;
        let mut status_w = 0;
        if w.label > 0 {
            num_w = w.num;
            if w.status > 0 && num_w >= w.status + 2 {
                status_w = w.status;
            }
            x += num_w as u16 + 1;
        }
        let edge = width.saturating_sub(1).saturating_sub(2);
        let room = edge.saturating_sub(x) as usize;
        let others = |room: usize| -> Vec<(u8, usize)> {
            let mut tail: Vec<(u8, usize)> = Vec::new();
            if room >= 48 && w.state > 0 {
                tail.push((0, w.state));
            }
            if room >= 60 && w.author > 0 {
                let others: usize = tail.iter().map(|(_, t)| t + 2).sum::<usize>()
                    + if w.age > 0 { w.age + 2 } else { 0 };
                let reserve = w.branches.min(BRANCH_RESERVE);
                let spare = room.saturating_sub(others + 1 + TITLE_FLOOR + reserve);
                tail.push((1, w.author.min(spare.max(AUTHOR_FLOOR))));
            }
            if room >= 40 && w.age > 0 {
                tail.push((2, w.age));
            }
            tail
        };
        let width_of = |t: &[(u8, usize)]| -> usize { t.iter().map(|(_, t)| t + 2).sum() };
        let mut tail = others(room);
        let mut actions = None;
        let mut spec = w.actions;
        if w.actions.any() {
            let free = room.saturating_sub(width_of(&tail) + 1);
            let core = w.actions.core();
            let tiers = [
                (w.actions, false, TITLE_KEEP_WORDS.max(TITLE_KEEP_HOST)),
                (w.actions, true, TITLE_KEEP_HOST),
                (core, false, TITLE_KEEP_WORDS),
                (core, true, TITLE_KEEP),
            ];
            for (candidate, icons, keep) in tiers {
                if candidate.any() && free >= candidate.width(icons) + 2 + keep {
                    actions = Some((candidate.width(icons), icons));
                    spec = candidate;
                    break;
                }
            }
            let icons = w.actions.core().width(true);
            if actions.is_none() && room >= icons && icons > 0 && room >= icons + 2 + TITLE_KEEP {
                tail = others(room.saturating_sub(icons + 2));
                actions = Some((icons, true));
                spec = core;
            }
        }
        if let Some((aw, _)) = actions {
            tail.push((3, aw));
        }
        let tail_w: usize = tail.iter().map(|(_, t)| t + 2).sum();
        let mut geo = Geo {
            repo_x,
            chip_w: w.chip,
            branch: None,
            label_x,
            num_w,
            status_w,
            title_x: x,
            title_w: room.saturating_sub(tail_w + 1),
            edge,
            state: None,
            author: None,
            age: None,
            actions: None,
            spec,
        };
        if w.branches > 0 {
            let keep = w.title.clamp(BRANCH_TITLE_MIN, BRANCH_TITLE_KEEP);
            let spare = geo.title_w.saturating_sub(keep + 1);
            let mut bw = w.branches.min(spare);
            if bw < w.branches.min(BRANCH_COMFORT) {
                let keep = w.title.clamp(BRANCH_TITLE_MIN, BRANCH_TITLE_LEAST);
                bw = w.branches.min(geo.title_w.saturating_sub(keep + 1));
            }
            if bw > 0 && bw >= w.branches.min(BRANCH_FLOOR) {
                let shift = bw as u16 + 1;
                geo.branch = Some((repo_x + w.chip as u16 + 1, bw));
                geo.label_x = geo.label_x.map(|l| l + shift);
                geo.title_x += shift;
                geo.title_w -= bw + 1;
            }
        }
        let mut tx = edge.saturating_sub(tail_w as u16);
        for (kind, width) in tail {
            let slot = Some((tx, width));
            match kind {
                0 => geo.state = slot,
                1 => geo.author = slot,
                2 => geo.age = slot,
                _ => geo.actions = actions.map(|(_, icons)| (tx, width, icons)),
            }
            tx += width as u16 + 2;
        }
        geo
    }
}

/// `draft`: what the row's chip says about a request.
pub fn state_chip(item: &Item) -> String {
    if item.kind != ItemKind::Pr {
        return String::new();
    }
    if item.draft {
        msg::radar::STATE_DRAFT.get().to_string()
    } else {
        String::new()
    }
}

/// Whether the host said anything about a row's checks or conflicts.
pub fn has_status(item: &Item) -> bool {
    item.checks.is_some() || item.has_conflicts.is_some()
}

/// What one frame measured: the columns' effective, automatic and content widths in the order repository,
/// author, `#`, age, branches (the terminal UI's `col_eff`, `col_auto`, `col_content`), the repository
/// column's limit and the geometry.
#[derive(Debug, Clone, Copy)]
pub struct Measured {
    pub geo: Geo,
    pub widths: Widths,
    pub eff: [usize; 5],
    pub auto: [usize; 5],
    pub content: [usize; 5],
    pub repo_max: usize,
}

/// Measures `items` for a body `width` cells wide, as the terminal UI's `paint_list` does.
pub fn measure(
    items: &[Item],
    columns: &gitpoulpi_session::RadarColumns,
    width: u16,
    now: i64,
    row_title: impl Fn(&Item) -> String,
) -> Measured {
    let content = items
        .iter()
        .map(|i| display_width(&i.repo_name))
        .max()
        .unwrap_or(4)
        .max(display_width(msg::radar::COLUMN_REPOSITORY.get()));
    let (chip_w, repo_max) = repo_width(content, columns.repo, width);
    let author_content = items
        .iter()
        .map(|i| display_width(&i.author))
        .max()
        .filter(|w| *w > 0)
        .map_or(0, |w| w.max(display_width(msg::radar::COLUMN_AUTHOR.get())));
    let author_w = author_width(author_content, columns.author);
    let branches_content = items
        .iter()
        .map(|i| display_width(&i.branches_text()))
        .max()
        .filter(|w| *w > 0)
        .map_or(0, |w| {
            w.max(display_width(msg::radar::COLUMN_BRANCHES.get()))
        });
    let branches_w = branches_width(branches_content, columns.branches);
    let label_w = items
        .iter()
        .map(|i| display_width(&i.label))
        .max()
        .unwrap_or(0)
        .clamp(0, 9);
    let status_w = if items.iter().any(has_status) { 3 } else { 0 };
    let num_w = num_width(label_w, status_w, columns.number);
    let state_w = items
        .iter()
        .map(|i| display_width(&state_chip(i)))
        .max()
        .unwrap_or(0);
    let age_content = items
        .iter()
        .filter_map(|i| iso_to_unix(&i.updated_at).map(|t| age_label(now, t)))
        .map(|a| display_width(&a))
        .max()
        .filter(|w| *w > 0)
        .map_or(0, |w| w.max(display_width(msg::radar::COLUMN_AGE.get())));
    let age_w = age_width(age_content, columns.age);
    let mut eff = [
        chip_w,
        author_w,
        if label_w > 0 { num_w } else { 0 },
        age_w,
        0,
    ];
    let auto = [
        repo_width(content, None, width).0,
        author_width(author_content, None),
        num_width(label_w, status_w, None),
        age_width(age_content, None),
        branches_width(branches_content, None),
    ];
    let content_cols = [
        content,
        author_content,
        num_width(label_w, status_w, None),
        age_content,
        branches_content,
    ];
    let widths = Widths {
        chip: chip_w,
        label: label_w,
        num: num_w,
        status: status_w,
        branches: branches_w,
        title: items
            .iter()
            .filter(|i| !i.branches_text().is_empty())
            .map(|i| display_width(&row_title(i)))
            .max()
            .unwrap_or(0),
        author: author_w,
        state: state_w,
        age: age_w,
        actions: Spec::of(items.iter()),
    };
    let geo = Geo::new(width, widths);
    eff[4] = geo.branch.map_or(0, |(_, w)| w);
    Measured {
        geo,
        widths,
        eff,
        auto,
        content: content_cols,
        repo_max,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths() -> Widths {
        Widths {
            chip: 10,
            label: 4,
            num: 7,
            status: 3,
            branches: 20,
            title: 40,
            author: 10,
            state: 5,
            age: 4,
            actions: Spec {
                primary: true,
                primary_word: 6,
                browser: true,
                conversation: true,
                ready: true,
                merge: true,
                close: true,
                clone: false,
            },
        }
    }

    #[test]
    fn a_wide_window_keeps_every_column_and_the_words() {
        let g = Geo::new(200, widths());
        assert!(g.branch.is_some() && g.state.is_some() && g.author.is_some() && g.age.is_some());
        let (_, _, icons) = g.actions.expect("actions");
        assert!(!icons, "words when wide");
        assert!(g.spec.merge, "host buttons when wide");
    }

    #[test]
    fn a_narrow_window_gives_up_in_the_terminals_order() {
        // The state chip, the author and the age wait for 48, 60 and 40 cells of room.
        let g = Geo::new(70, widths());
        assert!(g.state.is_none() && g.author.is_none());
        let g = Geo::new(45, widths());
        assert!(g.age.is_none());
        // Never panics down to nothing.
        for w in 0..=60 {
            let _ = Geo::new(w, widths());
        }
    }

    #[test]
    fn the_actions_column_gives_up_words_then_host_buttons_in_the_terminals_tiers() {
        // From wide to narrow: words with host buttons, glyphs with host buttons, words without, glyphs.
        let mut tiers: Vec<(bool, bool)> = Vec::new();
        for w in (20..=200u16).rev() {
            let g = Geo::new(w, widths());
            if let Some((_, _, icons)) = g.actions {
                let tier = (icons, g.spec.merge);
                if tiers.last() != Some(&tier) {
                    tiers.push(tier);
                }
            }
        }
        assert_eq!(
            tiers[..4],
            [(false, true), (true, true), (false, false), (true, false)]
        );
    }

    #[test]
    fn a_cut_branch_keeps_its_target() {
        let cut = fit_branches("feature/a-very-long-name", Some("main"), 16);
        assert!(cut.trim_end().ends_with("main"), "{cut}");
        assert_eq!(display_width(&cut), 16);
    }
}
