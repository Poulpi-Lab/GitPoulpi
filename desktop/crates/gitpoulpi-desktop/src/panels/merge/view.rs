//! The merge view's frame: the header (close, the file and its place among the conflicted files, the
//! conflict counter, take-all, reset, Base, Full file, Save), the strip, the A / B (/ Base) panes or the
//! card, and the Output. Keys of the A / B / Base panes are handled here; the Output's are the text
//! surface's.

use crate::zoom::zpx;
use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::merge_view::model::ConflictStatus;
use gitpoulpi_app::palette::vocab::merge_view::{MergeCmd, MergePane};
use gitpoulpi_core::domain::ConflictSide;
use gitpoulpi_i18n::msg::{merge as tr, merge_view as mv};
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    canvas, div, list, relative, AnyElement, Context, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window,
};

use super::cards::Card;
use super::rows::{side_color, slot, snapshot, TopPaint};
use super::{labels, Drag, MergePanel, Strip, MIN_PANE_PX, OUT_PCT_RANGE};
use crate::panels::editor::surface;
use crate::panels::editor::view::{bar_button, bar_button_hovering};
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
        let approx = if self.aligned.degraded[slot(side)] {
            format!(" ({})", tr::APPROXIMATE.get())
        } else {
            String::new()
        };
        format!("{letter} \u{b7} {}{approx}", labels::side(label, side))
    }

    /// The Output's title: the file, its line ending and encoding, a BOM, what was edited and what is left,
    /// and whether it is modified (the terminal UI's wording).
    pub fn output_title(&self) -> String {
        let m = &self.model;
        let mut t = tr::output_title(self.path.display());
        t.push_str(match m.eol() {
            gitpoulpi_core::domain::Eol::Lf => " \u{b7} LF",
            gitpoulpi_core::domain::Eol::Crlf => " \u{b7} CRLF",
        });
        t.push_str(&format!(
            " \u{b7} {}",
            m.merge().encoding.as_deref().unwrap_or("UTF-8")
        ));
        if m.merge().bom {
            t.push_str(" \u{b7} BOM");
        }
        let (unpicked, _, edited) = m.tally();
        if edited > 0 {
            t.push_str(&format!(" \u{b7} {}", mv::tally_edited(edited as u64)));
        }
        if unpicked > 0 {
            t.push_str(&format!(" \u{b7} {}", mv::tally_left(unpicked as u64)));
        }
        if m.is_dirty() {
            t.push_str(&format!(" \u{25cf} {}", mv::TALLY_MODIFIED.get()));
        }
        t
    }

    /// The key-hint row under the editor: the saving note, else the editor's own note, else the keys that
    /// fit (the terminal UI's last row).
    fn hint_row(&self, skin: &Skin, window: &Window) -> AnyElement {
        let cols = (self.bounds.get().size.width.as_f32() / surface::cell_width(window)) as usize;
        let text = match (self.saving.is_some(), self.note.as_ref()) {
            (true, _) => tr::msg_saving(self.path.display()),
            (false, Some(note)) => note.clone(),
            _ if self.bounds.get().size.width.as_f32() <= 0.0 => String::new(),
            _ => super::hints::fit_hints(
                cols.saturating_sub(2),
                self.focus_pane == MergePane::Output,
            ),
        };
        div()
            .id("merge-hints")
            .debug_selector(|| "merge-hints".to_string())
            .flex_none()
            .h(zpx(20.0))
            .px(zpx(8.0))
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_xs()
            .bg(skin.side_bg)
            .text_color(if self.saving.is_some() || self.note.is_some() {
                skin.warning
            } else {
                skin.muted
            })
            .child(text)
            .into_any_element()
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

    /// The title row, as the terminal UI's: the file and what is going on (`Merge: path ── merging x into
    /// main`) on the left, the file's place among the conflicted files and the two arrows on the right.
    fn title_row(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let (k, n) = self.file_pos;
        let mut title = tr::title(self.path.display());
        let desc = labels::description(&self.merge.labels.description);
        if !desc.is_empty() {
            title.push_str(&format!(" \u{2500}\u{2500} {desc}"));
        }
        let arrow =
            |id: &'static str, glyph: &'static str, cmd: MergeCmd, cx: &mut Context<Self>| {
                bar_button(id, glyph, n > 1, skin)
                    .debug_selector(move || format!("merge-{id}"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if n > 1 {
                            this.run_cmd(cmd, window, cx)
                        }
                    }))
            };
        h_flex()
            .id("merge-title-row")
            .debug_selector(|| "merge-title-row".to_string())
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .min_w_0()
                    .flex_1()
                    .child(title),
            )
            .when_some(self.proposed_by(), |d, client| {
                d.child(
                    div()
                        .id("merge-proposed")
                        .flex_none()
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
                    .flex_none()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(tr::file_of(k, n)),
            )
            .child(arrow("prev-file", "\u{2039}", MergeCmd::PrevFile, cx))
            .child(arrow("next-file", "\u{203a}", MergeCmd::NextFile, cx))
            // A card has no toolbar: its close cross ends the title row, as in the terminal UI.
            .when(self.card.is_some(), |d| {
                d.child(
                    bar_button("close", "\u{00d7}", true, skin)
                        .debug_selector(|| "merge-close".to_string())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run_cmd(MergeCmd::Close, window, cx)
                        })),
                )
            })
    }

    /// The toolbar row, planned by the room in cells as the terminal UI's is (`toolbar.rs`).
    fn toolbar_row(
        &self,
        skin: &Skin,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        use super::toolbar::{self, Act, Item, Kind};
        let no_conflicts = self.model.conflict_count() == 0;
        let dirty_busy = self.saving.is_some();
        let cols = (self.bounds.get().size.width.as_f32() / surface::cell_width(window)) as usize;
        let c = self.model.counter();
        let input = toolbar::Input {
            counter_long: self.model.counter_label(),
            counter_short: if self.model.is_outside() {
                tr::EDITED_OUTSIDE.get().to_string()
            } else {
                format!("{}/{}", c.current, c.total)
            },
            base_on: self.show_base,
            full_file: self.full_file,
            ai: self.ai_on(),
        };
        let plan = if self.bounds.get().size.width.as_f32() <= 0.0 {
            toolbar::for_width(usize::MAX / 2, &input)
        } else {
            toolbar::for_width(cols, &input)
        };
        let paint = |item: Item, cx: &mut Context<Self>| -> AnyElement {
            match item {
                Item::Text(t) => div()
                    .flex_none()
                    .text_xs()
                    .whitespace_nowrap()
                    .when(!t.trim().is_empty(), |d| {
                        d.font_weight(FontWeight::BOLD).text_color(skin.text)
                    })
                    .when(t.trim().is_empty() || t.ends_with(':'), |d| {
                        d.text_color(skin.muted)
                    })
                    .child(t.trim().to_string())
                    .into_any_element(),
                Item::Separator => div()
                    .flex_none()
                    .text_xs()
                    .text_color(skin.muted)
                    .child("\u{2502}")
                    .into_any_element(),
                Item::Button {
                    id,
                    label,
                    act,
                    kind,
                } => {
                    let disabled = (kind == Kind::Ai && no_conflicts)
                        || (no_conflicts
                            && matches!(
                                act,
                                Act::Cmd(
                                    MergeCmd::PrevConflict
                                        | MergeCmd::NextConflict
                                        | MergeCmd::TakeAllA
                                        | MergeCmd::TakeAllB
                                        | MergeCmd::Reset
                                )
                            ))
                        || (dirty_busy && matches!(act, Act::Cmd(MergeCmd::SaveResolve)));
                    let (rest, hover, fg) = match kind {
                        Kind::Primary => (skin.accent, skin.accent, skin.on_accent),
                        Kind::Plain => (skin.bg, skin.button_hover, skin.muted),
                        Kind::Toggled => (skin.button_hover, skin.button_hover, skin.on_button),
                        Kind::Ai => (skin.button, skin.button_hover, skin.ai),
                        Kind::Normal => (skin.button, skin.button_hover, skin.on_button),
                    };
                    let mut b = bar_button_hovering(id, &label, !disabled, skin, hover)
                        .flex_none()
                        .debug_selector(move || format!("merge-{id}"));
                    if kind == Kind::Plain {
                        b = b.bg(skin.bg);
                    } else if !disabled {
                        b = b.bg(rest).text_color(fg);
                    }
                    b.on_click(
                        cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                            if disabled {
                                return;
                            }
                            match act {
                                Act::Cmd(cmd) => this.run_cmd(cmd, window, cx),
                                Act::More => this.open_more_menu(ev.position(), window, cx),
                            }
                        }),
                    )
                    .into_any_element()
                }
            }
        };
        let left: Vec<AnyElement> = plan.left.into_iter().map(|i| paint(i, cx)).collect();
        let right: Vec<AnyElement> = plan.right.into_iter().map(|i| paint(i, cx)).collect();
        h_flex()
            .id("merge-toolbar")
            .debug_selector(|| "merge-toolbar".to_string())
            .flex_none()
            .h(zpx(28.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(skin.border)
            .children(left)
            .child(div().flex_1())
            .children(right)
    }

    /// Whether the AI button shows: the AI is on.
    fn ai_on(&self) -> bool {
        #[cfg(feature = "ai")]
        {
            crate::ai::enabled()
        }
        #[cfg(not(feature = "ai"))]
        {
            false
        }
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
                .px(zpx(10.0))
                .py(zpx(3.0))
                .gap(zpx(8.0))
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
        let area = self.panes_area.clone();
        let total: f32 = sides.iter().map(|s| self.weights[slot(*s)]).sum();
        let mut cum = 0.0;
        let dividers: Vec<_> = sides
            .iter()
            .take(sides.len().saturating_sub(1))
            .enumerate()
            .map(|(i, s)| {
                cum += self.weights[slot(*s)] / total.max(0.001);
                crate::util::splitter::grip(
                    format!("merge-divider-{i}"),
                    crate::util::splitter::Line::Vertical,
                    matches!(self.drag, Some(Drag::Divider(d)) if d == i),
                    None,
                    skin,
                )
                .absolute()
                .top_0()
                .left(relative(cum))
                .ml(zpx(-crate::util::splitter::GRIP / 2.0))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if ev.click_count >= 2 {
                            // A second press: back to the equal share, no drag.
                            this.weights = [1.0; 3];
                            this.drag = None;
                        } else {
                            this.drag = Some(Drag::Divider(i));
                        }
                        cx.notify();
                    }),
                )
            })
            .collect();
        let titles = h_flex()
            .relative()
            .flex_none()
            .w_full()
            .border_b_1()
            .border_color(skin.border)
            .child(
                canvas(move |b, _, _| area.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(sides.iter().map(|&side| {
                let total: f32 = sides.iter().map(|s| self.weights[slot(*s)]).sum();
                let focused = self.focus_pane.side() == Some(side);
                div()
                    .id(("mside", slot(side)))
                    .w(relative(self.weights[slot(side)] / total.max(0.001)))
                    .px(zpx(6.0))
                    .h(zpx(22.0))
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
            h_flex().flex_none().gap(zpx(4.0)).px(zpx(6.0)).children(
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
        if self.full_file && self.side_diffs.is_none() {
            self.side_diffs = Some(std::sync::Arc::new(super::rows::side_diffs(&self.merge)));
        }
        let paint = TopPaint {
            diffs: self.side_diffs.clone().filter(|_| self.full_file),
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
        let marks = self.conflict_marks(skin, cx);
        v_flex()
            .id("merge-panes")
            .debug_selector(|| "merge-panes".to_string())
            .relative()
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
                    .child(Scrollbar::vertical(&self.list))
                    .children(marks),
            )
            // The dividers run the whole height of the panes, as in the terminal UI.
            .children(dividers)
            .into_any_element()
    }

    /// The overview ruler beside the scrollbar: a tick per conflict at its place in the file, open ones
    /// and handled ones apart, the current one lit; a click goes to that conflict.
    fn conflict_marks(&self, skin: &Skin, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let len = self.top.rows.len();
        if len == 0 || self.card.is_some() {
            return Vec::new();
        }
        let current = self.model.current();
        (0..self.model.conflict_count())
            .filter_map(|c| {
                let row = *self.top.header_at.get(c)?;
                let colour = if c == current {
                    skin.accent
                } else if self.model.status(c) == Some(ConflictStatus::Unpicked) {
                    skin.warning
                } else {
                    skin.success
                };
                Some(
                    div()
                        .id(("merge-mark", c))
                        .debug_selector(move || format!("merge-mark-{c}"))
                        .absolute()
                        .right(zpx(0.0))
                        .top(relative(row as f32 / len as f32))
                        .w(zpx(10.0))
                        .h(zpx(4.0))
                        .bg(colour)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.agent_go_to(c, cx);
                        }))
                        .into_any_element(),
                )
            })
            .collect()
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
                    .h(zpx(22.0))
                    .px(zpx(6.0))
                    .items_center()
                    .gap(zpx(8.0))
                    .text_xs()
                    .text_color(skin.muted)
                    .child(
                        div()
                            .truncate()
                            .min_w_0()
                            .font_weight(FontWeight::BOLD)
                            .text_color(if self.focus_pane == MergePane::Output {
                                skin.accent
                            } else {
                                skin.muted
                            })
                            .child(self.output_title()),
                    )
                    .child(div().flex_1()),
            )
            .child(
                div()
                    .id("merge-output")
                    .debug_selector(|| "merge-output".to_string())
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
        // Each side's picture, when it is a picture conflict.
        let mut thumbs: Vec<Option<AnyElement>> = card
            .sides
            .iter()
            .map(|s| self.thumb_of_side(s.side, skin))
            .collect();
        let hover = skin.button_hover;
        let choices = card.choices.iter().enumerate().map(|(i, choice)| {
            let command = match choice.key {
                Action::MergeCardKeep => MergeCmd::Keep,
                _ => choice.action.cmd(),
            };
            let key = keymap.shown(choice.key);
            // The terminal UI paints the first choice as the primary button and the others as plain ones.
            let primary = i == 0;
            div()
                .id(("card-choice", i))
                .px(zpx(12.0))
                .h(zpx(28.0))
                .flex()
                .items_center()
                .gap(zpx(8.0))
                .rounded(zpx(3.0))
                .cursor_pointer()
                .bg(if primary { skin.accent } else { skin.button })
                .hover(move |d| d.bg(hover))
                .text_color(skin.on_button)
                .child(choice.label.clone())
                .when(!key.is_empty(), |d| {
                    d.child(div().text_xs().opacity(0.75).child(key))
                })
                .on_click(cx.listener(move |this, _, window, cx| this.run_cmd(command, window, cx)))
        });
        v_flex()
            .id("merge-card")
            .debug_selector(|| "merge-card".to_string())
            .size_full()
            .key_context(CARD_CONTEXT)
            .track_focus(&self.sides_focus)
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.on_card_key(ev, window, cx)),
            )
            .p(zpx(16.0))
            .gap(zpx(12.0))
            .child(card_headline(&card, skin))
            .child(h_flex().gap(zpx(12.0)).items_start().children(
                card.sides.iter().enumerate().map(|(n, side)| {
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .p(zpx(10.0))
                        .gap(zpx(4.0))
                        .rounded(zpx(4.0))
                        .border_1()
                        .border_color(side_color(side.side, skin))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(side_color(side.side, skin))
                                .child(side.title.clone()),
                        )
                        .children(side.lines.iter().map(|l| div().text_sm().child(l.clone())))
                        .children(thumbs.get_mut(n).and_then(Option::take))
                }),
            ))
            .child(h_flex().gap(zpx(8.0)).flex_wrap().children(choices))
            // The note at the bottom of the view, where the terminal UI's key line is.
            .child(div().flex_1())
            .child(
                div()
                    .debug_selector(|| "merge-card-note".to_string())
                    .text_xs()
                    .text_color(skin.muted)
                    .child(tr::CARD_NOTE.get()),
            )
            .into_any_element()
    }
}

