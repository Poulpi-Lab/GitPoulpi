//! `Ctrl+N` badges over a framed dialog, the terminal UI's `dialog_kit::frame` (`arm_prefix`, `top_badges`,
//! `inject_click`): `Ctrl+N` over a dialog, the palette or a picker puts a badge on each of its controls (its
//! close cross, its buttons, check boxes and fields; a picker's filter and first row), the key after it
//! presses that control with a left click on it, `m` starts the arrange mode and any other key cancels.
//!
//! A control takes part with `.nav_spot()` (a canvas laid over it that records where it was drawn). The
//! frame (`movable::record`) starts each dialog's list before its content paints ([`begin`]), so the spots
//! that follow are that dialog's; the badges are those of the dialog on top, in reading order, with the
//! characters the terminal hands out (`assign_navigation_badges`: `1`-`9`, then the letters no `Ctrl+N` key
//! uses). A press is a click, so a badge and the mouse can never disagree.

use std::collections::HashMap;
use std::rc::Rc;

use gitpoulpi_app::keymap::{self, Action};
use gitpoulpi_app::prefix_hint::assign_navigation_badges;
use gpui_kit::{
    canvas, div, px, App, Bounds, DispatchPhase, Global, IntoElement, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, PlatformInput, Point,
    Styled, Window,
};

/// Where the toolkit puts a dialog's close cross: a small button this far from the surface's top and right
/// edges (`max(padding - 10, 8)`, the dialogs here have no padding of their own), this big.
const CLOSE_INSET: f32 = 8.0;
const CLOSE_SIZE: f32 = 24.0;
/// How far into a control the click lands: near its start, as the terminal clicks a control's first cell
/// (past a field's own padding, on a check box's box or label).
const CLICK_IN: f32 = 20.0;
/// And how far down: the middle of a one-line control, the title row of a pane.
const CLICK_DOWN: f32 = 12.0;

/// What a badge does instead of a click (a list's badge focuses the list, as the terminal's press beside
/// its first row does).
pub type Press = Rc<dyn Fn(&mut Window, &mut App)>;

/// A control as its paint recorded it.
#[derive(Clone)]
struct Spot {
    bounds: Bounds<Pixels>,
    /// The list it is a row of (a list wears one badge, on its first row shown).
    list: Option<&'static str>,
    /// What its badge does, `None`: a left click on it.
    press: Option<Press>,
    /// The frame's close cross.
    cross: bool,
    /// Where it comes in the badge order: lower ranks first, reading order within a rank. A dialog's
    /// controls are all rank 0 (reading order alone); Settings ranks its parts as the terminal UI orders
    /// them ([`rank`]).
    rank: i8,
}

/// The ranks of the Settings screen's parts, in the terminal UI's order (`preferences/nav.rs`): the search
/// box, the section list, the sub-tabs and the list pane, the page's controls, the close cross.
pub mod rank {
    pub const SEARCH: i8 = -3;
    pub const SECTION: i8 = -2;
    pub const LIST: i8 = -1;
    pub const CONTROL: i8 = 0;
    pub const CROSS: i8 = 1;
}

/// The surface id of the Settings screen: a full panel, not a framed dialog, whose controls wear badges the
/// same way (the terminal UI's Settings `nav_targets`).
pub const SETTINGS: &str = "settings";

#[derive(Default)]
struct Store {
    /// `Ctrl+N` was pressed over a dialog: its badges are up, the next key is theirs.
    armed: bool,
    /// The dialog whose content is painting: where the spots that follow belong.
    painting: Option<&'static str>,
    /// Each dialog's controls as its last paint recorded them (window pixels), with the list each row
    /// belongs to (a list wears one badge, on its first row shown).
    spots: HashMap<&'static str, Vec<Spot>>,
    /// Each dialog's content box (the badges are laid inside it) and surface.
    content: HashMap<&'static str, Bounds<Pixels>>,
    surface: HashMap<&'static str, Bounds<Pixels>>,
}

impl Global for Store {}

fn store(cx: &mut App) -> &mut Store {
    if !cx.has_global::<Store>() {
        cx.set_global(Store::default());
    }
    cx.global_mut::<Store>()
}

