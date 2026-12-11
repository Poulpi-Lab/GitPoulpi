//! The A / B (/ Base) panes of the merge view: the aligned rows of the shared core model (each side's real
//! file, git's merge as the common frame, every conflict opened into a block as tall as its tallest side)
//! with a header row before each conflict, painted as one virtualised list so the panes scroll together.
//!
//! A conflict line of A or B has a gutter mark (`+` off, check on) that picks or drops the line; the
//! header row is the top of each side's frame with its chunk box, the terminal UI's `[ ] Conflict N`; the
//! take actions are the conflict's menu (right click) and keys. Syntax colours come from the lazily computed
//! streams of `panels::diff::syntax` (one per side), so a big file paints only what is in view.

use crate::zoom::zpx;
use std::sync::Arc;

use gitpoulpi_app::merge_view::model::{ChunkPick, MergeModel};
use gitpoulpi_app::palette::vocab::merge_view::MergeCmd;
use gitpoulpi_core::domain::{
    side_changes, AlignedRows, ConflictSide, LineChange, MergeDocument, SideChanges,
};
use gitpoulpi_i18n::msg::{merge as tr, merge_view as mv};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, relative, AnyElement, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, WeakEntity,
};

use super::MergePanel;
use crate::panels::diff::syntax::{apply_runs, Syntax};
use crate::panels::editor::surface::{line_h, text_px};
use crate::theme::Skin;

/// The slot of a side in the core's `[base, ours, theirs]` arrays.
pub fn slot(side: ConflictSide) -> usize {
    match side {
        ConflictSide::Base => 0,
        ConflictSide::Ours => 1,
        ConflictSide::Theirs => 2,
    }
}

/// One display row of the panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopRow {
    /// The header of conflict `c`.
    Header(usize),
    /// Aligned row `row`; `k` is its position inside its conflict's block (for picking a line).
    Line { row: usize, k: Option<usize> },
}

/// The display rows and where each conflict's header is.
#[derive(Debug, Default)]
pub struct TopRows {
    pub rows: Vec<TopRow>,
    pub header_at: Vec<usize>,
}

pub fn build(aligned: &AlignedRows) -> TopRows {
    let mut out = TopRows::default();
    let mut prev: Option<usize> = None;
    let mut k = 0usize;
    for (i, row) in aligned.rows.iter().enumerate() {
        match row.conflict {
            Some(c) => {
                if prev != Some(c) {
                    out.header_at.push(out.rows.len());
                    out.rows.push(TopRow::Header(c));
                    k = 0;
                }
                out.rows.push(TopRow::Line { row: i, k: Some(k) });
                k += 1;
            }
            None => out.rows.push(TopRow::Line { row: i, k: None }),
        }
        prev = row.conflict;
    }
    out
}

/// What one conflict looks like right now: the part of the model the rows read.
#[derive(Clone, Debug)]
pub struct CView {
    /// By slot.
    pub chunk: [ChunkPick; 3],
    pub badge: [Option<usize>; 3],
    pub picked: [Vec<bool>; 3],
}

pub fn snapshot(model: &MergeModel) -> Vec<CView> {
    (0..model.conflict_count())
        .map(|c| {
            let mut v = CView {
                chunk: [ChunkPick::None; 3],
                badge: [None; 3],
                picked: [Vec::new(), Vec::new(), Vec::new()],
            };
            for side in [ConflictSide::Base, ConflictSide::Ours, ConflictSide::Theirs] {
                let s = slot(side);
                v.chunk[s] = model.chunk_pick(c, side);
                v.badge[s] = model.order_badge(c, side);
                v.picked[s] = (0..model.block(c, side).len())
                    .map(|l| model.line_picked(c, side, l))
                    .collect();
            }
            v
        })
        .collect()
}

/// The colour of a side's panes.
pub fn side_color(side: ConflictSide, skin: &Skin) -> Hsla {
    match side {
        ConflictSide::Ours => skin.merge_ours,
        ConflictSide::Theirs => skin.merge_theirs,
        ConflictSide::Base => skin.merge_base,
    }
}

