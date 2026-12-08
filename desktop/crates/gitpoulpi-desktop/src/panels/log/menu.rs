//! The commit context menu: a popup at the pointer (right-click) or at the selected row (the menu key,
//! Shift+F10, `.`). Submenus drill in, as in the terminal UI: Enter or Right opens one, Left or Esc goes
//! back, Esc at the top closes. Rows are commands run through the one dispatcher; a row that cannot run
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
    /// The drill-in path: an index into each level's list, outermost first.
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
    scroll: gpui_kit::ScrollHandle,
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
            scroll: gpui_kit::ScrollHandle::new(),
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

    /// The caption, as the terminal UI's menu frame title: the menu's title, then the submenus opened.
    pub fn title(&self) -> String {
        self.header()
    }

    /// The row under the cursor, by index in the level on show.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The rows of the level on show.
    pub fn items(&self) -> &[Item] {
        let mut list: &[Item] = &self.root;
        for &ix in &self.path {
            match list.get(ix).map(|i| &i.kind) {
                Some(Kind::Sub(inner)) => list = inner,
                _ => break,
            }
        }
        list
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

    /// How deep the drill-in is (0 at the top).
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
            self.scroll.scroll_to_item(at);
            cx.notify();
        }
    }

    fn jump(&mut self, last: bool, cx: &mut Context<Self>) {
        let items = self.items();
        let rows: Vec<usize> = (0..items.len()).filter(|&i| pickable(&items[i])).collect();
        if let Some(&ix) = if last { rows.last() } else { rows.first() } {
            self.cursor = ix;
            self.scroll.scroll_to_item(ix);
            cx.notify();
        }
    }

    /// Enter / click on a row: a submenu opens, a command runs, a disabled row says why.
    pub fn activate_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.items().get(ix).cloned() else {
            return;
        };
        self.cursor = ix;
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
            Kind::Sub(inner) => {
                self.path.push(ix);
                self.cursor = first_row(&inner);
                cx.notify();
            }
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

    /// Left / Esc: one level back, or close at the top.
    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.path.pop() {
            Some(ix) => {
                self.cursor = ix;
                cx.notify();
            }
            None => self.close(window, cx),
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

    fn header(&self) -> String {
        let mut path = Vec::new();
        let mut list: &[Item] = &self.root;
        for &ix in &self.path {
            if let Some(item) = list.get(ix) {
                path.push(item.label.as_str());
                if let Kind::Sub(inner) = &item.kind {
                    list = inner;
                }
            }
        }
        crate::menu::look::caption_path(&self.title, path)
    }
}

/// A row the cursor can land on: neither a rule nor a grayed row.
fn pickable(item: &Item) -> bool {
    is_row(item) && item.disabled.is_none()
}

fn first_row(items: &[Item]) -> usize {
    items.iter().position(pickable).unwrap_or(0)
}

impl Focusable for CommitMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CommitMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let cursor = self.cursor;
        // Every row fits when the window has room for them (the terminal UI's menu takes the screen's
        // height); a shorter window scrolls them: the window less the margins and the caption.
        let room = (window.viewport_size().height - zpx(16.0) - zpx(32.0)).max(zpx(80.0));
        let deep = self.depth() > 0;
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
        let rows = self
            .items()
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
                    .debug_selector(move || format!("gp-menu-row-{ix}"))
                    .id(("gp-log-menu-row", ix))
                    .debug_selector(move || format!("log-menu-row-{ix}"))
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
                    .when(cursor == ix && !disabled, |d| d.bg(skin.selection))
                    .when(!disabled, |d| {
                        d.cursor_pointer().hover(|d| d.bg(skin.hover))
                    })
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
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.activate_at(ix, window, cx)),
                    )
                    .into_any_element()
            })
            .collect::<Vec<_>>();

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
                        .on_mouse_down_out(
                            cx.listener(|this, _, window, cx| this.close(window, cx)),
                        )
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            // The caption: the frame title of the terminal UI's menu, never a control
                            // but the way back out of a submenu (its `‹ Back` row).
                            h_flex()
                                .pt(zpx(4.0))
                                .px(zpx(10.0))
                                .gap_2()
                                .items_center()
                                .text_xs()
                                .text_color(skin.muted)
                                .when(deep, |d| {
                                    d.child(
                                        div()
                                            .id("gp-log-menu-back")
                                            .debug_selector(|| "gp-log-menu-back".to_string())
                                            .cursor_pointer()
                                            .hover(|d| d.bg(skin.hover))
                                            .child("\u{2039}")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                if this.depth() > 0 {
                                                    this.back(window, cx);
                                                }
                                            })),
                                    )
                                })
                                .child(
                                    div()
                                        .debug_selector(|| "gp-log-menu-caption".to_string())
                                        .flex_1()
                                        .truncate()
                                        .child(self.header()),
                                ),
                        )
                        .child(
                            div()
                                .relative()
                                .child(
                                    v_flex()
                                        .id("gp-log-menu-rows")
                                        .debug_selector(|| "gp-log-menu-rows".to_string())
                                        .max_h(room)
                                        .overflow_y_scroll()
                                        .track_scroll(&self.scroll)
                                        .py(zpx(4.0))
                                        .children(rows),
                                )
                                .child(gpui_kit::component::scroll::Scrollbar::vertical(
                                    &self.scroll,
                                )),
                        ),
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
