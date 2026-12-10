//! The tab bar: the house (Home) first, one tab per repository, the `+`, the command palette button and the
//! list button. It sits at the top, at the bottom or as a column at the left edge (`ui.tabs_position`), and
//! works the same in each: click, close cross, middle click, right-click menu, drag to reorder.
//!
//! When the tabs do not fit, the row scrolls between two arrows (an arrow is dimmed when nothing is hidden
//! on its side, the wheel scrolls too, and the current tab is brought into view whenever it changes); the
//! list button opens the searchable tab list, so no tab ever disappears. The column scrolls the same way.

use crate::util::grab::Grab as _;
use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, v_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, point, px, AnyElement, AppContext as _, Bounds, Context, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::model::Which;
use super::Shell;
use crate::theme::Skin;

/// A hover tooltip showing `text` (the terminal UI's `tooltip::hint_for` texts).
fn tip(
    text: &'static str,
) -> impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    move |window, cx| {
        crate::util::tip::guard(
            gpui_kit::component::tooltip::Tooltip::new(text.to_string()).build(window, cx),
            window,
            cx,
        )
    }
}

/// How far an arrow click or a wheel notch moves the row.
const STEP: f32 = 140.0;

/// A tab being dragged: where it was and what to show under the pointer.
#[derive(Clone)]
pub struct DraggedTab {
    pub from: usize,
    pub name: SharedString,
}

struct Ghost(SharedString);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        div()
            .px_2()
            .py_1()
            .rounded(zpx(3.0))
            .bg(skin.selection)
            .border_1()
            .border_color(skin.accent)
            .text_sm()
            .text_color(skin.text)
            .child(self.0.clone())
    }
}

/// What the bar keeps between two frames.
pub struct BarState {
    pub scroll: ScrollHandle,
    /// The tab to bring into view at the next frame.
    pub follow: Option<usize>,
    /// The repository tab the pointer is on (the element under a popup is not hovered).
    pub hovered: Option<usize>,
    /// Where each repository tab and the workspace chip were drawn last: the tab menu opened by its key
    /// hangs under its tab, the workspace list under the chip (the terminal UI's anchors).
    pub drawn: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<usize, Bounds<Pixels>>>>,
    pub chip: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
}

impl Default for BarState {
    fn default() -> Self {
        Self {
            scroll: ScrollHandle::new(),
            follow: None,
            hovered: None,
            drawn: Default::default(),
            chip: Default::default(),
        }
    }
}

impl BarState {
    /// Tabs hidden on the left (or above) and on the right (or below).
    pub fn hidden(&self, vertical: bool) -> (bool, bool) {
        let off = self.scroll.offset();
        let max = self.scroll.max_offset();
        let (pos, room) = if vertical {
            (off.y.as_f32(), max.y.as_f32())
        } else {
            (off.x.as_f32(), max.x.as_f32())
        };
        (pos < -0.5, room > 0.5 && pos > -room + 0.5)
    }

    fn scroll_by(&self, delta: f32, vertical: bool) {
        let off = self.scroll.offset();
        let max = self.scroll.max_offset();
        if vertical {
            let y = (off.y.as_f32() + delta).clamp(-max.y.as_f32(), 0.0);
            self.scroll.set_offset(point(off.x, px(y)));
        } else {
            let x = (off.x.as_f32() + delta).clamp(-max.x.as_f32(), 0.0);
            self.scroll.set_offset(point(px(x), off.y));
        }
    }
}

impl Shell {
    /// The repository tab the pointer is on, if any.
    pub fn hovered_tab(&self) -> Option<usize> {
        self.bar.hovered
    }