/// Each side's lines against the merge base, by slot (Base's own slot stays `None`).
pub type SideDiffs = [Option<SideChanges>; 3];

/// Diffs A and B against the base; both `None` without a base.
pub fn side_diffs(merge: &MergeDocument) -> SideDiffs {
    let sides = merge.side_lines();
    let mut out: SideDiffs = Default::default();
    if let Some(base) = sides[0] {
        for s in 1..3 {
            out[s] = sides[s].map(|lines| side_changes(base, lines));
        }
    }
    out
}

/// What the row closure of the list needs; owned so the closure outlives `render`.
pub struct TopPaint {
    pub merge: Arc<MergeDocument>,
    pub aligned: Arc<AlignedRows>,
    pub top: Arc<TopRows>,
    pub syn: Arc<[Option<Arc<Syntax>>; 3]>,
    pub conflicts: Vec<CView>,
    pub current: usize,
    pub cursor: usize,
    pub focused_side: Option<ConflictSide>,
    pub sides: Vec<ConflictSide>,
    pub weights: [f32; 3],
    /// The sides against the base while `Full file` is on.
    pub diffs: Option<Arc<SideDiffs>>,
    pub skin: Skin,
    pub cw: f32,
    pub editable: bool,
    pub hscroll: usize,
    pub me: WeakEntity<MergePanel>,
}

impl TopPaint {
    /// The text of `side` on aligned row `row`, with its syntax colours.
    fn code(&self, side: ConflictSide, line: usize, bg: Hsla) -> StyledText {
        let s = slot(side);
        let text = self.merge.side_lines()[s]
            .and_then(|l| l.get(line))
            .cloned()
            .unwrap_or_default();
        let runs = self.syn[s].as_ref().and_then(|syn| syn.runs(0, line));
        let span = gitpoulpi_app::diff::StyledSpan::new(
            text.clone(),
            gitpoulpi_app::diff::DiffRole::Context,
        );
        let spans = match runs {
            Some(runs) => apply_runs(&[span], &runs),
            None => vec![span],
        };
        let mut shown = String::new();
        let mut hl: Vec<(std::ops::Range<usize>, gpui_kit::HighlightStyle)> = Vec::new();
        for sp in &spans {
            if sp.text.is_empty() {
                continue;
            }
            let from = shown.len();
            shown.push_str(&sp.text.replace('\t', "    "));
            let fg = match &sp.syntax {
                Some(st) => crate::theme::syntax::readable(st, bg, self.skin.text),
                None => self.skin.text,
            };
            hl.push((
                from..shown.len(),
                gpui_kit::HighlightStyle {
                    color: Some(fg),
                    font_weight: sp
                        .syntax
                        .as_ref()
                        .is_some_and(|s| s.bold)
                        .then_some(gpui_kit::FontWeight::BOLD),
                    font_style: sp
                        .syntax
                        .as_ref()
                        .is_some_and(|s| s.italic)
                        .then_some(gpui_kit::FontStyle::Italic),
                    ..gpui_kit::HighlightStyle::default()
                },
            ));
        }
        if self.hscroll > 0 {
            let cut = shown
                .char_indices()
                .nth(self.hscroll)
                .map_or(shown.len(), |(i, _)| i);
            shown.drain(..cut);
            hl = hl
                .into_iter()
                .filter(|(r, _)| r.end > cut)
                .map(|(r, st)| (r.start.saturating_sub(cut)..r.end - cut, st))
                .collect();
        }
        if shown.is_empty() {
            shown.push(' ');
        }
        StyledText::new(SharedString::from(shown)).with_highlights(hl)
    }

    /// Some side went without its syntax colours this frame.
    pub fn wants_repaint(&self) -> bool {
        self.syn.iter().flatten().any(|s| s.request_repaint())
    }

    /// Asks the panel to paint again once the frame is done.
    pub fn schedule_repaint(&self, cx: &mut gpui_kit::App) {
        let me = self.me.clone();
        let syn = self.syn.clone();
        cx.defer(move |cx| {
            for s in syn.iter().flatten() {
                s.repaint_done();
            }
            let _ = me.update(cx, |_, cx| cx.notify());
        });
    }

