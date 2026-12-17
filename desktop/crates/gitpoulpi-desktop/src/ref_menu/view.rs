//! The menu as a view: rows, keyboard and mouse.

use super::*;
use crate::menu::cascade::{self, Cascade, Cascading};
use crate::zoom::zpx;

// -- the view ---------------------------------------------------------------------------------------

/// `open` with each row `slot` names swapped for the row of `fresh` with the same slot; every other row of
/// `open` kept, in place ([`RefMenu::refresh_rows`]).
pub fn keep_rows<K: PartialEq>(
    mut open: Vec<Item>,
    fresh: &[Item],
    slot: impl Fn(&Item) -> Option<K>,
) -> Vec<Item> {
    for row in &mut open {
        let Some(key) = slot(row) else { continue };
        if let Some(new) = fresh.iter().find(|f| slot(f).as_ref() == Some(&key)) {
            *row = new.clone();
        }
    }
    open
}

/// What the menu tells its owner.
pub enum RefMenuEvent {
    /// Run `op` on the menu's target, and close.
    Run(RefOp),
    /// A drop row was chosen.
    Drop(rules::DropOp),
    /// A hosting row was chosen: run its act, and close.
    Hosting(crate::hosting::HostingAct),
    /// A row that cannot run was chosen: say why (the menu stays open).
    Refused(String),
    Close,
}

impl EventEmitter<RefMenuEvent> for RefMenu {}

pub struct RefMenu {
    title: Option<String>,
    /// The rows of each open level: the first, then each submenu opened beside the one before
    /// (`menu::cascade`). The keyboard acts on the last.
    levels: Vec<Vec<Item>>,
    selected: Vec<usize>,
    /// For a drop menu: the op of each row, in order of the actionable rows.
    drops: Vec<Option<rules::DropOp>>,
    /// For a hosting menu: the act of each row of each open level, in the rows' order (`None` for a
    /// separator or a dimmed row; a submenu row holds its rows' acts as `HostingAct::Sub`).
    hosting: Vec<Vec<Option<crate::hosting::HostingAct>>>,
    pub position: Point<Pixels>,
    focus: FocusHandle,
    /// What hovering a row explains, by the row's label (the terminal UI's `RemoteMenuRow` tooltips).
    tips: std::collections::HashMap<String, String>,
    /// The rows were swapped for a different number of rows since the last paint (a late answer added or
    /// dropped one): the row a click or Enter names was counted on the old rows and would run a neighbour.
    /// The next paint clears it; until then `activate` does nothing (the terminal UI's `Menu::reshaped`).
    reshaped: bool,
    /// Which corner of the menu sits on `position` (a toolbar dropdown hangs above its arrow).
    pub anchor: gpui_kit::Anchor,
    /// Extra selectors of the rows, `{prefix}-row-{ix}` and `{prefix}-text-{label}` (a toolbar dropdown's
    /// own names).
    selectors: Option<&'static str>,
    /// The row the pointer is on, and where each row was drawn: a toolbar dropdown shows a row's tip at the
    /// side of the menu, never over the rows (the terminal UI's `RemoteMenuRow` tooltip).
    hovered: Option<usize>,
    drawn:
        std::rc::Rc<std::cell::RefCell<std::collections::HashMap<usize, gpui_kit::Bounds<Pixels>>>>,
    /// The rows of each level scroll when the window is too short for them all: the arrows keep the cursor
    /// in view and a scrollbar shows there is more.
    scrolls: Vec<gpui_kit::ScrollHandle>,
    /// Where the levels and rows were drawn, and what the pointer resting on a row will do.
    cascade: Cascade,
}

impl RefMenu {
    pub fn new(items: Vec<Item>, position: Point<Pixels>, cx: &mut Context<Self>) -> Self {
        let first = items.iter().position(Item::selectable).unwrap_or(0);
        Self {
            title: None,
            levels: vec![items],
            selected: vec![first],
            drops: Vec::new(),
            hosting: Vec::new(),
            position,
            focus: cx.focus_handle(),
            tips: Default::default(),
            reshaped: false,
            anchor: gpui_kit::Anchor::TopLeft,
            selectors: None,
            hovered: None,
            drawn: Default::default(),
            scrolls: vec![gpui_kit::ScrollHandle::new()],
            cascade: Cascade::default(),
        }
    }

