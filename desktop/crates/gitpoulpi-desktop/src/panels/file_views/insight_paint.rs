//! Painting the File View and Blame: the rows (line numbers, syntax colours, the annotation column and heat
//! strip), the header with its buttons and legend, and the detail card of a hunk.

use gitpoulpi_i18n::msg;
use std::sync::Arc;

use gitpoulpi_app::compare::relative_age;
use gitpoulpi_app::palette::vocab::blame::BlameOp;
use gitpoulpi_core::domain::short;
use gitpoulpi_i18n::msg::{blame_view as bv, file_view as fv};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity,
};

use super::blame::{BlameState, Hunk};
use super::insight::{InsightPanel, Mode};
use super::look::{code_text, heat_color, LINE_H, TEXT_PX};
use super::ViewEvent;
use crate::fonts;
use crate::panels::diff::syntax::Syntax;
use crate::panels::editor::view::{back_button, bar_button};
use crate::theme::Skin;

/// What a row needs, a snapshot the list closure owns.
pub(super) struct Rows {
    pub(super) lines: Arc<Vec<String>>,
    pub(super) blame: Option<BlameState>,
    pub(super) syntax: Option<Arc<Syntax>>,
    pub(super) skin: Skin,
    pub(super) cw: f32,
    pub(super) cursor: usize,
    pub(super) highlight: Option<(usize, usize)>,
    pub(super) ann_px: f32,
    pub(super) ann_left: bool,
    pub(super) digits: usize,
    pub(super) now: i64,
    pub(super) me: WeakEntity<InsightPanel>,
}

impl Rows {
    pub(super) fn row(&self, ix: usize, cx: &mut gpui_kit::App) -> AnyElement {
        let skin = &self.skin;
        let selected = ix == self.cursor;
        let text = self.lines.get(ix).map(String::as_str).unwrap_or("");
        let runs = self.syntax.as_ref().and_then(|s| s.runs(1, ix));
        if self.syntax.as_ref().is_some_and(|s| s.request_repaint()) {
            let (syn, me) = (self.syntax.clone(), self.me.clone());
            cx.defer(move |cx| {
                if let Some(s) = syn.as_ref() {
                    s.repaint_done();
                }
                let _ = me.update(cx, |_, cx| cx.notify());
            });
        }
        let number = div()
            .flex_none()
            .w(px(self.cw * (self.digits as f32 + 1.0) + 6.0))
            .pr(px(6.0))
            .text_right()
            .text_color(skin.muted)
            .child(format!("{}", ix + 1));
        let code = div()
            .debug_selector(|| format!("blame-code-{ix}"))
            .flex_1()
            .min_w_0()
            .pl(px(6.0))
            // A gap before the annotation column and an ellipsis where the line is cut: the code never
            // runs into, or under, the annotation next to it.
            .pr(px(8.0))
            .overflow_hidden()
            .text_ellipsis()
            .cursor_text()
            .whitespace_nowrap()
            .child(
                div()
                    .debug_selector(|| format!("blame-text-{ix}"))
                    .child(code_text(text, runs.as_deref(), skin.bg, skin.text)),
            );
        let me = self.me.clone();
        let mut row = h_flex()
            .id(("frow", ix))
            .w_full()
            .h(px(LINE_H))
            .items_center()
            .font_family(fonts::MONO_FAMILY)
            .text_size(px(TEXT_PX))
            .border_l_2()
            .border_color(if selected {
                skin.accent
            } else {
                gpui_kit::transparent_black()
            })
            .when(
                self.highlight.is_some_and(|(a, b)| ix >= a && ix <= b),
                |d| d.bg(skin.warning.opacity(0.18)),
            )
            .when(selected, |d| d.bg(skin.selection))
            .on_click(move |_, window, cx| {
                let _ = me.update(cx, |p, cx| {
                    p.select(ix, cx);
                    p.focus.focus(window, cx);
                });
            });
        match self.blame.as_ref() {
            None => row.child(number).child(code).into_any_element(),
            Some(b) => {
                let hunk = b.hunk_at(ix);
                let heat = div()
                    .flex_none()
                    .w(px(4.0))
                    .h_full()
                    .bg(hunk.map_or(skin.muted, |h| heat_color(h.heat)));
                let ann = self.annotation(ix, hunk, b);
                row = if self.ann_left {
                    row.child(heat).child(ann).child(number).child(code)
                } else {
                    row.child(heat).child(number).child(code).child(ann)
                };
                row.into_any_element()
            }
        }
    }

    /// The annotation cell: a hunk's first line carries the text, the others a bar in the author's colour.
    fn annotation(&self, ix: usize, hunk: Option<&Hunk>, b: &BlameState) -> AnyElement {
        let skin = &self.skin;
        let (down, menu) = (self.me.clone(), self.me.clone());
        let mut cell = div()
            .id(("ann", ix))
            .debug_selector(|| format!("blame-ann-{ix}"))
            .flex_none()
            .w(px(self.ann_px))
            .h_full()
            .px(px(6.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_color(skin.muted)
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let _ = down.update(cx, |p, cx| {
                    p.select(ix, cx);
                    p.card = true;
                    cx.notify();
                });
            })
            .on_mouse_down(MouseButton::Right, move |ev, window, cx| {
                let at = ev.position;
                let _ = menu.update(cx, |p, cx| p.open_menu(ix, at, window, cx));
            });
        if let (Some(hunk), Some(line)) = (hunk, b.lines.get(ix)) {
            if hunk.start == ix {
                let age = if hunk.uncommitted {
                    String::new()
                } else {
                    relative_age(self.now, line.timestamp)
                };
                let who = if hunk.uncommitted {
                    msg::wip::NOT_COMMITTED.get().to_string()
                } else {
                    line.author_name.clone()
                };
                cell = cell.child(
                    h_flex()
                        .gap(px(8.0))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(hunk.color)
                                .child(who),
                        )
                        .child(age)
                        .child(div().truncate().child(line.summary.clone())),
                );
            } else {
                cell = cell.child(div().w(px(2.0)).h_full().bg(hunk.color));
            }
        }
        cell.into_any_element()
    }
}

