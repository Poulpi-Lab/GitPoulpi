//! Drawing the Radar and its keyboard and mouse: the header (Back, Refresh, Scope, View, Show, Profile, the
//! filter, the two checkboxes), the grouped list, the status line and the footer. Every click is the
//! twin of a key and of a palette command (`RadarView::command`, `RadarView::act`).

use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::radar::{Act, ColumnCmd, RadarCommand};
use gitpoulpi_hosting::ChecksState;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::age_label;
use gitpoulpi_link::radar::model::{iso_to_unix, Heading, Item, ItemKind, Row};
use gpui_kit::component::{h_flex, input::Input, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    anchored, deferred, div, px, Anchor, AnyElement, Context, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::columns::{self, Col};
use super::labels::{act_label, heading_title, row_title};
use super::menu::{buttons, Entry};
use super::{Pick, RadarEvent, RadarView, CONTEXT};
use crate::commands::radar_ops::act_implemented;
use crate::theme::Skin;

/// The glyph of an action's button in a row.
fn glyph(act: Act) -> &'static str {
    match act {
        Act::Review => "\u{25CE}",
        Act::StartWork => "\u{2192}",
        Act::OpenBrowser => "\u{2197}",
        Act::Conversation => "\u{2261}",
        Act::Ready => "\u{00BB}",
        Act::Merge => "\u{2295}",
        Act::CloseItem => "\u{00D7}",
        Act::CloneRepo => "\u{21E3}",
        _ => "\u{2022}",
    }
}

/// The key that runs `act` on the selected row, for the button's tip.
fn key_of(act: Act) -> &'static str {
    match act {
        Act::Review => "e",
        Act::StartWork => "n",
        Act::OpenBrowser => "o",
        Act::Conversation => "i",
        Act::Ready => "y",
        Act::Merge => "m",
        Act::CloseItem => "x",
        Act::CloneRepo => "g",
        _ => "",
    }
}

impl RadarView {
    fn button(
        &self,
        id: &'static str,
        label: String,
        key: &str,
        cmd: RadarCommand,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (border, hover, muted) = (skin.border, skin.hover, skin.muted);
        h_flex()
            .id(id)
            .h(zpx(26.0))
            .px_2()
            .gap_2()
            .items_center()
            .rounded(zpx(3.0))
            .border_1()
            .border_color(border)
            .text_sm()
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(label)
            .when(!key.is_empty(), |d| {
                d.child(div().text_xs().text_color(muted).child(key.to_string()))
            })
            .on_click(cx.listener(move |this, _, window, cx| this.command(cmd, window, cx)))
            .into_any_element()
    }

