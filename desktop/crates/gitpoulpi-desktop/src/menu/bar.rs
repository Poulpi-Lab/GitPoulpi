//! The menu bar view: headings in a row, one dropdown under the open heading, submenus cascading beside it.
//!
//! It answers as a desktop menu bar does:
//! - a click on a heading opens its dropdown (a second click closes it); while one is open, hovering
//!   another heading switches to it. Esc or a click outside closes it.
//! - F10 or Alt + a heading's mnemonic opens a menu (see [`super::handle_chord`]); tapping Alt alone puts the
//!   keyboard on the bar, its first heading lit, no dropdown open (Left / Right move, Down, Enter or a
//!   mnemonic letter opens, Esc leaves).
//! - in a dropdown, Up / Down move within the deepest level, Right opens the submenu under the selection or
//!   goes to the next menu, Left closes the submenu or goes to the previous menu, Enter or Space runs.
//! - a group of commands is a submenu that opens beside its row after the pointer rests on it
//!   ([`super::cascade`], the context menus' safe triangle and delay); the heading's own category and the
//!   small groups are listed in the dropdown itself, between separators ([`Menu::rows`]).
//! - a row is its label, with its key right-aligned in a muted colour (a chevron for a submenu); a grayed row
//!   keeps its short label and says why in a tooltip, never inline. The frame, rows and hover are the context
//!   menus' (`ref_menu::view`).
//!
//! When the window is too narrow for every heading, the last ones fold into one `...` menu that lists their
//! groups.

use std::cell::Cell;
use std::rc::Rc;

use crate::zoom::zpx;
use gitpoulpi_app::keymap;
use gitpoulpi_config::MenuBarPref;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, v_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, deferred, div, px, AnyElement, AnyView, App, AppContext as _, Bounds, Context,
    FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, ParentElement as _, Pixels, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::cascade::{self, Cascade, Cascading};
use super::model::{self, Action, Group, Item, Menu, Row};
use crate::commands::{self, context::window_state, status};
use crate::theme::Skin;

const BAR_HEIGHT: f32 = 28.0;
/// Estimated width of a heading: padding plus its characters.
const HEADING_PAD: f32 = 20.0;
const CHAR_WIDTH: f32 = 8.0;

/// The submenu open beside the dropdown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sub {
    /// The dropdown's row it hangs from.
    pub from: usize,
    /// Its row under the keyboard (`None` when the pointer opened it).
    pub item: Option<usize>,
}

/// The open menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Open {
    pub heading: usize,
    /// The dropdown's row under the keyboard, or the one an open submenu hangs from (`None` when the pointer
    /// opened the menu and has picked nothing yet).
    pub row: Option<usize>,
    pub sub: Option<Sub>,
}

