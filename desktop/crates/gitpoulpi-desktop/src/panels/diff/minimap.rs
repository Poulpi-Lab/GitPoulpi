//! The minimap: the terminal UI's own (`minimap.rs`), a shrunken picture of the whole diff beside the
//! scrollbar. One measurement ([`sample`]) turns the text into ink per pixel and the change each pixel row
//! carries; the picture is that ink on the theme's minimap ground, a changed row in its change's colour, the
//! pixel rows in view lifted. A click or a drag on it scrolls there, the clicked line in the middle of the
//! view. The setting is `ui.minimap`, shared with the terminal UI; the strip is `COLS` cells wide and is
//! left out when the body is narrower than `MIN_INNER_WIDTH + COLS + 2` cells.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use gitpoulpi_app::diff::{DiffRole, RowChange, StyledLine};
use gpui_kit::{
    canvas, div, fill, point, px, size, AnyElement, Bounds, Context, Hsla, InteractiveElement as _,
    IntoElement, ListOffset, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _,
    Pixels, Styled as _,
};

use super::rows::{Line, Rows};
use super::{line_h, DiffPane};
use crate::theme::Skin;
use crate::zoom::zpx;

/// Cells the strip is wide.
pub const COLS: usize = 10;
/// Narrower than this (inner width in cells), a minimap would starve the text.
pub const MIN_INNER_WIDTH: usize = 50;
/// Ink pixels per cell across and down.
const PX_PER_COL: usize = 8;
const PX_PER_ROW: usize = 16;
/// The tallest a line is drawn, in pixel rows.
const MAX_PX_PER_LINE: usize = 3;

/// Where the strip was painted, for mapping a pointer to a row.
pub(super) type Placed = Rc<Cell<Bounds<Pixels>>>;

/// The measurement the picture is drawn from, kept while the rows do not change.
pub(super) type Cache = RefCell<Option<(Arc<Rows>, usize, Rc<Density>)>>;

/// What a pixel row carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Add,
    Del,
    Modified,
}

/// What the picture is drawn from.
#[derive(Debug, Default)]
pub(super) struct Density {
    width: usize,
    height: usize,
    /// `width * height` ink amounts, 0 (blank) ..= 255.
    ink: Vec<u8>,
    /// Per pixel row, the change it carries.
    tint: Vec<Option<Mark>>,
    /// Pixel rows per line, and lines per pixel row (at most one is above 1).
    ppl: usize,
    lpp: usize,
}

/// `(pixel rows per line, lines per pixel row)`: a file with fewer lines than the strip has pixel rows is
/// stretched (up to three rows a line, so a short file is a small picture at the top), a longer one is
/// squeezed to fit the whole file.
pub(super) fn scale(total: usize, rows_px: usize) -> (usize, usize) {
    let px = rows_px.max(1);
    if total >= px {
        (1, total.div_ceil(px))
    } else {
        ((px / total.max(1)).clamp(1, MAX_PX_PER_LINE), 1)
    }
}

/// The document line under pixel row `py`.
pub(super) fn line_at(py: usize, total: usize, rows_px: usize) -> usize {
    if total == 0 {
        return 0;
    }
    let (ppl, lpp) = scale(total, rows_px);
    (py / ppl * lpp).min(total - 1)
}

/// The first line to show so a click on `line` puts it mid-view.
pub(super) fn top_for(line: usize, total: usize, viewport: usize) -> usize {
    line.saturating_sub(viewport / 2)
        .min(total.saturating_sub(viewport))
}

/// Whether a body of `body_cells` columns has room for the strip.
pub(super) fn fits(body_cells: f32) -> bool {
    body_cells >= (MIN_INNER_WIDTH + COLS + 2) as f32
}

/// The text of one half as the minimap sees it: without its line-number gutter.
fn text_of(line: &StyledLine) -> String {
    let skip = usize::from(
        line.spans
            .first()
            .is_some_and(|s| s.role == DiffRole::Gutter),
    );
    line.spans
        .iter()
        .skip(skip)
        .map(|s| s.text.as_str())
        .collect()
}

