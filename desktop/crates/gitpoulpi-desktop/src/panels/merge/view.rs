//! The merge view's frame: the header (close, the file and its place among the conflicted files, the
//! conflict counter, take-all, reset, Base, Full file, Save), the strip, the A / B (/ Base) panes or the
//! card, and the Output. Keys of the A / B / Base panes are handled here; the Output's are the text
//! surface's.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::merge_view::{MergeCmd, MergePane};
use gitpoulpi_core::domain::ConflictSide;
use gitpoulpi_i18n::msg::{merge as tr, merge_view as mv};
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, list, px, relative, AnyElement, Context, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::cards::Card;
use super::rows::{side_color, slot, snapshot, TopPaint};
use super::{labels, MergePanel, Strip, OUT_SHARES};
use crate::panels::editor::surface;
use crate::panels::editor::view::{back_button, bar_button};
use crate::theme::Skin;

const SIDES_CONTEXT: &str = "GpMergeSides";
const CARD_CONTEXT: &str = "GpMergeCard";
const OUTPUT_CONTEXT: &str = "GpMergeOutputInput";

impl MergePanel {
    fn side_title(&self, side: ConflictSide) -> String {
        let l = &self.merge.labels;
        let (letter, label) = match side {
            ConflictSide::Ours => ("A", &l.current),
            ConflictSide::Theirs => ("B", &l.incoming),
            ConflictSide::Base => ("O", &l.base),
        };
        format!("{letter} \u{b7} {}", labels::side(label, side))
    }

    /// The sides shown: A and B (and Base) side by side, or the one tab at a narrow width.
    fn shown_sides(&self, narrow: bool) -> Vec<ConflictSide> {
        if narrow {
            vec![self.tab]
        } else if self.show_base {
            vec![ConflictSide::Ours, ConflictSide::Base, ConflictSide::Theirs]
        } else {
            vec![ConflictSide::Ours, ConflictSide::Theirs]
        }
    }

    /// The side the keyboard is on in the panes.
    pub(super) fn focused_side(&self) -> ConflictSide {
        self.focus_pane.side().unwrap_or(ConflictSide::Ours)
    }

    fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let (k, n) = self.file_pos;
        let cmd =
            |id: &'static str, label: String, on: bool, cmd: MergeCmd, cx: &mut Context<Self>| {
                bar_button(id, &label, on, skin).on_click(cx.listener(
                    move |this, _, window, cx| {
                        if on {
                            this.run_cmd(cmd, window, cx)
                        }
                    },
                ))
            };
        let toggle =
            |id: &'static str, label: &str, on: bool, command: MergeCmd, cx: &mut Context<Self>| {
                bar_button(id, label, true, skin)
                    .when(on, |d| d.bg(skin.hover).text_color(skin.accent))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.run_cmd(command, window, cx)),
                    )
            };
        let text = self.card.is_none();
        let dirty = self.model.is_dirty();
        let busy = self.saving.is_some();
        h_flex()
            .flex_none()
            .min_h(px(30.0))
            .px(px(8.0))
            .gap(px(6.0))
            .items_center()
            .flex_wrap()
            .border_b_1()
            .border_color(skin.border)
            .child(back_button("merge-close", skin).on_click(
                cx.listener(|this, _, window, cx| this.run_cmd(MergeCmd::Close, window, cx)),
            ))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .min_w_0()
                    .child(tr::title(self.path.display())),
            )
            .when_some(self.proposed_by(), |d, client| {
                d.child(
                    div()
                        .id("merge-proposed")
                        .text_xs()
                        .text_color(skin.accent)
                        .child(format!(
                            "{} {}",
                            crate::agent_view::SPARK,
                            gitpoulpi_i18n::msg::ui_intent::proposed_by(client)
                        )),
                )
            })
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .truncate()
                    .child(labels::description(&self.merge.labels.description)),
            )
            .child(cmd(
                "prev-file",
                "\u{2039}".into(),
                n > 1,
                MergeCmd::PrevFile,
                cx,
            ))
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(tr::file_of(k, n)),
            )
            .child(cmd(
                "next-file",
                "\u{203a}".into(),
                n > 1,
                MergeCmd::NextFile,
                cx,
            ))
            .when(text, |d| {
                d.child(div().flex_1())
                    .child(cmd(
                        "prev-conflict",
                        "\u{25b2}".into(),
                        true,
                        MergeCmd::PrevConflict,
                        cx,
                    ))
                    .child(div().text_xs().child(self.model.counter_label()))
                    .child(cmd(
                        "next-conflict",
                        "\u{25bc}".into(),
                        true,
                        MergeCmd::NextConflict,
                        cx,
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(tr::TAKE_ALL.get()),
                    )
                    .child(cmd("all-a", "A".into(), true, MergeCmd::TakeAllA, cx))
                    .child(cmd("all-b", "B".into(), true, MergeCmd::TakeAllB, cx))
                    .child(cmd(
                        "reset",
                        tr::RESET_ALL.get().into(),
                        true,
                        MergeCmd::Reset,
                        cx,
                    ))
                    .child(toggle(
                        "base",
                        tr::BASE.get(),
                        self.show_base,
                        MergeCmd::ToggleBase,
                        cx,
                    ))
                    .child(toggle(
                        "full",
                        tr::FULL_FILE.get(),
                        self.full_file,
                        MergeCmd::ToggleFullFile,
                        cx,
                    ))
                    .child(cmd(
                        "save",
                        tr::SAVE.get().into(),
                        dirty && !busy,
                        MergeCmd::Save,
                        cx,
                    ))
                    .child(
                        cmd(
                            "save-resolve",
                            tr::SAVE_RESOLVE.get().into(),
                            !busy,
                            MergeCmd::SaveResolve,
                            cx,
                        )
                        .bg(skin.accent)
                        .text_color(skin.on_button),
                    )
            })
    }

    fn strip_bar(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (text, primary, secondary) = match self.strip.as_ref()? {
            Strip::EditedOutside { disk } => (
                tr::STRIP_EDITED_OUTSIDE.get(),
                disk.is_some()
                    .then_some((tr::STRIP_CONTINUE.get(), MergeCmd::ContinueFromDisk)),
                Some((tr::STRIP_START_OVER.get(), MergeCmd::StartOver)),
            ),
            Strip::Resolved => (
                tr::STRIP_RESOLVED.get(),
                Some((tr::STRIP_UNRESOLVE.get(), MergeCmd::Unresolve)),
                Some((tr::STRIP_CLOSE.get(), MergeCmd::Close)),
            ),
            Strip::Changed => (
                tr::STRIP_CHANGED.get(),
                Some((tr::STRIP_RELOAD.get(), MergeCmd::Reload)),
                Some((tr::STRIP_CLOSE.get(), MergeCmd::Close)),
            ),
        };
        let button = |id: &'static str,
                      (label, command): (&'static str, MergeCmd),
                      cx: &mut Context<Self>| {
            bar_button(id, label, true, skin)
                .bg(skin.hover)
                .on_click(cx.listener(move |this, _, window, cx| this.run_cmd(command, window, cx)))
        };
        Some(
            h_flex()
                .id("merge-strip")
                .flex_none()
                .px(px(10.0))
                .py(px(3.0))
                .gap(px(8.0))
                .items_center()
                .border_b_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.warning)
                .child(div().flex_1().min_w_0().child(text))
                .children(primary.map(|p| button("strip-primary", p, cx)))
                .children(secondary.map(|s| button("strip-secondary", s, cx)))
                .into_any_element(),
        )
    }

    /// The panes: titles, then the aligned rows.
    fn panes(&mut self, skin: &Skin, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let narrow = self.narrow();
        let sides = self.shown_sides(narrow);
        let cw = surface::cell_width(window);
        let titles = h_flex()
            .flex_none()
            .w_full()
            .border_b_1()
            .border_color(skin.border)
            .children(sides.iter().map(|&side| {
                let total: f32 = sides.iter().map(|s| self.weights[slot(*s)]).sum();
                let focused = self.focus_pane.side() == Some(side);
                div()
                    .id(("mside", slot(side)))
                    .w(relative(self.weights[slot(side)] / total.max(0.001)))
                    .px(px(6.0))
                    .h(px(22.0))
                    .flex()
                    .items_center()
                    .truncate()
                    .text_xs()
                    .cursor_pointer()
                    .font_weight(if focused {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(side_color(side, skin))
                    .child(self.side_title(side))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus_pane_now(MergePane::of_side(side), window, cx)
                    }))
            }));
        let tabs = narrow.then(|| {
            h_flex().flex_none().gap(px(4.0)).px(px(6.0)).children(
                [ConflictSide::Ours, ConflictSide::Theirs, ConflictSide::Base]
                    .into_iter()
                    .filter(|s| *s != ConflictSide::Base || self.merge.base.is_some())
                    .map(|side| {
                        bar_button(
                            ("mtab", slot(side)),
                            &labels::tab(
                                &match side {
                                    ConflictSide::Ours => self.merge.labels.current.clone(),
                                    ConflictSide::Theirs => self.merge.labels.incoming.clone(),
                                    ConflictSide::Base => self.merge.labels.base.clone(),
                                },
                                side,
                            ),
                            true,
                            skin,
                        )
                        .when(self.tab == side, |d| d.bg(skin.hover))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.focus_pane_now(MergePane::of_side(side), window, cx)
                            },
                        ))
                    }),
            )
        });
        let paint = TopPaint {
            merge: self.merge.clone(),
            aligned: self.aligned.clone(),
            top: self.top.clone(),
            syn: self.syn.clone(),
            conflicts: snapshot(&self.model),
            current: self.model.current(),
            cursor: self.cursor,
            focused_side: (self.focus_pane != MergePane::Output).then(|| self.focused_side()),
            sides,
            weights: self.weights,
            full_file: self.full_file,
            skin: skin.clone(),
            cw,
            editable: !self.model.is_outside(),
            hscroll: self.h_scroll,
            me: cx.weak_entity(),
        };
        let items = list(self.list.clone(), move |ix, _w, cx| {
            let row = paint.row(ix);
            if paint.wants_repaint() {
                paint.schedule_repaint(cx);
            }
            row
        })
        .size_full();
        v_flex()
            .id("merge-panes")
            .size_full()
            .key_context(SIDES_CONTEXT)
            .track_focus(&self.sides_focus)
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    this.on_sides_key(ev, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if this.focus_pane == MergePane::Output {
                        this.focus_pane_now(MergePane::A, window, cx);
                    } else {
                        this.sides_focus.focus(window, cx);
                    }
                }),
            )
            .child(titles)
            .children(tabs)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(items)
                    .child(Scrollbar::vertical(&self.list)),
            )
            .into_any_element()
    }

    fn output(&mut self, skin: &Skin, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let body = surface::render(self, window, cx);
        if self.hl_pending {
            window.request_animation_frame();
        }
        v_flex()
            .size_full()
            .border_t_1()
            .border_color(skin.border)
            .child(
                h_flex()
                    .flex_none()
                    .h(px(22.0))
                    .px(px(6.0))
                    .items_center()
                    .gap(px(8.0))
                    .text_xs()
                    .text_color(skin.muted)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(skin.text)
                            .child(tr::output_title(self.path.display())),
                    )
                    .when(self.model.is_dirty(), |d| {
                        d.child(
                            div()
                                .text_color(skin.warning)
                                .child(mv::TALLY_MODIFIED.get()),
                        )
                    })
                    .child(div().flex_1())
                    .child(div().child(self.note.clone().unwrap_or_default())),
            )
            .child(
                div()
                    .id("merge-output")
                    .flex_1()
                    .min_h_0()
                    .key_context(OUTPUT_CONTEXT)
                    .track_focus(&self.surface.focus)
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        this.on_output_key(ev, window, cx)
                    }))
                    .child(body),
            )
            .into_any_element()
    }

    fn card_view(&mut self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(card) = self.card.clone() else {
            return div().into_any_element();
        };
        let keymap = gitpoulpi_app::keymap::current();
        let choices = card.choices.iter().enumerate().map(|(i, choice)| {
            let command = match choice.key {
                Action::MergeCardKeep => MergeCmd::Keep,
                _ => choice.action.cmd(),
            };
            let key = keymap.shown(choice.key);
            let destructive = choice.key == Action::MergeCardDelete;
            div()
                .id(("card-choice", i))
                .px(px(12.0))
                .h(px(28.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(3.0))
                .cursor_pointer()
                .bg(if destructive {
                    skin.danger
                } else {
                    skin.accent
                })
                .text_color(skin.on_button)
                .child(choice.label.clone())
                .when(!key.is_empty(), |d| {
                    d.child(div().text_xs().opacity(0.75).child(key))
                })
                .on_click(cx.listener(move |this, _, window, cx| this.run_cmd(command, window, cx)))
        });
        v_flex()
            .id("merge-card")
            .size_full()
            .key_context(CARD_CONTEXT)
            .track_focus(&self.sides_focus)
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.on_card_key(ev, window, cx)),
            )
            .p(px(16.0))
            .gap(px(12.0))
            .child(card_headline(&card, skin))
            .child(
                h_flex()
                    .gap(px(12.0))
                    .items_start()
                    .children(card.sides.iter().map(|side| {
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .p(px(10.0))
                            .gap(px(4.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(side_color(side.side, skin))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(side_color(side.side, skin))
                                    .child(side.title.clone()),
                            )
                            .children(side.lines.iter().map(|l| div().text_sm().child(l.clone())))
                    })),
            )
            .child(h_flex().gap(px(8.0)).flex_wrap().children(choices))
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(tr::CARD_NOTE.get()),
            )
            .into_any_element()
    }
}

fn card_headline(card: &Card, skin: &Skin) -> Stateful<gpui_kit::Div> {
    div()
        .id("card-headline")
        .text_color(skin.warning)
        .font_weight(FontWeight::SEMIBOLD)
        .child(card.headline.clone())
}

impl Render for MergePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let bounds = self.bounds.clone();
        let body: AnyElement = if self.card.is_some() {
            div()
                .flex_1()
                .min_h_0()
                .child(self.card_view(&skin, cx))
                .into_any_element()
        } else {
            let share = OUT_SHARES[self.out_step] as f32 / 100.0;
            let panes = self.panes(&skin, window, cx);
            let output = self.output(&skin, window, cx);
            v_flex()
                .flex_1()
                .min_h_0()
                .child(div().h(relative(1.0 - share)).min_h_0().child(panes))
                .child(div().h(relative(share)).min_h_0().child(output))
                .into_any_element()
        };
        v_flex()
            .id("merge-panel")
            .relative()
            .size_full()
            .border_1()
            .border_color(skin.border)
            .rounded(px(3.0))
            .child(
                canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(self.header(&skin, cx))
            .children(self.strip_bar(&skin, cx))
            .child(body)
    }
}