impl MergePanel {
    /// The side's picture under its words: read-only and fitted in a box of its own height, or a muted
    /// word while it is read or when there is none to draw (the terminal's `thumbs::paint`).
    fn thumb_of_side(
        &self,
        side: gitpoulpi_core::domain::ConflictSide,
        skin: &Skin,
    ) -> Option<AnyElement> {
        use super::thumbs::Slot;
        let slot = self.thumbs.slot(side)?;
        let sel = format!("merge-thumb-{}", super::thumbs::stage_number(side));
        let frame = div()
            .debug_selector(move || sel.clone())
            .w_full()
            .h(zpx(THUMB_H))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden();
        Some(match slot {
            Slot::Loading => frame
                .text_xs()
                .text_color(skin.muted)
                .child("\u{2026}")
                .into_any_element(),
            Slot::Note(text) => frame
                .text_xs()
                .text_color(skin.muted)
                .child(text.clone())
                .into_any_element(),
            Slot::Ready(image) => frame
                .child(
                    gpui_kit::img(gpui_kit::ImageSource::Image(image.clone()))
                        .max_w_full()
                        .max_h_full()
                        .object_fit(gpui_kit::ObjectFit::Contain),
                )
                .into_any_element(),
        })
    }
}

/// The height of a side's picture box, in pixels (the terminal's `MAX_THUMB_ROWS` rows).
const THUMB_H: f32 = 180.0;