/// Measures the rows into `rows_px` pixel rows.
fn sample(rows: &Rows, rows_px: usize) -> Density {
    let total = rows.lines.len();
    let width = COLS * PX_PER_COL;
    let (ppl, lpp) = scale(total, rows_px);
    let mut d = Density {
        width,
        height: rows_px,
        ink: vec![0; width * rows_px],
        tint: vec![None; rows_px],
        ppl,
        lpp,
    };
    let mut hits = vec![0u32; width];
    for y in 0..rows_px {
        let first = y / ppl * lpp;
        if first >= total {
            break;
        }
        let last = (first + lpp).min(total);
        hits.iter_mut().for_each(|h| *h = 0);
        let mut tint: Option<Mark> = None;
        for i in first..last {
            let texts: Vec<String> = match &rows.lines[i] {
                Line::Full(l) => vec![text_of(l)],
                Line::Split(a, b) => [a, b].into_iter().flatten().map(text_of).collect(),
            };
            for text in texts {
                let mut col = 0usize;
                for ch in text.chars() {
                    if col >= width {
                        break;
                    }
                    let span = if ch == '\t' {
                        4
                    } else {
                        unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0)
                    };
                    if !ch.is_whitespace() {
                        for h in &mut hits[col..(col + span).min(width)] {
                            *h += 1;
                        }
                    }
                    col += span;
                }
            }
            let mark = match rows.meta.get(i).map_or(RowChange::None, |m| m.change) {
                RowChange::None => None,
                RowChange::Add => Some(Mark::Add),
                RowChange::Del => Some(Mark::Del),
                RowChange::Both => Some(Mark::Modified),
            };
            tint = match (tint, mark) {
                (Some(Mark::Add), Some(Mark::Del)) | (Some(Mark::Del), Some(Mark::Add)) => {
                    Some(Mark::Modified)
                }
                (t, None) => t,
                (None, m) => m,
                (Some(a), Some(b)) => Some(if a == Mark::Modified || b == Mark::Modified {
                    Mark::Modified
                } else {
                    a
                }),
            };
        }
        let n = (last - first) as u32;
        for (x, h) in hits.iter().enumerate() {
            d.ink[y * width + x] = (h * 255 / n).min(255) as u8;
        }
        d.tint[y] = tint;
    }
    d
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b): (gpui_kit::Rgba, gpui_kit::Rgba) = (a.into(), b.into());
    gpui_kit::Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
    .into()
}

/// The strip's width in pixels for cells `cw` wide.
pub(super) fn strip_width(cw: f32) -> f32 {
    COLS as f32 * cw
}

impl DiffPane {
    /// Whether the minimap is turned on (`ui.minimap`).
    pub fn minimap_on(cx: &gpui_kit::App) -> bool {
        crate::prefs::PrefsStore::get(cx).ui().minimap
    }

    /// Whether the strip is drawn now: on, and the body has room for it.
    pub(super) fn minimap_shown(&self, cx: &gpui_kit::App) -> bool {
        Self::minimap_on(cx) && self.minimap_has_room()
    }

    /// Whether the body (the text and the strip) is wide enough, measured as last painted; true before the
    /// first paint.
    fn minimap_has_room(&self) -> bool {
        let w = self.outer_bounds.get().size.width.as_f32();
        let cw = self.cell_w.get();
        w <= 0.0 || cw <= 0.0 || fits(w / cw)
    }

    /// The pixel rows the strip has at its painted height.
    fn minimap_rows_px(&self, height: f32) -> usize {
        ((height / line_h()).floor().max(1.0) as usize) * PX_PER_ROW
    }

    /// Scrolls the diff so the line the pointer is on (window y) is in the middle of the view.
    pub(super) fn minimap_to(&mut self, y: f32, cx: &mut Context<Self>) {
        let b = self.minimap_at.get();
        let total = self.rows.lines.len();
        if total == 0 {
            return;
        }
        let h = b.size.height.as_f32().max(1.0);
        let rows_px = self.minimap_rows_px(h);
        let at = ((y - b.origin.y.as_f32()) / h).clamp(0.0, 1.0);
        let line = line_at((at * rows_px as f32) as usize, total, rows_px);
        let viewport = (self.body_bounds.get().size.height.as_f32() / line_h()) as usize;
        self.list.scroll_to(ListOffset {
            item_ix: top_for(line, total, viewport.max(1)),
            offset_in_item: zpx(0.0),
        });
        cx.notify();
    }

