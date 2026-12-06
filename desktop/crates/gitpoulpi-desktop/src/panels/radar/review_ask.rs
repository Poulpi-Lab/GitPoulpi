//! "How do you want to review this request?": the terminal UI's `radar/review_choice.rs`. Rows picked by a
//! letter (`l` open the local clone when one is known, else `c` clone it then review; `a` review through the
//! API), Enter picks the highlighted one, a click picks; Cancel and a "Remember for <profile>" checkbox (`r`)
//! that writes the profile's `review_mode`. `Esc`, the click outside close it.

use gitpoulpi_i18n::msg;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    deferred, div, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::acts::{ReviewAsk, ReviewWay};
use super::columns::CELL_PX;
use super::NavSpot;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The blank line the terminal UI leaves between the dialog's parts.
const ROW_GAP: f32 = 12.0;

/// A control of the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Row(usize),
    Cancel,
    Remember,
}

/// What the dialog decided after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Stay,
    Cancel,
    Pick { way: ReviewWay, remember: bool },
}

/// The open question.
#[derive(Debug, Clone)]
pub struct Asking {
    pub ask: ReviewAsk,
    pub options: Vec<ReviewWay>,
    pub focus: Slot,
    pub remember: bool,
}

fn key_of(way: ReviewWay) -> char {
    match way {
        ReviewWay::Local => 'l',
        ReviewWay::Clone => 'c',
        ReviewWay::Api => 'a',
    }
}

fn label_of(way: ReviewWay) -> &'static str {
    match way {
        ReviewWay::Local => msg::radar::CHOICE_LOCAL.get(),
        ReviewWay::Clone => msg::radar::CHOICE_CLONE.get(),
        ReviewWay::Api => msg::radar::CHOICE_API.get(),
    }
}

impl Asking {
    pub fn new(ask: ReviewAsk) -> Self {
        let options = if ask.cloned {
            vec![ReviewWay::Local, ReviewWay::Api]
        } else {
            vec![ReviewWay::Clone, ReviewWay::Api]
        };
        Self {
            ask,
            options,
            focus: Slot::Row(0),
            remember: false,
        }
    }

    /// Every control in Tab order.
    fn slots(&self) -> Vec<Slot> {
        let mut out: Vec<Slot> = (0..self.options.len()).map(Slot::Row).collect();
        out.push(Slot::Cancel);
        out.push(Slot::Remember);
        out
    }

    /// How many controls the question has (its `Ctrl+N` badges).
    pub fn slot_count(&self) -> usize {
        self.slots().len()
    }

    fn step(&mut self, forward: bool) {
        let slots = self.slots();
        let at = slots.iter().position(|s| *s == self.focus).unwrap_or(0);
        let next = if forward {
            (at + 1) % slots.len()
        } else {
            (at + slots.len() - 1) % slots.len()
        };
        self.focus = slots[next];
    }

    fn pick(&self, index: usize) -> Decision {
        match self.options.get(index) {
            Some(way) => Decision::Pick {
                way: *way,
                remember: self.remember,
            },
            None => Decision::Stay,
        }
    }

    pub fn activate(&mut self, slot: Slot) -> Decision {
        match slot {
            Slot::Row(i) => self.pick(i),
            Slot::Cancel => Decision::Cancel,
            Slot::Remember => {
                self.remember = !self.remember;
                Decision::Stay
            }
        }
    }

    /// A key: `typed` is the character it writes.
    pub fn key(&mut self, key: &str, typed: Option<&str>) -> Decision {
        match key {
            "escape" => return Decision::Cancel,
            "up" => self.step(false),
            "down" => self.step(true),
            "tab" => self.step(true),
            "enter" | "space" => return self.activate(self.focus),
            _ => {}
        }
        match typed.unwrap_or(key) {
            "k" => self.step(false),
            "j" => self.step(true),
            "r" => self.remember = !self.remember,
            t => {
                if let Some(c) = t.chars().next().filter(|_| t.chars().count() == 1) {
                    if let Some(i) = self.options.iter().position(|w| key_of(*w) == c) {
                        return self.pick(i);
                    }
                }
            }
        }
        Decision::Stay
    }
}