pub struct MenuBar {
    /// Every menu, as the registry lays them out.
    menus: Vec<Menu>,
    /// What the bar shows: `menus` with the ones that do not fit folded into a last `...` menu.
    effective: Vec<Menu>,
    /// How many of `menus` are shown as headings.
    visible: usize,
    width: f32,
    epoch: u64,
    pub(super) open: Option<Open>,
    /// Alt was tapped: the bar has the keyboard with this heading lit, no dropdown open.
    focused: Option<usize>,
    focus: FocusHandle,
    previous: Option<gpui_kit::WeakFocusHandle>,
    scroll: ScrollHandle,
    sub_scroll: ScrollHandle,
    cascade: Cascade,
    /// Where the bar's row was drawn: a press there is a heading's, not a click outside the menu.
    bar_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl MenuBar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut bar = Self {
            menus: Vec::new(),
            effective: Vec::new(),
            visible: 0,
            width: 1600.0,
            epoch: gitpoulpi_i18n::epoch(),
            open: None,
            focused: None,
            focus: cx.focus_handle(),
            previous: None,
            scroll: ScrollHandle::new(),
            sub_scroll: ScrollHandle::new(),
            cascade: Cascade::default(),
            bar_bounds: Rc::new(Cell::new(Bounds::default())),
        };
        bar.rebuild(None, cx);
        bar
    }

    /// Rebuilds the menus for the window's current state (availability, keys, recent repositories).
    fn rebuild(&mut self, window: Option<&Window>, cx: &mut Context<Self>) {
        let state = match window {
            Some(w) => window_state(w, cx),
            None => Default::default(),
        };
        let recent = crate::prefs::PrefsStore::get(cx).recent().to_vec();
        self.menus = model::build(state.palette_context(), &keymap::current(), &recent);
        self.epoch = gitpoulpi_i18n::epoch();
        self.relayout();
    }

    /// The settings changed (key bindings, language, recent repositories): the menus are built again,
    /// unless one is open (it rebuilds when it closes).
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.open.is_none() {
            self.rebuild(None, cx);
            cx.notify();
        }
    }

    /// Recomputes which headings fit and folds the rest.
    fn relayout(&mut self) {
        self.visible = self.visible_count(self.width);
        self.effective = self.menus[..self.visible.min(self.menus.len())].to_vec();
        if self.visible < self.menus.len() {
            let folded = self.folded_menu(self.visible);
            self.effective.push(folded);
        }
    }

    /// The window got another width.
    pub fn set_width(&mut self, width: f32) {
        if (width - self.width).abs() > 0.5 {
            self.width = width;
            self.relayout();
            let last = self.effective.len().saturating_sub(1);
            if let Some(o) = self.open.as_mut() {
                o.heading = o.heading.min(last);
            }
            if let Some(f) = self.focused.as_mut() {
                *f = (*f).min(last);
            }
        }
    }

    /// The menus as the bar shows them.
    pub fn shown_menus(&self) -> &[Menu] {
        &self.effective
    }

    pub fn menus(&self) -> &[Menu] {
        &self.menus
    }

    pub fn open_state(&self) -> Option<Open> {
        self.open
    }

    /// The heading lit while the bar has the keyboard with no dropdown open (Alt tapped).
    pub fn focused_heading(&self) -> Option<usize> {
        self.focused.filter(|_| self.open.is_none())
    }

    /// Whether the bar is drawn, by `ui.menu_bar`: always; never; or (`auto`, the default) while Alt is
    /// held, a menu is open (F10, a mnemonic, a click) or Alt was tapped, and so hidden again after a choice,
    /// Esc or a click elsewhere.
    pub fn is_shown(&self, alt_held: bool, cx: &App) -> bool {
        match crate::prefs::PrefsStore::get(cx).menu_bar() {
            MenuBarPref::Always => true,
            MenuBarPref::Never => false,
            MenuBarPref::Auto => alt_held || self.open.is_some() || self.focused.is_some(),
        }
    }

    /// Opens the menu with this mnemonic (a folded one opens the `...` menu on its first group).
    pub fn open_mnemonic(&mut self, c: char, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(real) = self
            .menus
            .iter()
            .position(|m| m.mnemonic == Some(c.to_ascii_lowercase()))
        else {
            return false;
        };
        if real < self.visible {
            self.open_heading(real, true, window, cx);
        } else {
            self.open_heading(self.visible, true, window, cx);
            let before: usize = self.menus[self.visible..real]
                .iter()
                .map(|m| m.groups.len())
                .sum();
            let at = self.current_rows().iter().position(|r| match *r {
                Row::Item { group, .. } | Row::Submenu(group) => group == before,
                Row::Separator => false,
            });
            if let Some(o) = self.open.as_mut() {
                o.row = at.or(o.row);
            }
        }
        true
    }

    /// Opens heading `ix` (rebuilding the menus first, so what is grayed is current). `keyboard`: its first
    /// row is selected, as a menu opened by a key; the pointer selects nothing.
    pub fn open_heading(
        &mut self,
        ix: usize,
        keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open.is_none() && self.focused.is_none() {
            self.previous = window.focused(cx).map(|h| h.downgrade());
        }
        self.rebuild(Some(window), cx);
        let ix = ix.min(self.effective.len().saturating_sub(1));
        self.focused = None;
        self.cascade.forget_below(0);
        self.open = Some(Open {
            heading: ix,
            row: None,
            sub: None,
        });
        if keyboard {
            let first = self.step_in(0, None, 1);
            if let Some(o) = self.open.as_mut() {
                o.row = first;
            }
        }
        self.scroll.scroll_to_item(0);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Opens the first heading (F10).
    pub fn open_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_heading(0, true, window, cx);
    }

    /// Alt tapped alone: the bar takes the keyboard with its first heading lit (no dropdown), or gives it
    /// back when it had it. Nothing with `ui.menu_bar = "never"`.
    pub fn alt_tapped(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if crate::prefs::PrefsStore::get(cx).menu_bar() == MenuBarPref::Never {
            return;
        }
        if self.open.is_some() || self.focused.is_some() {
            self.close(window, cx);
            return;
        }
        self.previous = window.focused(cx).map(|h| h.downgrade());
        self.rebuild(Some(window), cx);
        self.focused = Some(0);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Closes the open menu, or takes the keyboard off the bar, and gives the keyboard back.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was = self.open.take().is_some() | self.focused.take().is_some();
        self.cascade.forget_below(0);
        if !was {
            return;
        }
        match self.previous.take().and_then(|h| h.upgrade()) {
            Some(handle) => handle.focus(window, cx),
            None => window.focus(&self.focus, cx),
        }
        cx.notify();
    }

    fn current_menu(&self) -> Option<&Menu> {
        self.open.and_then(|o| self.effective.get(o.heading))
    }

    /// The open dropdown's rows.
    pub fn current_rows(&self) -> Vec<Row> {
        self.current_menu().map(Menu::rows).unwrap_or_default()
    }

    /// The group of the open submenu.
    fn sub_group(&self) -> Option<&Group> {
        let o = self.open?;
        let sub = o.sub?;
        match self.current_rows().get(sub.from)? {
            Row::Submenu(g) => self.current_menu()?.groups.get(*g),
            _ => None,
        }
    }

    /// The text each drawn row shows, the open dropdown's then its submenu's: the label and, after a tab,
    /// the key (empty for a separator). What a grayed row says why is not in it.
    pub fn shown_texts(&self) -> Vec<String> {
        let Some(menu) = self.current_menu() else {
            return Vec::new();
        };
        let mut out: Vec<String> = menu
            .rows()
            .into_iter()
            .map(|r| match r {
                Row::Item { .. } => {
                    let item = menu.item_of(r).expect("an item row");
                    format!("{}\t{}", row_label(item), item.shortcut)
                }
                Row::Submenu(g) => menu.groups[g].title.clone(),
                Row::Separator => String::new(),
            })
            .collect();
        if let Some(group) = self.sub_group() {
            out.extend(
                group
                    .items
                    .iter()
                    .map(|i| format!("{}\t{}", row_label(i), i.shortcut)),
            );
        }
        out
    }

    /// The item under the keyboard, in the submenu when one has the keyboard.
    pub fn selected_item(&self) -> Option<&Item> {
        let o = self.open?;
        if let Some(Sub { item: Some(i), .. }) = o.sub {
            return self.sub_group()?.items.get(i);
        }
        let row = *self.current_rows().get(o.row?)?;
        self.current_menu()?.item_of(row)
    }

    /// The next row of level `depth` (0: the dropdown, 1: the submenu) from `from`, `delta` rows away,
    /// wrapping; from nothing, the first (or the last going up).
    fn step_in(&self, depth: usize, from: Option<usize>, delta: isize) -> Option<usize> {
        let (count, pickable): (usize, Box<dyn Fn(usize) -> bool>) = if depth == 0 {
            let rows = self.current_rows();
            (rows.len(), Box::new(move |i| rows[i].pickable()))
        } else {
            (
                self.sub_group().map_or(0, |g| g.items.len()),
                Box::new(|_| true),
            )
        };
        match from {
            Some(at) => super::look::step(count, at, delta, true, pickable),
            None if delta >= 0 => (0..count).find(|&i| pickable(i)),
            None => (0..count).rev().find(|&i| pickable(i)),
        }
    }

    /// Up / Down / Home / End in the deepest level.
    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(mut o) = self.open else { return };
        match o.sub {
            Some(mut sub) if sub.item.is_some() => {
                sub.item = self.step_in(1, sub.item, delta);
                o.sub = Some(sub);
                if let Some(i) = sub.item {
                    self.sub_scroll.scroll_to_item(i);
                }
            }
            _ => {
                // The pointer's submenu closes as the keyboard moves in the dropdown.
                if o.sub.is_some() {
                    o.sub = None;
                    self.cascade.forget_below(0);
                }
                o.row = self.step_in(0, o.row, delta);
                if let Some(r) = o.row {
                    self.scroll.scroll_to_item(r);
                }
            }
        }
        self.open = Some(o);
        cx.notify();
    }

    /// Home / End: the first or last row of the deepest level.
    fn jump_to_edge(&mut self, last: bool, cx: &mut Context<Self>) {
        let Some(mut o) = self.open else { return };
        let delta = if last { -1 } else { 1 };
        match o.sub {
            Some(mut sub) if sub.item.is_some() => {
                sub.item = self.step_in(1, None, delta);
                o.sub = Some(sub);
            }
            _ => o.row = self.step_in(0, None, delta),
        }
        self.open = Some(o);
        cx.notify();
    }

    /// Opens the submenu of row `ix`; `keyboard`: with its first row selected.
    fn open_sub(&mut self, ix: usize, keyboard: bool, cx: &mut Context<Self>) {
        let Some(o) = self.open.as_mut() else { return };
        o.row = Some(ix);
        o.sub = Some(Sub {
            from: ix,
            item: None,
        });
        if keyboard {
            let first = self.step_in(1, None, 1);
            if let Some(Sub { item, .. }) = self.open.as_mut().and_then(|o| o.sub.as_mut()) {
                *item = first;
            }
        }
        self.cascade.forget_below(0);
        self.sub_scroll.scroll_to_item(0);
        cx.notify();
    }

    /// A row of level `depth` clicked: a submenu opens at once, an item runs (a grayed one says why).
    fn activate_at(
        &mut self,
        depth: usize,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if depth == 0 {
            match self.current_rows().get(ix).copied() {
                Some(Row::Submenu(_)) => self.open_sub(ix, false, cx),
                Some(row @ Row::Item { .. }) => {
                    if let Some(item) = self.current_menu().and_then(|m| m.item_of(row)).cloned() {
                        self.run_item(item, window, cx);
                    }
                }
                _ => {}
            }
        } else if let Some(item) = self.sub_group().and_then(|g| g.items.get(ix)).cloned() {
            self.run_item(item, window, cx);
        }
    }

    /// Enter / Space on the selection: a submenu opens with its first row selected, an item runs.
    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(o) = self.open else { return };
        if let Some(Sub { item: Some(i), .. }) = o.sub {
            return self.activate_at(1, i, window, cx);
        }
        let Some(row) = o.row else { return };
        match self.current_rows().get(row) {
            Some(Row::Submenu(_)) => self.open_sub(row, true, cx),
            Some(_) => self.activate_at(0, row, window, cx),
            None => {}
        }
    }

    fn run_item(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(reason) = &item.disabled {
            status::set(cx, format!("{} - {}", item.label, reason.to_lowercase()));
            return;
        }
        self.close(window, cx);
        let action = item.action;
        window.defer(cx, move |window, cx| match action {
            Action::Command(command) => {
                commands::run(command, window, cx);
            }
            Action::Zoom(step) => crate::zoom::run(step, cx),
            Action::Recent(path) => {
                crate::app::tabs::open_in_tab(std::path::PathBuf::from(&path), cx);
            }
        });
    }

    fn step_heading(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.effective.len() as isize;
        if n == 0 {
            return;
        }
        if let Some(o) = self.open {
            let next = (o.heading as isize + delta).rem_euclid(n) as usize;
            self.open_heading(next, true, window, cx);
        } else if let Some(f) = self.focused {
            self.focused = Some((f as isize + delta).rem_euclid(n) as usize);
            cx.notify();
        }
    }

    /// A key while the bar has the keyboard with no dropdown (Alt tapped).
    fn on_focused_key(
        &mut self,
        heading: usize,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        match ks.key.as_str() {
            "escape" | "f10" => self.close(window, cx),
            "left" => self.step_heading(-1, window, cx),
            "right" => self.step_heading(1, window, cx),
            "down" | "up" | "enter" | "space" => self.open_heading(heading, true, window, cx),
            key => {
                let plain = !(ks.modifiers.control || ks.modifiers.platform);
                let letter = key
                    .chars()
                    .next()
                    .filter(|_| plain && key.chars().count() == 1);
                if !letter.is_some_and(|c| self.open_mnemonic(c, window, cx)) {
                    return;
                }
            }
        }
        cx.stop_propagation();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(h) = self.focused_heading() {
            return self.on_focused_key(h, ev, window, cx);
        }
        let Some(o) = self.open else { return };
        let row_is_sub = o
            .row
            .and_then(|r| self.current_rows().get(r).copied())
            .is_some_and(|r| matches!(r, Row::Submenu(_)));
        match ev.keystroke.key.as_str() {
            "escape" if o.sub.is_some() => self.close_sub(cx),
            "escape" | "f10" => self.close(window, cx),
            "down" => self.step(1, cx),
            "up" => self.step(-1, cx),
            "home" => self.jump_to_edge(false, cx),
            "end" => self.jump_to_edge(true, cx),
            "enter" | "space" => self.activate(window, cx),
            "left" if o.sub.is_some() => self.close_sub(cx),
            "left" => self.step_heading(-1, window, cx),
            "right" if o.sub.is_none_or(|s| s.item.is_none()) && row_is_sub => {
                self.open_sub(o.row.unwrap_or(0), true, cx)
            }
            "right" => self.step_heading(1, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Closes the submenu, its row staying selected.
    fn close_sub(&mut self, cx: &mut Context<Self>) {
        if let Some(o) = self.open.as_mut() {
            o.sub = None;
        }
        self.cascade.forget_below(0);
        cx.notify();
    }

    /// A press anywhere outside the dropdown, its submenu and the bar's row closes the menu.
    fn pressed_outside(
        &mut self,
        ev: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cascade.contains(ev.position) || self.bar_bounds.get().contains(&ev.position) {
            return;
        }
        self.close(window, cx);
    }

    /// How many headings fit in `width` before the rest folds into the `...` menu.
    fn visible_count(&self, width: f32) -> usize {
        let cell = |m: &Menu| HEADING_PAD + CHAR_WIDTH * m.title.chars().count() as f32;
        let all: f32 = self.menus.iter().map(cell).sum();
        if all <= width - 12.0 {
            return self.menus.len();
        }
        // Room for the `...` heading itself.
        let mut used = 12.0 + HEADING_PAD + CHAR_WIDTH * 3.0;
        let mut count = 0;
        for m in &self.menus {
            used += cell(m);
            if used > width {
                break;
            }
            count += 1;
        }
        count.max(1)
    }
}

impl Cascading for MenuBar {
    fn cascade(&mut self) -> &mut Cascade {
        &mut self.cascade
    }

    fn levels_open(&self) -> usize {
        match self.open {
            Some(Open { sub: Some(_), .. }) => 2,
            _ => 1,
        }
    }

    fn opened_from(&self, depth: usize) -> Option<usize> {
        (depth == 0)
            .then(|| self.open.and_then(|o| o.sub).map(|s| s.from))
            .flatten()
    }

    fn is_submenu(&self, depth: usize, ix: usize) -> bool {
        depth == 0 && matches!(self.current_rows().get(ix), Some(Row::Submenu(_)))
    }

    fn open_submenu(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        if depth == 0 {
            self.open_sub(ix, false, cx);
        }
    }

    fn close_below(&mut self, depth: usize, cx: &mut Context<Self>) {
        if depth == 0 {
            if let Some(o) = self.open.as_mut() {
                o.sub = None;
                o.row = None;
            }
            self.cascade.forget_below(0);
            cx.notify();
        }
    }
}

impl Focusable for MenuBar {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The underlined mnemonic of a title: (before, letter, after).
fn mnemonic_parts(title: &str, mnemonic: Option<char>) -> (String, Option<String>, String) {
    let Some(m) = mnemonic else {
        return (title.to_string(), None, String::new());
    };
    match title
        .char_indices()
        .find(|(_, c)| c.to_ascii_lowercase() == m)
    {
        Some((at, c)) => (
            title[..at].to_string(),
            Some(c.to_string()),
            title[at + c.len_utf8()..].to_string(),
        ),
        None => (title.to_string(), None, String::new()),
    }
}

impl Render for MenuBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.open.is_none() && self.epoch != gitpoulpi_i18n::epoch() {
            self.rebuild(None, cx);
        }
        let skin = cx.global::<Skin>().clone();
        self.set_width(window.viewport_size().width.as_f32());
        let open = self.open;
        let lit = self.focused_heading();
        let drawn = self.bar_bounds.clone();

        let mut bar = h_flex()
            .id("gp-menu-bar")
            .debug_selector(|| "gp-menu-bar".into())
            .key_context("GpMenu")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.on_key(ev, window, cx)))
            .relative()
            .child(
                canvas(move |b, _, _| drawn.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .flex_none()
            .h(px(crate::zoom::scale(BAR_HEIGHT)))
            .px(zpx(6.0))
            .gap(zpx(2.0))
            .items_center()
            .border_b_1()
            .border_color(skin.border)
            .text_sm()
            // Alt tapped: a click anywhere else gives the keyboard back and hides the bar again.
            .when(lit.is_some(), |d| {
                d.on_mouse_down_out(cx.listener(|this, _, window, cx| this.close(window, cx)))
            });

        for (ix, menu) in self.effective.iter().enumerate() {
            let is_open = open.is_some_and(|o| o.heading == ix);
            bar = bar.child(self.heading_cell(
                ix,
                menu.clone(),
                is_open,
                lit == Some(ix),
                &skin,
                window,
                cx,
            ));
        }
        bar
    }
}

impl MenuBar {
    /// The menus past the visible ones, as one menu of their groups.
    fn folded_menu(&self, visible: usize) -> Menu {
        let mut groups = Vec::new();
        for menu in &self.menus[visible..] {
            for group in &menu.groups {
                groups.push(Group {
                    key: group.key.clone(),
                    title: if menu.is_flat() {
                        menu.title.clone()
                    } else {
                        format!("{} - {}", menu.title, group.title)
                    },
                    items: group.items.clone(),
                });
            }
        }
        Menu {
            heading: self.menus[visible].heading,
            title: "...".to_string(),
            mnemonic: None,
            groups,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn heading_cell(
        &self,
        ix: usize,
        menu: Menu,
        is_open: bool,
        lit: bool,
        skin: &Skin,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (before, letter, after) = mnemonic_parts(&menu.title, menu.mnemonic);
        let label = h_flex()
            .child(before)
            .when_some(letter, |d, l| d.child(div().underline().child(l)))
            .child(after);
        div()
            .relative()
            .child(
                div()
                    .id(("gp-menu-heading", ix))
                    .debug_selector(move || format!("gp-menu-heading-{ix}"))
                    .h(px(crate::zoom::scale(BAR_HEIGHT - 6.0)))
                    .px(zpx(8.0))
                    .flex()
                    .items_center()
                    .rounded(zpx(4.0))
                    .text_color(skin.text)
                    .when(is_open || lit, |d| d.bg(skin.selection))
                    .hover(|d| d.bg(skin.hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.open.is_some_and(|o| o.heading == ix) {
                            this.close(window, cx);
                        } else {
                            this.open_heading(ix, false, window, cx);
                        }
                    }))
                    .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                        if *hovered && this.open.is_some_and(|o| o.heading != ix) {
                            this.open_heading(ix, false, window, cx);
                        }
                    })),
            )
            .when(is_open, |d| d.child(self.dropdown(&menu, skin, window, cx)))
    }

    /// The rows of level `depth`: the dropdown's (`rows`), or the submenu's items.
    fn level_rows(
        &self,
        depth: usize,
        menu: &Menu,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(o) = self.open else {
            return Vec::new();
        };
        let me = cx.entity().downgrade();
        let row_of = |ix: usize, item: &Item, selected: bool| {
            row(
                RowAt {
                    depth,
                    ix,
                    probe: self.cascade.row_probe(depth, ix),
                    me: me.clone(),
                },
                &row_label(item),
                RowEnd::Key(item.shortcut.clone()),
                item.disabled.clone(),
                item.hint.clone(),
                selected,
                skin,
            )
        };
        if depth == 1 {
            let selected = o.sub.and_then(|s| s.item);
            return self
                .sub_group()
                .map(|g| {
                    g.items
                        .iter()
                        .enumerate()
                        .map(|(ix, item)| row_of(ix, item, selected == Some(ix)))
                        .collect()
                })
                .unwrap_or_default();
        }
        menu.rows()
            .into_iter()
            .enumerate()
            .map(|(ix, r)| match r {
                Row::Separator => div()
                    .debug_selector(move || format!("gp-bar-sep-{ix}"))
                    .h(zpx(1.0))
                    .my(zpx(3.0))
                    .bg(skin.border)
                    .into_any_element(),
                Row::Item { .. } => {
                    let item = menu.item_of(r).expect("an item row");
                    row_of(ix, item, o.row == Some(ix))
                }
                Row::Submenu(g) => row(
                    RowAt {
                        depth,
                        ix,
                        probe: self.cascade.row_probe(depth, ix),
                        me: me.clone(),
                    },
                    &menu.groups[g].title,
                    RowEnd::Chevron,
                    None,
                    None,
                    o.row == Some(ix),
                    skin,
                ),
            })
            .collect()
    }

    /// A level's frame: the context menus' (`ref_menu::view`): border, radius, shadow, font size; its rows
    /// scroll when the window is too short for them.
    fn frame(
        &self,
        depth: usize,
        rows: Vec<AnyElement>,
        room: Pixels,
        skin: &Skin,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let scroll = if depth == 0 {
            &self.scroll
        } else {
            &self.sub_scroll
        };
        v_flex()
            .id(("gp-bar-level", depth))
            .occlude()
            .relative()
            .child(self.cascade.panel_probe(depth))
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, _| {
                cascade::panel_moved(this, depth, ev.position)
            }))
            .max_w(window.viewport_size().width - px(16.0))
            .bg(skin.bg)
            .border_1()
            .border_color(skin.border)
            .rounded(zpx(4.0))
            .shadow_md()
            .text_sm()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .relative()
                    .child(
                        v_flex()
                            .id(("gp-bar-rows", depth))
                            .debug_selector(move || match depth {
                                0 => "gp-menu-panels".to_string(),
                                d => format!("gp-bar-rows-{d}"),
                            })
                            .py(zpx(4.0))
                            .max_h(room)
                            .overflow_y_scroll()
                            .track_scroll(scroll)
                            .children(rows),
                    )
                    .child(gpui_kit::component::scroll::Scrollbar::vertical(scroll)),
            )
    }

    /// The dropdown under a heading, and the submenu open beside it.
    fn dropdown(
        &self,
        menu: &Menu,
        skin: &Skin,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(o) = self.open else {
            return div().into_any_element();
        };
        let room = (window.viewport_size().height - zpx(BAR_HEIGHT + 24.0)).max(zpx(80.0));
        let rows = self.level_rows(0, menu, skin, cx);
        let submenu = o.sub.and_then(|sub| {
            let anchor = self.cascade.anchor_of(0, sub.from)?;
            let rows = self.level_rows(1, menu, skin, cx);
            let panel = self
                .frame(1, rows, room, skin, window, cx)
                .debug_selector(|| "gp-bar-sub".to_string());
            Some(cascade::beside(anchor, 11, panel))
        });
        // No strip under the rows and no close cross: a menu closes by Esc or a click outside, as every menu
        // of the terminal UI (where-we-are, "Closing a surface").
        deferred(
            self.frame(0, rows, room, skin, window, cx)
                .debug_selector(|| "gp-menu-popup".to_string())
                .absolute()
                .top(px(crate::zoom::scale(BAR_HEIGHT - 4.0)))
                .left_0()
                .on_mouse_down_out(cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.pressed_outside(ev, window, cx)
                }))
                .children(submenu),
        )
        .with_priority(10)
        .into_any_element()
    }
}

