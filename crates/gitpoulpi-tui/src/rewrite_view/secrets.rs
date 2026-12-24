//! The Secrets tab (slice S14): scan the scope's history for secrets, list
//! what was found, turn the ticked findings into one rule.
//!
//! The TUI never holds a secret value. A finding carries a rule id, paths,
//! two commits, counts and a redacted preview (`ghp_****abcd`); the rule it
//! adds names findings by their id (`f-` and twelve hex digits), and the
//! daemon, which can read the history, maps ids to values for the length of
//! the preview call. Findings are stale after any rewrite (the ids of a
//! history that no longer holds the value find nothing, and the daemon says
//! `InvalidRule`), so the tab says so and offers to scan again.

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;

use gitpoulpi_core::domain::rewrite::{RewriteProgress, SecretFinding};
use gitpoulpi_i18n::msg::{rewrite_secrets as s, rewrite_view as t};
use gitpoulpi_i18n::M;

use super::bars::BarId;
use super::head;
use super::render::{bad, bold, dim, plain, row_bg, warn, wrap, RewriteHit, Ui};
use super::{DetailForm, Focus, Notice, PreviewTab, RewriteView};
use crate::dialog_kit;
use crate::th;
use crate::ui_kit::wrap_at_most;

pub(crate) use gitpoulpi_app::rewrite_analysis::secrets::{
    add_findings_rule, is_id_rule, rule_label, rule_text, ScanResult,
};
pub(crate) use gitpoulpi_link::rewrite_analysis::SecretsState;

fn short(oid: &gitpoulpi_core::domain::Oid) -> String {
    super::preview::short(oid)
}

impl RewriteView {
    pub(crate) fn scanning(&self) -> bool {
        self.secrets.running.is_some()
    }

    /// Why the findings on screen should not be trusted any more.
    pub(crate) fn secrets_stale_reason(&self) -> Option<M> {
        self.secrets.stale_reason(&self.recipe.scope)
    }

    // ------------------------------------------------------------- daemon

    /// "Scan for secrets": the scope of the workbench, as a job.
    pub(crate) fn start_scan(&mut self) {
        if self.busy() {
            return;
        }
        self.notice = None;
        self.secrets.error = None;
        let scope = self.recipe.scope.clone();
        self.secrets.running = Some(gitpoulpi_link::rewrite_analysis::start_scan(
            &self.requester,
            scope,
        ));
    }

    /// Stops the running scan (the job is the daemon's).
    pub(crate) fn cancel_scan(&mut self) {
        if let Some(job) = self.secrets.running.as_ref().and_then(|r| r.job) {
            crate::jobs_ui::cancel(job);
        }
    }

    /// Collects the scan's progress and answer. Never waits.
    pub(super) fn poll_secrets(&mut self, progress: Option<(u64, RewriteProgress)>) {
        let Some(run) = self.secrets.running.as_mut() else {
            return;
        };
        let Some((answer, scope)) = run.poll(progress) else {
            return;
        };
        self.secrets.running = None;
        match answer {
            Ok(scan) => self.secrets.finished(scan, scope),
            Err(error) => {
                if gitpoulpi_link::rewrite_analysis::is_canceled(&error) {
                    self.notice = Some(Notice {
                        text: s::SCAN_CANCELED.get().to_string(),
                        error: false,
                    });
                } else {
                    self.secrets.error = Some(gitpoulpi_link::rewrite_analysis::error_line(&error));
                }
            }
        }
    }

    // ----------------------------------------------------------- the list

    pub(crate) fn findings_len(&self) -> usize {
        self.secrets.len()
    }

    fn findings(&self) -> &[SecretFinding] {
        self.secrets.findings()
    }

    pub(crate) fn ticked_findings(&self) -> usize {
        self.secrets.ticked_count()
    }

    pub(crate) fn move_secret_cursor(&mut self, delta: isize) {
        self.secrets.move_cursor(delta);
    }

    /// Ticks or unticks finding `index`.
    pub(crate) fn toggle_finding(&mut self, index: usize) {
        self.secrets.toggle(index);
    }

    pub(crate) fn check_all_findings(&mut self) {
        self.secrets.check_all();
    }

    pub(crate) fn uncheck_all_findings(&mut self) {
        self.secrets.uncheck_all();
    }