impl super::RadarView {
    /// The letters of the open question's rows (`l`, `c`, `a`), empty when none is open.
    pub fn asking_ways(&self) -> Vec<String> {
        self.asking
            .as_ref()
            .map(|a| a.options.iter().map(|w| key_of(*w).to_string()).collect())
            .unwrap_or_default()
    }

    /// The key while the question is open.
    pub(super) fn ask_key(
        &mut self,
        key: &str,
        typed: Option<&str>,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(asking) = self.asking.as_mut() else {
            return;
        };
        let decision = if key == "tab" && shift {
            asking.step(false);
            Decision::Stay
        } else {
            asking.key(key, typed)
        };
        self.ask_decided(decision, window, cx);
    }

    /// The `Ctrl+N` badge of control `n` pressed: the same as a click on it.
    pub(super) fn ask_press(
        &mut self,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(asking) = self.asking.as_mut() else {
            return false;
        };
        let Some(slot) = asking.slots().get(n).copied() else {
            return false;
        };
        asking.focus = slot;
        let decision = asking.activate(slot);
        self.ask_decided(decision, window, cx);
        true
    }

    /// The question closed: the keyboard goes back to the list if the question had it.
    fn ask_closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ask_focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
    }

    /// Carries out what the dialog decided.
    pub(super) fn ask_decided(
        &mut self,
        decision: Decision,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match decision {
            Decision::Stay => cx.notify(),
            Decision::Cancel => {
                self.asking = None;
                self.ask_closed(window, cx);
                cx.notify();
            }
            Decision::Pick { way, remember } => {
                let Some(asking) = self.asking.take() else {
                    return;
                };
                self.ask_closed(window, cx);
                if remember && way != ReviewWay::Local {
                    if let Err(why) = self.model.remember_review_way(&asking.ask.profile_id, way) {
                        self.asking = Some(asking);
                        self.ask_focus.focus(window, cx);
                        self.say(msg::radar::msg_remember_failed(why), cx);
                        return;
                    }
                }
                let out = self.model.start_review(&asking.ask.item, way);
                self.carry(out, window, cx);
                cx.notify();
            }
        }
    }

    /// The question, over the list.
    pub(super) fn ask_overlay(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let asking = self.asking.as_ref()?;
        let (accent, text, muted, sel, hover, border) = (
            skin.accent,
            skin.text,
            skin.muted,
            skin.selection,
            skin.hover,
            skin.border,
        );
        let (bg, btn, on_btn, btn_hover) =
            (skin.side_bg, skin.button, skin.on_button, skin.button_hover);
        let mut rows = gpui_kit::component::v_flex().gap(zpx(2.0));
        for (i, way) in asking.options.iter().enumerate() {
            let focused = asking.focus == Slot::Row(i);
            let way = *way;
            rows = rows.child(
                div()
                    .id(("radar-ask-row", i))
                    .debug_selector(move || format!("radar-ask-row-{i}"))
                    .h(zpx(24.0))
                    .px(zpx(CELL_PX))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_color(text)
                    .when(focused, move |d| {
                        d.bg(sel).font_weight(gpui_kit::FontWeight::BOLD)
                    })
                    .hover(move |d| d.bg(hover))
                    .child(SharedString::from(format!("{}  ", key_of(way))))
                    // The badge sits on the gap after the letter, so it does not hide the letter that picks
                    // the row (the terminal UI's `nav_targets`).
                    .child(div().relative().child(label_of(way)).children(self.badge(
                        NavSpot::Choice(i),
                        skin,
                        cx,
                    )))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let d = match this.asking.as_mut() {
                            Some(a) => {
                                a.focus = Slot::Row(i);
                                a.activate(Slot::Row(i))
                            }
                            None => Decision::Stay,
                        };
                        this.ask_decided(d, window, cx);
                    })),
            );
        }
        let remember = asking.remember;
        let rows_n = asking.options.len();
        let cancel_focus = asking.focus == Slot::Cancel;
        let check_focus = asking.focus == Slot::Remember;
        let buttons = gpui_kit::component::h_flex()
            .gap(zpx(CELL_PX * 2.0))
            .items_center()
            .child(
                div()
                    .id("radar-ask-cancel")
                    .debug_selector(|| "radar-ask-cancel".into())
                    .px(zpx(CELL_PX))
                    .h(zpx(24.0))
                    .flex()
                    .items_center()
                    .bg(btn)
                    .text_color(on_btn)
                    .cursor_pointer()
                    .when(cancel_focus, move |d| d.border_1().border_color(accent))
                    .hover(move |d| d.bg(btn_hover))
                    .relative()
                    .child(msg::radar::CHOICE_CANCEL.get())
                    .children(self.badge(NavSpot::Choice(rows_n), skin, cx))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.ask_decided(Decision::Cancel, window, cx)
                    })),
            )
            .child(
                div()
                    .id("radar-ask-remember")
                    .debug_selector(|| "radar-ask-remember".into())
                    .h(zpx(24.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_color(text)
                    .when(check_focus, move |d| d.text_color(accent))
                    .relative()
                    .children(self.badge(NavSpot::Choice(rows_n + 1), skin, cx))
                    .child(SharedString::from(format!(
                        "{} {}",
                        if remember { "[x]" } else { "[ ]" },
                        msg::radar::choice_remember(&asking.ask.profile)
                    )))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let d = match this.asking.as_mut() {
                            Some(a) => {
                                a.focus = Slot::Remember;
                                a.activate(Slot::Remember)
                            }
                            None => Decision::Stay,
                        };
                        this.ask_decided(d, window, cx);
                    })),
            );
        let card = gpui_kit::component::v_flex()
            .id("radar-ask")
            .debug_selector(|| "radar-ask".into())
            .key_context("GpMenu GpMenuRadarAsk")
            .track_focus(&self.ask_focus)
            .w(zpx(CELL_PX * 64.0))
            .gap(zpx(6.0))
            .p(zpx(CELL_PX * 2.0))
            .bg(bg)
            .border_1()
            .border_color(accent)
            .rounded(zpx(4.0))
            .shadow_md()
            .occlude()
            .text_color(text)
            // The title and the closing cross, as every dialog of the terminal UI has them.
            .child(
                gpui_kit::component::h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(msg::radar::CHOICE_TITLE.get()),
                    )
                    .child(
                        div()
                            .id("radar-ask-close")
                            .debug_selector(|| "radar-ask-close".into())
                            .px(zpx(4.0))
                            .rounded(zpx(3.0))
                            .text_color(muted)
                            .cursor_pointer()
                            .hover(move |d| d.bg(hover).text_color(text))
                            .child("\u{00d7}")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.ask_decided(Decision::Cancel, window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .truncate()
                    .child(SharedString::from(asking.ask.caption.clone())),
            )
            .child(div().text_color(muted).truncate().child(SharedString::from(
                msg::radar::choice_project(&asking.ask.project),
            )))
            // The terminal UI leaves a blank line before the answers, before the buttons and before the
            // key line.
            .child(rows.mt(zpx(ROW_GAP)))
            .child(buttons.mt(zpx(ROW_GAP)))
            .child(
                div()
                    .mt(zpx(ROW_GAP))
                    .text_color(muted)
                    .child(msg::radar::CHOICE_HINT.get()),
            );
        // A click on the dimmed area outside the card closes it and goes no further.
        Some(
            deferred(
                div()
                    .id("radar-ask-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_color(border)
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.ask_decided(Decision::Cancel, window, cx);
                        }),
                    )
                    .child(
                        div()
                            .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(card),
                    ),
            )
            .with_priority(5)
            .into_any_element(),
        )
    }
}