/// What an item's row says: its label alone, a grayed one included (why it is grayed is its tooltip).
fn row_label(item: &Item) -> String {
    item.label.clone()
}

/// Which row a drawn row is, for its click, its hover and where it was drawn.
struct RowAt {
    depth: usize,
    ix: usize,
    probe: AnyElement,
    me: gpui_kit::WeakEntity<MenuBar>,
}

/// What a row shows on its right: its key, or the chevron of a submenu.
enum RowEnd {
    Key(String),
    Chevron,
}

/// A row: the label, then its key chord right-aligned in a muted colour (or a submenu's chevron); a grayed
/// row is muted, never lit by the pointer, and says why in a tooltip. `hint`: where a command with no key of
/// its own is reached (`b (management tab)`), said in the tooltip too, never in the key column.
#[allow(clippy::too_many_arguments)]
fn row(
    at: RowAt,
    label: &str,
    end: RowEnd,
    disabled: Option<String>,
    hint: Option<String>,
    selected: bool,
    skin: &Skin,
) -> AnyElement {
    let (hover, sel, muted) = (skin.hover, skin.selection, skin.muted);
    let RowAt {
        depth,
        ix,
        probe,
        me,
    } = at;
    let (moved, left) = (me.clone(), me.clone());
    let live = disabled.is_none();
    let why = match (disabled.filter(|w| !w.is_empty()), hint) {
        (Some(why), Some(hint)) => Some(format!("{why}\n{hint}")),
        (why, hint) => why.or(hint),
    };
    h_flex()
        .debug_selector(move || match depth {
            0 => format!("gp-bar-row-{ix}"),
            d => format!("gp-bar-row-{d}-{ix}"),
        })
        .id(("gp-bar-row", depth * 10_000 + ix))
        .relative()
        .child(probe)
        .h(zpx(26.0))
        .px_3()
        .gap(zpx(24.0))
        .items_center()
        .text_color(if live { skin.text } else { muted })
        // A grayed row is never lit by the pointer: a band would say "clickable" (the terminal UI's rule).
        .when(live, |d| d.hover(move |d| d.bg(hover)))
        .when(selected, |d| d.bg(sel))
        .child(
            div()
                .flex_1()
                .truncate()
                .child(SharedString::from(label.to_string())),
        )
        .map(|d| match end {
            RowEnd::Key(k) if !k.is_empty() => {
                d.child(div().flex_none().text_xs().text_color(muted).child(k))
            }
            RowEnd::Key(_) => d,
            RowEnd::Chevron => d.child(
                Icon::new(AssetIcon::ChevronRight)
                    .size(zpx(12.0))
                    .text_color(muted)
                    .flex_none(),
            ),
        })
        .when_some(why, |d, why| {
            d.tooltip(move |window, cx| {
                let inner =
                    gpui_kit::component::tooltip::Tooltip::new(why.clone()).build(window, cx);
                cx.new(|_| Tip(inner)).into()
            })
        })
        .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
            let _ = moved.update(cx, |this, cx| {
                cascade::row_moved(this, depth, ix, ev.position, cx)
            });
        })
        .on_hover(move |on: &bool, _, cx| {
            if !*on {
                let _ = left.update(cx, |this, _| cascade::row_left(this, depth, ix));
            }
        })
        .on_click(move |_, window, cx| {
            let _ = me.update(cx, |this, cx| this.activate_at(depth, ix, window, cx));
        })
        .into_any_element()
}

/// A grayed row's tooltip (the toolkit's), marked for the tests. It is not guarded by `util::tip`: the menu
/// is the popup.
struct Tip(AnyView);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "gp-menu-tip".to_string())
            .child(self.0.clone())
    }
}
