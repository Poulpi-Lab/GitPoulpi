//! The commit context menu: a popup at the pointer (right-click) or at the selected row (the menu key,
//! Shift+F10, `.`). A submenu opens beside its parent (`menu::cascade`, the desktop's own: the terminal UI
//! drills in): when the pointer rests on its row, on a click, or on Enter or Right; Left or Esc closes it,
//! Esc at the top closes the menu. Rows are commands run through the one dispatcher; a row that cannot run
//! stays listed, grayed with its reason, and the arrows step over it. A click away and Esc close it; like
//! every menu, it has no close cross (`menu::look`).

use crate::zoom::zpx;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    actions, anchored, deferred, div, point, Anchor, App, Context, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _,
    Pixels, Point, Render, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::menu_items::{is_row, Item, Kind};
use crate::commands::{self, status};
use crate::menu::cascade::{self, Cascade, Cascading};
use crate::theme::Skin;

actions!(
    gp_log_menu,
    [MenuUp, MenuDown, MenuFirst, MenuLast, MenuRun, MenuBack, MenuInto]
);

/// Binds the menu's keys. They are bound in the menu's own context, which sits inside the Log's: the
/// deeper context wins, so the Log's arrows and Esc do not act while the menu is open.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", MenuUp, Some(CONTEXT)),
        KeyBinding::new("down", MenuDown, Some(CONTEXT)),
        KeyBinding::new("home", MenuFirst, Some(CONTEXT)),
        KeyBinding::new("end", MenuLast, Some(CONTEXT)),
        KeyBinding::new("enter", MenuRun, Some(CONTEXT)),
        KeyBinding::new("space", MenuRun, Some(CONTEXT)),
        KeyBinding::new("right", MenuInto, Some(CONTEXT)),
        KeyBinding::new("left", MenuBack, Some(CONTEXT)),
        KeyBinding::new("backspace", MenuBack, Some(CONTEXT)),
        KeyBinding::new("escape", MenuBack, Some(CONTEXT)),
    ]);
}

/// Key context of the open menu. It contains `GpMenu`, so the global key interceptor stays out of the
/// way while the menu owns the keyboard.
pub const CONTEXT: &str = "GpMenuLog";

/// The Log and the commit a row's command acts on (see `CommitMenu::acting`).
type Acting = (
    gpui_kit::WeakEntity<super::LogPanel>,
    gitpoulpi_core::domain::Oid,
);

/// The menu closed itself (a row ran, Esc, the close control, a click away).
pub struct Closed;

pub struct CommitMenu {
    title: String,
    root: Vec<Item>,
    /// The submenus open beside each other: the row of each level whose submenu is open, outermost first.
    /// The keyboard acts on the deepest level.
    path: Vec<usize>,
    cursor: usize,
    at: Point<Pixels>,
    focus: FocusHandle,
    /// Where the keyboard goes back to when the menu closes.
    back_to: FocusHandle,
    /// A menu opened on a row other than the selection: the commit its rows act on, made the Log's acting
    /// commit while a command runs (the terminal UI's menu carries its commit; nothing selects it).
    acting: Option<Acting>,
    /// The rows scroll when the window is too short for them all (a long pill menu): the arrows keep the
    /// cursor in view and a scrollbar shows there is more.
    scrolls: Vec<gpui_kit::ScrollHandle>,
    /// Where the levels and rows were drawn, and what the pointer resting on a row will do.
    cascade: Cascade,
    /// The frame's height as last drawn: the menu is placed so all of it (its bottom border too) is inside
    /// the window, as the terminal UI's whole frame is on screen. The window snap alone left a long menu's
    /// bottom rows under the window's edge.
    drawn_h: std::rc::Rc<std::cell::Cell<Pixels>>,
}

impl EventEmitter<Closed> for CommitMenu {}

impl CommitMenu {
    pub fn new(
        title: String,
        items: Vec<Item>,
        at: Point<Pixels>,
        back_to: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = Self {
            title,
            cursor: first_row(&items),
            root: items,
            path: Vec::new(),
            at,
            focus: cx.focus_handle(),
            back_to,
            acting: None,
            scrolls: vec![gpui_kit::ScrollHandle::new()],
            cascade: Cascade::default(),
            drawn_h: Default::default(),
        };
        // Focused once the gesture that opened it is over: the press that opens a menu bubbles on to the
        // panes under it, and one of them taking the keyboard back left the menu deaf to Esc and the arrows.
        this.focus.focus(window, cx);
        let focus = this.focus.clone();
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        this
    }