    /// The tab bar, for a row (`vertical == false`) or the left column.
    pub(super) fn tab_bar(&mut self, vertical: bool, cx: &mut Context<Self>) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let (text, muted, accent, selection, border, hover, _warning, danger) = (
            skin.text,
            skin.muted,
            skin.accent,
            skin.selection,
            skin.border,
            skin.hover,
            skin.warning,
            skin.danger,
        );
        if let Some(ix) = self.bar.follow.take() {
            self.bar.scroll.scroll_to_item(ix);
        }
        let home_active = self.active == Which::Home && !self.new_tab;
        let tabs = self.tabs.iter().enumerate().map(|(ix, tab)| {
            let active = self.active == Which::Repo(ix);
            let name = SharedString::from(tab.name.clone());
            let ghost = name.clone();
            // No status marks on a tab: the terminal UI's tab is its name and a close cross.
            let probe = self.bar.drawn.clone();
            h_flex()
                .id(("tab", ix))
                .group(SharedString::from(format!("tab-g{ix}")))
                .debug_selector(move || format!("tab-{ix}"))
                .relative()
                .child(
                    gpui_kit::canvas(
                        move |b, _, _| {
                            probe.borrow_mut().insert(ix, b);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .flex_none()
                .h(zpx(24.0))
                .px(zpx(10.0))
                .gap(zpx(6.0))
                .items_center()
                .rounded(zpx(3.0))
                .border_l_2()
                .border_color(gpui_kit::transparent_black())
                .text_sm()
                .cursor_pointer()
                .when(active, |d| d.bg(selection).text_color(text))
                .when(!active, |d| d.text_color(muted))
                .when(vertical, |d| d.w_full())
                .hover(move |d| d.bg(hover))
                .on_hover(cx.listener(move |this, over: &bool, _, _| {
                    if *over {
                        this.bar.hovered = Some(ix);
                    } else if this.bar.hovered == Some(ix) {
                        this.bar.hovered = None;
                    }
                }))
                .child(
                    div()
                        .when(vertical, |d| d.flex_1().min_w_0().truncate())
                        .child(name.clone()),
                )
                .child(
                    div()
                        .id(("tab-close", ix))
                        .debug_selector(move || format!("tab-close-{ix}"))
                        .text_xs()
                        .text_color(if active { accent } else { muted })
                        .hover(move |d| d.text_color(danger))
                        .opacity(if active { 1.0 } else { 0.0 })
                        .group_hover(SharedString::from(format!("tab-g{ix}")), |d| d.opacity(1.0))
                        .child("\u{00D7}")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.request_close(vec![ix], window, cx);
                        })),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.activate(Which::Repo(ix), window, cx)
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                        this.open_tab_menu(ix, ev.position, window, cx)
                    }),
                )
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(move |this, _, window, cx| {
                        this.request_close(vec![ix], window, cx)
                    }),
                )
                .point_drag(
                    DraggedTab {
                        from: ix,
                        name: name.clone(),
                    },
                    move |_, _, _, cx| {
                        let g = ghost.clone();
                        cx.new(|_| Ghost(g))
                    },
                )
                .drag_over::<DraggedTab>(move |s, _, _, _| s.border_color(accent))
                .on_drop(cx.listener(move |this, d: &DraggedTab, window, cx| {
                    this.move_tab(d.from, ix, window, cx)
                }))
                .into_any_element()
        });
        let home = div()
            .id("tab-home")
            .debug_selector(|| "tab-home".into())
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(8.0))
            .flex()
            .items_center()
            .gap(zpx(6.0))
            .rounded(zpx(3.0))
            .cursor_pointer()
            .when(home_active, |d| d.bg(selection))
            .hover(move |d| d.bg(hover))
            .tooltip(tip(msg::tooltip::REPO_MANAGEMENT.get()))
            .child(
                Icon::new(AssetIcon::House)
                    .size(zpx(14.0))
                    .text_color(accent),
            )
            .when(vertical, |d| {
                d.child(
                    div()
                        .text_sm()
                        .child(msg::settings_value::STARTUP_HOME.get()),
                )
            })
            .on_click(cx.listener(|this, _, window, cx| this.activate(Which::Home, window, cx)));
        let radar_active = self.active == Which::Radar;
        let radar = self.radar_tab_visible().then(|| {
            h_flex()
                .id("tab-radar")
                .group(SharedString::from("tab-radar-g"))
                .debug_selector(|| "tab-radar".into())
                .flex_none()
                .h(zpx(24.0))
                .px(zpx(10.0))
                .gap(zpx(6.0))
                .items_center()
                .rounded(zpx(3.0))
                .text_sm()
                .cursor_pointer()
                .when(radar_active, |d| d.bg(selection).text_color(text))
                .when(!radar_active, |d| d.text_color(muted))
                .when(vertical, |d| d.w_full())
                .hover(move |d| d.bg(hover))
                .tooltip(tip(msg::tooltip::RADAR_TAB.get()))
                .child(
                    div()
                        .when(vertical, |d| d.flex_1().min_w_0().truncate())
                        .child(msg::radar::TITLE.get()),
                )
                .child(
                    div()
                        .id("tab-radar-close")
                        .debug_selector(|| "tab-radar-close".into())
                        .tooltip(tip(msg::tooltip::RADAR_CLOSE.get()))
                        .text_xs()
                        .opacity(if radar_active { 1.0 } else { 0.0 })
                        .group_hover(SharedString::from("tab-radar-g"), |d| d.opacity(1.0))
                        .text_color(if radar_active { accent } else { muted })
                        .hover(move |d| d.text_color(danger))
                        .child("\u{00D7}")
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_radar(window, cx);
                        })),
                )
                .on_click(cx.listener(|this, _, window, cx| this.open_radar(window, cx)))
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(|this, _, window, cx| this.close_radar(window, cx)),
                )
        });
        let ws_active = self.active == Which::Workspaces;
        let workspaces = self.workspaces_tab_visible().then(|| {
            h_flex()
                .id("tab-workspaces")
                .group(SharedString::from("tab-workspaces-g"))
                .flex_none()
                .h(zpx(24.0))
                .px(zpx(10.0))
                .gap(zpx(6.0))
                .items_center()
                .rounded(zpx(3.0))
                .text_sm()
                .cursor_pointer()
                .when(ws_active, |d| d.bg(selection).text_color(text))
                .when(!ws_active, |d| d.text_color(muted))
                .when(vertical, |d| d.w_full())
                .hover(move |d| d.bg(hover))
                .child(
                    div()
                        .when(vertical, |d| d.flex_1().min_w_0().truncate())
                        .child(msg::workspaces::PAGE_WORKSPACES.get()),
                )
                .child(
                    div()
                        .id("tab-workspaces-close")
                        .text_xs()
                        .opacity(if ws_active { 1.0 } else { 0.0 })
                        .group_hover(SharedString::from("tab-workspaces-g"), |d| d.opacity(1.0))
                        .text_color(if ws_active { accent } else { muted })
                        .hover(move |d| d.text_color(danger))
                        .child("\u{00D7}")
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_workspaces(window, cx);
                        })),
                )
                .on_click(cx.listener(|this, _, window, cx| this.open_workspaces(window, cx)))
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(|this, _, window, cx| this.close_workspaces(window, cx)),
                )
        });
        let notes_active = self.active == Which::Notes;
        let notes = self.notes.is_some().then(|| {
            h_flex()
                .id("tab-notes")
                .debug_selector(|| "tab-notes".into())
                .flex_none()
                .h(zpx(24.0))
                .px(zpx(10.0))
                .gap(zpx(6.0))
                .items_center()
                .rounded(zpx(3.0))
                .text_sm()
                .cursor_pointer()
                .when(notes_active, |d| d.bg(selection).text_color(text))
                .when(!notes_active, |d| d.text_color(muted))
                .when(vertical, |d| d.w_full())
                .hover(move |d| d.bg(hover))
                .tooltip(|window, cx| {
                    crate::util::tip::guard(
                        gpui_kit::component::tooltip::Tooltip::new(
                            gitpoulpi_i18n::msg::updates::TAB_CLOSE_TIP
                                .get()
                                .to_string(),
                        )
                        .build(window, cx),
                        window,
                        cx,
                    )
                })
                .child(
                    div()
                        .when(vertical, |d| d.flex_1().min_w_0().truncate())
                        .child(msg::updates::TAB_TITLE.get()),
                )
                .child(
                    div()
                        .id("tab-notes-close")
                        .debug_selector(|| "tab-notes-close".into())
                        .text_xs()
                        .text_color(accent)
                        .hover(move |d| d.text_color(danger))
                        .child("\u{00D7}")
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_notes(window, cx);
                        })),
                )
                .on_click(cx.listener(|this, _, window, cx| this.open_notes(window, cx)))
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(|this, _, window, cx| this.close_notes(window, cx)),
                )
        });
        // The chip: the workspace the window is in, or "No workspace"; it appears once a workspace exists.
        let chip = (self.workspaces_offered() && self.ws_chip.visible()).then(|| {
            let skin = cx.global::<Skin>().clone();
            let (label, dot) = match self.ws_chip.look() {
                Some(look) if !look.none => (
                    look.label,
                    crate::panels::workspaces::view::color_of(&skin, look.color.as_deref()),
                ),
                _ => (msg::workspaces::CHIP_NONE.get().to_string(), muted),
            };
            let probe = self.bar.chip.clone();
            h_flex()
                .id("tab-ws-chip")
                .debug_selector(|| "tab-ws-chip".into())
                .relative()
                .child(
                    gpui_kit::canvas(move |b, _, _| probe.set(b), |_, _, _, _| {})
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                )
                .flex_none()
                .h(zpx(24.0))
                .px(zpx(8.0))
                .gap(zpx(6.0))
                .items_center()
                .rounded(zpx(3.0))
                .text_sm()
                .text_color(if self.ws_chip.active.is_some() {
                    text
                } else {
                    muted
                })
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .max_w(zpx(180.0))
                .tooltip(tip(msg::workspaces::CHIP_TOOLTIP.get()))
                .child(div().text_color(dot).child("\u{25CF}"))
                .child(div().min_w_0().truncate().child(label))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.workspace_switcher(window, cx);
                }))
                .when(self.ws_combo.is_some(), |d| d.bg(hover))
        });
        // The transient New tab (`Shell::new_tab`): lit, with its cross, after the repository tabs.
        let new_tab = self.new_tab.then(|| {
            h_flex()
                .id("tab-newtab")
                .debug_selector(|| "tab-newtab".into())
                .flex_none()
                .h(zpx(24.0))
                .px(zpx(10.0))
                .gap(zpx(6.0))
                .items_center()
                .rounded(zpx(3.0))
                .text_sm()
                .bg(selection)
                .text_color(text)
                .when(vertical, |d| d.w_full())
                .child(
                    div()
                        .when(vertical, |d| d.flex_1().min_w_0().truncate())
                        .child(msg::tab_bar::NEW_TAB.get()),
                )
                .child(
                    div()
                        .id("tab-newtab-close")
                        .debug_selector(|| "tab-newtab-close".into())
                        .text_xs()
                        .text_color(accent)
                        .cursor_pointer()
                        .hover(move |d| d.text_color(danger))
                        .child("\u{00D7}")
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_new_tab(window, cx);
                        })),
                )
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(|this, _, window, cx| this.close_new_tab(window, cx)),
                )
        });
        let plus = div()
            .id("tab-new")
            .debug_selector(|| "tab-new".into())
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(8.0))
            .flex()
            .items_center()
            .rounded(zpx(3.0))
            .text_color(accent)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child("+")
            .tooltip(|window, cx| {
                crate::util::tip::guard(
                    gpui_kit::component::tooltip::Tooltip::new(
                        gitpoulpi_i18n::msg::tooltip::NEW_TAB.get().to_string(),
                    )
                    .build(window, cx),
                    window,
                    cx,
                )
            })
            .on_click(cx.listener(|this, ev: &gpui_kit::ClickEvent, window, cx| {
                // Under the `+`, as the terminal UI's menu hangs.
                let at = ev.position();
                this.open_new_menu(at, window, cx)
            }));
        let (before, after) = self.bar.hidden(vertical);
        // The terminal UI draws the scroll arrows only when the tabs overflow; the horizontal bar's "..." (the
        // tab picker) is always there, at the bar's far right end.
        let overflow = before || after;
        let list = div()
            .id("tab-list")
            .debug_selector(|| "tab-list".into())
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(8.0))
            .flex()
            .items_center()
            .rounded(zpx(3.0))
            .text_color(muted)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child("\u{2026}")
            .tooltip(tip(msg::tooltip::TAB_OVERFLOW.get()))
            .on_click(cx.listener(|this, _, window, cx| {
                this.pick_tab(window, cx);
            }));
        // The command palette, by a click: beside the `...`, as in the terminal UI's tab bar; it opens the
        // palette exactly as its shortcut does.
        let palette = div()
            .id("tab-palette")
            .debug_selector(|| "tab-palette".into())
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(8.0))
            .flex()
            .items_center()
            .rounded(zpx(3.0))
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(
                Icon::new(AssetIcon::Command)
                    .size(zpx(14.0))
                    .text_color(muted),
            )
            .tooltip(crate::util::tip::text(crate::app::chrome::with_key(
                msg::tooltip::COMMAND_PALETTE.get(),
                gitpoulpi_app::keymap::Action::GlobalPalette,
            )))
            .on_click(|_, window, cx| crate::commands::run_id_later("global.palette", window, cx));
        let arrow = |id: &'static str, glyph: &'static str, on: bool, delta: f32| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .flex_none()
                .h(zpx(24.0))
                .px(zpx(6.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .text_color(if on { text } else { muted })
                .when(on, |d| d.cursor_pointer().hover(move |d| d.bg(hover)))
                .child(glyph)
                .tooltip(tip(if delta > 0.0 {
                    msg::tooltip::TAB_SCROLL_LEFT.get()
                } else {
                    msg::tooltip::TAB_SCROLL_RIGHT.get()
                }))
                .when(on, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        this.bar.scroll_by(delta, vertical);
                        cx.notify();
                    }))
                })
        };
        let strip = if vertical {
            // Its own height (shrinking when the tabs overflow), so the `+` sits right under the last tab
            // as in the terminal UI's column, not at the bottom of the window.
            v_flex()
                .id("tabs-scroll")
                .flex_initial()
                .min_h_0()
                .gap(zpx(2.0))
                .overflow_y_scroll()
                .track_scroll(&self.bar.scroll)
                .children(tabs)
        } else {
            h_flex()
                .id("tabs-scroll")
                .flex_initial()
                .min_w_0()
                .gap(zpx(4.0))
                .overflow_x_scroll()
                .track_scroll(&self.bar.scroll)
                .children(tabs)
        };
        let strip = strip.on_scroll(cx.listener(
            move |this, ev: &gpui_kit::ScrollEvent, window, cx| {
                let d = ev.delta.pixel_delta(window.line_height());
                let amount = if vertical { d.y } else { d.x + d.y };
                this.bar.scroll_by(amount.as_f32(), vertical);
                cx.stop_propagation();
                cx.notify();
            },
        ));
        if vertical {
            v_flex()
                .id("tab-bar")
                .flex_none()
                .w(zpx(190.0))
                .h_full()
                .p(zpx(4.0))
                .gap(zpx(2.0))
                .border_r_1()
                .border_color(border)
                .child(home)
                .children(chip)
                .children(radar)
                .children(workspaces)
                .children(notes)
                .when(overflow, |d| {
                    d.child(arrow("tab-up", "\u{25B2}", before, STEP))
                })
                .child(strip)
                .when(overflow, |d| {
                    d.child(arrow("tab-down", "\u{25BC}", after, -STEP))
                })
                .children(new_tab)
                .child(
                    h_flex()
                        .gap(zpx(2.0))
                        .child(palette)
                        .when(overflow, |d| d.child(list))
                        .child(plus),
                )
                .into_any_element()
        } else {
            h_flex()
                .id("tab-bar")
                .flex_none()
                .h(zpx(32.0))
                .px(zpx(8.0))
                .gap(zpx(4.0))
                .items_center()
                .border_color(border)
                .child(home)
                .children(chip)
                .children(radar)
                .children(workspaces)
                .children(notes)
                .when(overflow, |d| {
                    d.child(arrow("tab-left", "\u{2039}", before, STEP))
                })
                .child(strip)
                .when(overflow, |d| {
                    d.child(arrow("tab-right", "\u{203A}", after, -STEP))
                })
                .children(new_tab)
                .child(plus)
                .child(div().flex_1().min_w_0())
                .child(palette)
                .child(list)
                .into_any_element()
        }
    }
}
