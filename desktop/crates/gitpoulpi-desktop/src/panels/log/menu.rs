//! The context menu of the Log (commit, WIP, stash, ref pill, column chooser): a popup at the pointer
//! (right-click) or at the selected row (the menu key, Shift+F10, `.`), the terminal UI's `context_menu`.
//! Submenus drill in: Enter or Right opens one and a `‹ Back` row leads the list; Left, Backspace or Esc
//! goes back, Esc at the top closes. The title is what the menu is about (`a1b2c3d`, `a1b2c3d › Reset`).
//! A row that cannot run is listed grayed with its reason in its label (`Split commit... (reason)`), is
//! never selected and a click on it does nothing. A row has its glyph in its label, its key at the right.
//! Rows are commands run through the one dispatcher.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    actions, anchored, deferred, div, point, Anchor, App, Context, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _,
    Pixels, Point, Render, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::menu_items::{is_row, Item, Kind};
use crate::commands;
use crate::theme::Skin;

actions!(
    gp_log_menu,
    [MenuUp, MenuDown, MenuFirst, MenuLast, MenuRun, MenuBack, MenuInto]
);

/// The mark at the end of a row that opens a submenu, and the one on the row that leaves it.
pub const SUBMENU_MARK: &str = "\u{203A}";
pub const BACK_MARK: &str = "\u{2039}";

/// Binds the menu's keys. They are bound in the menu's own context, which sits inside the Log's: the
/// deeper context wins, so the Log's arrows and Esc do not act while the menu is open.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", MenuUp, Some(CONTEXT)),
        KeyBinding::new("k", MenuUp, Some(CONTEXT)),
        KeyBinding::new("down", MenuDown, Some(CONTEXT)),
        KeyBinding::new("j", MenuDown, Some(CONTEXT)),
        KeyBinding::new("home", MenuFirst, Some(CONTEXT)),
        KeyBinding::new("end", MenuLast, Some(CONTEXT)),
        KeyBinding::new("enter", MenuRun, Some(CONTEXT)),
        KeyBinding::new("space", MenuRun, Some(CONTEXT)),
        KeyBinding::new("right", MenuInto, Some(CONTEXT)),
        KeyBinding::new("l", MenuInto, Some(CONTEXT)),
        KeyBinding::new("left", MenuBack, Some(CONTEXT)),
        KeyBinding::new("h", MenuBack, Some(CONTEXT)),
        KeyBinding::new("backspace", MenuBack, Some(CONTEXT)),
        KeyBinding::new("escape", MenuBack, Some(CONTEXT)),
    ]);
}

/// Key context of the open menu. It contains `GpMenu`, so the global key interceptor stays out of the
/// way while the menu owns the keyboard.
pub const CONTEXT: &str = "GpMenuLog";

/// The menu closed itself (a row ran, Esc, the close control, a click away).
pub struct Closed;