    /// The rows act on `commit` of `log` (see `acting`).
    pub fn set_acting(
        &mut self,
        log: gpui_kit::WeakEntity<super::LogPanel>,
        commit: gitpoulpi_core::domain::Oid,
    ) {
        self.acting = Some((log, commit));
    }

    /// The caption, as the terminal UI's menu frame title (a submenu opens beside its parent, so the path
    /// into it is on screen).
    pub fn title(&self) -> String {
        self.title.clone()
    }

    /// The row under the cursor, by index in the level on show.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The rows of the deepest level open (the one the keyboard acts on).
    pub fn items(&self) -> &[Item] {
        self.items_at(self.path.len())
    }

    /// The rows of level `depth` (0: the menu itself).
    pub fn items_at(&self, depth: usize) -> &[Item] {
        let mut list: &[Item] = &self.root;
        for &ix in self.path.iter().take(depth) {
            match list.get(ix).map(|i| &i.kind) {
                Some(Kind::Sub(inner)) => list = inner,
                _ => return &[],
            }
        }
        list
    }

    /// The lit row of level `depth`: the cursor on the deepest level, the row whose submenu is open above.
    pub fn selected_at(&self, depth: usize) -> Option<usize> {
        match depth.cmp(&self.path.len()) {
            std::cmp::Ordering::Less => self.path.get(depth).copied(),
            std::cmp::Ordering::Equal => Some(self.cursor),
            std::cmp::Ordering::Greater => None,
        }
    }

    /// The labels of the rows on show (rules left out), for tests and the title.
    pub fn labels(&self) -> Vec<String> {
        self.items()
            .iter()
            .filter(|i| is_row(i))
            .map(|i| i.label.clone())
            .collect()
    }

    /// The row under the cursor.
    pub fn current(&self) -> Option<&Item> {
        self.items().get(self.cursor)
    }

    /// The `debug_selector` of row `ix` of the deepest level (`log-menu-row-{ix}` on the menu itself,
    /// `log-menu-row-{depth}-{ix}` on a submenu).
    pub fn row_selector(&self, ix: usize) -> String {
        match self.path.len() {
            0 => format!("log-menu-row-{ix}"),
            d => format!("log-menu-row-{d}-{ix}"),
        }
    }

    /// How many submenus are open (0: none).
    pub fn depth(&self) -> usize {
        self.path.len()
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let items = self.items();
        // The arrows wrap, and step over the rules and the grayed rows (the terminal UI's `Menu::step`).
        if let Some(at) = crate::menu::look::step(items.len(), self.cursor, delta, true, |i| {
            pickable(&items[i])
        }) {
            self.cursor = at;
            if let Some(scroll) = self.scrolls.last() {
                scroll.scroll_to_item(at);
            }
            cx.notify();
        }
    }

    fn jump(&mut self, last: bool, cx: &mut Context<Self>) {
        let items = self.items();
        let rows: Vec<usize> = (0..items.len()).filter(|&i| pickable(&items[i])).collect();
        if let Some(&ix) = if last { rows.last() } else { rows.first() } {
            self.cursor = ix;
            if let Some(scroll) = self.scrolls.last() {
                scroll.scroll_to_item(ix);
            }
            cx.notify();
        }
    }