    /// The strip: the picture of the rows, the view lifted.
    pub(super) fn minimap(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.rows.clone();
        let colors = skin.minimap;
        let border = skin.border;
        let top = self.list.logical_scroll_top().item_ix;
        let viewport = (self.body_bounds.get().size.height.as_f32() / line_h()).max(1.0) as usize;
        let placed = self.minimap_at.clone();
        let cache = self.minimap_cache.clone();
        let strip = canvas(
            move |bounds, _, _| placed.set(bounds),
            move |bounds, _, window, _| {
                let total = rows.lines.len();
                let (x0, y0) = (bounds.origin.x.as_f32(), bounds.origin.y.as_f32());
                let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
                window.paint_quad(fill(bounds, colors.bg));
                if total == 0 || h < 1.0 {
                    return;
                }
                let rows_px = (((h / line_h()).floor().max(1.0)) as usize) * PX_PER_ROW;
                let density = {
                    let mut slot = cache.borrow_mut();
                    match slot.as_ref() {
                        Some((r, n, d)) if Arc::ptr_eq(r, &rows) && *n == rows_px => d.clone(),
                        _ => {
                            let d = Rc::new(sample(&rows, rows_px));
                            *slot = Some((rows.clone(), rows_px, d.clone()));
                            d
                        }
                    }
                };
                let row_h = h / density.height as f32;
                let col_w = w / density.width as f32;
                // The pixel rows in view.
                let from = top * density.ppl / density.lpp;
                let to = ((top + viewport) * density.ppl).div_ceil(density.lpp);
                let view = from..to.min(density.height);
                if !view.is_empty() {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(x0), px(y0 + view.start as f32 * row_h)),
                            size(px(w), px(view.len() as f32 * row_h)),
                        ),
                        colors.view,
                    ));
                }
                for y in 0..density.height {
                    let ground = if view.contains(&y) {
                        colors.view
                    } else {
                        colors.bg
                    };
                    let ink = match density.tint[y] {
                        Some(Mark::Add) => colors.add,
                        Some(Mark::Del) => colors.del,
                        Some(Mark::Modified) => colors.modified,
                        None => colors.ink,
                    };
                    // Runs of columns inked about the same are one quad.
                    let level = |x: usize| {
                        let a = density.ink[y * density.width + x] as f32 / 255.0;
                        let a = (a * 1.6).min(1.0) * 0.9;
                        if a < 0.08 {
                            0
                        } else {
                            ((a / 0.3).ceil() as u8).min(3)
                        }
                    };
                    let mut x = 0;
                    while x < density.width {
                        let l = level(x);
                        let mut e = x + 1;
                        while e < density.width && level(e) == l {
                            e += 1;
                        }
                        if l > 0 {
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(px(x0 + x as f32 * col_w), px(y0 + y as f32 * row_h)),
                                    size(px((e - x) as f32 * col_w), px(row_h.max(1.0))),
                                ),
                                mix(ground, ink, f32::from(l) * 0.3),
                            ));
                        }
                        x = e;
                    }
                }
            },
        )
        .size_full();
        div()
            .id("diff-minimap")
            .debug_selector(|| "diff-minimap".to_string())
            .flex_none()
            .w(px(strip_width(self.cell_w.get().max(1.0))))
            .h_full()
            .border_l_1()
            .border_color(border)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    this.minimap_drag = true;
                    this.minimap_to(ev.position.y.as_f32(), cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.minimap_drag && ev.dragging() {
                    this.minimap_to(ev.position.y.as_f32(), cx);
                } else {
                    this.minimap_drag = false;
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.minimap_drag = false),
            )
            .child(strip)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_file_is_stretched_up_to_three_pixel_rows_a_line_and_a_long_one_squeezed() {
        assert_eq!(scale(10, 160), (3, 1));
        assert_eq!(scale(100, 160), (1, 1));
        assert_eq!(scale(160, 160), (1, 1));
        assert_eq!(scale(1600, 160), (1, 10));
    }

    #[test]
    fn a_click_puts_the_line_in_the_middle_of_the_view_inside_the_file() {
        assert_eq!(top_for(50, 100, 20), 40);
        assert_eq!(top_for(2, 100, 20), 0);
        assert_eq!(top_for(99, 100, 20), 80);
    }

    #[test]
    fn the_strip_is_left_out_of_a_narrow_body() {
        assert!(!fits(61.0));
        assert!(fits(62.0));
    }
}