    /// `position` is where this corner of the menu goes.
    pub fn with_anchor(mut self, anchor: gpui_kit::Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// The rows are also named `{prefix}-row-{ix}` and `{prefix}-text-{label}`.
    pub fn with_selectors(mut self, prefix: &'static str) -> Self {
        self.selectors = Some(prefix);
        self
    }

    /// Gives rows a tooltip: `(label of the row, what hovering it says)`.
    pub fn with_tips(mut self, tips: Vec<(String, String)>) -> Self {
        self.tips = tips.into_iter().collect();
        self
    }

    /// The tooltip of the row labelled `label`, if it has one.
    pub fn tip_of(&self, label: &str) -> Option<&str> {
        self.tips.get(label).map(String::as_str)
    }

    /// A caption over the rows (the terminal UI's menu title: a file's name, "N files").
    pub fn with_title(mut self, title: String) -> Self {
        self.title = Some(title);
        self
    }

    /// The first level's rows are replaced, the cursor and the open submenus kept where they still are (the
    /// terminal UI rebuilds an open menu in place when git's binary answer lands).
    pub fn replace_items(&mut self, items: Vec<Item>, cx: &mut Context<Self>) {
        if self.levels.first().map_or(0, Vec::len) != items.len() {
            self.reshaped = true;
        }
        let mut levels = vec![items];
        for depth in 1..self.levels.len() {
            let ix = self.selected.get(depth - 1).copied().unwrap_or(0);
            match levels[depth - 1].get(ix) {
                Some(Item::Submenu { items, .. }) => levels.push(items.clone()),
                _ => break,
            }
        }
        self.levels = levels;
        self.selected.truncate(self.levels.len());
        self.scrolls.truncate(self.levels.len());
        self.cascade.forget_below(self.levels.len() - 1);
        cx.notify();
    }

    /// Takes from `fresh` only the first-level rows `slot` names, each into the open row with the same slot;
    /// every other row stays exactly as it was (the terminal UI's `Menu::refresh_rows`). A late answer (git's
    /// binary verdict) rebuilds an open menu from the current state, and that state may have grown or lost a
    /// row meanwhile (the LFS submenu once LFS status lands): a plain [`RefMenu::replace_items`] would move
    /// every row below it, under a pointer already aimed at the row the user read. Such a row waits for the
    /// next menu.
    pub fn refresh_rows<K: PartialEq>(
        &mut self,
        fresh: Vec<Item>,
        slot: impl Fn(&Item) -> Option<K>,
        cx: &mut Context<Self>,
    ) {
        let rows = keep_rows(
            self.levels.first().cloned().unwrap_or_default(),
            &fresh,
            slot,
        );
        self.replace_items(rows, cx);
    }

    /// A drop menu: `title` names the pair, `rows` are the offers.
    pub fn for_drop(
        title: String,
        rows: Vec<(Item, Option<rules::DropOp>)>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Self {
        let drops = rows.iter().map(|(_, op)| *op).collect();
        let mut menu = Self::new(rows.into_iter().map(|(i, _)| i).collect(), position, cx);
        menu.title = Some(title);
        menu.drops = drops;
        menu
    }

    /// A hosting menu: `title` names the item, `rows` are its rows and what each runs.
    pub fn for_hosting(
        title: String,
        rows: Vec<crate::hosting::menus::MenuRow>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Self {
        let hosting = vec![rows.iter().map(|(_, act)| act.clone()).collect()];
        let mut menu = Self::new(rows.into_iter().map(|(i, _)| i).collect(), position, cx);
        menu.title = Some(title);
        menu.hosting = hosting;
        menu
    }

    /// The caption over the rows, if any.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The rows of the deepest level open (the one the keyboard acts on).
    pub fn items(&self) -> &[Item] {
        self.levels.last().map(Vec::as_slice).unwrap_or(&[])
    }

    /// How many levels are open: 1, and one more per submenu open beside it.
    pub fn depth(&self) -> usize {
        self.levels.len()
    }

    /// The `debug_selector` of row `ix` of the deepest level (`ref-menu-row-{ix}` on the menu itself,
    /// `ref-menu-row-{depth}-{ix}` on a submenu).
    pub fn row_selector(&self, ix: usize) -> String {
        match self.levels.len() - 1 {
            0 => format!("ref-menu-row-{ix}"),
            d => format!("ref-menu-row-{d}-{ix}"),
        }
    }

    /// The rows of level `depth` (0: the menu itself).
    pub fn items_at(&self, depth: usize) -> &[Item] {
        self.levels.get(depth).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The lit row of level `depth`: the cursor on the deepest level, the row whose submenu is open above.
    pub fn selected_at(&self, depth: usize) -> Option<usize> {
        self.selected.get(depth).copied()
    }

    pub fn selected(&self) -> usize {
        self.selected.last().copied().unwrap_or(0)
    }

    pub fn labels(&self) -> Vec<String> {
        self.items().iter().map(|i| i.label().to_string()).collect()
    }

    /// The text the `ix`th row shows: its label, and a grayed row's reason in brackets.
    pub fn shown_label(&self, ix: usize) -> String {
        match self.items().get(ix) {
            Some(Item::Action {
                label, disabled, ..
            }) => crate::menu::look::disabled_label(label, disabled.as_deref()),
            Some(item) => item.label().to_string(),
            None => String::new(),
        }
    }

    /// The key hint the `ix`th row shows.
    pub fn key_of(&self, ix: usize) -> Option<String> {
        match self.items().get(ix) {
            Some(Item::Action { key, .. }) => key.clone(),
            _ => None,
        }
    }

    /// Whether the `ix`th row is dimmed, and why.
    pub fn refusal(&self, ix: usize) -> Option<String> {
        match self.items().get(ix) {
            Some(Item::Action { disabled, .. }) => disabled.clone(),
            _ => None,
        }
    }

    pub fn move_by(&mut self, delta: isize, cx: &mut Context<Self>) {
        let items = self.items();
        let Some(at) = crate::menu::look::step(items.len(), self.selected(), delta, false, |i| {
            items[i].selectable()
        }) else {
            return;
        };
        if let Some(s) = self.selected.last_mut() {
            *s = at;
        }
        if let Some(scroll) = self.scrolls.last() {
            scroll.scroll_to_item(at);
        }
        cx.notify();
    }

    /// The caption over the first level: the title (a submenu opens beside its parent, so the path into it
    /// is on screen).
    pub fn caption(&self) -> Option<String> {
        self.title.clone()
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(s) = self.selected.last_mut() {
            *s = ix;
        }
        cx.notify();
    }

    /// Enter, Right or a click on the `ix`th row of the deepest level.
    pub fn activate(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.activate_at(self.levels.len() - 1, ix, cx);
    }

    /// A click on the `ix`th row of level `depth` (Enter and Right on the deepest one): a submenu opens
    /// beside it at once, a row runs.
    pub fn activate_at(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        // Rows moved since the frame the pointer (or the cursor) was aimed at: wait for the repaint rather
        // than run the row now at that index.
        if self.reshaped {
            return;
        }
        let Some(item) = self.items_at(depth).get(ix).cloned() else {
            return;
        };
        if let Some(s) = self.selected.get_mut(depth) {
            *s = ix;
        }
        cx.notify();
        match item {
            Item::Separator => {}
            Item::Submenu { .. } => self.open_at(depth, ix, cx),
            // A placeholder row (git has not answered yet) has no reason to give.
            Item::Action {
                disabled: Some(why),
                ..
            } if why.is_empty() => {}
            Item::Action {
                disabled: Some(why),
                ..
            } => cx.emit(RefMenuEvent::Refused(why)),
            Item::Action { op: None, .. } if !self.hosting.is_empty() => {
                if let Some(Some(act)) = self.hosting.get(depth).and_then(|acts| acts.get(ix)) {
                    cx.emit(RefMenuEvent::Hosting(act.clone()));
                }
            }
            Item::Action { op: Some(op), .. } => {
                if self.drops.is_empty() {
                    cx.emit(RefMenuEvent::Run(op));
                } else {
                    match self.drops.get(ix) {
                        Some(Some(d)) => cx.emit(RefMenuEvent::Drop(*d)),
                        // A row with no offer behind it (Cancel) closes the menu.
                        Some(None) => cx.emit(RefMenuEvent::Close),
                        None => {}
                    }
                }
            }
            Item::Action { op: None, .. } => {}
        }
    }

    /// Opens the submenu of row `ix` of level `depth` beside it (whatever was open under `depth` closes);
    /// the cursor goes to its first row.
    fn open_at(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        let Some(Item::Submenu { items, .. }) = self.items_at(depth).get(ix).cloned() else {
            return;
        };
        self.truncate_to(depth);
        if let Some(s) = self.selected.get_mut(depth) {
            *s = ix;
        }
        let first = items.iter().position(Item::selectable).unwrap_or(0);
        if !self.hosting.is_empty() {
            let sub = match self.hosting.get(depth).and_then(|acts| acts.get(ix)) {
                Some(Some(crate::hosting::HostingAct::Sub(acts))) => acts.clone(),
                _ => Vec::new(),
            };
            self.hosting.push(sub);
        }
        self.levels.push(items);
        self.selected.push(first);
        self.scrolls.push(gpui_kit::ScrollHandle::new());
        cx.notify();
    }

    /// Keeps the levels up to `depth`.
    fn truncate_to(&mut self, depth: usize) {
        let keep = depth + 1;
        self.levels.truncate(keep);
        self.selected.truncate(keep);
        self.scrolls.truncate(keep);
        if !self.hosting.is_empty() {
            self.hosting.truncate(keep);
        }
        self.cascade.forget_below(depth);
    }

    pub fn activate_selected(&mut self, cx: &mut Context<Self>) {
        self.activate(self.selected(), cx);
    }

    /// Left or Escape: the deepest submenu closes, the cursor back on its row in the parent; `false` on the
    /// first level (Escape there closes the menu).
    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        if self.levels.len() > 1 {
            self.truncate_to(self.levels.len() - 2);
            cx.notify();
            true
        } else {
            false
        }
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(RefMenuEvent::Close);
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        match ks.key.as_str() {
            "up" => self.move_by(-1, cx),
            "down" => self.move_by(1, cx),
            "enter" | "right" => self.activate_selected(cx),
            "left" => {
                self.back(cx);
            }
            "escape" if !self.back(cx) => self.close(cx),
            "escape" => {}
            _ => {}
        }
        cx.stop_propagation();
    }
}

impl Cascading for RefMenu {
    fn cascade(&mut self) -> &mut Cascade {
        &mut self.cascade
    }

    fn levels_open(&self) -> usize {
        self.levels.len()
    }

    fn opened_from(&self, depth: usize) -> Option<usize> {
        (self.levels.len() > depth + 1)
            .then(|| self.selected_at(depth))
            .flatten()
    }

    fn is_submenu(&self, depth: usize, ix: usize) -> bool {
        matches!(self.items_at(depth).get(ix), Some(Item::Submenu { .. }))
    }

    fn open_submenu(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        self.open_at(depth, ix, cx);
    }

    fn close_below(&mut self, depth: usize, cx: &mut Context<Self>) {
        self.truncate_to(depth);
        cx.notify();
    }
}

impl Focusable for RefMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl RefMenu {
    /// The rows of level `depth`, drawn.
    fn level_rows(
        &self,
        depth: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let selected = self.selected_at(depth);
        // A toolbar dropdown's own row names and side tips are its first level's.
        let named = self.selectors.filter(|_| depth == 0);
        self.items_at(depth)
            .iter()
            .enumerate()
            .map(|(ix, item)| {
                let at = RowAt {
                    depth,
                    ix,
                    probe: self.cascade.row_probe(depth, ix),
                    me: me.clone(),
                };
                let row = match item {
                    Item::Separator => div()
                        .h(zpx(1.0))
                        .my(zpx(3.0))
                        .bg(skin.border)
                        .into_any_element(),
                    Item::Action {
                        label,
                        disabled,
                        danger,
                        key,
                        ..
                    } => {
                        let color = if disabled.is_some() {
                            skin.muted
                        } else if *danger {
                            skin.danger
                        } else {
                            skin.text
                        };
                        let text = crate::menu::look::disabled_label(label, disabled.as_deref());
                        row(
                            at,
                            &text,
                            key.as_deref(),
                            false,
                            color,
                            selected == Some(ix) && disabled.is_none(),
                            disabled.is_none(),
                            &skin,
                            // A toolbar dropdown's tip goes beside the menu (below), not under the pointer.
                            named
                                .is_none()
                                .then(|| self.tips.get(label.as_str()).cloned())
                                .flatten(),
                        )
                    }
                    Item::Submenu { label, .. } => row(
                        at,
                        label,
                        None,
                        true,
                        skin.text,
                        selected == Some(ix),
                        true,
                        &skin,
                        None,
                    ),
                };
                match named {
                    Some(prefix) => {
                        let text = item.label().to_string();
                        let tip = self.tips.get(item.label()).cloned();
                        let beside = tip.filter(|_| self.hovered == Some(ix)).and_then(|t| {
                            let at = self.drawn.borrow().get(&ix).copied()?;
                            Some(side_tip(&t, at, window, &skin, prefix, ix))
                        });
                        let probe = self.drawn.clone();
                        div()
                            .id(("ref-menu-named", ix))
                            .debug_selector(move || format!("{prefix}-row-{ix}"))
                            .relative()
                            .child(
                                gpui_kit::canvas(
                                    move |b, _, _| {
                                        probe.borrow_mut().insert(ix, b);
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .size_full(),
                            )
                            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                                let now = if *on {
                                    Some(ix)
                                } else if this.hovered == Some(ix) {
                                    None
                                } else {
                                    this.hovered
                                };
                                if now != this.hovered {
                                    this.hovered = now;
                                    cx.notify();
                                }
                            }))
                            .child(
                                div()
                                    .debug_selector(move || format!("{prefix}-text-{text}"))
                                    .child(row),
                            )
                            .children(beside)
                            .into_any_element()
                    }
                    None => row,
                }
            })
            .collect()
    }

    /// The scrolling list of level `depth`'s rows, at most `room` tall.
    fn level_list(
        &self,
        depth: usize,
        room: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let rows = self.level_rows(depth, window, cx);
        let scroll = self.scrolls.get(depth).cloned().unwrap_or_default();
        div()
            .relative()
            .child(
                v_flex()
                    .id(("ref-menu-rows", depth))
                    .debug_selector(move || match depth {
                        0 => "ref-menu-rows".to_string(),
                        d => format!("ref-menu-rows-{d}"),
                    })
                    .max_h(room)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .children(rows),
            )
            .child(gpui_kit::component::scroll::Scrollbar::vertical(&scroll))
            .into_any_element()
    }

    /// The submenus open, each beside the row it came from.
    fn submenus(
        &self,
        room: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let skin = cx.global::<Skin>().clone();
        (1..self.levels.len())
            .filter_map(|depth| {
                let from = self.selected_at(depth - 1)?;
                let anchor = self.cascade.anchor_of(depth - 1, from)?;
                let panel = v_flex()
                    .id(("ref-menu-sub", depth))
                    .debug_selector(move || format!("ref-menu-sub-{depth}"))
                    .occlude()
                    .relative()
                    .child(self.cascade.panel_probe(depth))
                    .on_mouse_move(
                        cx.listener(move |this, ev: &gpui_kit::MouseMoveEvent, _, _| {
                            cascade::panel_moved(this, depth, ev.position)
                        }),
                    )
                    .min_w(zpx(200.0))
                    .max_w(window.viewport_size().width - gpui_kit::px(16.0))
                    .py(zpx(4.0))
                    .bg(skin.bg)
                    .border_1()
                    .border_color(skin.border)
                    .rounded(zpx(4.0))
                    .shadow_md()
                    .text_sm()
                    .child(self.level_list(depth, room, window, cx));
                Some(cascade::beside(anchor, 8 + depth, panel))
            })
            .collect()
    }
}

impl Render for RefMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.reshaped = false;
        let skin = cx.global::<Skin>().clone();
        // Every row fits when the window has room (the terminal UI's menus take the screen's height); a
        // shorter window scrolls them: the window less the margins and the caption.
        let room = (window.viewport_size().height - zpx(16.0) - zpx(40.0)).max(zpx(80.0));
        let list = self.level_list(0, room, window, cx);
        let submenus = self.submenus(room, window, cx);
        v_flex()
            .id("ref-menu")
            .debug_selector(|| "ref-menu".to_string())
            .key_context("GpMenu")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, _, cx| this.key(ev, cx)))
            // A press on a submenu is not a click outside.
            .on_mouse_down_out(cx.listener(|this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                if !this.cascade.contains(ev.position) {
                    this.close(cx)
                }
            }))
            .on_mouse_move(cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, _, _| {
                cascade::panel_moved(this, 0, ev.position)
            }))
            .relative()
            .child(self.cascade.panel_probe(0))
            .min_w(zpx(260.0))
            // As wide as its longest row, as the terminal UI's menu (`context_menu.rs`), up to the window.
            .max_w(window.viewport_size().width - gpui_kit::px(16.0))
            .py(zpx(4.0))
            .bg(skin.bg)
            .border_1()
            .border_color(skin.border)
            .rounded(zpx(4.0))
            .shadow_md()
            .text_sm()
            .when_some(self.caption(), |d, t| {
                d.child(
                    crate::menu::look::caption(t, &skin)
                        .debug_selector(|| "ref-menu-caption".to_string()),
                )
            })
            .child(list)
            .children(submenus)
    }
}

