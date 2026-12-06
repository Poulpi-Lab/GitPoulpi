//! The screens of the Secrets, Identities and Size tabs. Nothing here decides anything: every control calls
//! a method of `analysis.rs`, the one its key reaches too.

use crate::check::Checkbox;
use crate::zoom::zpx;
use gitpoulpi_app::rewrite_analysis::identities as ident_model;
use gitpoulpi_app::rewrite_analysis::secrets::rule_text;
use gitpoulpi_app::rewrite_analysis::size::{Row, SizeSort, SizeView};
use gitpoulpi_core::domain::rewrite::{human_size, BlobState};
use gitpoulpi_i18n::msg::{
    rewrite_identities as m, rewrite_secrets as s, rewrite_size as z, rewrite_view as t,
};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::render::{button, short};
use super::{RewriteView, Tab};
use crate::theme::Skin;

/// One list row: a tick, the cells, the cursor drawn as the selection. A click ticks it.
fn list_row(
    skin: &Skin,
    ix: usize,
    on: bool,
    at_cursor: bool,
    cells: Vec<AnyElement>,
    cx: &mut Context<RewriteView>,
) -> AnyElement {
    let (hover, sel) = (skin.hover, skin.selection);
    h_flex()
        .id(("rewrite-row", ix))
        .gap_2()
        .px_1()
        .items_center()
        .rounded(zpx(3.0))
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .when(at_cursor, move |d| d.bg(sel))
        .child(Checkbox::new(("rewrite-tick", ix)).checked(on))
        .children(cells)
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_row(ix, cx)))
        .into_any_element()
}

fn cell(text: impl Into<SharedString>, color: gpui_kit::Hsla) -> AnyElement {
    div()
        .text_xs()
        .text_color(color)
        .child(text.into())
        .into_any_element()
}

/// A cell of a fixed width, cut with an ellipsis (the terminal UI's columns); `right`: aligned right.
fn col(
    text: impl Into<SharedString>,
    color: gpui_kit::Hsla,
    width: f32,
    right: bool,
) -> AnyElement {
    div()
        .flex_none()
        .w(zpx(width))
        .min_w_0()
        .truncate()
        .text_xs()
        .text_color(color)
        .when(right, |d| d.flex().justify_end())
        .child(text.into())
        .into_any_element()
}

/// The bold first line of the detail under a list: what the cursor's row is about.
fn heading(text: impl Into<SharedString>, color: gpui_kit::Hsla) -> AnyElement {
    div()
        .debug_selector(|| "rewrite-detail-head".into())
        .text_xs()
        .font_weight(gpui_kit::FontWeight::BOLD)
        .text_color(color)
        .child(text.into())
        .into_any_element()
}

fn line(text: impl Into<SharedString>, color: gpui_kit::Hsla) -> AnyElement {
    div()
        .text_sm()
        .text_color(color)
        .child(text.into())
        .into_any_element()
}

impl RewriteView {
    /// The body of the preview pane for the tab on screen, one of the three analysis tabs.
    pub(super) fn analysis_tab(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        match self.tab {
            Tab::Secrets => self.secrets_tab(skin, cx),
            Tab::Identities => self.identities_tab(skin, cx),
            _ => self.size_tab(skin, cx),
        }
    }