    /// Enter / click on a row of the deepest level: a submenu opens, a command runs, a disabled row says
    /// why.
    pub fn activate_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.activate_in(self.path.len(), ix, window, cx);
    }

    /// A click on row `ix` of level `depth`: as [`Self::activate_at`]; a submenu row opens its submenu
    /// beside it (closing the one open under `depth`).
    pub fn activate_in(
        &mut self,
        depth: usize,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.items_at(depth).get(ix).cloned() else {
            return;
        };
        if matches!(item.kind, Kind::Sub(_)) && item.disabled.is_none() {
            return self.open_at(depth, ix, cx);
        }
        if depth == self.path.len() {
            self.cursor = ix;
        }
        if let Some(reason) = &item.disabled {
            status::set(cx, format!("{} - {}", item.label, reason.to_lowercase()));
            cx.notify();
            return;
        }
        match item.kind {
            Kind::Rule => {}
            Kind::Ref(op, target) => {
                self.close(window, cx);
                if let Some(op) = op {
                    window.defer(cx, move |window, cx| {
                        if let Some(ws) = crate::app::workspace_of(cx) {
                            ws.update(cx, |ws, cx| match (op, target) {
                                // From the Log, a branch is renamed on its pill (the terminal UI's
                                // `RenameSpot::Pill`).
                                (
                                    crate::commands::refs_ops::RefOp::Rename,
                                    crate::ref_target::RefTarget::Local(name),
                                ) => ws.start_rename_in_log(name, window, cx),
                                (op, target) => ws.run_ref_op(op, Some(target), window, cx),
                            });
                        }
                    });
                }
            }
            Kind::Sub(_) => {}
            Kind::Run(command) => {
                self.close(window, cx);
                let acting = self.acting.clone();
                window.defer(cx, move |window, cx| match acting {
                    // The command reads the menu's commit as the one it acts on, the selection stays; what it
                    // put off to later (a deferred step) still sees it, then it is let go.
                    Some((log, commit)) => {
                        let _ = log.update(cx, |l, _| l.set_acting(Some(commit)));
                        commands::run(command, window, cx);
                        window.defer(cx, move |_, cx| {
                            let _ = log.update(cx, |l, _| l.set_acting(None));
                        });
                    }
                    None => {
                        commands::run(command, window, cx);
                    }
                });
            }
        }
    }

    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.activate_at(self.cursor, window, cx);
    }

    /// Opens the submenu of row `ix` of level `depth` beside it (whatever was open under `depth` closes);
    /// the cursor goes to its first row.
    fn open_at(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        let Some(Kind::Sub(inner)) = self.items_at(depth).get(ix).map(|i| i.kind.clone()) else {
            return;
        };
        self.truncate_to(depth);
        self.path.push(ix);
        self.cursor = first_row(&inner);
        self.scrolls.push(gpui_kit::ScrollHandle::new());
        cx.notify();
    }

    /// Keeps the levels up to `depth`; the cursor goes back to the row whose submenu closed.
    fn truncate_to(&mut self, depth: usize) {
        if self.path.len() > depth {
            self.cursor = self.path[depth];
            self.path.truncate(depth);
        }
        self.scrolls.truncate(depth + 1);
        self.cascade.forget_below(depth);
    }

    /// Left / Esc: the deepest submenu closes, or the menu at the top.
    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.path.len() {
            0 => self.close(window, cx),
            n => {
                self.truncate_to(n - 1);
                cx.notify();
            }
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.back_to.focus(window, cx);
        cx.emit(Closed);
    }

    /// One key, as the menu reads it (`up`, `down`, `home`, `end`, `enter`, `space`, `right`, `left`,
    /// `escape`). `true` when the key was the menu's.
    pub fn press(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            "down" => self.step(1, cx),
            "up" => self.step(-1, cx),
            "home" => self.jump(false, cx),
            "end" => self.jump(true, cx),
            "enter" | "space" => self.activate(window, cx),
            "right" => {
                if self
                    .current()
                    .is_some_and(|i| matches!(i.kind, Kind::Sub(_)))
                {
                    self.activate(window, cx);
                }
            }
            "left" | "backspace" | "escape" => self.back(window, cx),
            _ => return false,
        }
        true
    }
}

/// A row the cursor can land on: neither a rule nor a grayed row.
fn pickable(item: &Item) -> bool {
    is_row(item) && item.disabled.is_none()
}

fn first_row(items: &[Item]) -> usize {
    items.iter().position(pickable).unwrap_or(0)
}

impl Cascading for CommitMenu {
    fn cascade(&mut self) -> &mut Cascade {
        &mut self.cascade
    }

    fn levels_open(&self) -> usize {
        self.path.len() + 1
    }

    fn opened_from(&self, depth: usize) -> Option<usize> {
        self.path.get(depth).copied()
    }

    fn is_submenu(&self, depth: usize, ix: usize) -> bool {
        self.items_at(depth)
            .get(ix)
            .is_some_and(|i| matches!(i.kind, Kind::Sub(_)) && i.disabled.is_none())
    }