/// Which row a drawn row is, for its click, its hover and where it was drawn.
struct RowAt {
    depth: usize,
    ix: usize,
    probe: gpui_kit::AnyElement,
    me: gpui_kit::WeakEntity<RefMenu>,
}

#[allow(clippy::too_many_arguments)]
fn row(
    at: RowAt,
    label: &str,
    key: Option<&str>,
    submenu: bool,
    color: gpui_kit::Hsla,
    selected: bool,
    live: bool,
    skin: &Skin,
    tip: Option<String>,
) -> gpui_kit::AnyElement {
    let (hover, sel, muted) = (skin.hover, skin.selection, skin.muted);
    let RowAt {
        depth,
        ix,
        probe,
        me,
    } = at;
    let (moved, left) = (me.clone(), me.clone());
    gpui_kit::component::h_flex()
        .debug_selector(move || match depth {
            0 => format!("ref-menu-row-{ix}"),
            d => format!("ref-menu-row-{d}-{ix}"),
        })
        .id(("ref-menu-row", depth * 10_000 + ix))
        .relative()
        .child(probe)
        .h(zpx(26.0))
        .px_3()
        .gap_3()
        .items_center()
        .text_color(color)
        // A grayed row is never lit: a band would say "clickable" (the terminal UI's rule).
        .when(live, |d| d.hover(move |d| d.bg(hover)))
        .when(selected, |d| d.bg(sel))
        .child(
            div()
                .flex_1()
                .truncate()
                .child(SharedString::from(label.to_string())),
        )
        .when_some(key.map(str::to_string), |d, k| {
            d.child(div().flex_none().text_xs().text_color(muted).child(k))
        })
        .when(submenu, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_color(muted)
                    .child(crate::menu::look::SUBMENU_MARK),
            )
        })
        .when_some(tip, |d, tip| {
            d.tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            })
        })
        .on_mouse_move(move |ev: &gpui_kit::MouseMoveEvent, _, cx| {
            let _ = moved.update(cx, |this, cx| {
                cascade::row_moved(this, depth, ix, ev.position, cx)
            });
        })
        .on_hover(move |on: &bool, _, cx| {
            if !*on {
                let _ = left.update(cx, |this, _| cascade::row_left(this, depth, ix));
            }
        })
        .on_click(move |_, _, cx| {
            let _ = me.update(cx, |this, cx| this.activate_at(depth, ix, cx));
        })
        .into_any_element()
}