    /// One of the four lists of the header: its label and its current choice.
    fn combo(
        &self,
        id: &'static str,
        label: &str,
        key: &str,
        which: Pick,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (border, hover, muted) = (skin.border, skin.hover, skin.muted);
        h_flex()
            .id(id)
            .h(zpx(26.0))
            .px_2()
            .gap_2()
            .items_center()
            .rounded(zpx(3.0))
            .border_1()
            .border_color(border)
            .text_sm()
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(div().text_color(muted).child(label.to_string()))
            .child(
                div()
                    .max_w(zpx(180.0))
                    .truncate()
                    .child(self.current_label(which)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("{key} \u{25BE}")),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.pick(which, window, cx);
            }))
            .into_any_element()
    }

    fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let muted = skin.muted;
        let top = h_flex()
            .flex_none()
            .gap_2()
            .px_2()
            .pt_2()
            .items_center()
            .child(self.button(
                "radar-back",
                msg::radar::BTN_BACK.get().to_string(),
                "Esc",
                RadarCommand::Back,
                skin,
                cx,
            ))
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(msg::radar::TITLE.get()),
            )
            .child(self.button(
                "radar-refresh",
                msg::radar::BTN_REFRESH.get().to_string(),
                "r",
                RadarCommand::Refresh,
                skin,
                cx,
            ))
            .child(div().flex_1())
            .child(
                div()
                    .id("radar-close")
                    .px_2()
                    .text_color(muted)
                    .cursor_pointer()
                    .child("\u{00D7}")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.command(RadarCommand::CloseTab, window, cx)
                    })),
            );
        let mut filters = h_flex()
            .flex_none()
            .gap_2()
            .p_2()
            .items_center()
            .child(self.combo(
                "radar-scope",
                msg::radar::LABEL_SCOPE.get(),
                "w",
                Pick::Scope,
                skin,
                cx,
            ))
            .child(self.combo(
                "radar-view",
                msg::radar::LABEL_VIEW.get(),
                "v",
                Pick::View,
                skin,
                cx,
            ))
            .child(self.combo(
                "radar-who",
                msg::radar::LABEL_SHOW.get(),
                "f",
                Pick::Who,
                skin,
                cx,
            ))
            .child(self.combo(
                "radar-profile",
                msg::radar::LABEL_PROFILE.get(),
                "P",
                Pick::Profile,
                skin,
                cx,
            ))
            .child(
                div()
                    .id("radar-filter")
                    .flex_1()
                    .min_w(zpx(120.0))
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        if ev.keystroke.key == "escape" {
                            if this.input.read(cx).value().is_empty() {
                                this.focus_list(window, cx);
                            } else {
                                this.input
                                    .update(cx, |i, cx| i.set_value(String::new(), window, cx));
                            }
                            cx.stop_propagation();
                        }
                    }))
                    .child(Input::new(&self.input).cleanable(true)),
            );
        if !self.model.active.is_empty() {
            for (id, label, on, cmd, key) in [
                (
                    "radar-not-cloned",
                    msg::radar::NOT_CLONED.get(),
                    self.model.state.show_not_cloned,
                    RadarCommand::NotCloned,
                    "a",
                ),
                (
                    "radar-drafts",
                    msg::radar::CHECK_DRAFTS.get(),
                    self.model.state.show_drafts,
                    RadarCommand::Drafts,
                    "d",
                ),
            ] {
                let text = format!("{} {label}", if on { "[x]" } else { "[ ]" });
                filters = filters.child(self.button(id, text, key, cmd, skin, cx));
            }
        }
        v_flex()
            .flex_none()
            .child(top)
            .child(filters)
            .into_any_element()
    }

    fn heading_row(
        &self,
        ix: usize,
        heading: Heading,
        count: usize,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = ix == self.model.selected;
        let folded = self.model.folded.contains(&heading);
        let (sel, accent, muted, hover) = (skin.selection, skin.accent, skin.muted, skin.hover);
        h_flex()
            .id(("radar-heading", ix))
            .h(zpx(28.0))
            .px_3()
            .gap_2()
            .items_center()
            .cursor_pointer()
            .when(selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .child(
                div()
                    .text_color(accent)
                    .child(if folded { "\u{25B8}" } else { "\u{25BE}" }),
            )
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(heading_title(heading).to_uppercase()),
            )
            .child(div().text_xs().text_color(muted).child(count.to_string()))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.selected = ix;
                this.model.toggle_fold();
                cx.notify();
            }))
            .into_any_element()
    }

    fn item_row(&self, ix: usize, item: &Item, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let selected = ix == self.model.selected;
        let (sel, hover, text, muted, accent, success, danger, warning) = (
            skin.selection,
            skin.hover,
            skin.text,
            skin.muted,
            skin.accent,
            skin.success,
            skin.danger,
            skin.warning,
        );
        let pinned = self.model.state.is_pinned(&item.key);
        let kind = match item.kind {
            ItemKind::Pr => "\u{21C4}",
            ItemKind::Issue => "\u{25CF}",
            ItemKind::Wip => "\u{270E}",
        };
        let (checks, checks_color) = match item.checks {
            Some(ChecksState::Passing) => ("\u{2713}", success),
            Some(ChecksState::Failing) => ("\u{2717}", danger),
            Some(ChecksState::Pending) => ("\u{25CF}", warning),
            None => ("", muted),
        };
        let conflict = item.has_conflicts == Some(true);
        let age = iso_to_unix(&item.updated_at)
            .filter(|_| item.kind != ItemKind::Wip)
            .map(|t| age_label(self.model.now(), t))
            .unwrap_or_default();
        let cloned = item.repo.is_some();
        let branches = item.branches_text();
        let title = row_title(item);
        let tip = super::labels::status_words(item).join(", ");
        let acts = buttons(item);
        let hint_repo = if cloned {
            item.repo_name.clone()
        } else {
            item.host_project.clone()
        };
        let cols = self.model.state.columns;
        let mut actions = h_flex().flex_none().w(zpx(150.0)).gap_1().justify_end();
        for act in acts {
            let reason = super::acts::why_not(item, act);
            let enabled = reason.is_none() && act_implemented(act);
            let tip = match (reason, act_implemented(act)) {
                (Some(why), _) => format!("{} ({}): {why}", act_label(act), key_of(act)),
                (None, false) => format!(
                    "{} ({}): {}",
                    act_label(act),
                    key_of(act),
                    msg::desktop::NOT_AVAILABLE_YET.get()
                ),
                (None, true) => format!("{} ({})", act_label(act), key_of(act)),
            };
            actions = actions.child(
                div()
                    .id(("radar-act", ix * 16 + act_slot(act)))
                    .w(zpx(22.0))
                    .h(zpx(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(zpx(3.0))
                    .text_color(if enabled { text } else { muted })
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                    })
                    .child(glyph(act))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.model.selected = ix;
                        this.act(act, window, cx);
                    })),
            );
        }
        h_flex()
            .id(("radar-row", ix))
            .h(zpx(28.0))
            .px_3()
            .gap_2()
            .items_center()
            .text_sm()
            .cursor_pointer()
            .when(selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .child(
                div()
                    .id(("radar-pin", ix))
                    .w(zpx(16.0))
                    .text_color(if pinned { warning } else { muted })
                    .cursor_pointer()
                    .child(if pinned { "\u{2605}" } else { "\u{2606}" })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.model.selected = ix;
                        this.act(Act::Pin, window, cx);
                    })),
            )
            .child(div().w(zpx(16.0)).text_color(accent).child(kind))
            .child(
                div()
                    .flex_none()
                    .w(px(columns::width_px(&cols, Col::Repo)))
                    .truncate()
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(if cloned { text } else { muted })
                    .child(hint_repo),
            )
            .child(
                h_flex()
                    .id(("radar-num", ix))
                    .flex_none()
                    .w(px(columns::width_px(&cols, Col::Num)))
                    .overflow_hidden()
                    .gap_1()
                    .text_color(muted)
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                    })
                    .child(item.label.clone())
                    .child(div().text_color(checks_color).child(checks))
                    .when(conflict, |d| d.child(div().text_color(danger).child("!"))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(title))
                    .when(item.draft, |d| {
                        d.child(
                            div()
                                .ml_2()
                                .text_xs()
                                .text_color(muted)
                                .child(msg::radar::STATE_DRAFT.get()),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(columns::width_px(&cols, Col::Branches)))
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .child(branches),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(columns::width_px(&cols, Col::Author)))
                    .truncate()
                    .text_color(muted)
                    .child(item.author.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(columns::width_px(&cols, Col::Age)))
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .child(age),
            )
            .child(actions)
            .child(
                div()
                    .id(("radar-menu-btn", ix))
                    .w(zpx(18.0))
                    .text_color(muted)
                    .cursor_pointer()
                    .child("\u{22EE}")
                    .on_click(cx.listener(move |this, ev: &gpui_kit::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.model.selected = ix;
                        this.open_menu(ev.position(), cx);
                    })),
            )
            .on_click(
                cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                    this.model.selected = ix;
                    this.menu = None;
                    if ev.click_count() >= 2 {
                        this.activate(window, cx);
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                    this.model.selected = ix;
                    this.open_menu(ev.position, cx);
                }),
            )
            .into_any_element()
    }

    /// The titles of the sizable columns, above the list; the picked one is lit. A click on a title picks it.
    fn column_header(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let cols = self.model.state.columns;
        let (muted, accent, hover) = (skin.muted, skin.accent, skin.hover);
        let cell = |col: Col, cx: &mut Context<Self>| {
            let picked = self.col_pick == Some(col);
            div()
                .id(("radar-col", col as usize))
                .flex_none()
                .w(px(columns::width_px(&cols, col)))
                .truncate()
                .text_xs()
                .text_color(if picked { accent } else { muted })
                .when(picked, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .child(col.name())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.col_pick = Some(col);
                    let text = msg::radar::column_picked(
                        col.name(),
                        columns::width(&this.model.state.columns, col) as u64,
                    );
                    this.say(text, cx);
                }))
        };
        h_flex()
            .id("radar-columns")
            .flex_none()
            .h(zpx(20.0))
            .px_3()
            .gap_2()
            .items_center()
            .child(div().flex_none().w(zpx(16.0)))
            .child(div().flex_none().w(zpx(16.0)))
            .child(cell(Col::Repo, cx))
            .child(cell(Col::Num, cx))
            .child(div().flex_1().min_w_0())
            .child(cell(Col::Branches, cx))
            .child(cell(Col::Author, cx))
            .child(cell(Col::Age, cx))
            .child(div().flex_none().w(zpx(150.0)))
            .child(div().flex_none().w(zpx(18.0)))
            .into_any_element()
    }

    fn note_row(&self, ix: usize, note: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(n) = self.model.notes.get(note).cloned() else {
            return div().into_any_element();
        };
        let (sel, hover, muted, accent) = (skin.selection, skin.hover, skin.muted, skin.accent);
        let action = n.act.as_ref().map(|(a, _)| *a);
        h_flex()
            .id(("radar-note", ix))
            .h(zpx(28.0))
            .px_3()
            .pl(zpx(36.0))
            .gap_3()
            .items_center()
            .text_sm()
            .cursor_pointer()
            .when(ix == self.model.selected, |d| d.bg(sel))
            .hover(move |d| d.bg(hover))
            .child(div().w(zpx(150.0)).truncate().child(n.name.clone()))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_color(muted)
                    .child(n.text.clone()),
            )
            .when_some(action, |d, a| {
                d.child(
                    div()
                        .id(("radar-note-act", ix))
                        .px_2()
                        .text_color(accent)
                        .cursor_pointer()
                        .child(act_label(a))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.model.selected = ix;
                            this.act(a, window, cx);
                        })),
                )
            })
            .on_click(
                cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                    this.model.selected = ix;
                    if ev.click_count() >= 2 {
                        this.activate(window, cx);
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                    this.model.selected = ix;
                    this.open_menu(ev.position, cx);
                }),
            )
            .into_any_element()
    }

    fn hint_row(&self, ix: usize, offer: usize, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(o) = self.model.offers.get(offer).cloned() else {
            return div().into_any_element();
        };
        let (sel, hover, muted, border) = (skin.selection, skin.hover, skin.muted, skin.border);
        h_flex()
            .id(("radar-hint", ix))
            .h(zpx(30.0))
            .px_3()
            .pl(zpx(36.0))
            .gap_3()
            .items_center()
            .text_sm()
            .when(ix == self.model.selected, |d| d.bg(sel))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_color(muted)
                    .child(msg::radar::offer(o.label)),
            )
            .child(
                div()
                    .id(("radar-turn-on", ix))
                    .px_2()
                    .rounded(zpx(3.0))
                    .border_1()
                    .border_color(border)
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(msg::radar::ACT_TURN_ON.get())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.model.selected = ix;
                        this.act(Act::TurnOn, window, cx);
                    })),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.selected = ix;
                cx.notify();
            }))
            .into_any_element()
    }

    fn menu_overlay(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let (bg, border, text, muted, sel, hover, danger) = (
            skin.bg,
            skin.border,
            skin.text,
            skin.muted,
            skin.selection,
            skin.hover,
            skin.danger,
        );
        let mut list = v_flex()
            .id("radar-menu")
            .min_w(zpx(260.0))
            .max_w(zpx(460.0))
            .py(zpx(4.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .rounded(zpx(4.0))
            .shadow_md()
            .text_sm()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_menu(cx)))
            .child(
                div()
                    .px_3()
                    .pb(zpx(3.0))
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(menu.title.clone())),
            );
        for (ix, entry) in menu.entries.iter().enumerate() {
            list = list.child(match entry {
                Entry::Separator => div().h(zpx(1.0)).my(zpx(3.0)).bg(border).into_any_element(),
                Entry::Act {
                    label, danger: bad, ..
                } => div()
                    .id(("radar-menu-row", ix))
                    .h(zpx(26.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .text_color(if *bad { danger } else { text })
                    .cursor_pointer()
                    .when(ix == menu.selected, |d| d.bg(sel))
                    .hover(move |d| d.bg(hover))
                    .child(SharedString::from(label.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| this.menu_run(ix, window, cx)))
                    .into_any_element(),
                Entry::Disabled { label, why } => {
                    let why = why.clone();
                    div()
                        .id(("radar-menu-row", ix))
                        .h(zpx(26.0))
                        .px_3()
                        .flex()
                        .items_center()
                        .text_color(muted)
                        .cursor_pointer()
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(why.clone())
                                .build(window, cx)
                        })
                        .child(SharedString::from(label.clone()))
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.menu_run(ix, window, cx)),
                        )
                        .into_any_element()
                }
            });
        }
        Some(
            deferred(
                anchored()
                    .position(menu.at)
                    .anchor(Anchor::TopLeft)
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(div().occlude().child(list)),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    // ---- the keyboard ----------------------------------------------------------------------------------

    fn menu_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            "up" | "k" => {
                if let Some(m) = self.menu.as_mut() {
                    m.step(-1)
                }
            }
            "down" | "j" => {
                if let Some(m) = self.menu.as_mut() {
                    m.step(1)
                }
            }
            "enter" | "right" => {
                let ix = self.menu.as_ref().map(|m| m.selected).unwrap_or(0);
                self.menu_run(ix, window, cx);
            }
            "escape" | "left" => self.menu = None,
            _ => {}
        }
        cx.notify();
    }

    /// The Radar's keys (the terminal UI's table). `true` when the key was taken.
    pub fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let ks = &ev.keystroke;
        if ks.modifiers.alt || ks.modifiers.platform {
            return false;
        }
        let key = ks.key.as_str();
        if self.menu.is_some() {
            self.menu_key(key, window, cx);
            return true;
        }
        if ks.modifiers.control {
            if key == "f" {
                self.command(RadarCommand::Search, window, cx);
                return true;
            }
            return false;
        }
        if key == "menu" || (key == "f10" && ks.modifiers.shift) {
            self.command(RadarCommand::Menu, window, cx);
            return true;
        }
        if self.col_pick.is_some() {
            let typed = ks.key_char.as_deref().unwrap_or(key);
            let cmd = match typed {
                "[" => Some(ColumnCmd::Narrower),
                "]" => Some(ColumnCmd::Wider),
                "0" => Some(ColumnCmd::Reset),
                "=" => Some(ColumnCmd::Fit),
                "+" => Some(ColumnCmd::FitAll),
                _ if key == "tab" => Some(ColumnCmd::Pick),
                _ => None,
            };
            if let Some(cmd) = cmd {
                return self.take(window, cx, move |t, w, cx| {
                    t.command(RadarCommand::Column(cmd), w, cx)
                });
            }
            if key == "escape" || key == "enter" {
                self.col_pick = None;
                cx.notify();
                return true;
            }
        }
        match key {
            "escape" => return self.escape(cx),
            "up" => self.model.step(-1),
            "down" => self.model.step(1),
            "pageup" => self.model.step(-10),
            "pagedown" => self.model.step(10),
            "home" => self.model.step(isize::MIN / 2),
            "end" => self.model.step(isize::MAX / 2),
            "enter" => return self.take(window, cx, |this, w, cx| this.activate(w, cx)),
            "space" => self.model.toggle_fold(),
            "f5" => {
                return self.take(window, cx, |t, w, cx| {
                    t.command(RadarCommand::Refresh, w, cx)
                })
            }
            _ => {
                // What the key types: a capital for Shift+letter even when the platform sent no text.
                let typed = match ks.key_char.as_deref() {
                    Some(text) => text.to_string(),
                    None if ks.modifiers.shift && key.chars().count() == 1 => key.to_uppercase(),
                    None => key.to_string(),
                };
                let Some(cmd) = command_of(&typed) else {
                    return false;
                };
                return self.take(window, cx, move |t, w, cx| match cmd {
                    Keyed::Cmd(c) => t.command(c, w, cx),
                    Keyed::Quit => {
                        crate::commands::exec::run_id("global.quit", w, cx);
                    }
                    Keyed::Help => {
                        crate::commands::exec::run_id("global.help", w, cx);
                    }
                });
            }
        }
        self.follow = true;
        cx.notify();
        true
    }

    fn take(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>),
    ) -> bool {
        f(self, window, cx);
        true
    }

    fn escape(&mut self, cx: &mut Context<Self>) -> bool {
        cx.emit(RadarEvent::Back);
        true
    }
}

