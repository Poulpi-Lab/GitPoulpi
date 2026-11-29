//! The Size tab (slice S18): analyse what the history weighs, list the
//! largest files, the biggest folders and the files deleted from HEAD that
//! the history still stores, and turn ticked rows into a removal rule.
//!
//! The analysis reads sizes and paths only. "Remove from history" writes a
//! `RemovePaths` rule (exact paths, glob characters escaped), or, from the
//! Files list, a `RemoveBlobsOver` rule whose limit sits just under the
//! smallest ticked file. The space those rules free comes back only after
//! the rewrite, a purge of the old objects and a gc, and the tab says so.

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;

use gitpoulpi_core::domain::rewrite::{human_size, BlobState, RewriteProgress};
use gitpoulpi_i18n::msg::{rewrite_size as z, rewrite_view as t};
use gitpoulpi_i18n::M;

use super::bars::BarId;
use super::head;
use super::render::{bad, bold, dim, plain, row_bg, warn, wrap, RewriteHit, Ui};
use super::{DetailForm, Focus, Notice, PreviewTab, RewriteView};
use crate::dialog_kit;
use crate::th;

pub(crate) use gitpoulpi_app::rewrite_analysis::size::{
    add_over_rule, PathsAdded, Row, SizeResult, SizeSort, SizeView,
};
pub(crate) use gitpoulpi_link::rewrite_analysis::SizeState;

fn short(oid: &gitpoulpi_core::domain::Oid) -> String {
    super::preview::short(oid)
}

impl RewriteView {
    pub(crate) fn analysing(&self) -> bool {
        self.size.running.is_some()
    }

    /// Why the rows on screen should not be trusted any more.
    pub(crate) fn size_stale_reason(&self) -> Option<M> {
        self.size.stale_reason(&self.recipe.scope)
    }

    // ------------------------------------------------------------- daemon

    /// "Analyse sizes": the scope of the workbench, as a job.
    pub(crate) fn start_analysis(&mut self) {
        if self.busy() {
            return;
        }
        self.notice = None;
        self.size.error = None;
        let scope = self.recipe.scope.clone();
        self.size.running = Some(gitpoulpi_link::rewrite_analysis::start_analysis(
            &self.requester,
            scope,
        ));
    }

    /// The palette and F7: open the tab and run.
    pub(crate) fn analyse_from_anywhere(&mut self) {
        self.tab = PreviewTab::Size;
        self.focus = Focus::Preview;
        self.start_analysis();
    }

    /// Stops the running analysis (the job is the daemon's).
    pub(crate) fn cancel_analysis(&mut self) {
        if let Some(job) = self.size.running.as_ref().and_then(|r| r.job) {
            crate::jobs_ui::cancel(job);
        }
    }

    /// Collects the analysis' progress and answer. Never waits.
    pub(super) fn poll_size(&mut self, progress: Option<(u64, RewriteProgress)>) {
        let Some(run) = self.size.running.as_mut() else {
            return;
        };
        let Some((answer, scope)) = run.poll(progress) else {
            return;
        };
        self.size.running = None;
        match answer {
            Ok(analysis) => self.size.finished(analysis, scope),
            Err(error) => {
                if gitpoulpi_link::rewrite_analysis::is_canceled(&error) {
                    self.notice = Some(Notice {
                        text: z::CANCELED.get().to_string(),
                        error: false,
                    });
                } else {
                    self.size.error = Some(gitpoulpi_link::rewrite_analysis::error_line(&error));
                }
            }
        }
    }

    // ----------------------------------------------------------- the list

