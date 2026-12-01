//! Painting the File View and Blame: the rows (line numbers, syntax colours, the annotation column and heat
//! strip), the header with its buttons and legend, and the detail card of a hunk.

use crate::zoom::{self, zpx};
use gitpoulpi_i18n::msg;
use std::sync::Arc;

use gitpoulpi_app::compare::relative_age;
use gitpoulpi_app::palette::vocab::blame::BlameOp;
use gitpoulpi_core::domain::short;
use gitpoulpi_i18n::msg::{blame_view as bv, file_view as fv};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, relative, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity,
};

use super::blame::{BlameState, Hunk};
use super::insight::{InsightPanel, Mode};
use super::look::{code_text, heat_color, line_h, text_px};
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
    pub(super) dates: gitpoulpi_app::dates::DateSettings,
    pub(super) avatars: Option<super::avatars::Avatars>,
    pub(super) hover_hunk: Option<usize>,
    pub(super) selected_hunk: Option<usize>,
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
            .w(px(self.cw * (self.digits as f32 + 1.0) + zoom::scale(6.0)))
            .pr(zpx(6.0))
            .text_right()
            .text_color(skin.muted)
            .child(format!("{}", ix + 1));
        let code = div()
            .debug_selector(|| format!("blame-code-{ix}"))
            .flex_1()
            .min_w_0()
            .pl(zpx(6.0))
            // A gap before the annotation column and an ellipsis where the line is cut: the code never
            // runs into, or under, the annotation next to it.
            .pr(zpx(8.0))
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
        let row = h_flex()
            .id(("frow", ix))
            .w_full()
            .h(px(line_h()))
            .items_center()
            .font_family(fonts::MONO_FAMILY)
            .text_size(px(text_px()))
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
        let row = match self.blame.as_ref() {
            None => row.child(number).child(code),
            Some(b) => {
                let hi = b.hunk_index(ix);
                let hunk = hi.and_then(|h| b.hunks.get(h));
                let (heat, bar) = match hunk {
                    Some(h) if h.uncommitted => {
                        (skin.warning.opacity(0.55), skin.warning.opacity(0.55))
                    }
                    Some(h) => (heat_color(h.heat), h.color),
                    None => (skin.muted, skin.muted),
                };
                let strip = |color: gpui_kit::Hsla, w: f32, what: &'static str| {
                    div()
                        .debug_selector(move || format!("blame-{what}-{ix}"))
                        .flex_none()
                        .w(px(w))
                        .h_full()
                        .bg(color)
                };
                // The border of the annotation column: a wider grip around its 1 px line, dragged to
                // size the column (the terminal UI's handle).
                let line_color = skin.border;
                let me = self.me.clone();
                let handle = div()
                    .debug_selector(move || format!("blame-handle-{ix}"))
                    .id(("blame-handle", ix))
                    .flex_none()
                    .w(zpx(5.0))
                    .h_full()
                    .flex()
                    .justify_center()
                    .cursor_col_resize()
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        cx.stop_propagation();
                        let _ = me.update(cx, |p, cx| p.begin_handle_drag(cx));
                    })
                    .child(div().w(zpx(1.0)).h_full().bg(line_color));
                let ann = self.annotation(ix, hi, hunk, b);
                if self.ann_left {
                    row.child(ann)
                        .child(strip(bar, 3.0, "bar"))
                        .child(strip(heat, 3.0, "heat"))
                        .child(handle)
                        .child(number)
                        .child(code)
                } else {
                    row.child(number)
                        .child(code)
                        .child(handle)
                        .child(strip(heat, 3.0, "heat"))
                        .child(strip(bar, 3.0, "bar"))
                        .child(ann)
                }
            }
        };
        let rendered = row.into_any_element();
        if let Some(a) = &self.avatars {
            a.flush(cx);
        }
        rendered
    }

    /// The annotation cell, as the terminal UI lays it out per hunk: the first row has the author (with
    /// the avatar) and the age at the right edge, the second the summary, the third the short id and the
    /// date, and a thin rule closes the hunk. A one-line hunk, or a narrow column, has one compact line:
    /// author, age and summary.
    fn annotation(
        &self,
        ix: usize,
        hi: Option<usize>,
        hunk: Option<&Hunk>,
        b: &BlameState,
    ) -> AnyElement {
        let skin = &self.skin;
        let (down, menu, enter, leave) = (
            self.me.clone(),
            self.me.clone(),
            self.me.clone(),
            self.me.clone(),
        );
        let tinted = hi.is_some() && (hi == self.hover_hunk || hi == self.selected_hunk);
        let closes =
            hunk.is_some_and(|h| ix + 1 == h.end) && hi.is_some_and(|h| h + 1 < b.hunks.len());
        let mut cell = div()
            .id(("ann", ix))
            .debug_selector(|| format!("blame-ann-{ix}"))
            .flex_none()
            .w(px(self.ann_px))
            .h_full()
            .px(zpx(6.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_color(skin.muted)
            .cursor_pointer()
            .when(tinted && ix != self.cursor, |d| d.bg(skin.hover))
            .when(closes, |d| d.border_b_1().border_color(skin.border))
            .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                let double = ev.click_count >= 2;
                let _ = down.update(cx, |p, cx| {
                    p.select(ix, cx);
                    if double {
                        // The terminal UI's Enter on a hunk: the commit in the Log.
                        p.run_blame(BlameOp::ShowInLog, window, cx);
                    } else {
                        p.card = true;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Right, move |ev, window, cx| {
                let at = ev.position;
                let _ = menu.update(cx, |p, cx| p.open_menu(ix, at, window, cx));
            })
            .on_mouse_move(move |_, _, cx| {
                let _ = enter.update(cx, |p, cx| p.hover_ann(ix, cx));
            })
            .on_hover(move |over, _, cx| {
                if !*over {
                    let _ = leave.update(cx, |p, cx| p.leave_ann(ix, cx));
                }
            });
        let (Some(hunk), Some(line)) = (hunk, b.lines.get(ix)) else {
            return cell.into_any_element();
        };
        let (n, k) = (hunk.end - hunk.start, ix - hunk.start);
        let strong = |t: String| {
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(skin.text)
                .child(t)
        };
        if hunk.uncommitted {
            if k == 0 {
                cell = cell.child(
                    div()
                        .italic()
                        .child(msg::wip::NOT_COMMITTED.get().to_string()),
                );
            }
            return cell.into_any_element();
        }
        let age = relative_age(self.now, line.timestamp);
        let face = |ix: usize| {
            self.avatars.as_ref().map(|a| {
                a.draw(
                    &line.author_name,
                    &line.author_email,
                    &line.commit.to_hex(),
                    ix,
                    14.0,
                    skin,
                )
            })
        };
        let full = n >= 2 && self.ann_px >= FULL_ANN_COLS * self.cw;
        if k == 0 && full {
            cell = cell.child(
                h_flex()
                    .debug_selector(move || format!("blame-ann-text-{ix}"))
                    .h_full()
                    .gap(zpx(6.0))
                    .items_center()
                    .children(face(ix))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(strong(line.author_name.clone())),
                    )
                    .child(div().flex_none().child(age)),
            );
        } else if k == 0 {
            cell = cell.child(
                h_flex()
                    .debug_selector(move || format!("blame-ann-text-{ix}"))
                    .h_full()
                    .gap(zpx(6.0))
                    .items_center()
                    .children(face(ix))
                    .child(
                        strong(line.author_name.clone())
                            .flex_none()
                            .max_w(relative(0.5)),
                    )
                    .child(div().flex_none().child(age))
                    .child(div().truncate().child(line.summary.clone())),
            );
        } else if k == 1 && full {
            cell = cell.child(
                div()
                    .debug_selector(move || format!("blame-ann-text-{ix}"))
                    .truncate()
                    .text_color(skin.text)
                    .child(line.summary.clone()),
            );
        } else if k == 2 && full {
            cell = cell.child(
                div()
                    .debug_selector(move || format!("blame-ann-text-{ix}"))
                    .truncate()
                    .child(format!(
                        "{}  {}",
                        short(line.commit),
                        self.dates.format_short(line.timestamp)
                    )),
            );
        }
        cell.into_any_element()
    }
}

/// The annotation switches to its compact one-line form below this many columns (the terminal UI's).
const FULL_ANN_COLS: f32 = 30.0;

pub(super) fn notice(skin: &Skin, text: String) -> AnyElement {
    div()
        .flex_1()
        .p(zpx(12.0))
        .text_color(skin.muted)
        .child(SharedString::from(text))
        .into_any_element()
}

impl InsightPanel {
    pub(super) fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let blame = self.mode == Mode::Blame;
        if !self.embedded {
            // As the terminal UI's border title: `File View - path @ rev`, a Blame's age ramp, and the
            // close cross. The view tabs, the column selector and Edit are on the bar over the view
            // (`app/workspace/view_bar.rs`); the Blame's other actions are its keys and its menu.
            return h_flex()
                .debug_selector(|| "insight-title".to_string())
                .flex_none()
                .min_h(zpx(26.0))
                .px(zpx(8.0))
                .gap(zpx(8.0))
                .items_center()
                .border_b_1()
                .border_color(skin.border)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate()
                        .min_w_0()
                        .child(self.title()),
                )
                .when(blame, |d| d.child(legend(skin)))
                .child(div().flex_1())
                .child(
                    div()
                        .id("insight-close")
                        .debug_selector(|| "insight-close".to_string())
                        .p(zpx(4.0))
                        .rounded(zpx(3.0))
                        .cursor_pointer()
                        .text_color(skin.muted)
                        .hover({
                            let hover = skin.hover;
                            move |d| d.bg(hover)
                        })
                        .child("\u{2715}")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ViewEvent::Close))),
                )
                .into_any_element();
        }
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
            .min_h(zpx(30.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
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
            .into_any_element()
    }

    /// The detail card of the cursor line's hunk, when it is pinned.
    pub(super) fn card_view(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let b = self.blame()?;
        let hunk = b.hunks.get(self.card_hunk()?)?;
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
                .top(zpx(6.0))
                .right(zpx(16.0))
                .w(zpx(340.0))
                .p(zpx(8.0))
                .gap(zpx(4.0))
                .rounded(zpx(4.0))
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
                                .px(zpx(4.0))
                                .child("\u{d7}")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.card = false;
                                    cx.notify();
                                })),
                        ),
                )
                .children(when.map(|w| div().text_xs().text_color(skin.muted).child(w)))
                .child(div().child(line.summary.clone()))
                .child(h_flex().flex_wrap().gap(zpx(4.0)).children(buttons))
                .into_any_element(),
        )
    }
}

/// The title's legend: the age heat ramp, old to new.
fn legend(skin: &Skin) -> impl IntoElement {
    h_flex()
        .gap(zpx(4.0))
        .items_center()
        .text_xs()
        .text_color(skin.muted)
        .child(bv::LEGEND_OLD.get())
        .children((0..5).map(|i| div().w(zpx(8.0)).h(zpx(8.0)).bg(heat_color(i as f32 / 4.0))))
        .child(bv::LEGEND_NEW.get())
}