    /// "Remove from history": the ticked findings become one scanning rule
    /// of the recipe (an earlier one made here is extended, not repeated).
    pub(crate) fn remove_findings(&mut self) {
        let ids = self.secrets.ticked_ids();
        if ids.is_empty() {
            self.notice = Some(Notice {
                text: s::NONE_TICKED.get().to_string(),
                error: true,
            });
            return;
        }
        let index = add_findings_rule(&mut self.recipe.rules, &ids);
        self.rules.cursor = index;
        self.detail = DetailForm::default();
        self.sync_detail();
        self.touch();
        self.notice = Some(Notice {
            text: s::added_rule(ids.len() as u64, index + 1),
            error: false,
        });
    }

    // --------------------------------------------------------------- keys

    pub(super) fn on_secrets_key(&mut self, key: KeyEvent, plain: bool) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') if plain => self.move_secret_cursor(-1),
            KeyCode::Down | KeyCode::Char('j') if plain => self.move_secret_cursor(1),
            KeyCode::PageUp => self.move_secret_cursor(-10),
            KeyCode::PageDown => self.move_secret_cursor(10),
            KeyCode::Char(' ') | KeyCode::Enter if plain => {
                self.toggle_finding(self.secrets.cursor)
            }
            KeyCode::Char('s') if plain => self.start_scan(),
            KeyCode::Char('r') if plain => self.remove_findings(),
            _ => {}
        }
    }

    // -------------------------------------------------------------- paint

    pub(super) fn paint_secrets(&self, ui: &mut Ui<'_>, body: Rect) {
        let x = body.x + 1;
        let w = body.width.saturating_sub(1);
        let width = body.width.saturating_sub(2) as usize;
        let mut y = body.y;
        let bottom = body.bottom();
        // With a list to show, the header text stops above its last rows:
        // the informing lines go first, the warning and the error stay.
        let list_follows = self.secrets.result.is_some() && !self.findings().is_empty();
        let cap = if list_follows {
            head::cap(body, 2)
        } else {
            bottom
        };
        let reserve = u16::from(self.secrets_stale_reason().is_some())
            + self
                .secrets
                .error
                .as_ref()
                .map_or(0, |why| wrap(why, width).len().min(2) as u16);
        let lines =
            |ui: &mut Ui<'_>, y: &mut u16, text: &str, style: Style, max: usize, optional: bool| {
                let stop = head::limit(cap, reserve, optional).min(bottom);
                for line in wrap_at_most(text, width, max) {
                    if *y >= stop {
                        return;
                    }
                    ui.text(x, *y, w, &line, style);
                    *y += 1;
                }
            };
        lines(ui, &mut y, s::ROTATE_FIRST.get(), warn(), 2, false);

        // The scan button (a Cancel while it runs) and what was read.
        if y < bottom {
            if self.scanning() {
                ui.button(x, y, t::BTN_CANCEL.get(), RewriteHit::Cancel, false, true);
            } else {
                ui.button(
                    x,
                    y,
                    s::BTN_SCAN.get(),
                    RewriteHit::SecretsScan,
                    self.secrets.result.is_none(),
                    !self.busy(),
                );
            }
            y += 1;
        }
        // What was read and what could not be: the counters that make "not
        // exhaustive" visible.
        if let Some(r) = &self.secrets.result {
            let mut parts = vec![s::summary(r.scan.commits, r.scan.blobs_scanned)];
            if r.scan.blobs_skipped_binary > 0 {
                parts.push(s::skipped_binary(r.scan.blobs_skipped_binary));
            }
            if r.scan.blobs_skipped_large > 0 {
                parts.push(s::skipped_large(r.scan.blobs_skipped_large));
            }
            lines(ui, &mut y, &parts.join("; "), dim(), 2, true);
        }
        lines(ui, &mut y, s::NOT_EXHAUSTIVE.get(), dim(), 2, true);
        if let Some(reason) = self.secrets_stale_reason() {
            lines(ui, &mut y, reason.get(), warn(), 1, false);
        }
        if let Some(why) = &self.secrets.error {
            lines(ui, &mut y, why, bad(), 2, false);
        }
        if y >= bottom {
            return;
        }

        let findings = self.findings();
        if self.secrets.result.is_none() {
            if !self.scanning() {
                lines(ui, &mut y, s::IDLE.get(), plain(), 3, false);
            }
            return;
        }
        if findings.is_empty() {
            lines(ui, &mut y, s::NONE_FOUND.get(), plain(), 1, false);
            return;
        }

        // List, then the detail of the finding under the cursor, then the
        // actions. The detail and the actions go when the pane is short.
        let actions_y = bottom - 1;
        let detail_h: u16 = if bottom.saturating_sub(y) >= 8 { 3 } else { 0 };
        let list_end = actions_y.saturating_sub(detail_h);
        let room = list_end.saturating_sub(y) as usize;
        let cursor = self.secrets.cursor.min(findings.len() - 1);
        let top = self.settle(
            BarId::Secrets,
            Some(cursor),
            self.paint.secrets_top.get(),
            room,
            findings.len(),
        );
        self.paint.secrets_top.set(top);
        self.paint_bar(
            ui,
            BarId::Secrets,
            (body.right(), y, room as u16),
            findings.len(),
            room,
            top,
            Some(cursor),
        );
        let focused = self.focus == Focus::Preview;
        let ticked = &self.secrets.result.as_ref().map(|r| &r.ticked);
        let label_w = (width / 4).clamp(12, 26);
        let preview_w = 22usize;
        for (slot, finding) in findings.iter().enumerate().skip(top).take(room) {
            let ry = y + (slot - top) as u16;
            let band = Rect::new(body.x, ry, body.width, 1);
            let hit = RewriteHit::SecretRow(slot);
            let bg = row_bg(slot == cursor && focused, ui.hot(hit));
            dialog_kit::fill(ui.buf, band, Style::default().bg(bg));
            let on = ticked.is_some_and(|t| t.contains(&finding.id));
            let style = Style::default().fg(th().ui.text).bg(bg);
            let mut cx = band.x + 1;
            cx += ui.text(cx, ry, 4, if on { "[x] " } else { "[ ] " }, style);
            let label = rule_text(finding);
            ui.text(cx, ry, label_w as u16, &label, style);
            cx += label_w as u16 + 1;
            ui.text(
                cx,
                ry,
                preview_w as u16,
                &finding.preview,
                Style::default().fg(th().ui.accent).bg(bg),
            );
            cx += preview_w as u16 + 1;
            let path = if finding.more_paths > 0 {
                s::finding_files(u64::from(finding.more_paths), &finding.path)
            } else {
                finding.path.clone()
            };
            ui.text(
                cx,
                ry,
                band.right().saturating_sub(cx + 1),
                &path,
                Style::default().fg(th().ui.muted).bg(bg),
            );
            ui.fine.push((band, hit));
        }
        if detail_h > 0 {
            let f = &findings[cursor];
            let dy = list_end;
            let path = if f.more_paths > 0 {
                s::finding_files(u64::from(f.more_paths), &f.path)
            } else {
                f.path.clone()
            };
            ui.text(x, dy, w, &path, bold(false));
            ui.text(
                x,
                dy + 1,
                w,
                &s::detail_span(short(&f.first_commit), short(&f.last_commit)),
                dim(),
            );
            ui.text(x, dy + 2, w, &s::detail_counts(f.commits, f.blobs), dim());
        }
        // Actions.
        let n = self.ticked_findings();
        let remove = if n == 0 {
            s::BTN_REMOVE.get().to_string()
        } else {
            s::btn_remove_n(n)
        };
        let mut ax = x;
        ax += ui.button(
            ax,
            actions_y,
            &remove,
            RewriteHit::SecretsRemove,
            n > 0,
            n > 0 && !self.busy(),
        ) + 1;
        ax += ui.button(
            ax,
            actions_y,
            t::PROTECTED_ALL.get(),
            RewriteHit::SecretsAll,
            false,
            true,
        ) + 1;
        ui.button(
            ax,
            actions_y,
            t::PROTECTED_NONE.get(),
            RewriteHit::SecretsNone,
            false,
            true,
        );
    }

    /// The tab a click on the Secrets hits belongs to.
    pub(super) fn on_secrets_press(&mut self, hit: RewriteHit) {
        self.focus = Focus::Preview;
        self.tab = PreviewTab::Secrets;
        match hit {
            RewriteHit::SecretsScan => self.start_scan(),
            RewriteHit::SecretsRemove => self.remove_findings(),
            RewriteHit::SecretsAll => self.check_all_findings(),
            RewriteHit::SecretsNone => self.uncheck_all_findings(),
            RewriteHit::SecretRow(i) => {
                self.secrets.cursor = i;
                self.toggle_finding(i);
            }
            _ => {}
        }
    }
}
