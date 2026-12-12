//! Painting the File View and Blame: the rows (line numbers, syntax colours, the annotation column and heat
//! strip), the header with its buttons and legend, and the detail card of a hunk.

use crate::zoom::{self, zpx};
use gitpoulpi_i18n::msg;
use std::sync::Arc;

use gitpoulpi_app::compare::relative_age;
use gitpoulpi_app::palette::vocab::blame::BlameOp;
use gitpoulpi_core::domain::short;
use gitpoulpi_i18n::msg::blame_view as bv;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, relative, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window,
};

use super::blame::{BlameState, Hunk};
use super::insight::{InsightPanel, Mode};
use super::look::{code_text, heat_color, line_h, text_px};
use super::ViewEvent;
use crate::panels::diff::syntax::Syntax;
use crate::panels::editor::view::bar_button;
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
    /// The border of the annotation column is under the pointer or held.
    pub(super) handle_lit: bool,
    /// The text selection, painted under the code.
    pub(super) text_sel: Option<crate::panels::diff::TextSel>,
    pub(super) painted: super::insight_select::Painted,
    /// How far the code is scrolled sideways, in pixels (`InsightPanel::hscroll`).
    pub(super) h_off: f32,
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
        let lit = self
            .text_sel
            .filter(|s| !s.is_empty())
            .and_then(|s| s.byte_range_in_row(ix, text))
            .map(|r| (r, skin.text_selection));
        if lit.is_some() {
            crate::util::select_text::note_lit("file-view", skin.text_selection);
        }
        let styled = code_text(text, runs.as_deref(), skin.bg, skin.text, lit);
        let (shown, painted) = (styled.layout().clone(), self.painted.clone());
        let shown_layout = shown.clone();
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
                    // Scrolled sideways: the text starts left of the cell, which clips it. The box takes the
                    // whole line then, so it is not cut with an ellipsis to the cell's width before it moves
                    // (the moved text was blank on Windows past the first notch).
                    .when(self.h_off > 0.0, |d| {
                        d.flex_none()
                            .w(px((text.chars().count() as f32 + 1.0) * self.cw))
                            .ml(px(-self.h_off))
                    })
                    .child(styled)
                    // Where the row's code was laid out, once it is (a test's mouse aims with it).
                    .child(
                        gpui_kit::canvas(
                            |_, _, _| {},
                            move |_, _, _, _| {
                                painted.borrow_mut().insert(ix, shown.clone());
                            },
                        )
                        .absolute()
                        .size_0(),
                    ),
            );
        let layout = shown_layout;
        let line = text.to_string();
        let cols = move |x: gpui_kit::Pixels| super::insight_select::cols_at(&layout, &line, x);
        let (cols_down, cols_drag) = (cols.clone(), cols);
        let (drag, up) = (self.me.clone(), self.me.clone());
        let me = self.me.clone();
        let row = h_flex()
            .id(("frow", ix))
            .w_full()
            .h(px(line_h()))
            .items_center()
            .font_family(crate::fonts::code_family())
            .font_weight(crate::fonts::code_weight())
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
            // The press picks the row, as the terminal UI's does, and starts a text selection: a drag sweeps
            // the code (from the gutter: whole lines), a double click takes the word under the pointer. The
            // release is no click of its own, so a drag never acts like one.
            .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                let (col, under) = cols_down(ev.position.x);
                let double = ev.click_count >= 2;
                let _ = me.update(cx, |p, cx| {
                    p.select(ix, cx);
                    p.focus.focus(window, cx);
                    p.press_text(ix, col, under, double, cx);
                });
            })
            .on_mouse_move(move |ev, _, cx| {
                if ev.dragging() {
                    let (col, under) = cols_drag(ev.position.x);
                    let _ = drag.update(cx, |p, cx| p.drag_text(ix, col, under, cx));
                }
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                let _ = up.update(cx, |p, cx| p.release_text(cx));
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
                // The line is one splitter made of a piece per row: the pointer on any piece lights
                // them all.
                let me = self.me.clone();
                let hover_me = self.me.clone();
                let handle = crate::util::splitter::grip(
                    format!("blame-handle-{ix}"),
                    crate::util::splitter::Line::Vertical,
                    self.handle_lit,
                    Some(skin.border),
                    skin,
                )
                .on_hover(move |on, _, cx| {
                    let on = *on;
                    let _ = hover_me.update(cx, |p, cx| {
                        if p.handle_hot != on {
                            p.handle_hot = on;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = me.update(cx, |p, cx| p.begin_handle_drag(cx));
                });
                // Too narrow a pane for the annotation: only the code and the two strips, as the terminal
                // UI's layout leaves them (`effective_ann` gave 0, and no border to drag either).
                if self.ann_px <= 0.0 {
                    let r = if self.ann_left {
                        row.child(strip(bar, 3.0, "bar"))
                            .child(strip(heat, 3.0, "heat"))
                            .child(number)
                            .child(code)
                    } else {
                        row.child(number)
                            .child(code)
                            .child(strip(heat, 3.0, "heat"))
                            .child(strip(bar, 3.0, "bar"))
                    };
                    return r.into_any_element();
                }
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
                .font_weight(FontWeight::BOLD)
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
                        // The full date and time, as the terminal UI's `format_date_time`.
                        self.dates.format_time(line.timestamp)
                    )),
            );
        }
        cell.into_any_element()
    }
}

