//! The Radar's own `Ctrl+N` badges (the terminal UI's `radar::input::nav_targets` / `nav_focus`): while the
//! navigation prefix waits, the filter, the four comboboxes, the Refresh and Back buttons, the two account
//! check boxes, the section headings on screen and the `[Turn on]` button each wear a character, in that
//! order, from the same `assign_navigation_badges` the terminal uses. The key after the prefix presses the
//! part: a text or list part takes the keyboard, a combobox opens, a button runs, a heading takes the
//! selection. While the review question is up, its own controls wear them instead (the terminal UI's
//! `review_choice::nav_targets`): each answer row, Cancel and the "Remember" check box, a press being the
//! same as a click.

use gitpoulpi_app::palette::vocab::radar::{Act, RadarCommand};
use gitpoulpi_app::prefix_hint::assign_navigation_badges;
use gitpoulpi_link::radar::model::Row;
use gpui_kit::{Context, Window};

use super::RadarView;

/// A part of the Radar a badge names (the terminal UI's `Spot`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSpot {
    Filter,
    Scope,
    View,
    Who,
    Profile,
    Refresh,
    Back,
    NotCloned,
    Drafts,
    /// The heading on row `ix` of the list.
    Heading(usize),
    TurnOn,
    /// Control `n` of the review question, in its Tab order (the answer rows, Cancel, the check box).
    Choice(usize),
}

/// What the last frame drew, as the badges need it: which parts are on screen.
#[derive(Debug, Clone, Default)]
pub struct Shown {
    /// Back and Refresh fit on the title line.
    pub title_buttons: bool,
    /// The account check boxes drawn on the filter line.
    pub not_cloned: bool,
    pub drafts: bool,
    /// The rows of the list on screen.
    pub rows: std::ops::Range<usize>,
    /// The first hint row on screen whose `[Turn on]` button is drawn.
    pub turn_on_row: Option<usize>,
}

impl RadarView {
    /// The parts `Ctrl+N` badges now, in the terminal's order. None while a conversation or a review is up;
    /// the review question's own controls while it is.
    pub fn nav_spots(&self) -> Vec<NavSpot> {
        if self.item().is_some() || self.review().is_some() {
            return Vec::new();
        }
        if let Some(asking) = &self.asking {
            return (0..asking.slot_count()).map(NavSpot::Choice).collect();
        }
        let s = &self.shown;
        let mut out = vec![
            NavSpot::Filter,
            NavSpot::Scope,
            NavSpot::View,
            NavSpot::Who,
            NavSpot::Profile,
        ];
        if s.title_buttons {
            out.extend([NavSpot::Refresh, NavSpot::Back]);
        }
        if s.not_cloned {
            out.push(NavSpot::NotCloned);
        }
        if s.drafts {
            out.push(NavSpot::Drafts);
        }
        for ix in s.rows.clone() {
            if let Some(Row::Heading(..)) = self.model.rows.get(ix) {
                out.push(NavSpot::Heading(ix));
            }
        }
        if s.turn_on_row.is_some() {
            out.push(NavSpot::TurnOn);
        }
        out
    }

    /// The badges handed out while the navigation prefix waits, else none.
    pub fn nav_badges(&self, cx: &gpui_kit::App) -> Vec<(char, NavSpot)> {
        if !crate::commands::keys::nav_pending(cx) {
            return Vec::new();
        }
        assign_navigation_badges(&self.nav_spots())
    }

    /// The character `spot` wears now.
    pub(super) fn badge_of(&self, spot: NavSpot, cx: &gpui_kit::App) -> Option<char> {
        self.nav_badges(cx)
            .into_iter()
            .find(|(_, s)| *s == spot)
            .map(|(c, _)| c)
    }

    /// The key after `Ctrl+N`: presses the part wearing `c`. `false` when no part wears it.
    pub fn nav_press(&mut self, c: char, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(spot) = assign_navigation_badges(&self.nav_spots())
            .into_iter()
            .find(|(b, _)| *b == c)
            .map(|(_, s)| s)
        else {
            return false;
        };
        self.model.message = None;
        match spot {
            NavSpot::Filter => self.command(RadarCommand::Search, window, cx),
            NavSpot::Scope => self.command(RadarCommand::Scope, window, cx),
            NavSpot::View => self.command(RadarCommand::View, window, cx),
            NavSpot::Who => self.command(RadarCommand::Filter, window, cx),
            NavSpot::Profile => self.command(RadarCommand::Profile, window, cx),
            NavSpot::NotCloned => self.command(RadarCommand::NotCloned, window, cx),
            NavSpot::Drafts => self.command(RadarCommand::Drafts, window, cx),
            NavSpot::TurnOn => self.act(Act::TurnOn, window, cx),
            NavSpot::Choice(n) => return self.ask_press(n, window, cx),
            NavSpot::Refresh => self.command(RadarCommand::Refresh, window, cx),
            NavSpot::Back => self.command(RadarCommand::Back, window, cx),
            // Lands the selection on the heading (folding stays on Space, Enter or a click).
            NavSpot::Heading(ix) => {
                self.menu = None;
                self.combo = None;
                self.model.selected = ix;
                self.follow = true;
                self.focus_list(window, cx);
            }
        }
        cx.notify();
        true
    }
}
