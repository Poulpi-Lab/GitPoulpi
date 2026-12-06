//! The blob diff drill-in of the Commits tab, as the terminal UI's (`rewrite_view/drill.rs`): Enter or a
//! double press on a row opens the files the content rules changed in that commit (left) and the diff of
//! the selected one (right), over the workbench, with its own cross. The diff is the daemon's
//! (`RewriteBlobDiff`); when a secret rule made the change the removed lines arrive already hidden, and a
//! run of them is one row that says so.
//!
//! Keys: Esc or Backspace close it; Tab goes between the files and the diff; Left goes to the files, Right
//! or Enter to the diff; Up / Down pick a file, or scroll the diff when it has the keys; PageUp / PageDown /
//! Home / End scroll the diff. A press outside the panel closes it.

use gitpoulpi_core::domain::rewrite::{
    BlobChange, BlobChangeKind, BlobLineKind, CommitChange, PathChange, REDACTED_LINE,
};
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_ipc::rewrite::BlobDiffArgs;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use super::RewriteView;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The height of one diff line.
const LINE_H: f32 = 18.0;

/// What the right half shows.
pub enum DrillDiff {
    Loading,
    Ready(Box<BlobChange>),
    Failed(String),
}

/// The open drill-in: one commit's changed files and the diff of one.
pub struct Drill {
    pub commit: CommitChange,
    pub cursor: usize,
    /// The keys drive the diff (scroll) instead of the file list.
    pub in_diff: bool,
    pub diff: DrillDiff,
    /// The answer on its way: for which file, and its generation.
    pending: Option<(usize, u64)>,
    generation: u64,
    scroll: gpui_kit::ScrollHandle,
}

/// One line of the rendered diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLine {
    Header(String),
    Note(String),
    Hunk(String),
    Context(String),
    Removed(String),
    Added(String),
    /// Removed lines the daemon hid because they held a secret.
    Hidden(String),
}

impl DiffLine {
    pub fn text(&self) -> &str {
        match self {
            DiffLine::Header(s)
            | DiffLine::Note(s)
            | DiffLine::Hunk(s)
            | DiffLine::Context(s)
            | DiffLine::Removed(s)
            | DiffLine::Added(s)
            | DiffLine::Hidden(s) => s,
        }
    }
}

/// The path a [`PathChange`] row is about (the new path of a rename).
pub fn path_of(change: &PathChange) -> &str {
    match change {
        PathChange::Removed { path }
        | PathChange::Modified { path }
        | PathChange::LfsImported { path }
        | PathChange::LfsExported { path } => path,
        PathChange::Renamed { to, .. } => to,
    }
}

/// The diff as lines: the file's fate and sizes, then the hunks (the terminal UI's `diff_lines`).
pub fn diff_lines(change: &BlobChange) -> Vec<DiffLine> {
    use gitpoulpi_app::rewrite_rules::form::format_size;
    let mut out = vec![DiffLine::Header(match change.kind {
        BlobChangeKind::Modified => t::path_modified(&change.path),
        BlobChangeKind::Removed => t::path_removed(&change.path),
        BlobChangeKind::Unchanged => t::diff_unchanged(&change.path),
    })];
    out.push(DiffLine::Note(t::diff_sizes(
        format_size(change.old_size),
        format_size(change.new_size),
    )));
    if change.binary {
        out.push(DiffLine::Note(t::DIFF_BINARY.get().to_string()));
        return out;
    }
    if change.redacted && change.hunks.is_empty() {
        out.push(DiffLine::Hidden(t::DIFF_HIDDEN.get().to_string()));
    }
    for hunk in &change.hunks {
        out.push(DiffLine::Hunk(format!(
            "@@ -{} +{} @@",
            hunk.old_start, hunk.new_start
        )));
        let mut hidden_run = false;
        for line in &hunk.lines {
            let hidden = line.kind == BlobLineKind::Removed
                && (change.redacted || line.text == REDACTED_LINE);
            if hidden {
                if !hidden_run {
                    out.push(DiffLine::Hidden(t::DIFF_HIDDEN.get().to_string()));
                }
                hidden_run = true;
                continue;
            }
            hidden_run = false;
            out.push(match line.kind {
                BlobLineKind::Context => DiffLine::Context(line.text.clone()),
                BlobLineKind::Removed => DiffLine::Removed(line.text.clone()),
                BlobLineKind::Added => DiffLine::Added(line.text.clone()),
            });
        }
    }
    out
}

impl RewriteView {
    pub fn drill(&self) -> Option<&Drill> {
        self.drill.as_ref()
    }