/// The characters of the File View / Blame title that always stay on its row (then an ellipsis).
const TITLE_MIN_CHARS: usize = 18;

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
    pub(super) fn header(
        &self,
        skin: &Skin,
        cw: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let blame = self.mode == Mode::Blame;
        // As the terminal UI's border title, in the File History's right half too (`file_panel`'s
        // `render_file_panel_in` draws it there as well): `File View - path @ rev`, a Blame's age ramp and
        // its Enter hint, and the close cross. The view tabs, the column selector and Edit are on the bar
        // over the view (`app/workspace/view_bar.rs`); the Blame's other actions are its keys and its menu.
        // One row where nothing is drawn over anything: the title first (it alone shrinks, cut at the end
        // with an ellipsis so the path's start stays, as the terminal UI's clipped border title), then the
        // legend and the hint at the right. The legend is left out when the title does not leave room for
        // it, as in the terminal UI (`file_panel`: the body wider than title + legend + 3 + 12 cells); it
        // only explains the heat colours. The hint goes only when even the title's start would not fit
        // beside it: Enter still goes to the commit, as does Show in Log in the menu and the card. The title
        // never goes.
        let title = self.title();
        let hint = gitpoulpi_i18n::msg::file_panel::GOTO_COMMIT.get().trim();
        let (title_min, show_hint, show_legend) = {
            let rem = window.rem_size();
            let size = window.text_style().font_size.to_pixels(rem);
            let xs = gpui_kit::rems(0.75).to_pixels(rem);
            let w = |t: &str, at| crate::panels::log::cell_text::shaped(window, cx, t, at, false);
            let full = w(&title, size);
            // `Blame - crates/gi...`: enough of the title to name the view and the path's start.
            let start: String = title.chars().take(TITLE_MIN_CHARS).collect();
            let title_min = full.min(w(&format!("{start}\u{2026}"), size));
            let width = self.body_area.get().size.width.as_f32();
            // The row's padding, the cross and the gaps between the parts.
            let chrome = zoom::scale(16.0 + 4.0 * 8.0 + 24.0);
            let hint_w = w(hint, size);
            // Before the first layout the width is unknown: the hint is drawn.
            let show_hint = blame && (width <= 0.0 || width >= title_min + hint_w + chrome);
            let legend = w(bv::LEGEND_OLD.get(), xs)
                + w(bv::LEGEND_NEW.get(), xs)
                + zoom::scale(5.0 * 8.0 + 6.0 * 4.0);
            let show_legend = show_hint && width > full + hint_w + legend + chrome + 15.0 * cw;
            (title_min, show_hint, show_legend)
        };
        h_flex()
            .debug_selector(|| "insight-title".to_string())
            .flex_none()
            .min_h(zpx(26.0))
            .px(zpx(8.0))
            .gap(zpx(8.0))
            .items_center()
            .overflow_hidden()
            .border_b_1()
            .border_color(skin.border)
            // The terminal UI's border title: plain, in the focused border's colour.
            .child(
                crate::weight::set(div(), "insight-title-text", false)
                    .text_color(crate::weight::note_color(
                        "insight-title-text",
                        skin.border_focused,
                    ))
                    .flex_initial()
                    .truncate()
                    .min_w(px(title_min))
                    .child(title),
            )
            .child(div().flex_1())
            .when(show_legend, |d| {
                d.child(
                    div()
                        .debug_selector(|| "insight-legend".to_string())
                        .flex_none()
                        .child(legend(skin)),
                )
            })
            // The terminal UI's title: Blame names its Enter key (`file_panel::goto_commit`).
            .when(show_hint, |d| {
                d.child(
                    div()
                        .debug_selector(|| "insight-hint".to_string())
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(skin.border_focused)
                        .child(hint),
                )
            })
            .child(
                crate::panels::editor::view::close_cross("insight-close", skin)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ViewEvent::Close))),
            )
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
                                .font_weight(FontWeight::BOLD)
                                .text_color(hunk.color)
                                .child(head),
                        )
                        .child(
                            div()
                                .id("card-close")
                                .cursor_pointer()
                                .hover(|d| d.bg(skin.hover))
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