/// What a typed character does.
enum Keyed {
    Cmd(RadarCommand),
    Quit,
    Help,
}

fn command_of(typed: &str) -> Option<Keyed> {
    use RadarCommand as C;
    let act = |a| Keyed::Cmd(C::Act(a));
    Some(match typed {
        "k" => return None,
        "o" => act(Act::OpenBrowser),
        "a" => Keyed::Cmd(C::NotCloned),
        "d" => Keyed::Cmd(C::Drafts),
        "T" => act(Act::TurnOn),
        "c" => act(Act::Checkout),
        "e" => act(Act::Review),
        "i" => act(Act::Conversation),
        "t" => act(Act::Worktree),
        "s" => act(Act::Show),
        "n" => act(Act::StartWork),
        "m" => act(Act::Merge),
        "x" => act(Act::CloseItem),
        "y" => act(Act::Ready),
        "g" => act(Act::CloneRepo),
        "p" => act(Act::Pin),
        "z" => act(Act::Snooze),
        "u" => act(Act::Unsnooze),
        "r" => Keyed::Cmd(C::Refresh),
        "w" => Keyed::Cmd(C::Scope),
        "v" => Keyed::Cmd(C::View),
        "f" => Keyed::Cmd(C::Filter),
        "P" => Keyed::Cmd(C::Profile),
        "C" => Keyed::Cmd(C::Column(ColumnCmd::Pick)),
        "/" => Keyed::Cmd(C::Search),
        "." => Keyed::Cmd(C::Menu),
        "q" => Keyed::Quit,
        "?" => Keyed::Help,
        _ => return None,
    })
}