/// The tip of a toolbar dropdown's row, at the side of the menu: right of the row when it fits in the window,
/// else left of it, its top a little above the row's (the terminal UI's `RemoteMenuRow` tooltip).
fn side_tip(
    text: &str,
    row: gpui_kit::Bounds<Pixels>,
    window: &Window,
    skin: &Skin,
    prefix: &'static str,
    ix: usize,
) -> gpui_kit::AnyElement {
    use gpui_kit::{anchored, deferred, px, Anchor};
    let view = window.viewport_size();
    // The menu's own padding sits between the row and the menu's edge.
    let gap = zpx(14.0);
    let width = crate::app::tip_box_width(window, text);
    let fits = row.right() + gap + width <= view.width - px(8.0);
    deferred(
        anchored().anchor(Anchor::TopLeft).child(
            div()
                .debug_selector(move || format!("{prefix}-tip-{ix}"))
                .absolute()
                .top(-zpx(4.0))
                .when(fits, |d| d.left(row.size.width + gap))
                .when(!fits, |d| d.left(-(width + gap)))
                .w(width)
                .px(zpx(8.0))
                .py(zpx(4.0))
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .bg(skin.bg)
                .text_xs()
                .text_color(skin.text)
                .child(SharedString::from(text.to_string())),
        ),
    )
    .with_priority(8)
    .into_any_element()
}