/// The frame of dialog `id` is about to paint its content in `content` (its surface is `surface`): the
/// spots recorded from here on are its own, and its close cross is the first.
pub fn begin(id: &'static str, content: Bounds<Pixels>, surface: Bounds<Pixels>, cx: &mut App) {
    let s = store(cx);
    s.painting = Some(id);
    s.content.insert(id, content);
    s.surface.insert(id, surface);
    let close = Bounds::new(
        Point::new(
            surface.right() - px(CLOSE_INSET + CLOSE_SIZE),
            surface.top() + px(CLOSE_INSET),
        ),
        gpui_kit::size(px(CLOSE_SIZE), px(CLOSE_SIZE)),
    );
    s.spots.insert(
        id,
        vec![Spot {
            bounds: close,
            list: None,
            press: None,
            cross: true,
            rank: 0,
        }],
    );
}

/// Settings is about to paint in `bounds`: the spots recorded from here on are its own (it has no frame
/// cross; its own cross records itself with [`rank::CROSS`]).
pub fn begin_settings(bounds: Bounds<Pixels>, cx: &mut App) {
    let s = store(cx);
    s.painting = Some(SETTINGS);
    s.content.insert(SETTINGS, bounds);
    s.surface.insert(SETTINGS, bounds);
    s.spots.insert(SETTINGS, Vec::new());
}

/// The surface whose controls wear the badges: the framed dialog on top, else Settings while it is open.
fn top(cx: &mut App) -> Option<&'static str> {
    crate::movable::top_id(cx).or_else(|| crate::settings::current(cx).map(|_| SETTINGS))
}

fn record_spot(
    bounds: Bounds<Pixels>,
    list: Option<&'static str>,
    press: Option<Press>,
    rank: i8,
    window: &mut Window,
    cx: &mut App,
) {
    // Only what is on screen: the part a scrolled body or the window's edge leaves visible.
    let seen = bounds.intersect(&window.content_mask().bounds);
    if seen.size.width <= px(0.) || seen.size.height <= px(0.) {
        return;
    }
    let s = store(cx);
    let Some(id) = s.painting else { return };
    s.spots.entry(id).or_default().push(Spot {
        bounds: seen,
        list,
        press,
        cross: false,
        rank,
    });
}

/// The recorder laid over a control (`list`: the list the row belongs to): it takes no room and no
/// pointer.
pub fn spot(list: Option<&'static str>, press: Option<Press>) -> impl IntoElement {
    ranked_spot(list, press, 0)
}