    /// The rows of the list on screen, in the chosen order.
    pub(super) fn rows(&self) -> Vec<Row<'_>> {
        self.size.rows()
    }

    pub(crate) fn size_len(&self) -> usize {
        self.size.len()
    }

    pub(crate) fn ticked_rows(&self) -> usize {
        self.size.ticked_count()
    }

    pub(crate) fn move_size_cursor(&mut self, delta: isize) {
        self.size.move_cursor(delta);
    }

    /// Ticks or unticks row `index` of the list on screen.
    pub(crate) fn toggle_size_row(&mut self, index: usize) {
        self.size.toggle(index);
    }

    pub(crate) fn check_all_size(&mut self) {
        self.size.check_all();
    }

    pub(crate) fn uncheck_all_size(&mut self) {
        self.size.uncheck_all();
    }

    pub(crate) fn set_size_view(&mut self, view: SizeView) {
        self.size.set_view(view);
        self.paint.size_top.set(0);
    }

    pub(crate) fn set_size_sort(&mut self, sort: SizeSort) {
        self.size.set_sort(sort);
        self.paint.size_top.set(0);
    }

    fn ticked_bytes(&self) -> u64 {
        self.size.ticked_bytes()
    }

    /// The size limit "Remove every file over" would set (Files list only).
    pub(crate) fn over_limit(&self) -> Option<u64> {
        self.size.over_limit()
    }

    /// The listed files above `limit`: how many and how big.
    fn over_estimate(&self, limit: u64) -> (u64, u64) {
        self.size.over_estimate(limit)
    }

    /// "Remove from history": the ticked rows' paths become one `RemovePaths`
    /// rule (a path already in a rule is not repeated).
    pub(crate) fn remove_ticked_paths(&mut self) {
        match self.size.remove_ticked_paths(&mut self.recipe.rules) {
            PathsAdded::NothingTicked => self.size_notice(z::NONE_TICKED.get().to_string(), true),
            PathsAdded::Already(at) => self.size_notice(z::already(at), false),
            PathsAdded::Added { count, index } => {
                self.after_rule_added(index);
                self.size_notice(z::added_paths(count, index + 1), false);
            }
        }
    }

    /// "Remove every file over": a size rule just under the smallest ticked file.
    pub(crate) fn remove_over(&mut self) {
        if self.size.view != SizeView::Files {
            return self.size_notice(z::OVER_NEEDS_FILES.get().to_string(), true);
        }
        let Some(limit) = self.over_limit() else {
            return self.size_notice(z::OVER_NEEDS_TICKED.get().to_string(), true);
        };
        let (index, bytes) = add_over_rule(&mut self.recipe.rules, limit);
        self.after_rule_added(index);
        self.size_notice(z::added_over(index + 1, human_size(bytes)), false);
    }

    fn after_rule_added(&mut self, index: usize) {
        self.rules.cursor = index;
        self.detail = DetailForm::default();
        self.sync_detail();
        self.touch();
    }

    fn size_notice(&mut self, text: String, error: bool) {
        self.notice = Some(Notice { text, error });
    }

    // --------------------------------------------------------------- keys

    pub(super) fn on_size_key(&mut self, key: KeyEvent, plain: bool) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') if plain => self.move_size_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') if plain => self.move_size_cursor(1),
            KeyCode::PageUp => self.move_size_cursor(-10),
            KeyCode::PageDown => self.move_size_cursor(10),
            KeyCode::Char(' ') | KeyCode::Enter if plain => self.toggle_size_row(self.size.cursor),
            KeyCode::Char('s') if plain => self.start_analysis(),
            KeyCode::Char('v') if plain => self.set_size_view(self.size.view.next()),
            KeyCode::Char('o') if plain => self.set_size_sort(self.size.sort.next()),
            KeyCode::Char('r') if plain => self.remove_ticked_paths(),
            KeyCode::Char('b') if plain => self.remove_over(),
            _ => {}
        }
    }

    // -------------------------------------------------------------- paint

    pub(super) fn paint_size(&self, ui: &mut Ui<'_>, body: Rect) {
        let x = body.x + 1;
        let w = body.width.saturating_sub(1);
        let width = body.width.saturating_sub(2) as usize;
        let mut y = body.y;
        let bottom = body.bottom();
        // With a list to show, the header text stops above its last rows (the
        // Show / Sort row and the actions row stay): the informing lines go
        // first, the warning and the error stay.
        let list_follows = self.size.result.is_some() && !self.rows().is_empty();
        let cap = if list_follows {
            head::cap(body, 3)
        } else {
            bottom
        };
        let reserve = u16::from(self.size_stale_reason().is_some())
            + self
                .size
                .error
                .as_ref()
                .map_or(0, |why| wrap(why, width).len().min(2) as u16);
        let lines =
            |ui: &mut Ui<'_>, y: &mut u16, text: &str, style: Style, max: usize, optional: bool| {
                let stop = head::limit(cap, reserve, optional).min(bottom);
                for line in wrap(text, width).into_iter().take(max) {
                    if *y >= stop {
                        return;
                    }
                    ui.text(x, *y, w, &line, style);
                    *y += 1;
                }
            };

        // The run button (a Cancel while it runs) and the figures.
        if y < bottom {
            if self.analysing() {
                ui.button(x, y, t::BTN_CANCEL.get(), RewriteHit::Cancel, false, true);
            } else {
                ui.button(
                    x,
                    y,
                    z::BTN_ANALYSE.get(),
                    RewriteHit::SizeRun,
                    self.size.result.is_none(),
                    !self.busy(),
                );
            }
            y += 1;
        }
        if let Some(r) = &self.size.result {
            let a = &r.analysis;
            let summary = z::summary(
                a.commits,
                a.blobs_total,
                human_size(a.bytes_total),
                human_size(a.disk_total),
            );
            lines(ui, &mut y, &summary, dim(), 2, true);
            let totals = z::totals(
                human_size(a.bytes_in_head),
                human_size(a.bytes_history_only),
            );
            lines(ui, &mut y, &totals, dim(), 1, true);
            if a.blobs_cut + a.folders_cut + a.deleted_cut > 0 {
                let cut = a.blobs_cut.max(a.folders_cut).max(a.deleted_cut);
                lines(ui, &mut y, &z::capped(a.top, cut), dim(), 2, true);
            }
        }
        if let Some(reason) = self.size_stale_reason() {
            lines(ui, &mut y, reason.get(), warn(), 1, false);
        }
        if let Some(why) = &self.size.error {
            lines(ui, &mut y, why, bad(), 2, false);
        }
        if y >= bottom {
            return;
        }
        if self.size.result.is_none() {
            if !self.analysing() {
                lines(ui, &mut y, z::INTRO.get(), plain(), 3, false);
                lines(ui, &mut y, z::IDLE.get(), dim(), 3, false);
            }
            return;
        }

        // Which list and which order, as buttons.
        let mut cx = x;
        cx += ui.text(cx, y, 12, z::SHOW_LABEL.get(), dim()) + 1;
        for (i, view) in SizeView::ALL.iter().enumerate() {
            cx += ui.button(
                cx,
                y,
                view.label().get(),
                RewriteHit::SizeView(i as u8),
                *view == self.size.view,
                true,
            ) + 1;
        }
        cx += 1;
        cx += ui.text(cx, y, 10, z::SORT_LABEL.get(), dim()) + 1;
        for (i, sort) in SizeSort::ALL.iter().enumerate() {
            cx += ui.button(
                cx,
                y,
                sort.label().get(),
                RewriteHit::SizeSort(i as u8),
                *sort == self.size.sort,
                true,
            ) + 1;
        }
        y += 1;
        if y >= bottom {
            return;
        }

        let rows = self.rows();
        if rows.is_empty() {
            lines(ui, &mut y, z::NONE_FOUND.get(), plain(), 1, false);
            return;
        }

        // Estimate, list, detail, actions: the estimate, detail and actions
        // go first when the pane is short.
        let actions_y = bottom - 1;
        let spare = bottom.saturating_sub(y);
        let detail_h: u16 = if spare >= 9 { 3 } else { 0 };
        let over = self.over_limit();
        let estimate_h: u16 = if spare >= 6 { 1 } else { 0 }
            + u16::from(spare >= 10 && over.is_some() && self.size.view == SizeView::Files);
        let list_end = actions_y.saturating_sub(detail_h + estimate_h);
        let room = list_end.saturating_sub(y) as usize;
        let cursor = self.size.cursor.min(rows.len() - 1);
        let top = self.settle(
            BarId::Size,
            Some(cursor),
            self.paint.size_top.get(),
            room,
            rows.len(),
        );
        self.paint.size_top.set(top);
        self.paint_bar(
            ui,
            BarId::Size,
            (body.right(), y, room as u16),
            rows.len(),
            room,
            top,
            Some(cursor),
        );
        let focused = self.focus == Focus::Preview;
        let size_w = 10usize;
        let state_w = (width / 6).clamp(8, 14);
        for (slot, row) in rows.iter().enumerate().skip(top).take(room) {
            let ry = y + (slot - top) as u16;
            let band = Rect::new(body.x, ry, body.width, 1);
            let hit = RewriteHit::SizeRow(slot);
            let bg = row_bg(slot == cursor && focused, ui.hot(hit));
            dialog_kit::fill(ui.buf, band, Style::default().bg(bg));
            let on = self.size.ticked.contains(&row.key());
            let style = Style::default().fg(th().ui.text).bg(bg);
            let mut cx = band.x + 1;
            cx += ui.text(cx, ry, 4, if on { "[x] " } else { "[ ] " }, style);
            let size = human_size(row.size());
            let pad = size_w.saturating_sub(size.chars().count());
            ui.text(
                cx + pad as u16,
                ry,
                size_w as u16,
                &size,
                Style::default().fg(th().ui.accent).bg(bg),
            );
            cx += size_w as u16 + 1;
            let state = match row {
                Row::Blob(b) => match b.state {
                    BlobState::InHead => z::STATE_HEAD.get(),
                    BlobState::Replaced => z::STATE_OLD.get(),
                    BlobState::Deleted => z::STATE_DELETED.get(),
                },
                Row::Folder(f) if !f.in_head => z::FOLDER_GONE.get(),
                Row::Folder(_) => "",
                Row::Deleted(_) => z::STATE_DELETED.get(),
            };
            let state_style = if row.gone() {
                Style::default().fg(th().status.warning).bg(bg)
            } else {
                Style::default().fg(th().ui.muted).bg(bg)
            };
            ui.text(cx, ry, state_w as u16, state, state_style);
            cx += state_w as u16 + 1;
            let path = match row {
                Row::Blob(b) if b.more_paths > 0 => z::paths_more(u64::from(b.more_paths), &b.path),
                Row::Folder(f) => format!("{}/", f.path),
                other => other.path().to_string(),
            };
            ui.text(
                cx,
                ry,
                band.right().saturating_sub(cx + 1),
                &path,
                Style::default().fg(th().ui.text).bg(bg),
            );
            ui.fine.push((band, hit));
        }

        let n = self.ticked_rows();
        if estimate_h > 0 && n > 0 {
            let text = z::estimate(n as u64, human_size(self.ticked_bytes()));
            let line = wrap(&text, width).into_iter().next().unwrap_or_default();
            ui.text(x, list_end, w, &line, warn());
            if let (Some(limit), true) = (over, estimate_h > 1) {
                let (count, bytes) = self.over_estimate(limit);
                let text = z::estimate_over(count, human_size(bytes));
                let line = wrap(&text, width).into_iter().next().unwrap_or_default();
                ui.text(x, list_end + 1, w, &line, dim());
            }
        }
        if detail_h > 0 {
            let dy = list_end + estimate_h;
            let row = rows[cursor];
            ui.text(x, dy, w, row.path(), bold(false));
            match row {
                Row::Blob(b) => {
                    ui.text(
                        x,
                        dy + 1,
                        w,
                        &z::detail_span(short(&b.first_commit), short(&b.last_commit)),
                        dim(),
                    );
                    ui.text(
                        x,
                        dy + 2,
                        w,
                        &z::detail_blob(human_size(b.size), human_size(b.disk_size)),
                        dim(),
                    );
                }
                Row::Folder(f) => {
                    ui.text(
                        x,
                        dy + 1,
                        w,
                        &z::detail_folder(f.blobs, human_size(f.size)),
                        dim(),
                    );
                }
                Row::Deleted(d) => {
                    ui.text(
                        x,
                        dy + 1,
                        w,
                        &z::detail_span(short(&d.first_commit), short(&d.last_commit)),
                        dim(),
                    );
                    ui.text(
                        x,
                        dy + 2,
                        w,
                        &z::detail_deleted(d.versions, human_size(d.size)),
                        dim(),
                    );
                }
            }
        }

        // Actions.
        let remove = if n == 0 {
            z::BTN_REMOVE.get().to_string()
        } else {
            z::btn_remove_n(n)
        };
        let mut ax = x;
        ax += ui.button(
            ax,
            actions_y,
            &remove,
            RewriteHit::SizeRemovePaths,
            n > 0,
            n > 0 && !self.busy(),
        ) + 1;
        let over_label = match over {
            Some(limit) => z::btn_remove_over(human_size(limit + 1)),
            None => z::btn_remove_over("..."),
        };
        ax += ui.button(
            ax,
            actions_y,
            &over_label,
            RewriteHit::SizeRemoveOver,
            false,
            over.is_some() && !self.busy(),
        ) + 1;
        ax += ui.button(
            ax,
            actions_y,
            t::PROTECTED_ALL.get(),
            RewriteHit::SizeAll,
            false,
            true,
        ) + 1;
        ui.button(
            ax,
            actions_y,
            t::PROTECTED_NONE.get(),
            RewriteHit::SizeNone,
            false,
            true,
        );
    }

    /// The tab a click on the Size hits belongs to.
    pub(super) fn on_size_press(&mut self, hit: RewriteHit) {
        self.focus = Focus::Preview;
        self.tab = PreviewTab::Size;
        match hit {
            RewriteHit::SizeRun => self.start_analysis(),
            RewriteHit::SizeRemovePaths => self.remove_ticked_paths(),
            RewriteHit::SizeRemoveOver => self.remove_over(),
            RewriteHit::SizeAll => self.check_all_size(),
            RewriteHit::SizeNone => self.uncheck_all_size(),
            RewriteHit::SizeView(i) => {
                if let Some(view) = SizeView::ALL.get(usize::from(i)) {
                    self.set_size_view(*view);
                }
            }
            RewriteHit::SizeSort(i) => {
                if let Some(sort) = SizeSort::ALL.get(usize::from(i)) {
                    self.set_size_sort(*sort);
                }
            }
            RewriteHit::SizeRow(i) => {
                self.size.cursor = i;
                self.toggle_size_row(i);
            }
            _ => {}
        }
    }
}