    /// "All" and "None" of the list on screen.
    fn tick_buttons(&self, skin: &Skin, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            button(skin, "rewrite-tick-all", t::PROTECTED_ALL.get(), false)
                .debug_selector(|| "rewrite-tick-all".into())
                .on_click(cx.listener(|this, _, _, cx| this.tick_all(true, cx)))
                .into_any_element(),
            button(skin, "rewrite-tick-none", t::PROTECTED_NONE.get(), false)
                .on_click(cx.listener(|this, _, _, cx| this.tick_all(false, cx)))
                .into_any_element(),
        ]
    }

    fn run_button(
        &self,
        skin: &Skin,
        label: &'static str,
        running: bool,
        primary: bool,
        cx: &mut Context<Self>,
        start: fn(&mut RewriteView, &mut Context<RewriteView>),
    ) -> AnyElement {
        if running {
            button(skin, "rewrite-analysis-cancel", t::BTN_CANCEL.get(), false)
                .on_click(cx.listener(|this, _, _, cx| this.cancel(cx)))
                .into_any_element()
        } else {
            button(skin, "rewrite-analysis-run", label, primary)
                .debug_selector(|| "rewrite-analysis-run".into())
                .when(self.busy(), |d| d.opacity(0.5))
                .on_click(cx.listener(move |this, _, _, cx| start(this, cx)))
                .into_any_element()
        }
    }

    /// The progress of a scan or a size analysis, right of the preview's tabs as the terminal UI's
    /// `paint_progress`: a bar of 14 cells in the accent, then "<what>: done / total" dim.
    pub(super) fn analysis_strip(&self, skin: &Skin) -> Option<AnyElement> {
        let label = if self.scanning() {
            s::SCANNING.get()
        } else if self.analysing() {
            z::ANALYSING.get()
        } else {
            return None;
        };
        let (done, total) = self
            .analysis_progress()
            .map(|p| (p.done, p.total))
            .unwrap_or((0, 0));
        const CELLS: u64 = 14;
        let filled = if total == 0 {
            0
        } else {
            done.min(total) * CELLS / total
        };
        let bar: String = (0..CELLS)
            .map(|i| if i < filled { '\u{2593}' } else { '\u{2591}' })
            .collect();
        Some(
            h_flex()
                .id("rewrite-progress")
                .debug_selector(|| "rewrite-progress".into())
                .min_w_0()
                .overflow_x_hidden()
                .justify_end()
                .gap_2()
                .items_center()
                .text_sm()
                .child(div().text_color(skin.accent).child(bar))
                .child(div().text_color(skin.muted).child(
                    gitpoulpi_i18n::msg::rewrite_view::progress(label, done, total),
                ))
                .into_any_element(),
        )
    }

    // ---- Secrets ---------------------------------------------------------------------------------------

    fn secrets_tab(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let muted = skin.muted;
        let st = &self.secrets;
        let n = st.ticked_count();
        let mut body = v_flex()
            .id("rewrite-secrets")
            .size_full()
            .gap_1()
            .child(line(s::ROTATE_FIRST.get(), skin.warning))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(self.run_button(
                        skin,
                        s::BTN_SCAN.get(),
                        self.scanning(),
                        st.result.is_none(),
                        cx,
                        |this, cx| this.start_scan(cx),
                    )),
            );
        if let Some(r) = &st.result {
            let mut parts = vec![s::summary(r.scan.commits, r.scan.blobs_scanned)];
            if r.scan.blobs_skipped_binary > 0 {
                parts.push(s::skipped_binary(r.scan.blobs_skipped_binary));
            }
            if r.scan.blobs_skipped_large > 0 {
                parts.push(s::skipped_large(r.scan.blobs_skipped_large));
            }
            body = body.child(cell(parts.join("; "), muted));
        }
        body = body.child(cell(s::NOT_EXHAUSTIVE.get(), muted));
        if let Some(reason) = self.secrets_stale_reason() {
            body = body.child(line(reason.get(), skin.warning));
        }
        if let Some(why) = &st.error {
            body = body.child(line(why.clone(), skin.danger));
        }
        if st.result.is_none() {
            if !self.scanning() {
                body = body.child(line(s::IDLE.get(), skin.text));
            }
            return body.into_any_element();
        }
        if st.is_empty() {
            return body
                .child(line(s::NONE_FOUND.get(), skin.text))
                .into_any_element();
        }
        let cursor = st.cursor.min(st.len() - 1);
        let rows: Vec<AnyElement> = st
            .findings()
            .iter()
            .enumerate()
            .map(|(ix, f)| {
                let on = st.result.as_ref().is_some_and(|r| r.ticked.contains(&f.id));
                let path = if f.more_paths > 0 {
                    s::finding_files(u64::from(f.more_paths), &f.path)
                } else {
                    f.path.clone()
                };
                list_row(
                    skin,
                    ix,
                    on,
                    ix == cursor,
                    vec![
                        col(rule_text(f), skin.text, 170.0, false),
                        col(f.preview.clone(), skin.accent, 170.0, false),
                        cell(path, muted),
                    ],
                    cx,
                )
            })
            .collect();
        let f = &st.findings()[cursor];
        let path = if f.more_paths > 0 {
            s::finding_files(u64::from(f.more_paths), &f.path)
        } else {
            f.path.clone()
        };
        body = body
            .child(self.list_box(rows))
            .child(heading(path, skin.text))
            .child(cell(
                s::detail_span(short(&f.first_commit), short(&f.last_commit)),
                muted,
            ))
            .child(cell(s::detail_counts(f.commits, f.blobs), muted));
        let remove = if n == 0 {
            s::BTN_REMOVE.get().to_string()
        } else {
            s::btn_remove_n(n)
        };
        body.child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    button(skin, "rewrite-secrets-remove", remove, n > 0)
                        .debug_selector(|| "rewrite-secrets-remove".into())
                        .when(n == 0, |d| d.opacity(0.5))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.remove_findings(window, cx)),
                        ),
                )
                .children(self.tick_buttons(skin, cx)),
        )
        .into_any_element()
    }

    /// The rows in a box that scrolls and follows the cursor.
    fn list_box(&self, rows: Vec<AnyElement>) -> AnyElement {
        v_flex()
            .id("rewrite-list")
            .gap_0p5()
            .flex_1()
            .min_h(zpx(60.0))
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .children(rows)
            .into_any_element()
    }

    // ---- Size ------------------------------------------------------------------------------------------

    fn size_tab(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let muted = skin.muted;
        let st = &self.size;
        let mut body = v_flex().id("rewrite-size").size_full().gap_1();
        body = body.child(
            h_flex()
                .gap_2()
                .items_center()
                .flex_wrap()
                .child(self.run_button(
                    skin,
                    z::BTN_ANALYSE.get(),
                    self.analysing(),
                    st.result.is_none(),
                    cx,
                    |this, cx| this.start_analysis(cx),
                )),
        );
        if self.analysing() {}
        if let Some(r) = &st.result {
            let a = &r.analysis;
            body = body
                .child(cell(
                    z::summary(
                        a.commits,
                        a.blobs_total,
                        human_size(a.bytes_total),
                        human_size(a.disk_total),
                    ),
                    muted,
                ))
                .child(cell(
                    z::totals(
                        human_size(a.bytes_in_head),
                        human_size(a.bytes_history_only),
                    ),
                    muted,
                ));
            if a.blobs_cut + a.folders_cut + a.deleted_cut > 0 {
                let cut = a.blobs_cut.max(a.folders_cut).max(a.deleted_cut);
                body = body.child(cell(z::capped(a.top, cut), muted));
            }
        }
        if let Some(reason) = self.size_stale_reason() {
            body = body.child(line(reason.get(), skin.warning));
        }
        if let Some(why) = &st.error {
            body = body.child(line(why.clone(), skin.danger));
        }
        if st.result.is_none() {
            if !self.analysing() {
                body = body
                    .child(line(z::INTRO.get(), skin.text))
                    .child(line(z::IDLE.get(), muted));
            }
            return body.into_any_element();
        }
        // The selected view and order are lit as the terminal UI's primary buttons.
        let (border, primary, plain) = (skin.border, skin.button_hover(true), skin.hover);
        let lit = skin.clone();
        let chip = move |id: (&'static str, usize), on: bool, label: &'static str| {
            let el = div()
                .id(id)
                .px_2()
                .h(zpx(22.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(border)
                .text_xs()
                .cursor_pointer()
                .hover(move |d| d.bg(if on { primary } else { plain }))
                .child(label);
            if on {
                crate::theme::primary_button(el, &lit)
            } else {
                el
            }
        };
        body = body.child(
            h_flex()
                .gap_1()
                .items_center()
                .flex_wrap()
                .child(cell(z::SHOW_LABEL.get(), muted))
                .children(SizeView::ALL.into_iter().enumerate().map(|(i, v)| {
                    chip(("rewrite-size-view", i), v == st.view, v.label().get())
                        .on_click(cx.listener(move |this, _, _, cx| this.set_size_view(v, cx)))
                }))
                .child(cell(z::SORT_LABEL.get(), muted))
                .children(SizeSort::ALL.into_iter().enumerate().map(|(i, o)| {
                    chip(("rewrite-size-sort", i), o == st.sort, o.label().get())
                        .on_click(cx.listener(move |this, _, _, cx| this.set_size_sort(o, cx)))
                })),
        );
        let rows = st.rows();
        if rows.is_empty() {
            return body
                .child(line(z::NONE_FOUND.get(), skin.text))
                .into_any_element();
        }
        let cursor = st.cursor.min(rows.len() - 1);
        let elements: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(ix, row)| {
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
                let path = match row {
                    Row::Blob(b) if b.more_paths > 0 => {
                        z::paths_more(u64::from(b.more_paths), &b.path)
                    }
                    Row::Folder(f) => format!("{}/", f.path),
                    _ => row.path().to_string(),
                };
                list_row(
                    skin,
                    ix,
                    st.ticked.contains(&row.key()),
                    ix == cursor,
                    vec![
                        col(human_size(row.size()), skin.accent, 64.0, true),
                        col(
                            state,
                            if row.gone() { skin.warning } else { muted },
                            90.0,
                            false,
                        ),
                        cell(path, skin.text),
                    ],
                    cx,
                )
            })
            .collect();
        let head = heading(rows[cursor].path().to_string(), skin.text);
        let detail = match rows[cursor] {
            Row::Blob(b) => vec![
                z::detail_span(short(&b.first_commit), short(&b.last_commit)),
                z::detail_blob(human_size(b.size), human_size(b.disk_size)),
            ],
            Row::Folder(f) => vec![z::detail_folder(f.blobs, human_size(f.size))],
            Row::Deleted(d) => vec![
                z::detail_span(short(&d.first_commit), short(&d.last_commit)),
                z::detail_deleted(d.versions, human_size(d.size)),
            ],
        };
        let n = st.ticked_count();
        let over = st.over_limit();
        body = body.child(self.list_box(elements));
        if n > 0 {
            body = body.child(cell(
                z::estimate(n as u64, human_size(st.ticked_bytes())),
                skin.warning,
            ));
            if let Some(limit) = over {
                let (count, bytes) = st.over_estimate(limit);
                body = body.child(cell(z::estimate_over(count, human_size(bytes)), muted));
            }
        }
        body = body
            .child(head)
            .children(detail.into_iter().map(|d| cell(d, muted)));
        let remove = if n == 0 {
            z::BTN_REMOVE.get().to_string()
        } else {
            z::btn_remove_n(n)
        };
        let over_label = match over {
            Some(limit) => z::btn_remove_over(human_size(limit + 1)),
            None => z::btn_remove_over("..."),
        };
        body.child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    button(skin, "rewrite-size-remove", remove, n > 0)
                        .debug_selector(|| "rewrite-size-remove".into())
                        .when(n == 0, |d| d.opacity(0.5))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.remove_ticked_paths(window, cx)),
                        ),
                )
                .child(
                    button(skin, "rewrite-size-over", over_label, false)
                        .when(over.is_none(), |d| d.opacity(0.5))
                        .on_click(cx.listener(|this, _, window, cx| this.remove_over(window, cx))),
                )
                .children(self.tick_buttons(skin, cx)),
        )
        .into_any_element()
    }

    // ---- Identities ------------------------------------------------------------------------------------

    fn identities_tab(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let muted = skin.muted;
        let st = &self.identities;
        let can = self.can_merge();
        let total = st.rows().len() as u64;
        let mut body = v_flex()
            .id("rewrite-identities")
            .size_full()
            .gap_1()
            .child(cell(m::INTRO.get(), muted))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(
                        button(skin, "rewrite-ident-merge", m::BTN_MERGE.get(), can)
                            .when(!can, |d| d.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| this.open_merge_pick(cx))),
                    )
                    .child(
                        button(skin, "rewrite-ident-refresh", m::BTN_REFRESH.get(), false)
                            .when(st.load.is_some(), |d| d.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.identities.error = None;
                                this.load_identities(cx);
                            })),
                    )
                    .children(self.tick_buttons(skin, cx))
                    .child(cell(m::selected(st.ticked_count() as u64, total), muted)),
            );
        if let Some(why) = &st.error {
            body = body.child(line(why.clone(), skin.danger));
        } else if st.load.is_some() || st.saving.is_some() {
            body = body.child(line(m::LOADING.get(), muted));
        } else if let Some(done) = &st.done {
            body = body.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(line(m::merged(done.added as u64, &done.file), skin.text))
                    .child(
                        button(skin, "rewrite-ident-undo", m::BTN_UNDO.get(), false).on_click(
                            cx.listener(|_, _, window, cx| {
                                crate::commands::run_id_later("global.undo", window, cx);
                            }),
                        ),
                    ),
            );
        } else if st.loaded.as_ref().is_some_and(|l| !l.list.has_mailmap) {
            body = body.child(cell(m::no_file(m::BTN_MERGE.get()), muted));
        }
        let rows = st.rows();
        if rows.is_empty() {
            if st.loaded.is_some() {
                body = body.child(line(m::NONE.get(), skin.text));
            }
            return body.into_any_element();
        }
        let cursor = st.cursor.min(rows.len() - 1);
        let elements: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(ix, row)| {
                let ident = ident_model::show(&row.ident());
                let mut cells = vec![cell(
                    ident,
                    if row.mapped_to.is_some() {
                        muted
                    } else {
                        skin.text
                    },
                )];
                if let Some(to) = &row.mapped_to {
                    cells.push(cell(m::mapped(ident_model::show(to)), muted));
                }
                cells.push(div().flex_1().into_any_element());
                cells.push(cell(m::counts(row.as_author, row.as_committer), muted));
                list_row(
                    skin,
                    ix,
                    st.ticked.contains(&row.ident()),
                    ix == cursor,
                    cells,
                    cx,
                )
            })
            .collect();
        body.child(self.list_box(elements)).into_any_element()
    }

    /// The offer under the Summary of a plan that changes authors on pushed commits.
    pub(super) fn mailmap_offer_row(
        &self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.mailmap_offer() {
            return None;
        }
        Some(
            v_flex()
                .id("rewrite-mailmap-offer")
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .child(m::OFFER.get()),
                )
                // The button as wide as its label, as the terminal UI's.
                .child(
                    h_flex().child(
                        button(skin, "rewrite-mailmap-use", m::OFFER_BTN.get(), false)
                            .when(self.busy(), |d| d.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| this.use_mailmap_instead(cx))),
                    ),
                )
                .into_any_element(),
        )
    }
}