pub struct CommitMenu {
    title: String,
    root: Vec<Item>,
    /// The drill-in path: an index into each level's list, outermost first.
    path: Vec<usize>,
    /// The row under the keyboard, counting the `Back` row when there is one.
    cursor: usize,
    at: Point<Pixels>,
    focus: FocusHandle,
    /// Where the keyboard goes back to when the menu closes.
    back_to: FocusHandle,
    /// The frame carries a close cross (the columns chooser: a checklist that stays open).
    closable: bool,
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
            closable: false,
        };
        this.focus.focus(window, cx);
        // Again once the press that opened the menu has bubbled up: a container that tracks its own focus
        // takes it on that press, and the keys must reach the menu.
        let focus = this.focus.clone();
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        this
    }

    /// Gives the frame the app's close cross.
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// Swaps the rows keeping the cursor where it is: a checklist redraws its boxes after a click without
    /// closing.
    pub fn replace_items(&mut self, items: Vec<Item>, cx: &mut Context<Self>) {
        self.root = items;
        self.path.clear();
        self.cursor = self.cursor.min(self.items().len().saturating_sub(1));
        cx.notify();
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

    /// The row under the cursor (`None` on the `Back` row).
    pub fn current(&self) -> Option<&Item> {
        self.items().get(self.cursor.checked_sub(self.back_rows())?)
    }

    /// How deep the drill-in is (0 at the top).
    pub fn depth(&self) -> usize {
        self.path.len()
    }

    /// The title as drawn: what the menu is about, then the submenus opened, `a1b2c3d › Reset`.
    pub fn title(&self) -> String {
        self.header()
    }

    /// Whether the `Back` row leads the list.
    fn back_rows(&self) -> usize {
        usize::from(!self.path.is_empty())
    }

    /// Whether the keyboard and the mouse may land on display row `d` (the `Back` row counts).
    fn selectable_at(&self, d: usize) -> bool {
        match d.checked_sub(self.back_rows()) {
            None => true,
            Some(ix) => self.items().get(ix).is_some_and(selectable),
        }
    }

    fn display_rows(&self) -> Vec<usize> {
        (0..self.items().len() + self.back_rows())
            .filter(|d| self.selectable_at(*d))
            .collect()
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let rows = self.display_rows();
        if rows.is_empty() {
            return;
        }
        let at = rows.iter().position(|&i| i == self.cursor).unwrap_or(0) as isize;
        let next = (at + delta).rem_euclid(rows.len() as isize) as usize;
        self.cursor = rows[next];
        cx.notify();
    }

    fn jump(&mut self, last: bool, cx: &mut Context<Self>) {
        let rows = self.display_rows();
        if let Some(&ix) = if last { rows.last() } else { rows.first() } {
            self.cursor = ix;
            cx.notify();
        }
    }

    /// Enter / click on row `ix` of the level on show (the `Back` row is not counted): a submenu opens,
    /// a command runs, a grayed row does nothing.
    pub fn activate_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.items().get(ix).cloned() else {
            return;
        };
        if item.disabled.is_some() {
            return;
        }
        self.cursor = ix + self.back_rows();
        match item.kind {
            Kind::Rule => {}
            Kind::Ref(op, target) => {
                self.close(window, cx);
                if let Some(op) = op {
                    window.defer(cx, move |window, cx| {
                        let Some(ws) = crate::app::workspace_of(cx) else {
                            return;
                        };
                        // A rename from a pill is typed in a box over the pill, in the Log.
                        if let (crate::commands::refs_ops::RefOp::Rename, Some(name)) =
                            (op, local_name(&target))
                        {
                            let log = ws.read(cx).log.clone();
                            if log.update(cx, |l, cx| l.start_inline_rename(&name, window, cx)) {
                                return;
                            }
                        }
                        ws.update(cx, |ws, cx| ws.run_ref_op(op, Some(target), window, cx));
                    });
                }
            }
            Kind::Sub(inner) => {
                self.path.push(ix);
                self.cursor = first_row(&inner) + 1;
                cx.notify();
            }
            Kind::Run(command) => {
                self.close(window, cx);
                window.defer(cx, move |window, cx| {
                    commands::run(command, window, cx);
                });
            }
            Kind::Call(run) => {
                self.close(window, cx);
                window.defer(cx, move |window, cx| (run.0)(window, cx));
            }
            // A checklist row: runs and leaves the menu open (its owner redraws the boxes).
            Kind::Keep(run) => {
                window.defer(cx, move |window, cx| (run.0)(window, cx));
            }
        }
    }

    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.cursor.checked_sub(self.back_rows()) {
            Some(ix) => self.activate_at(ix, window, cx),
            None => self.back(window, cx),
        }
    }

    /// Left / Esc: one level back, or close at the top.
    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.path.pop() {
            Some(ix) => {
                self.cursor = ix + self.back_rows();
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
            "down" | "j" => self.step(1, cx),
            "up" | "k" => self.step(-1, cx),
            "home" => self.jump(false, cx),
            "end" => self.jump(true, cx),
            "enter" | "space" => self.activate(window, cx),
            "right" | "l" => {
                // Right only ever opens: on an action row it would fire the action.
                if self
                    .current()
                    .is_some_and(|i| matches!(i.kind, Kind::Sub(_)))
                {
                    self.activate(window, cx);
                }
            }
            "left" | "h" | "backspace" | "escape" => self.back(window, cx),
            _ => return false,
        }
        true
    }

    fn header(&self) -> String {
        let mut label = self.title.clone();
        let mut list: &[Item] = &self.root;
        for &ix in &self.path {
            if let Some(item) = list.get(ix) {
                label = format!("{label} {SUBMENU_MARK} {}", item.label);
                if let Kind::Sub(inner) = &item.kind {
                    list = inner;
                }
            }
        }
        label
    }
}