    fn open_submenu(&mut self, depth: usize, ix: usize, cx: &mut Context<Self>) {
        self.open_at(depth, ix, cx);
    }

    fn close_below(&mut self, depth: usize, cx: &mut Context<Self>) {
        self.truncate_to(depth);
        cx.notify();
    }
}

impl Focusable for CommitMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl CommitMenu {
    /// The rows of level `depth`, drawn.
    fn level_rows(&self, depth: usize, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let skin = cx.global::<Skin>().clone();
        let lit = self.selected_at(depth);
        self.items_at(depth)
            .iter()
            .enumerate()
            .map(|(ix, item)| {
                if !is_row(item) {
                    return div()
                        .h(zpx(1.0))
                        .my(zpx(3.0))
                        .bg(skin.border)
                        .into_any_element();
                }
                let disabled = item.disabled.is_some();
                let sub = matches!(item.kind, Kind::Sub(_));
                h_flex()
                    .debug_selector(move || match depth {
                        0 => format!("gp-menu-row-{ix}"),
                        d => format!("gp-menu-row-{d}-{ix}"),
                    })
                    .id(("gp-log-menu-row", depth * 10_000 + ix))
                    .debug_selector(move || match depth {
                        0 => format!("log-menu-row-{ix}"),
                        d => format!("log-menu-row-{d}-{ix}"),
                    })
                    .relative()
                    .child(self.cascade.row_probe(depth, ix))
                    .px(zpx(10.0))
                    .h(zpx(26.0))
                    .gap_4()
                    .items_center()
                    .justify_between()
                    .text_color(if disabled {
                        skin.muted
                    } else if item.danger {
                        skin.danger
                    } else {
                        skin.text
                    })
                    // A grayed row is never lit: a band would say "clickable" (the terminal UI's rule).
                    .when(lit == Some(ix) && !disabled, |d| d.bg(skin.selection))
                    .when(!disabled, |d| d.hover(|d| d.bg(skin.hover)))
                    .child(div().flex_1().truncate().child(row_text(item)))
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(if sub {
                                crate::menu::look::SUBMENU_MARK.to_string()
                            } else {
                                item.shortcut.clone()
                            }),
                    )
                    .on_mouse_move(cx.listener(
                        move |this, ev: &gpui_kit::MouseMoveEvent, _, cx| {
                            cascade::row_moved(this, depth, ix, ev.position, cx)
                        },
                    ))
                    .on_hover(cx.listener(move |this, on: &bool, _, _| {
                        if !*on {
                            cascade::row_left(this, depth, ix)
                        }
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.activate_in(depth, ix, window, cx)
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// The scrolling list of level `depth`'s rows, at most `room` tall.
    fn level_list(
        &self,
        depth: usize,
        room: Pixels,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let rows = self.level_rows(depth, cx);
        let scroll = self.scrolls.get(depth).cloned().unwrap_or_default();
        div()
            .relative()
            .child(
                v_flex()
                    .id(("gp-log-menu-rows", depth))
                    .debug_selector(move || match depth {
                        0 => "gp-log-menu-rows".to_string(),
                        d => format!("gp-log-menu-rows-{d}"),
                    })
                    .max_h(room)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .py(zpx(4.0))
                    .children(rows),
            )
            .child(gpui_kit::component::scroll::Scrollbar::vertical(&scroll))
            .into_any_element()
    }

    /// The submenus open, each beside the row it came from.
    fn submenus(&self, room: Pixels, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let skin = cx.global::<Skin>().clone();
        (1..=self.path.len())
            .filter_map(|depth| {
                let from = self.selected_at(depth - 1)?;
                let anchor = self.cascade.anchor_of(depth - 1, from)?;
                let panel = v_flex()
                    .id(("gp-log-menu-sub", depth))
                    .debug_selector(move || format!("gp-log-menu-sub-{depth}"))
                    .occlude()
                    .relative()
                    .child(self.cascade.panel_probe(depth))
                    .on_mouse_move(
                        cx.listener(move |this, ev: &gpui_kit::MouseMoveEvent, _, _| {
                            cascade::panel_moved(this, depth, ev.position)
                        }),
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .w(zpx(320.0))
                    .bg(skin.bg)
                    .text_sm()
                    .border_1()
                    .border_color(skin.border)
                    .rounded(zpx(4.0))
                    .shadow_md()
                    .child(self.level_list(depth, room, cx));
                Some(cascade::beside(anchor, 11 + depth, panel))
            })
            .collect()
    }
}

impl Render for CommitMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        // Every row fits when the window has room for them (the terminal UI's menu takes the screen's
        // height); a shorter window scrolls them: the window less the margins and the caption.
        let room = (window.viewport_size().height - zpx(16.0) - zpx(32.0)).max(zpx(80.0));
        // Placed here, not by the snap: the top at the pointer unless the frame would pass the window's
        // bottom margin, then raised to end on it (never above the top margin).
        let margin = zpx(8.0);
        let drawn_h = self.drawn_h.get();
        let top = if drawn_h > gpui_kit::px(0.0) {
            self.at
                .y
                .min(window.viewport_size().height - margin - drawn_h)
                .max(margin)
        } else {
            self.at.y
        };
        let measure = {
            let cell = self.drawn_h.clone();
            let me = cx.entity().downgrade();
            gpui_kit::canvas(
                move |b, _, cx| {
                    if cell.get() != b.size.height {
                        cell.set(b.size.height);
                        let _ = me.update(cx, |_, cx| cx.notify());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };
        let list = self.level_list(0, room, cx);
        let submenus = self.submenus(room, cx);

        deferred(
            anchored()
                .position(point(self.at.x, top))
                .anchor(Anchor::TopLeft)
                .snap_to_window_with_margin(zpx(8.0))
                .child(
                    v_flex()
                        .id("gp-log-menu")
                        .debug_selector(|| "gp-log-menu".to_string())
                        .child(measure)
                        .child(self.cascade.panel_probe(0))
                        .key_context(CONTEXT)
                        .track_focus(&self.focus)
                        .on_action(cx.listener(|this, _: &MenuUp, w, cx| {
                            this.press("up", w, cx);
                        }))
                        .on_action(cx.listener(|this, _: &MenuDown, w, cx| {
                            this.press("down", w, cx);
                        }))
                        .on_action(cx.listener(|this, _: &MenuFirst, w, cx| {
                            this.press("home", w, cx);
                        }))
                        .on_action(cx.listener(|this, _: &MenuLast, w, cx| {
                            this.press("end", w, cx);
                        }))
                        .on_action(cx.listener(|this, _: &MenuRun, w, cx| {
                            this.press("enter", w, cx);
                        }))
                        .on_action(cx.listener(|this, _: &MenuInto, w, cx| {
                            this.press("right", w, cx);
                        }))
                        .on_action(cx.listener(|this, _: &MenuBack, w, cx| {
                            this.press("escape", w, cx);
                        }))
                        .occlude()
                        .w(zpx(320.0))
                        .bg(skin.bg)
                        .text_sm()
                        .border_1()
                        .border_color(skin.border)
                        .rounded(zpx(4.0))
                        .shadow_md()
                        // A press on a submenu is not a click outside.
                        .on_mouse_down_out(cx.listener(
                            |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                                if !this.cascade.contains(ev.position) {
                                    this.close(window, cx)
                                }
                            },
                        ))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_move(cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, _, _| {
                            cascade::panel_moved(this, 0, ev.position)
                        }))
                        .child(
                            // The caption: the frame title of the terminal UI's menu, never a control.
                            h_flex()
                                .pt(zpx(4.0))
                                .px(zpx(10.0))
                                .gap_2()
                                .items_center()
                                .text_xs()
                                .text_color(skin.muted)
                                .child(
                                    div()
                                        .debug_selector(|| "gp-log-menu-caption".to_string())
                                        .flex_1()
                                        .truncate()
                                        .child(self.title.clone()),
                                ),
                        )
                        .child(list)
                        .children(submenus),
                ),
        )
        .with_priority(10)
    }
}

/// A row's text: its glyph, its label and, grayed, its reason (`menu::look::disabled_label`).
fn row_text(item: &Item) -> String {
    let label = match item.glyph {
        Some(g) => format!("{g} {}", item.label),
        None => item.label.clone(),
    };
    crate::menu::look::disabled_label(&label, item.disabled.as_deref())
}