/// [`spot`] with its place in the badge order ([`rank`]).
pub fn ranked_spot(list: Option<&'static str>, press: Option<Press>, rank: i8) -> impl IntoElement {
    canvas(
        move |b, window, cx| record_spot(b, list, press, rank, window, cx),
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// `.nav_spot()` on a control: it wears a `Ctrl+N` badge in its dialog (the control becomes the
/// positioned box its recorder is laid in).
pub trait NavSpot: ParentElement + Styled + Sized {
    fn nav_spot(self) -> Self {
        self.relative().child(spot(None, None))
    }

    /// A row of list `list`: the list wears one badge, on its first row shown (the terminal's lists).
    fn nav_spot_row(self, list: &'static str) -> Self {
        self.relative().child(spot(Some(list), None))
    }

    /// A badge that runs `press` instead of clicking (a list's badge that focuses the list).
    fn nav_spot_press(self, press: Press) -> Self {
        self.relative().child(spot(None, Some(press)))
    }

    /// A control with its place in the badge order ([`rank`], the Settings screen's parts).
    fn nav_spot_ranked(self, rank: i8) -> Self {
        self.relative().child(ranked_spot(None, None, rank))
    }
}

/// Laid in a dialog whose own `Ctrl+N` list leaves its close cross out (the terminal's flow, clone and
/// workspace forms list their controls only): the cross wears no badge.
pub fn no_cross_badge() -> impl IntoElement {
    canvas(
        |_, _, cx| {
            let s = store(cx);
            if let Some(id) = s.painting {
                if let Some(spots) = s.spots.get_mut(id) {
                    spots.retain(|sp| !sp.cross);
                }
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

impl<T: ParentElement + Styled> NavSpot for T {}

/// The badges of the dialog on top: each control with its character, in reading order, and what its press
/// runs instead of a click.
fn badges(cx: &mut App) -> Vec<(char, Bounds<Pixels>, Option<Press>)> {
    let Some(id) = top(cx) else {
        return Vec::new();
    };
    let s = store(cx);
    let surface = s.surface.get(id).copied();
    let mut spots: Vec<Spot> = Vec::new();
    let mut lists: Vec<(&'static str, Spot)> = Vec::new();
    // Inside the dialog only (a list's open popup paints outside it).
    for sp in s.spots.get(id).cloned().unwrap_or_default() {
        if surface.is_some_and(|sf| !sf.intersects(&sp.bounds)) {
            continue;
        }
        match sp.list {
            None => spots.push(sp),
            Some(name) => match lists.iter_mut().find(|(n, _)| *n == name) {
                Some((_, first)) => {
                    let key = |r: &Bounds<Pixels>| (r.top().as_f32(), r.left().as_f32());
                    if key(&sp.bounds) < key(&first.bounds) {
                        *first = sp;
                    }
                }
                None => lists.push((name, sp)),
            },
        }
    }
    spots.extend(lists.into_iter().map(|(_, sp)| sp));
    let mut ranks: Vec<i8> = spots.iter().map(|sp| sp.rank).collect();
    ranks.sort_unstable();
    ranks.dedup();
    let mut ordered: Vec<Spot> = Vec::new();
    for r in ranks {
        let mut order: Vec<Bounds<Pixels>> = spots
            .iter()
            .filter(|sp| sp.rank == r)
            .map(|sp| sp.bounds)
            .collect();
        reading_order(&mut order);
        ordered.extend(order.iter().filter_map(|b| {
            spots
                .iter()
                .find(|sp| sp.rank == r && sp.bounds.origin == b.origin)
                .cloned()
        }));
    }
    let ixs: Vec<usize> = (0..ordered.len()).collect();
    assign_navigation_badges(&ixs)
        .into_iter()
        .map(|(c, i)| (c, ordered[i].bounds, ordered[i].press.clone()))
        .collect()
}

/// Rows top to bottom (controls whose middles are within a few pixels share a row), each row left to right;
/// two spots at the same place are one control.
fn reading_order(spots: &mut Vec<Bounds<Pixels>>) {
    let mid = |b: &Bounds<Pixels>| (b.top() + b.size.height / 2.0).as_f32();
    spots.sort_by(|a, b| mid(a).total_cmp(&mid(b)));
    let mut rows: Vec<Vec<Bounds<Pixels>>> = Vec::new();
    for b in spots.drain(..) {
        match rows.last_mut() {
            Some(row) if (mid(&b) - mid(&row[0])).abs() <= 6.0 => row.push(b),
            _ => rows.push(vec![b]),
        }
    }
    for mut row in rows {
        row.sort_by(|a, b| a.left().as_f32().total_cmp(&b.left().as_f32()));
        for b in row {
            if !spots.iter().any(|s| s.origin == b.origin) {
                spots.push(b);
            }
        }
    }
}

/// Whether the badges are up.
pub fn armed(cx: &App) -> bool {
    cx.try_global::<Store>().is_some_and(|s| s.armed)
}

/// `Ctrl+N` over a dialog: its controls wear their badges.
pub fn arm(window: &mut Window, cx: &mut App) {
    store(cx).armed = true;
    window.refresh();
}

/// Takes the badges away without any other effect.
pub fn disarm(window: &mut Window, cx: &mut App) {
    if armed(cx) {
        store(cx).armed = false;
        window.refresh();
    }
}

/// The hint while the badges are up (the terminal footer's `form_badges_hint`): only what they answer to.
pub fn hint(cx: &App) -> String {
    use gitpoulpi_i18n::msg::footer_hint as h;
    let km = keymap::current();
    let mut parts = vec![format!("<badge>={}", h::FOCUS_SUBPANE.get())];
    let key = km.shown_key(Action::NavArrangeDialog);
    // Settings is no framed dialog: nothing to arrange.
    if !key.is_empty() && crate::movable::any_live_in(cx) {
        parts.push(format!("{key}={}", h::ARRANGE.get()));
    }
    parts.push(h::ESC_CANCEL.get().to_string());
    format!(
        "{}{}",
        h::lead(km.shown(Action::GlobalNavPrefix)),
        parts.join("  ")
    )
}

/// Presses the control that wears badge `c`: a left click on it once the key is handled. `false`: no
/// control wears it.
pub fn press(c: char, window: &mut Window, cx: &mut App) -> bool {
    let Some((_, r, run)) = badges(cx).into_iter().find(|(b, _, _)| *b == c) else {
        return false;
    };
    if let Some(run) = run {
        window.defer(cx, move |window, cx| run(window, cx));
        return true;
    }
    let at = Point::new(
        r.left() + px(CLICK_IN.min(r.size.width.as_f32() / 2.0)),
        r.top() + px(CLICK_DOWN.min(r.size.height.as_f32() / 2.0)),
    );
    window.defer(cx, move |window, cx| click(at, window, cx));
    true
}

fn click(at: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let back = window.mouse_position();
    let none = Modifiers::default();
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: none,
            click_count: 1,
            first_mouse: false,
        }),
        cx,
    );
    window.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: none,
            click_count: 1,
        }),
        cx,
    );
    // The pointer is where the user left it, not on the pressed control.
    window.dispatch_event(
        PlatformInput::MouseMove(MouseMoveEvent {
            position: back,
            pressed_button: None,
            modifiers: none,
        }),
        cx,
    );
}

/// Laid after dialog `id`'s content: it ends the dialog's list of spots (a control painted after it, in
/// the window or a popup, is not the dialog's), and while the badges are up and the dialog is on top it
/// carries them; a press of the mouse anywhere then takes them away (the terminal's
/// `cancel_pending_prefix`) and goes on to what it presses.
pub fn overlay(id: &'static str, cx: &mut App) -> Option<impl IntoElement> {
    let end = canvas(|_, _, cx| store(cx).painting = None, |_, _, _, _| {})
        .absolute()
        .size_0();
    let mut layer = div().absolute().top_0().left_0().size_full().child(end);
    let origin = store(cx).content.get(id).map(|b| b.origin);
    if let (true, Some(origin)) = (armed(cx) && top(cx) == Some(id), origin) {
        let skin = cx.global::<crate::theme::Skin>().clone();
        let chips = badges(cx).into_iter().map(move |(c, r, _)| {
            div()
                .absolute()
                .left((r.left() - origin.x).max(px(0.)))
                .top((r.top() - origin.y).max(px(0.)))
                .child(super::nav_badges::chip(c, &skin))
        });
        layer = layer
            .child(
                canvas(
                    |_, _, _| {},
                    |_, _, window, _| {
                        window.on_mouse_event(|_: &MouseDownEvent, phase, window, cx| {
                            if phase == DispatchPhase::Capture && armed(cx) {
                                disarm(window, cx);
                                super::status::set(cx, gitpoulpi_i18n::msg::input::CANCELED.get());
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(chips);
    }
    Some(layer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(Point::new(px(x), px(y)), gpui_kit::size(px(w), px(h)))
    }

    /// Controls of one row whose heights differ (a check box beside a button) read left to right; the
    /// rows read top to bottom; a control recorded twice is one.
    #[test]
    fn spots_read_in_rows_then_left_to_right() {
        let mut spots = vec![
            b(300., 100., 80., 28.),
            b(10., 104., 16., 16.),
            b(400., 8., 24., 24.),
            b(10., 50., 300., 30.),
            b(300., 100., 80., 28.),
        ];
        reading_order(&mut spots);
        let xs: Vec<(f32, f32)> = spots
            .iter()
            .map(|s| (s.left().as_f32(), s.top().as_f32()))
            .collect();
        assert_eq!(xs, vec![(400., 8.), (10., 50.), (10., 104.), (300., 100.)]);
    }
}