/// A slot number for a button's element id.
fn act_slot(act: Act) -> usize {
    match act {
        Act::Review | Act::StartWork => 0,
        Act::OpenBrowser => 1,
        Act::Conversation => 2,
        Act::Ready => 3,
        Act::Merge => 4,
        Act::CloseItem => 5,
        Act::CloneRepo => 6,
        _ => 7,
    }
}

impl Render for RadarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(view) = self.review() {
            return view.clone().into_any_element();
        }
        if let Some(view) = self.item() {
            return view.clone().into_any_element();
        }
        let skin = cx.global::<Skin>().clone();
        let mut list = v_flex();
        let rows = self.model.rows.clone();
        for (ix, row) in rows.iter().enumerate() {
            let el = match row {
                Row::Heading(h, count) => self.heading_row(ix, *h, *count, &skin, cx),
                Row::Item(i) => match self.model.board.items.get(*i) {
                    Some(item) => {
                        let item = item.clone();
                        self.item_row(ix, &item, &skin, cx)
                    }
                    None => continue,
                },
                Row::Note(i) => self.note_row(ix, *i, &skin, cx),
                Row::Hint(i) => self.hint_row(ix, *i, &skin, cx),
                Row::Blank => div().h(zpx(10.0)).into_any_element(),
                Row::Empty => {
                    let text = if self.model.repos.is_empty() {
                        msg::radar::EMPTY_SCOPE.get()
                    } else if !self.model.profile.is_empty() {
                        msg::radar::EMPTY_PROFILE.get()
                    } else {
                        msg::radar::EMPTY.get()
                    };
                    div()
                        .id(("radar-empty", ix))
                        .h(zpx(28.0))
                        .px(zpx(36.0))
                        .flex()
                        .items_center()
                        .text_sm()
                        .text_color(skin.muted)
                        .child(text)
                        .into_any_element()
                }
            };
            list = list.child(el);
        }
        if self.follow {
            self.follow = false;
            self.scroll.scroll_to_item(self.model.selected);
        }
        let busy = self.model.busy() || self.acting;
        let status = if busy {
            format!("{}  {}", "\u{2026}", self.model.status_line())
        } else {
            self.model.status_line()
        };
        let footer = self
            .model
            .message
            .clone()
            .unwrap_or_else(|| msg::radar::HINT.get().to_string());
        let overlay = self.menu_overlay(&skin, cx);
        v_flex()
            .id("radar")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.key(ev, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .bg(skin.bg)
            .text_color(skin.text)
            .child(self.header(&skin, cx))
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .pb_1()
                    .text_xs()
                    .text_color(skin.muted)
                    .truncate()
                    .child(SharedString::from(status)),
            )
            .child(self.column_header(&skin, cx))
            .child(
                div()
                    .id("radar-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_t_1()
                    .border_color(skin.border)
                    .child(list),
            )
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(skin.muted)
                    .truncate()
                    .child(SharedString::from(footer)),
            )
            .children(overlay)
            .into_any_element()
    }
}
