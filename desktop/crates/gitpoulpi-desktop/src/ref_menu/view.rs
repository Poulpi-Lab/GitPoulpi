//! The menu as a view: rows, keyboard and mouse.

use super::*;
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
    /// The rows of each open level; the last is shown.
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
    /// The rows scroll when the window is too short for them all: the arrows keep the cursor in view and a
    /// scrollbar shows there is more.
    scroll: gpui_kit::ScrollHandle,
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
            scroll: gpui_kit::ScrollHandle::new(),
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

    /// The rows shown now.
    pub fn items(&self) -> &[Item] {
        self.levels.last().map(Vec::as_slice).unwrap_or(&[])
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
        self.scroll.scroll_to_item(at);
        cx.notify();
    }

    /// The caption: the title, then the submenus opened (`main › Copy`).
    pub fn caption(&self) -> Option<String> {
        let path: Vec<&str> = (1..self.levels.len())
            .filter_map(|d| {
                let ix = self.selected.get(d - 1).copied()?;
                self.levels[d - 1].get(ix).map(Item::label)
            })
            .collect();
        if self.title.is_none() && path.is_empty() {
            return None;
        }
        Some(crate::menu::look::caption_path(
            self.title.as_deref().unwrap_or(""),
            path,
        ))
    }

    pub fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(s) = self.selected.last_mut() {
            *s = ix;
        }
        cx.notify();
    }

    /// Enter, Right or a click on the `ix`th row.
    pub fn activate(&mut self, ix: usize, cx: &mut Context<Self>) {
        // Rows moved since the frame the pointer (or the cursor) was aimed at: wait for the repaint rather
        // than run the row now at that index.
        if self.reshaped {
            return;
        }
        let Some(item) = self.items().get(ix).cloned() else {
            return;
        };
        self.select(ix, cx);
        match item {
            Item::Separator => {}
            Item::Submenu { items, .. } => {
                let first = items.iter().position(Item::selectable).unwrap_or(0);
                if let Some(acts) = self.hosting.last() {
                    let sub = match acts.get(ix) {
                        Some(Some(crate::hosting::HostingAct::Sub(acts))) => acts.clone(),
                        _ => Vec::new(),
                    };
                    self.hosting.push(sub);
                }
                self.levels.push(items);
                self.selected.push(first);
                cx.notify();
            }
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
                if let Some(Some(act)) = self.hosting.last().and_then(|acts| acts.get(ix)) {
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

    pub fn activate_selected(&mut self, cx: &mut Context<Self>) {
        self.activate(self.selected(), cx);
    }

    /// Left: back to the parent level; Escape on the first level closes.
    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        if self.levels.len() > 1 {
            self.levels.pop();
            self.selected.pop();
            if self.hosting.len() > 1 {
                self.hosting.pop();
            }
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

impl Focusable for RefMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for RefMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.reshaped = false;
        let skin = cx.global::<Skin>().clone();
        // Every row fits when the window has room (the terminal UI's menus take the screen's height); a
        // shorter window scrolls them: the window less the margins and the caption.
        let room = (window.viewport_size().height - zpx(16.0) - zpx(40.0)).max(zpx(80.0));
        let me = cx.entity().downgrade();
        let selected = self.selected();
        let named = self.selectors;
        let rows = self.items().iter().enumerate().map(|(ix, item)| {
            let me = me.clone();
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
                        ix,
                        &text,
                        key.as_deref(),
                        false,
                        color,
                        ix == selected && disabled.is_none(),
                        disabled.is_none(),
                        &skin,
                        me,
                        // A toolbar dropdown's tip goes beside the menu (below), not under the pointer.
                        named
                            .is_none()
                            .then(|| self.tips.get(label.as_str()).cloned())
                            .flatten(),
                    )
                }
                Item::Submenu { label, .. } => row(
                    ix,
                    label,
                    None,
                    true,
                    skin.text,
                    ix == selected,
                    true,
                    &skin,
                    me,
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
        });
        v_flex()
            .id("ref-menu")
            .debug_selector(|| "ref-menu".to_string())
            .key_context("GpMenu")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, _, cx| this.key(ev, cx)))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close(cx)))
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
            .child(
                div()
                    .relative()
                    .child(
                        v_flex()
                            .id("ref-menu-rows")
                            .debug_selector(|| "ref-menu-rows".to_string())
                            .max_h(room)
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(rows),
                    )
                    .child(gpui_kit::component::scroll::Scrollbar::vertical(
                        &self.scroll,
                    )),
            )
    }
}

#[allow(clippy::too_many_arguments)]
fn row(
    ix: usize,
    label: &str,
    key: Option<&str>,
    submenu: bool,
    color: gpui_kit::Hsla,
    selected: bool,
    live: bool,
    skin: &Skin,
    me: gpui_kit::WeakEntity<RefMenu>,
    tip: Option<String>,
) -> gpui_kit::AnyElement {
    let (hover, sel, muted) = (skin.hover, skin.selection, skin.muted);
    gpui_kit::component::h_flex()
        .debug_selector(move || format!("ref-menu-row-{ix}"))
        .id(("ref-menu-row", ix))
        .h(zpx(26.0))
        .px_3()
        .gap_3()
        .items_center()
        .text_color(color)
        // A grayed row is never lit: a band would say "clickable" (the terminal UI's rule).
        .when(live, |d| d.cursor_pointer().hover(move |d| d.bg(hover)))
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
        .on_click(move |_, _, cx| {
            let _ = me.update(cx, |this, cx| this.activate(ix, cx));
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