fn card_headline(card: &Card, skin: &Skin) -> Stateful<gpui_kit::Div> {
    div()
        .id("card-headline")
        .text_color(skin.warning)
        .font_weight(FontWeight::SEMIBOLD)
        .child(card.headline.clone())
}

impl Render for MergePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.save_sizes();
        let skin = cx.global::<Skin>().clone();
        let bounds = self.bounds.clone();
        let me = cx.weak_entity();
        if self.mode() == gitpoulpi_app::merge_view::mode::Mode::TooSmall {
            // Too small for either layout: the close cross and one line saying why (the terminal UI's
            // `render_too_small`).
            return v_flex()
                .id("merge-panel")
                .relative()
                .size_full()
                .child(
                    canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                        .absolute()
                        .size_full(),
                )
                .child(
                    h_flex().justify_end().child(
                        bar_button("close", "\u{2715}", true, &skin)
                            .debug_selector(|| "merge-close".to_string())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run_cmd(MergeCmd::Close, window, cx)
                            })),
                    ),
                )
                .child(
                    div()
                        .debug_selector(|| "merge-too-small".to_string())
                        .text_sm()
                        .text_color(skin.muted)
                        .child(tr::TOO_SMALL.get()),
                );
        }
        let body: AnyElement = if self.card.is_some() {
            div()
                .flex_1()
                .min_h_0()
                .child(self.card_view(&skin, cx))
                .into_any_element()
        } else {
            let share = f32::from(self.out_pct) / 100.0;
            let panes = self.panes(&skin, window, cx);
            let output = self.output(&skin, window, cx);
            let body_area = self.body_area.clone();
            v_flex()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    canvas(move |b, _, _| body_area.set(b), |_, _, _, _| {})
                        .absolute()
                        .size_full(),
                )
                .child(div().h(relative(1.0 - share)).min_h_0().child(panes))
                .child(
                    div()
                        .relative()
                        .h(relative(share))
                        .min_h_0()
                        .child(output)
                        .child(
                            // The rule above the Output: drag to resize, press twice for the default.
                            crate::util::splitter::grip(
                                "merge-splitter",
                                crate::util::splitter::Line::Horizontal,
                                matches!(self.drag, Some(Drag::Splitter)),
                                None,
                                &skin,
                            )
                            .absolute()
                            .top(zpx(-crate::util::splitter::GRIP / 2.0))
                            .left_0()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    if ev.click_count >= 2 {
                                        this.out_pct = super::DEFAULT_OUT_PCT;
                                        this.drag = None;
                                    } else {
                                        this.drag = Some(Drag::Splitter);
                                    }
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .into_any_element()
        };
        v_flex()
            .id("merge-panel")
            .relative()
            .size_full()
            .border_1()
            .border_color(skin.border)
            .rounded(zpx(3.0))
            .child(
                canvas(
                    move |b, _, _| bounds.set(b),
                    move |_, _, window, _| {
                        // Window-level, so a drag keeps following the pointer past the view's edge.
                        let me = me.clone();
                        window.on_mouse_event(move |e: &gpui_kit::MouseMoveEvent, phase, _, cx| {
                            if phase.bubble() {
                                let _ = me.update(cx, |p, cx| {
                                    p.drag_to(e.position, e.pressed_button.is_some(), cx)
                                });
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(self.title_row(&skin, cx))
            // The conflict walker and the text tools mean nothing on a card (binary, deleted, ...).
            .when(self.card.is_none(), |d| {
                d.child(self.toolbar_row(&skin, window, cx))
            })
            .children(self.strip_bar(&skin, cx))
            .child(body)
            .children(self.card.is_none().then(|| self.hint_row(&skin, window)))
            .children(self.menu.clone())
    }
}

impl MergePanel {
    /// The pointer moved at `at` with the button `held` or not: a drag of the splitter or of a divider
    /// follows it, within the panes' limits (the terminal UI's `drag_splitter` and `drag_divider`).
    fn drag_to(
        &mut self,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        held: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.drag else { return };
        if !held {
            self.drag = None;
            return;
        }
        match drag {
            Drag::Splitter => {
                let body = self.body_area.get();
                let height = body.size.height.as_f32();
                if height <= 0.0 {
                    return;
                }
                let out_h = (body.bottom() - at.y).as_f32();
                let pct = (out_h / height * 100.0).round() as i32;
                self.out_pct =
                    pct.clamp(i32::from(OUT_PCT_RANGE.0), i32::from(OUT_PCT_RANGE.1)) as u16;
            }
            Drag::Divider(i) => {
                let area = self.panes_area.get();
                let width = area.size.width.as_f32();
                let sides = self.shown_sides(false);
                if width <= 0.0 || i + 1 >= sides.len() {
                    return;
                }
                let weight = |k: usize| self.weights[slot(sides[k])];
                let total: f32 = sides.iter().map(|s| self.weights[slot(*s)]).sum();
                if total <= 0.0 {
                    return;
                }
                let start: f32 = (0..i).map(weight).sum::<f32>() / total * width;
                let pair_weight = weight(i) + weight(i + 1);
                let pair_width = pair_weight / total * width;
                let min = crate::zoom::scale(MIN_PANE_PX).min(pair_width / 2.0);
                let left = ((at.x - area.left()).as_f32() - start).clamp(min, pair_width - min);
                let share = left / pair_width;
                self.weights[slot(sides[i])] = pair_weight * share;
                self.weights[slot(sides[i + 1])] = pair_weight * (1.0 - share);
            }
        }
        cx.notify();
    }
}