    fn frac(&self, side: ConflictSide) -> f32 {
        let total: f32 = self.sides.iter().map(|s| self.weights[slot(*s)]).sum();
        self.weights[slot(side)] / total.max(0.001)
    }

    pub fn row(&self, ix: usize) -> AnyElement {
        match self.top.rows.get(ix).copied() {
            Some(TopRow::Header(c)) => self.header(ix, c),
            Some(TopRow::Line { row, k }) => self.line(ix, row, k),
            None => div().into_any_element(),
        }
    }

    fn line(&self, ix: usize, row: usize, k: Option<usize>) -> AnyElement {
        let skin = &self.skin;
        let ar = &self.aligned.rows[row];
        let conflict = ar.conflict;
        let current = conflict == Some(self.current);
        let cols = self.sides.iter().map(|&side| {
            let s = slot(side);
            let line = ar.lines[s];
            let picked = conflict
                .zip(k)
                .and_then(|(c, k)| {
                    self.conflicts
                        .get(c)
                        .and_then(|v| v.picked[s].get(k).copied())
                })
                .unwrap_or(false);
            let in_block = conflict.is_some() && line.is_some();
            let tint = side_color(side, skin);
            // Full file: the side's line against the merge base, in the diff's colours (the terminal UI's
            // `line_marker`): an added or changed line wears `+` on the diff's added background, a line
            // with base lines removed just before it `-`.
            let (diff_mark, removed_here) = match (self.diffs.as_deref(), line) {
                (Some(d), Some(i)) => match d[s].as_ref() {
                    Some(ch) => (
                        ch.lines.get(i).is_some_and(|c| *c != LineChange::Same),
                        ch.removed_before.get(i).copied().unwrap_or(false),
                    ),
                    None => (false, false),
                },
                _ => (false, false),
            };
            let bg = if in_block && picked {
                Some(tint.opacity(0.30))
            } else if diff_mark {
                Some(skin.diff.add_bg)
            } else if in_block {
                Some(tint.opacity(0.10))
            } else {
                None
            };
            let margin = if diff_mark {
                Some(("+", skin.diff.add_fg))
            } else if removed_here {
                Some(("-", skin.diff.del_fg))
            } else {
                None
            };
            let backdrop = bg.map_or(skin.bg, |b| {
                // Syntax colours are checked against the pane colour the tint sits on.
                let _ = b;
                skin.bg
            });
            let mark = match (in_block, picked, side) {
                (true, true, _) => "\u{2713}",
                (true, false, ConflictSide::Base) => " ",
                (true, false, _) => "+",
                _ => " ",
            };
            let number = line.map(|l| (l + 1).to_string()).unwrap_or_default();
            let me = self.me.clone();
            let toggle = conflict
                .zip(k)
                .filter(|_| in_block && side != ConflictSide::Base);
            let gutter = div()
                .id(("mline", ix * 4 + s))
                .flex_none()
                .w(px(self.cw * 7.0))
                .flex()
                .justify_end()
                .gap(px(self.cw))
                .text_color(skin.muted)
                .when_some(toggle, |d, (c, k)| {
                    d.debug_selector(move || format!("mgutter-{c}-{s}-{k}"))
                })
                .when(toggle.is_some(), |d| {
                    d.cursor_pointer().on_click(move |_, _, cx| {
                        if let Some((c, k)) = toggle {
                            let _ = me.update(cx, |p, cx| p.toggle_line_at(c, side, k, cx));
                        }
                    })
                })
                .when_some(margin, |d, (m, color)| {
                    d.child(
                        div()
                            .debug_selector(move || format!("mmargin-{s}-{ix}"))
                            .text_color(color)
                            .child(m),
                    )
                })
                .child(number)
                .child(mark);
            let cursor_here = current && self.focused_side == Some(side) && k == Some(self.cursor);
            let menu_me = self.me.clone();
            div()
                .when_some(conflict, |d, c| {
                    d.on_mouse_down(gpui_kit::MouseButton::Right, move |ev, window, cx| {
                        let _ = menu_me
                            .update(cx, |p, cx| p.open_chunk_menu(c, ev.position, window, cx));
                    })
                })
                .flex()
                .h(px(line_h()))
                .min_w_0()
                .overflow_hidden()
                .w(relative(self.frac(side)))
                .when_some(bg, |d, b| d.bg(b))
                .when(cursor_here, |d| d.border_l_2().border_color(skin.accent))
                .child(gutter)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_nowrap()
                        .when_some(line, |d, l| d.child(self.code(side, l, backdrop))),
                )
        });
        h_flex()
            .w_full()
            .font_family(crate::fonts::code_family())
            .font_weight(crate::fonts::code_weight())
            .text_size(px(text_px()))
            .line_height(px(line_h()))
            .children(cols)
            .into_any_element()
    }

    /// The header of conflict `c`, the terminal UI's: on each side the top of the conflict's frame,
    /// `[ ] Conflict N` (A and B's box picks or drops the whole side, Base has none) and the rule. The take
    /// actions are the conflict's menu (right click) and keys, as in the terminal UI.
    fn header(&self, ix: usize, c: usize) -> AnyElement {
        let skin = &self.skin;
        let view = self.conflicts.get(c);
        let current = c == self.current;
        let title = tr::conflict_n(c as u64 + 1);
        let cells = self.sides.iter().map(|&side| {
            let color = if current {
                side_color(side, skin)
            } else {
                skin.text
            };
            let pick = view.map_or(ChunkPick::None, |v| v.chunk[slot(side)]);
            let mark = match pick {
                ChunkPick::All => "[x]",
                ChunkPick::Some => "[~]",
                ChunkPick::None => "[ ]",
            };
            let cmd = match side {
                ConflictSide::Ours => Some((MergeCmd::ChunkA, "chunk-a")),
                ConflictSide::Theirs => Some((MergeCmd::ChunkB, "chunk-b")),
                ConflictSide::Base => None,
            };
            let me = self.me.clone();
            let s = slot(side);
            // Both sides taken: which comes first in the Output.
            let order = view.and_then(|v| v.badge[s]).map(|n| match n {
                1 => mv::ORD_1.get(),
                2 => mv::ORD_2.get(),
                _ => mv::ORD_3.get(),
            });
            let title = match order {
                Some(o) => format!("{title} \u{00b7} {o}"),
                None => title.clone(),
            };
            h_flex()
                .debug_selector(move || format!("mhead-{c}-{s}"))
                .w(relative(self.frac(side)))
                .min_w_0()
                .h_full()
                .px(zpx(6.0))
                .gap(zpx(6.0))
                .items_center()
                .overflow_hidden()
                .when_some(cmd, |d, (cmd, id)| {
                    d.child(
                        div()
                            .debug_selector(move || format!("{id}-{c}"))
                            .id((id, ix))
                            .flex_none()
                            .cursor_pointer()
                            .text_color(color)
                            .hover(|d| d.bg(skin.hover))
                            .child(mark)
                            .on_click(move |_, window, cx| {
                                let _ = me.update(cx, |p, cx| {
                                    p.model_go_to(c);
                                    p.run_cmd(cmd, window, cx)
                                });
                            }),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(color)
                        .when(current, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                        .child(title),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(zpx(8.0))
                        .h(px(1.0))
                        .bg(color.opacity(0.6)),
                )
        });
        let menu_me = self.me.clone();
        h_flex()
            .id(("mhead", ix))
            .debug_selector(move || format!("mhead-{c}"))
            .on_mouse_down(gpui_kit::MouseButton::Right, move |ev, window, cx| {
                let _ = menu_me.update(cx, |p, cx| p.open_chunk_menu(c, ev.position, window, cx));
            })
            .w_full()
            .h(px(line_h()))
            .font_family(crate::fonts::code_family())
            .font_weight(crate::fonts::code_weight())
            .text_size(px(text_px()))
            .line_height(px(line_h()))
            .children(cells)
            .when(!self.editable, |d| d.opacity(0.5))
            .into_any_element()
    }
}