/// The name of a local branch target.
fn local_name(target: &crate::ref_target::RefTarget) -> Option<String> {
    match target {
        crate::ref_target::RefTarget::Local(n) => Some(n.clone()),
        _ => None,
    }
}

/// A row the keyboard and the mouse can land on: not a rule, not grayed.
fn selectable(item: &Item) -> bool {
    is_row(item) && item.disabled.is_none()
}

/// The first selectable row of `items` (0 when there is none).
fn first_row(items: &[Item]) -> usize {
    items.iter().position(selectable).unwrap_or(0)
}

/// A label as drawn: a grayed row says why in parentheses (a checklist's dimmed row has no reason to say).
pub fn shown_label(item: &Item) -> String {
    match item.disabled.as_deref() {
        Some(why) if !why.is_empty() => format!("{} ({why})", item.label),
        _ => item.label.clone(),
    }
}

impl Focusable for CommitMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CommitMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let cursor = self.cursor;
        let off = self.back_rows();
        let back_row = (off == 1).then(|| {
            h_flex()
                .debug_selector(|| "log-menu-back".to_string())
                .id("gp-log-menu-back")
                .px(zpx(10.0))
                .h(zpx(26.0))
                .gap_2()
                .items_center()
                .text_color(skin.text)
                .when(cursor == 0, |d| d.bg(skin.selection))
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(format!("{BACK_MARK} {}", msg::menu_ctx::BACK.get()))
                .on_click(cx.listener(|this, _, window, cx| this.back(window, cx)))
                .into_any_element()
        });
        let rows = self
            .items()
            .iter()
            .enumerate()
            .map(|(ix, item)| {
                if !is_row(item) {
                    return div()
                        .debug_selector(move || format!("log-menu-rule-{ix}"))
                        .h(zpx(1.0))
                        .my(zpx(3.0))
                        .bg(skin.accent)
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
                    .when(cursor == ix + off && !disabled, |d| d.bg(skin.selection))
                    .when(!disabled, |d| {
                        d.cursor_pointer().hover(|d| d.bg(skin.hover))
                    })
                    .child(div().flex_1().truncate().child(shown_label(item)))
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(if sub {
                                SUBMENU_MARK.to_string()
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
        let closable = self.closable;
        deferred(
            anchored()
                .position(point(self.at.x, self.at.y))
                .anchor(Anchor::TopLeft)
                .snap_to_window_with_margin(zpx(8.0))
                .child(
                    v_flex()
                        .id("gp-log-menu")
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
                        .w(zpx(340.0))
                        .bg(skin.bg)
                        .text_sm()
                        .border_1()
                        .border_color(skin.accent)
                        .rounded(zpx(4.0))
                        .shadow_md()
                        .on_mouse_down_out(
                            cx.listener(|this, _, window, cx| this.close(window, cx)),
                        )
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            h_flex()
                                .debug_selector(|| "log-menu-title".to_string())
                                .h(zpx(24.0))
                                .px(zpx(10.0))
                                .gap_2()
                                .items_center()
                                .text_color(skin.accent)
                                .child(div().flex_1().truncate().child(self.header()))
                                .when(closable, |d| {
                                    d.child(
                                        div()
                                            .id("gp-log-menu-close")
                                            .debug_selector(|| "log-menu-close".to_string())
                                            .px(zpx(6.0))
                                            .rounded(zpx(3.0))
                                            .cursor_pointer()
                                            .hover(|d| d.bg(skin.hover))
                                            .child("\u{2715}")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.close(window, cx)
                                            })),
                                    )
                                }),
                        )
                        .child(
                            v_flex()
                                .id("gp-log-menu-rows")
                                .max_h(zpx(560.0))
                                .overflow_y_scroll()
                                .pb(zpx(4.0))
                                .children(back_row)
                                .children(rows),
                        ),
                ),
        )
        .with_priority(10)
    }
}