pub(super) fn notice(skin: &Skin, text: String) -> AnyElement {
    div()
        .flex_1()
        .p(px(12.0))
        .text_color(skin.muted)
        .child(SharedString::from(text))
        .into_any_element()
}

impl InsightPanel {
    pub(super) fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let blame = self.mode == Mode::Blame;
        let op =
            |id: &'static str, label: String, on: bool, op: BlameOp, cx: &mut Context<Self>| {
                bar_button(id, &label, on, skin).on_click(cx.listener(
                    move |this, _, window, cx| {
                        if on {
                            this.run_blame(op, window, cx)
                        }
                    },
                ))
            };
        let blame_ready = self.blame_shown();
        h_flex()
            .flex_none()
            .min_h(px(30.0))
            .px(px(8.0))
            .gap(px(6.0))
            .items_center()
            .flex_wrap()
            .border_b_1()
            .border_color(skin.border)
            .when(!self.embedded, |d| {
                d.child(
                    back_button("insight-close", skin)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ViewEvent::Close))),
                )
            })
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .min_w_0()
                    .child(self.title()),
            )
            .child(div().flex_1())
            .when(blame, |d| {
                d.child(legend(skin))
                    .child(op(
                        "blame-prev",
                        "\u{25b2}".into(),
                        blame_ready,
                        BlameOp::PrevHunk,
                        cx,
                    ))
                    .child(op(
                        "blame-next",
                        "\u{25bc}".into(),
                        blame_ready,
                        BlameOp::NextHunk,
                        cx,
                    ))
                    .child(op(
                        "blame-narrow",
                        "<".into(),
                        blame_ready,
                        BlameOp::Narrower,
                        cx,
                    ))
                    .child(op(
                        "blame-wide",
                        ">".into(),
                        blame_ready,
                        BlameOp::Wider,
                        cx,
                    ))
                    .child(op(
                        "blame-info",
                        msg::desktop::FILE_VIEWS_CARD.get().to_string(),
                        blame_ready,
                        BlameOp::ToggleCard,
                        cx,
                    ))
                    .child(op(
                        "blame-history",
                        bv::ROW_HISTORY.get().to_string(),
                        true,
                        BlameOp::OpenHistory,
                        cx,
                    ))
            })
            .when(!blame, |d| {
                d.child(
                    bar_button("insight-history", fv::TITLE_HISTORY.get(), true, skin).on_click(
                        cx.listener(|this, _, _, cx| {
                            cx.emit(ViewEvent::OpenHistory {
                                path: this.target.path.clone(),
                                at: this.target.at,
                            })
                        }),
                    ),
                )
            })
    }

    /// The detail card of the cursor line's hunk, when it is pinned.
    pub(super) fn card_view(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.card {
            return None;
        }
        let b = self.blame()?;
        let hunk = b.hunk_at(self.cursor)?;
        let line = b.lines.get(hunk.start)?;
        let dates = crate::prefs::PrefsStore::get(cx).dates().clone();
        let head = if hunk.uncommitted {
            bv::NOT_COMMITTED_YET.get().to_string()
        } else {
            format!("{}  {}", short(hunk.commit), line.author_name)
        };
        let when = (!hunk.uncommitted).then(|| dates.format_verbose(line.timestamp));
        let buttons = BlameOp::POPUP.iter().enumerate().map(|(i, op)| {
            let op = *op;
            bar_button(
                ("card-op", i),
                op.popup_label().get(),
                !hunk.uncommitted || op == BlameOp::OpenHistory,
                skin,
            )
            .on_click(cx.listener(move |this, _, window, cx| this.run_blame(op, window, cx)))
        });
        Some(
            v_flex()
                .id("blame-card")
                .absolute()
                .top(px(6.0))
                .right(px(16.0))
                .w(px(340.0))
                .p(px(8.0))
                .gap(px(4.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(skin.border)
                .bg(skin.side_bg)
                .child(
                    h_flex()
                        .justify_between()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(hunk.color)
                                .child(head),
                        )
                        .child(
                            div()
                                .id("card-close")
                                .cursor_pointer()
                                .px(px(4.0))
                                .child("\u{d7}")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.card = false;
                                    cx.notify();
                                })),
                        ),
                )
                .children(when.map(|w| div().text_xs().text_color(skin.muted).child(w)))
                .child(div().child(line.summary.clone()))
                .child(h_flex().flex_wrap().gap(px(4.0)).children(buttons))
                .into_any_element(),
        )
    }
}

/// The title's legend: the age heat ramp, old to new.
fn legend(skin: &Skin) -> impl IntoElement {
    h_flex()
        .gap(px(4.0))
        .items_center()
        .text_xs()
        .text_color(skin.muted)
        .child(bv::LEGEND_OLD.get())
        .children((0..8).map(|i| div().w(px(8.0)).h(px(8.0)).bg(heat_color(i as f32 / 7.0))))
        .child(bv::LEGEND_NEW.get())
}