    /// Opens the drill-in on row `index` of the Commits tab. A commit with no changed file (its details
    /// changed, not its content) says so instead.
    pub fn open_drill(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.loaded.get(index).cloned() else {
            return;
        };
        if row.paths.is_empty() {
            return self.say(t::DRILL_NONE.get(), false, cx);
        }
        self.rows.cursor = index;
        self.drill = Some(Drill {
            commit: row,
            cursor: 0,
            in_diff: false,
            diff: DrillDiff::Loading,
            pending: None,
            generation: 0,
            scroll: gpui_kit::ScrollHandle::new(),
        });
        self.request_diff(cx);
        cx.notify();
    }

    pub fn close_drill(&mut self, cx: &mut Context<Self>) {
        self.drill = None;
        cx.notify();
    }

    /// Asks for the diff of the file under the drill's cursor.
    fn request_diff(&mut self, cx: &mut Context<Self>) {
        let (Some(plan), Some(drill)) = (&self.plan, &mut self.drill) else {
            return;
        };
        let Some(path) = drill.commit.paths.get(drill.cursor).map(path_of) else {
            return;
        };
        let args = BlobDiffArgs {
            run: plan.run.clone(),
            commit: drill.commit.old,
            path: path.to_string(),
        };
        drill.generation += 1;
        let (for_cursor, generation) = (drill.cursor, drill.generation);
        drill.pending = Some((for_cursor, generation));
        drill.diff = DrillDiff::Loading;
        drill.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        let fut = self.backend.call_typed::<BlobChange>(
            OperationKind::RewriteBlobDiff,
            serde_json::to_value(args).unwrap_or_default(),
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                let Some(drill) = &mut this.drill else {
                    return;
                };
                if drill.pending != Some((for_cursor, generation)) {
                    return;
                }
                drill.pending = None;
                drill.diff = match answer {
                    Ok(change) => DrillDiff::Ready(Box::new(change)),
                    Err(error) => DrillDiff::Failed(crate::daemon::host::failure_text(&error)),
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// Selects file `index` of the list and loads its diff.
    pub fn drill_select(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(drill) = &mut self.drill else {
            return;
        };
        let last = drill.commit.paths.len().saturating_sub(1);
        let index = index.min(last);
        if index != drill.cursor || matches!(drill.diff, DrillDiff::Failed(_)) {
            drill.cursor = index;
            self.request_diff(cx);
        }
        cx.notify();
    }

    fn drill_scroll(&mut self, lines: isize, cx: &mut Context<Self>) {
        let Some(drill) = &self.drill else {
            return;
        };
        let at = -drill.scroll.offset().y;
        let max = drill.scroll.max_offset().y;
        let to = (at + zpx(LINE_H) * lines as f32).clamp(px(0.0), max);
        drill.scroll.set_offset(gpui_kit::point(px(0.0), -to));
        cx.notify();
    }

    /// A key while the drill-in is open: it takes every key (the terminal UI's `on_drill_key`).
    pub(super) fn drill_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(drill) = &mut self.drill else {
            return;
        };
        let (in_diff, cursor) = (drill.in_diff, drill.cursor);
        let page = 20;
        match key {
            "escape" | "backspace" => return self.close_drill(cx),
            "tab" => drill.in_diff = !in_diff,
            "left" => drill.in_diff = false,
            "right" | "enter" => drill.in_diff = true,
            "up" | "k" if in_diff => return self.drill_scroll(-1, cx),
            "down" | "j" if in_diff => return self.drill_scroll(1, cx),
            "up" | "k" => return self.drill_select(cursor.saturating_sub(1), cx),
            "down" | "j" => return self.drill_select(cursor + 1, cx),
            "pageup" => return self.drill_scroll(-page, cx),
            "pagedown" => return self.drill_scroll(page, cx),
            "home" => return self.drill_scroll(isize::MIN / 4, cx),
            "end" => return self.drill_scroll(isize::MAX / 4, cx),
            _ => {}
        }
        cx.notify();
    }

    /// The overlay over the workbench, `None` when it is closed (the terminal UI's `paint_drill`).
    pub(super) fn drill_panel(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let drill = self.drill.as_ref()?;
        let (hover, sel, muted, text) = (skin.hover, skin.selection, skin.muted, skin.text);
        let hex = drill.commit.old.to_hex();
        let title = t::drill_title(&hex[..hex.len().min(7)]);
        let files = v_flex()
            .id("rewrite-drill-files")
            .w(gpui_kit::relative(0.33))
            .min_w(zpx(160.0))
            .max_w(zpx(360.0))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(skin.border)
            .children(drill.commit.paths.iter().enumerate().map(|(ix, change)| {
                let mark = match change {
                    PathChange::Removed { .. } => "- ",
                    PathChange::Renamed { .. } => "> ",
                    PathChange::Modified { .. } => "~ ",
                    PathChange::LfsImported { .. } => "@ ",
                    PathChange::LfsExported { .. } => "# ",
                };
                div()
                    .id(("rewrite-drill-path", ix))
                    .debug_selector(move || format!("rewrite-drill-path-{ix}"))
                    .flex_none()
                    .h(zpx(20.0))
                    .px_1()
                    .flex()
                    .items_center()
                    .text_sm()
                    .truncate()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(ix == drill.cursor, move |d| d.bg(sel))
                    .child(format!("{mark}{}", path_of(change)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(d) = &mut this.drill {
                            d.in_diff = false;
                        }
                        this.drill_select(ix, cx)
                    }))
            }))
            .when(drill.commit.paths.len() >= 64, |d| {
                d.child(
                    div()
                        .px_1()
                        .text_sm()
                        .text_color(muted)
                        .child(t::drill_capped(64)),
                )
            });
        let line_h = zpx(LINE_H);
        let diff_body: AnyElement = match &drill.diff {
            DrillDiff::Loading => div()
                .text_sm()
                .text_color(muted)
                .child(t::ROWS_LOADING.get())
                .into_any_element(),
            DrillDiff::Failed(why) => div()
                .text_sm()
                .text_color(skin.danger)
                .child(t::diff_failed(why))
                .into_any_element(),
            DrillDiff::Ready(change) => v_flex()
                .font_family(crate::fonts::MONO_FAMILY)
                .children(diff_lines(change).into_iter().map(|line| {
                    let (prefix, fg, bg) = match &line {
                        DiffLine::Header(_) => ("", text, None),
                        DiffLine::Note(_) => ("", muted, None),
                        DiffLine::Hunk(_) => ("", skin.diff.hunk_fg, None),
                        DiffLine::Context(_) => ("  ", text, None),
                        DiffLine::Removed(_) => ("- ", skin.diff.del_fg, Some(skin.diff.del_bg)),
                        DiffLine::Added(_) => ("+ ", skin.diff.add_fg, Some(skin.diff.add_bg)),
                        DiffLine::Hidden(_) => ("- ", skin.warning, Some(skin.diff.del_bg)),
                    };
                    let bold = matches!(line, DiffLine::Header(_)) && drill.in_diff;
                    div()
                        .flex_none()
                        .h(line_h)
                        .px_1()
                        .flex()
                        .items_center()
                        .text_sm()
                        .whitespace_nowrap()
                        .text_color(fg)
                        .when_some(bg, |d, bg| d.bg(bg))
                        .when(bold, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                        .child(format!("{prefix}{}", line.text()))
                }))
                .into_any_element(),
        };
        let diff = div()
            .id("rewrite-drill-diff")
            .debug_selector(|| "rewrite-drill-diff".into())
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&drill.scroll)
            .bg(skin.bg)
            .child(diff_body)
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(d) = &mut this.drill {
                    d.in_diff = true;
                }
                cx.notify();
            }));
        let panel = v_flex()
            .id("rewrite-drill")
            .debug_selector(|| "rewrite-drill".into())
            .occlude()
            .absolute()
            .top(zpx(22.0))
            .bottom(zpx(22.0))
            .left(zpx(24.0))
            .right(zpx(24.0))
            .bg(skin.bg)
            .border_1()
            .border_color(skin.border_focused)
            .rounded(zpx(3.0))
            .shadow_md()
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                cx.stop_propagation()
            })
            .child(
                h_flex()
                    .px_2()
                    .pt_1()
                    .items_center()
                    .child(div().flex_1().text_sm().child(title))
                    .child(
                        crate::panels::editor::view::close_cross("rewrite-drill-close", skin)
                            .debug_selector(|| "rewrite-drill-close".into())
                            .on_click(cx.listener(|this, _, _, cx| this.close_drill(cx))),
                    ),
            )
            .child(h_flex().flex_1().min_h_0().p_1().child(files).child(diff));
        // A press outside the panel closes it (the terminal UI's `DrillShield`).
        Some(
            div()
                .id("rewrite-drill-shield")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    gpui_kit::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.close_drill(cx);
                    }),
                )
                .child(panel)
                .into_any_element(),
        )
    }
}
